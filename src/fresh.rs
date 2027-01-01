//! Seasons that follow those in the library: announced, on their way, or out but not there yet. TVmaze knows them by the
//! public number of the series; names and plots in other languages than English come from JustWatch.
use crate::lang::{tf, tr};
use crate::{about::date, discover, jellyfin::*, log, settings::{kids, on, K}, told, web, App, Msg};
use serde_json::Value;
use std::{collections::HashMap, time::{Duration, Instant}};

const AT: &str = "https://api.tvmaze.com";
/// What was found for a series, and when it was asked for.
pub type Found = HashMap<String, (Instant, Vec<Row>)>;
type Names = HashMap<(i64, i64), (String, String)>;

/// The number of the last season there; extras do not count.
fn last(rows: &[Row]) -> Option<i64> { rows.iter().filter(|r| r.title != tr("Extras")).flat_map(|r| &r.items).filter(|i| i.kind == Kind::Episode).filter_map(|i| told::place(&i.sub)).map(|p| p.0).max() }
/// One row per season after `last`, from the two answers of TVmaze. `today` as "2027-01-31".
fn rows(seasons: &Value, episodes: &Value, last: i64, today: &str, show: &Item, names: &Names) -> Vec<Row> {
    let n = |v: &Value, k: &str| v[k].as_i64().unwrap_or(0);
    let mut l: Vec<&Value> = seasons.as_array().into_iter().flatten().filter(|s| n(s, "number") > last && n(s, "number") < 1000).collect(); l.sort_by_key(|s| n(s, "number"));
    l.into_iter().take(3).map(|x| {
        let no = n(x, "number");
        let mut eps: Vec<&Value> = episodes.as_array().into_iter().flatten().filter(|e| n(e, "season") == no && n(e, "number") > 0).collect(); eps.sort_by_key(|e| n(e, "number"));
        let from = Some(s(x, "premiereDate")).filter(|d| !d.is_empty()).or_else(|| eps.iter().map(|e| s(e, "airdate")).filter(|d| !d.is_empty()).min()).unwrap_or_default();
        let when = if from.is_empty() { tr("Angekündigt").to_string() } else if from.as_str() > today { tf("Ab {}", &[&date(&from)]) } else { tr("Noch nicht in deiner Bibliothek").into() };
        let card = |k: i64, title: String, sub: String, pic: String, about: String| Item { id: format!("fresh-{}-{no}-{k}", show.id), title, sub, other: pic, overview: about, backdrop_of: show.backdrop_of.clone(), tmdb_id: show.tmdb_id.clone(), series: "tv".into(), set: no.to_string(), kind: Kind::Soon, ..Item::default() };
        let items = if eps.is_empty() { vec![card(0, show.title.clone(), when.clone(), String::new(), String::new())] } else { eps.iter().map(|e| {
            let k = n(e, "number"); let day = date(&s(e, "airdate")); let (name, plot) = names.get(&(no, k)).cloned().unwrap_or_default();
            let name = if !name.is_empty() { name } else { let t = s(e, "name"); if t.is_empty() || t.eq_ignore_ascii_case("tba") || t == format!("Episode {k}") { tf("Folge {}", &[&k]) } else { t } };
            // Picture and plot of an episode nobody here has seen yet.
            let shy = on(K::Spoiler); let plot = if shy { String::new() } else if plot.is_empty() { told::plain(&s(e, "summary")) } else { plot };
            card(k, name, if day.is_empty() { format!("S{no} E{k}") } else { format!("S{no} E{k}  ·  {day}") }, if shy { String::new() } else { s(&e["image"], "medium") }, plot)
        }).collect() };
        Row { title: format!("{}  ·  {when}", tf("Staffel {}", &[&no])), items, shape: Shape::Wide, ..Row::default() }
    }).collect()
}
/// Puts the new seasons behind those that are there, before the extras.
pub fn add(rows: &mut Vec<Row>, new: &[Row]) {
    rows.retain(|r| !r.items.first().is_some_and(|i| i.id.starts_with("fresh-")));
    let at = rows.iter().rposition(|r| r.title != tr("Extras") && r.items.first().is_some_and(|i| i.kind == Kind::Episode)).map_or(0, |n| n + 1);
    rows.splice(at..at, new.iter().cloned());
}
fn ask(show: &Item, last: i64) -> Result<Vec<Row>, String> {
    let id = web::json(&format!("{AT}/lookup/shows?imdb={}", show.imdb))?["id"].as_i64().ok_or("no such series")?;
    let seasons = web::json(&format!("{AT}/shows/{id}/seasons"))?;
    if !seasons.as_array().into_iter().flatten().any(|s| s["number"].as_i64().is_some_and(|n| n > last)) { return Ok(vec![]); }
    let episodes = web::json(&format!("{AT}/shows/{id}/episodes"))?;
    let names = if crate::lang::code() == "en" || episodes.as_array().into_iter().flatten().all(|e| e["season"].as_i64().unwrap_or(0) <= last) { Names::new() } else { told::names(show).unwrap_or_default() };
    Ok(rows(&seasons, &episodes, last, &day(crate::together::now() / 86_400_000), show, &names))
}
impl App {
    /// Called with every series page that arrives: what is known goes in at once, else it is asked for.
    pub fn fresh(&mut self, head: &Item, rows: &mut Vec<Row>) {
        if head.kind != Kind::Series || kids() || !on(K::Seasons) { return; }
        let Some(last) = last(rows) else { return };
        if let Some((t, l)) = self.fresh.get(&head.id) { if t.elapsed() < Duration::from_secs(6 * 3600) {
            let l: Vec<Row> = l.iter().filter(|r| r.items.first().and_then(|i| i.set.parse().ok()).is_some_and(|n: i64| n > last)).cloned().collect(); return add(rows, &l);
        } }
        if head.imdb.len() < 4 || !head.imdb.starts_with("tt") || !head.imdb[2..].bytes().all(|b| b.is_ascii_digit()) { return; }
        self.fresh.insert(head.id.clone(), (Instant::now(), vec![]));
        let show = head.clone(); self.fetch(move |_| Ok(Msg::Fresh(show.id.clone(), ask(&show, last).map_err(|e| log!("seasons: {e}")).ok())));
    }
    pub fn fresh_came(&mut self, id: String, l: Option<Vec<Row>>) {
        // Without an answer it is asked again next time.
        let Some(l) = l else { self.fresh.remove(&id); return };
        log!("seasons to come: {}", l.len()); self.fresh.insert(id.clone(), (Instant::now(), l.clone())); if l.is_empty() { return; }
        for p in self.over.iter_mut().filter(|p| p.loaded && p.view == View::Detail(id.clone())) { let mut r = p.rows.clone(); add(&mut r, &l); p.refresh(None, r, None); }
    }
}
pub fn known(i: &Item) -> bool { i.id.starts_with("fresh-") }
/// What OK offers on such a card.
pub fn can_ask(i: &Item, sv: &discover::Services) -> bool { known(i) && i.asked == 0 && !i.tmdb_id.is_empty() && sv.0[discover::SEERR].is_some() }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn own() -> Vec<Row> {
        let e = |s: i64, n: i64| Item { id: format!("e{s}{n}"), kind: Kind::Episode, sub: format!("S{s} E{n} · Name"), ..Item::default() };
        vec![Row { title: "Staffel 1".into(), items: vec![e(1, 1)], shape: Shape::Wide, ..Row::default() }, Row { title: "Staffel 2".into(), items: vec![e(2, 1), e(2, 2)], shape: Shape::Wide, ..Row::default() }, Row { title: "Extras".into(), items: vec![e(0, 1)], shape: Shape::Wide, ..Row::default() }, Row { title: "Besetzung".into(), items: vec![Item::default()], shape: Shape::Face, ..Row::default() }]
    }
    fn came(today: &str) -> Vec<Row> {
        let s = json!([{"number":5,"premiereDate":null},{"number":1,"premiereDate":"2020-01-01"},{"number":3,"premiereDate":"2026-06-21"},{"number":4,"premiereDate":"2027-03-12"}]);
        let e = json!([{"season":3,"number":2,"name":"Episode 2","airdate":"2026-06-28","image":null,"summary":null},{"season":3,"number":1,"name":"First","airdate":"2026-06-21","image":{"medium":"https://x/a.jpg"},"summary":"<p>Tom &amp; Eva</p>"},{"season":4,"number":1,"name":"TBA","airdate":"2027-03-12"},{"season":1,"number":1,"name":"Old","airdate":"2020-01-01"}]);
        rows(&s, &e, 2, today, &Item { id: "x".into(), title: "Serie".into(), backdrop_of: "x".into(), tmdb_id: "7".into(), ..Item::default() }, &Names::from([((3, 2), ("Zweite".into(), "Worum".into()))]))
    }
    #[test] fn next_seasons() {
        let r = came("2027-01-01"); let t: Vec<_> = r.iter().map(|r| (r.title.as_str(), r.items.len())).collect();
        assert_eq!(t, [("Staffel 3  ·  Noch nicht in deiner Bibliothek", 2), ("Staffel 4  ·  Ab 12. März 2027", 1), ("Staffel 5  ·  Angekündigt", 1)]);
        let a = &r[0].items; assert_eq!((a[0].title.as_str(), a[0].sub.as_str(), a[0].overview.as_str(), a[0].other.as_str()), ("First", "S3 E1  ·  21. Juni 2026", "Tom & Eva", "https://x/a.jpg"));
        assert_eq!((a[1].title.as_str(), a[1].overview.as_str(), r[1].items[0].title.as_str(), r[2].items[0].title.as_str()), ("Zweite", "Worum", "Folge 1", "Serie"));
    }
    #[test] fn place_in_page() {
        let mut p = own(); assert_eq!(last(&p), Some(2)); assert_eq!(last(&p[2..]), None);
        let play = crate::page::continue_at(&p); let new = came("2027-01-01"); add(&mut p, &new); add(&mut p, &new);
        let t: Vec<_> = p.iter().map(|r| r.title.split("  ·").next().unwrap_or("")).collect(); assert_eq!(t, ["Staffel 1", "Staffel 2", "Staffel 3", "Staffel 4", "Staffel 5", "Extras", "Besetzung"]);
        // Nothing that is not there may count as the episode to go on with.
        assert_eq!(crate::page::continue_at(&p), play); assert_eq!(last(&p), Some(2));
    }
}
