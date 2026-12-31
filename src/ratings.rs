//! What others think of a title: IMDb, Rotten Tomatoes, Metacritic, TVmaze. All of them without an account.
//! Only the public IMDb number of the title leaves the house.
use crate::lang::{tf, tr};
use crate::{jellyfin::{s, Item, Kind}, log, web};
use serde_json::Value;
use std::thread;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum By { Imdb, Tomatoes, Metacritic, Tmdb, Tvmaze, Server }
#[derive(Clone, PartialEq, Debug)]
pub struct Rating { pub by: By, pub text: String }

/// Jellyfin keeps an own rating from 0 to 10, here it is one to five stars; 0 is none.
pub fn stars(v: Option<f64>) -> usize { v.map_or(0, |v| (v / 2.0).round().clamp(1.0, 5.0) as usize) }
pub fn stored(stars: usize) -> Option<f64> { (stars > 0).then(|| stars.min(5) as f64 * 2.0) }
pub fn named(stars: usize) -> String { match stars { 0 => tr("Keine Bewertung").into(), 1 => tr("1 Stern").into(), n => tf("{} Sterne", &[&n]) } }
fn ten(v: f64) -> String { crate::lang::decimal(&format!("{v:.1}")) }
fn imdb(v: &Value) -> Option<f64> { v[0]["rating"].as_f64().filter(|r| *r > 0.0) }
/// Newest Tomatometer and Metascore, and IMDb in case the other source is away.
fn wikidata(v: &Value) -> (Option<i32>, Option<i32>, Option<f64>) {
    let all: Vec<_> = v["results"]["bindings"].as_array().into_iter().flatten().map(|b| { let f = |k: &str| s(&b[k], "value"); (f("by"), f("score"), f("method"), f("at")) }).collect();
    let newest = |ok: &dyn Fn(&(String, String, String, String)) -> bool| all.iter().filter(|x| ok(x)).max_by(|a, b| a.3.cmp(&b.3)).map(|x| x.1.clone());
    let number = |t: String, end: &str| t.trim().strip_suffix(end).and_then(|t| t.trim().replace(',', ".").parse::<f64>().ok());
    (newest(&|x| x.0.ends_with("/Q105584") && x.1.ends_with('%')).and_then(|t| number(t, "%")).map(|n| n.round() as i32),
     newest(&|x| x.0.ends_with("/Q150248") && x.1.ends_with("/100")).and_then(|t| number(t, "/100")).map(|n| n.round() as i32),
     newest(&|x| x.0.ends_with("/Q37312") && x.1.ends_with("/10")).and_then(|t| number(t, "/10")))
}
enum Answer { Stars(Option<Value>), Wiki(Option<Value>), Maze(Option<Value>) }
/// Everything known about a title, best known names first. Hands over what is there after every answer: one of the
/// sources may take ten seconds. Waits for IMDb first, as only then it is clear whose rating the server keeps.
pub fn of(i: &Item, mut tell: impl FnMut(Vec<Rating>)) -> usize {
    let id = i.imdb.as_str();
    let known = id.len() > 3 && id.starts_with("tt") && id[2..].bytes().all(|b| b.is_ascii_digit());
    if !known { let l = list(i, None, (None, None, None), None); let n = l.len(); tell(l); return n; }
    let ask = |what: &str, url: String| web::json(&url).map_err(|e| log!("ratings, {what}: {e}")).ok();
    let (tx, rx) = std::sync::mpsc::channel();
    thread::scope(|t| {
        let (a, b, c) = (tx.clone(), tx.clone(), tx);
        t.spawn(move || a.send(Answer::Stars(ask("imdb", format!("https://api.agregarr.org/api/ratings?id={id}")))));
        t.spawn(move || b.send(Answer::Wiki(ask("wikidata", format!("https://query.wikidata.org/sparql?format=json&query=SELECT%20%3Fby%20%3Fscore%20%3Fmethod%20%3Fat%20WHERE%20%7B%3Ff%20wdt%3AP345%20%22{id}%22%3Bp%3AP444%20%3Fs.%3Fs%20ps%3AP444%20%3Fscore.OPTIONAL%7B%3Fs%20pq%3AP447%20%3Fby%7DOPTIONAL%7B%3Fs%20pq%3AP459%20%3Fmethod%7DOPTIONAL%7B%3Fs%20pq%3AP585%20%3Fat%7D%7D")))));
        if i.kind == Kind::Series { t.spawn(move || c.send(Answer::Maze(ask("tvmaze", format!("https://api.tvmaze.com/lookup/shows?imdb={id}"))))); } else { drop(c); }
        let (mut stars, mut wiki, mut maze, mut ready, mut n) = (None, (None, None, None), None, false, 0);
        for m in rx {
            match m { Answer::Stars(v) => { stars = v.as_ref().and_then(imdb); ready = true; } Answer::Wiki(v) => if let Some(v) = v { wiki = wikidata(&v); }, Answer::Maze(v) => maze = v.and_then(|v| v["rating"]["average"].as_f64()) }
            if ready { let l = list(i, stars, wiki, maze); n = l.len(); tell(l); }
        }
        n
    })
}
fn list(i: &Item, stars: Option<f64>, wiki: (Option<i32>, Option<i32>, Option<f64>), maze: Option<f64>) -> Vec<Rating> {
    let stars = stars.or(wiki.2); let mut out = vec![];
    let mut add = |by: By, t: Option<String>| if let Some(text) = t { out.push(Rating { by, text }); };
    add(By::Imdb, stars.map(ten));
    add(By::Tomatoes, i.critics.map(|c| c.round() as i32).or(wiki.0).map(|c| format!("{c} %")));
    add(By::Metacritic, wiki.1.map(|m| m.to_string()));
    // Jellyfin does not say whose rating it stores. Close to IMDb's it may be IMDb's own.
    let own = i.crowd.filter(|c| *c > 0.0); let tmdb = i.tmdb && stars.zip(own).is_some_and(|(a, b)| (a - b).abs() > 0.15);
    add(if tmdb { By::Tmdb } else { By::Server }, own.map(ten));
    add(By::Tvmaze, maze.filter(|m| *m > 0.0).map(ten));
    out
}

#[cfg(test)]
mod tests {
    use super::*; use serde_json::json;
    #[test] fn own_stars() {
        for n in 0..=5 { assert_eq!(stars(stored(n)), n); }
        // Given elsewhere as thumbs or points.
        assert_eq!([1.0, 7.0, 10.0, 0.0].map(|v| stars(Some(v))), [1, 4, 5, 1]);
    }
    #[test] fn sources() {
        let e = |by: &str, score: &str, at: &str| json!({ "by": { "value": format!("http://www.wikidata.org/entity/{by}") }, "score": { "value": score }, "at": { "value": at } });
        let v = json!({ "results": { "bindings": [e("Q105584", "85%", "2021"), e("Q105584", "8.0/10", "2025"), e("Q105584", "89%", "2025"), e("Q150248", "82/100", ""), e("Q37312", "9.3/10", ""), e("Q2158761", "4,42/5", "")] } });
        assert_eq!(wikidata(&v), (Some(89), Some(82), Some(9.3))); assert_eq!(wikidata(&json!({})), (None, None, None));
        assert_eq!((imdb(&json!([{ "rating": 6 }])), imdb(&json!([]))), (Some(6.0), None));
        let i = Item { critics: Some(37.0), crowd: Some(6.5), tmdb: true, ..Default::default() };
        let l = list(&i, Some(6.0), (Some(40), None, None), None);
        assert_eq!(l.iter().map(|r| (r.by, r.text.as_str())).collect::<Vec<_>>(), [(By::Imdb, "6,0"), (By::Tomatoes, "37 %"), (By::Tmdb, "6,5")]);
        assert_eq!(list(&i, None, (None, None, None), Some(8.7)).iter().map(|r| r.by).collect::<Vec<_>>(), [By::Tomatoes, By::Server, By::Tvmaze]);
    }
}
