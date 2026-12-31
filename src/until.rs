//! "Muss um 22:30 Uhr aus sein": only what is over by then.
use crate::lang::{tf, tr};
use crate::{jellyfin::*, ui::local, App};

/// The next half hours to choose from, in minutes since 1970, for the minute it is now.
pub fn times(now: i64) -> Vec<i64> { let first = (now + 40 + 29) / 30 * 30; (0..12).map(|n| first + n * 30).collect() }
/// The time chosen last, if it lies ahead tonight, else a good one and a half hours from now.
pub fn usual(now: i64, of_day: i64, last: i64) -> i64 { let l = times(now); l.iter().copied().find(|t| (of_day + t - now).rem_euclid(1440) == last).unwrap_or_else(|| l.iter().copied().find(|t| *t >= now + 105).unwrap_or(l[0])) }
/// What fits, best use of the evening first. `clock` names a minute since 1970.
pub fn rows(films: &[Item], going: &[Item], now: i64, until: i64, clock: &dyn Fn(i64) -> String) -> Vec<Row> {
    let tag = |i: &Item, at: i64| Item { tag: tf("bis {}", &[&clock(at)]), ..i.clone() };
    // A minute to get it going.
    let end = |i: &Item, from: i64| { let left = i.runtime_ms - from; (left > 0).then(|| now + 1 + (left + 59_999) / 60_000).filter(|e| *e <= until) };
    let doors = times(now).into_iter().map(|t| Item { id: format!("until:{t}"), title: clock(t), tag: if t == until { tr("Gewählt").into() } else { String::new() }, kind: Kind::Door, ..Item::default() }).collect();
    let on: Vec<Item> = going.iter().filter_map(|i| end(i, i.resume_ms).map(|e| tag(i, e))).collect();
    let begun = |i: &Item| on.iter().any(|x| x.id == i.id);
    let mut fits: Vec<(i64, &Item)> = films.iter().filter(|i| i.kind == Kind::Movie && !begun(i)).filter_map(|i| Some((end(i, 0)?, i))).collect(); fits.sort_by_key(|x| std::cmp::Reverse(x.0));
    let pick = |f: &dyn Fn(i64, &Item) -> bool, best: bool| { let mut l: Vec<&(i64, &Item)> = fits.iter().filter(|x| f(x.0, x.1)).collect(); if best { l.sort_by(|a, b| b.1.crowd.unwrap_or(0.0).total_cmp(&a.1.crowd.unwrap_or(0.0))); } l.into_iter().take(40).map(|x| tag(x.1, x.0)).collect::<Vec<_>>() };
    let near = until - 30;
    let mut out = vec![Row { title: tr("Aus sein muss es um").into(), items: doors, shape: Shape::Tile, ..Row::default() }];
    for (t, items, shape, direct) in [(tr("Das schaffst du noch zu Ende"), on.clone(), Shape::Wide, true), (tr("Passt genau"), pick(&|e, i| e > near && !i.played, true), Shape::Poster, false), (tr("Ist früher aus"), pick(&|e, i| e <= near && !i.played, false), Shape::Poster, false), (tr("Schon gesehen, passt auch"), pick(&|_, i| i.played, true), Shape::Poster, false)] { if !items.is_empty() { out.push(Row { title: t.into(), items, shape, direct, grid: false }); } }
    out
}
pub fn now() -> i64 { crate::together::now() / 60_000 }
pub fn name(t: i64) -> String { local((t - now()) * 60_000).0 }
fn of_day(t: i64) -> i64 { let n = name(t); n.split_once(':').map_or(0, |(h, m)| h.parse::<i64>().unwrap_or(0) * 60 + m.parse::<i64>().unwrap_or(0)) }
impl App {
    pub fn until_open(&mut self, t: Option<i64>) {
        self.fill_index(); let n = now();
        let t = t.unwrap_or_else(|| usual(n, of_day(n), self.prefs["until"].as_i64().unwrap_or(22 * 60 + 30)));
        if self.prefs["until"] != of_day(t) { self.prefs["until"] = of_day(t).into(); self.save_prefs(); }
        // Another time replaces the page instead of lying on top of it.
        if matches!(self.over.last().map(|p| &p.view), Some(View::Until(_))) { self.over.pop(); }
        self.push(View::Until(t), &tf("Fertig bis {}", &[&name(t)]));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn f(id: &str, min: i64, seen: bool, crowd: f64) -> Item { Item { id: id.into(), runtime_ms: min * 60_000, played: seen, crowd: Some(crowd), ..Item::default() } }
    #[test] fn what_fits() {
        let films = [f("lang", 200, false, 9.0), f("a", 100, false, 6.0), f("b", 95, false, 8.0), f("kurz", 40, false, 7.0), f("alt", 90, true, 7.0)]; let going = [Item { resume_ms: 170 * 60_000, ..f("lang", 200, false, 9.0) }, f("folge", 121, false, 1.0)];
        let r = rows(&films, &going, 1000, 1120, &|t| t.to_string()); let ids = |n: usize| r[n].items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>();
        assert_eq!((ids(1), ids(2), ids(3), ids(4)), (vec!["lang"], vec!["b", "a"], vec!["kurz"], vec!["alt"])); assert_eq!((r[1].items[0].tag.as_str(), r[2].items[1].tag.as_str()), ("bis 1031", "bis 1101"));
        assert!(r[0].items.iter().all(|i| i.tag.is_empty())); let r = rows(&films, &[], 1000, 1110, &|t| t.to_string()); assert_eq!(r[0].items.iter().find(|i| !i.tag.is_empty()).map(|i| i.id.as_str()), Some("until:1110"));
    }
    #[test] fn choosing_the_time() { let l = times(1000); assert_eq!((l[0], l[1], l.len()), (1050, 1080, 12)); assert_eq!((usual(1200, 1200, 1350), usual(1200, 1200, 600), usual(1380, 1380, 30)), (1350, 1320, 1470)); }
}
