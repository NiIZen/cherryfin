//! Film series with missing parts. Seerr knows them best; without it Wikidata does. The own films are named there only by their public numbers.
use crate::lang::{bare, tf, tr};
use crate::{discover::{self, Services}, jellyfin::*, log, web, App, Msg};
use serde_json::{json, Value};
use std::{collections::{BTreeMap, HashMap}, path::Path, thread, time::Duration};

/// A series: its name and its parts as (TMDb, IMDb, title, year, picture).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Set { pub name: String, pub parts: Vec<Part> }
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Part { pub tmdb: String, pub imdb: String, pub title: String, pub year: i64, pub pic: String, pub asked: i32 }

/// Each language keeps its own names.
pub fn file() -> String { match crate::lang::now() { 0 => "gaps.json".into(), _ => format!("gaps-{}.json", crate::lang::code()) } }
fn seerr(sv: &Services, ids: &[String]) -> Result<Vec<Set>, String> {
    let x = sv.0[discover::SEERR].as_ref().ok_or("Seerr ist nicht verbunden")?; let mut out = vec![]; let mut bad = None;
    for four in ids.chunks(4) { thread::scope(|t| for h in four.iter().map(|id| t.spawn(move || x.get(&format!("/api/v1/collection/{id}?language={}", crate::lang::code())))).collect::<Vec<_>>() { match h.join().unwrap_or(Err("Fehler".into())) { Ok(v) => out.push(from_seerr(&v)), Err(e) => bad = Some(e) } }); }
    match bad { Some(e) if out.is_empty() => Err(e), _ => Ok(out) }
}
fn from_seerr(v: &Value) -> Set {
    Set { name: bare(&s(v, "name")), parts: v["parts"].as_array().into_iter().flatten().map(|p| { let i = discover::from_seerr(p, false); Part { year: i.sub.parse().unwrap_or(0), tmdb: i.tmdb_id, imdb: i.imdb, title: i.title, pic: i.other, asked: i.asked } }).collect() }
}
/// One question for many films at once: Wikidata wants few requests rather than small ones.
fn wikidata(tmdb: &[String]) -> Result<Vec<Set>, String> {
    let lang = crate::lang::code(); let q = format!("SELECT ?s ?t (SAMPLE(?i0) AS ?i) (SAMPLE(?nd) AS ?de) (SAMPLE(?ne) AS ?en) (SAMPLE(?sd) AS ?sde) (SAMPLE(?se) AS ?sen) (MIN(YEAR(?d)) AS ?y) WHERE {{ VALUES ?own {{ {} }} ?x wdt:P4947 ?own; wdt:P179 ?s. ?f wdt:P179 ?s; wdt:P4947 ?t. OPTIONAL {{ ?f wdt:P345 ?i0 }} OPTIONAL {{ ?f wdt:P577 ?d }} OPTIONAL {{ ?f rdfs:label ?nd FILTER(LANG(?nd)=\"{lang}\") }} OPTIONAL {{ ?f rdfs:label ?ne FILTER(LANG(?ne) IN (\"mul\",\"en\")) }} OPTIONAL {{ ?s rdfs:label ?sd FILTER(LANG(?sd)=\"{lang}\") }} OPTIONAL {{ ?s rdfs:label ?se FILTER(LANG(?se) IN (\"mul\",\"en\")) }} }} GROUP BY ?s ?t", tmdb.iter().map(|t| format!("\"{t}\"")).collect::<Vec<_>>().join(" "));
    let b = web::call("https://query.wikidata.org/sparql", None, Some(&format!("format=json&query={}", encode(&q))), 75)?;
    Ok(from_wikidata(&serde_json::from_slice(&b).map_err(|e| e.to_string())?))
}
fn from_wikidata(v: &Value) -> Vec<Set> {
    let mut by: BTreeMap<String, Set> = BTreeMap::new();
    for b in v["results"]["bindings"].as_array().into_iter().flatten() {
        let g = |k: &str| s(&b[k], "value"); let or = |a: &str, z: &str| { let x = g(a); if x.is_empty() { g(z) } else { x } };
        let x = by.entry(g("s")).or_default(); x.name = or("sde", "sen"); if crate::lang::now() > 1 && list(&g("sen")) { x.name.clear(); } let title = or("de", "en"); if title.is_empty() || x.parts.iter().any(|p| p.tmdb == g("t")) { continue; }
        x.parts.push(Part { tmdb: g("t"), imdb: g("i"), title, year: g("y").parse().unwrap_or(0), ..Part::default() });
    }
    sensible(by.into_values().collect())
}
/// A series that is only a list, told by its German or English name.
fn list(n: &str) -> bool { let n = n.to_lowercase(); ["liste ", "greatest", "best ", "top ", "phase", "saga", " films", "kanon", "100", "500"].iter().any(|w| n.contains(w)) }
/// Lists of the best films are no series, and a trilogy inside a longer series is told by that one.
fn sensible(mut l: Vec<Set>) -> Vec<Set> {
    l.retain(|x| { let n = x.name.to_lowercase(); (2..=30).contains(&x.parts.len()) && !n.is_empty() && (crate::lang::now() > 1 || !list(&n)) });
    l.sort_by_key(|x| std::cmp::Reverse(x.parts.len())); let mut out: Vec<Set> = vec![];
    for x in l { if !out.iter().any(|o| x.parts.iter().all(|p| o.parts.iter().any(|q| q.tmdb == p.tmdb))) { out.push(x); } }
    for x in &mut out { x.name = bare(&x.name); } out
}
/// A picture and a title in the language of the app for a missing part.
fn dress(p: &mut Part) {
    let land = crate::lang::land(); let q = format!("query{{popularTitles(country:{land},first:6,filter:{{objectTypes:[MOVIE],searchQuery:{}}}){{edges{{node{{content(country:{land},language:\"{}\"){{title posterUrl externalIds{{tmdbId}}}}}}}}}}}}", json!(p.title), crate::lang::code());
    let Ok(v) = web::call("https://apis.justwatch.com/graphql", None, Some(&json!({ "query": q }).to_string()), 10).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string())) else { return };
    let Some(c) = v["data"]["popularTitles"]["edges"].as_array().into_iter().flatten().map(|e| &e["node"]["content"]).find(|c| c["externalIds"]["tmdbId"].as_str() == Some(&p.tmdb)) else { return };
    if let Some(u) = c["posterUrl"].as_str().filter(|u| u.starts_with("/poster/")) { p.pic = format!("https://images.justwatch.com{}", u.replace("{profile}", "s332").replace("{format}", "jpg")); }
    if let Some(t) = c["title"].as_str() { p.title = t.into(); }
}
fn save(l: &[Set]) -> Value { json!(l.iter().map(|x| json!({ "n": x.name, "p": x.parts.iter().map(|p| json!([p.tmdb, p.imdb, p.title, p.year, p.pic])).collect::<Vec<_>>() })).collect::<Vec<_>>()) }
fn load(v: &Value) -> Vec<Set> { let t = |v: &Value| v.as_str().unwrap_or("").to_string(); v.as_array().into_iter().flatten().map(|x| Set { name: s(x, "n"), parts: x["p"].as_array().into_iter().flatten().map(|p| Part { tmdb: t(&p[0]), imdb: t(&p[1]), title: t(&p[2]), year: p[3].as_i64().unwrap_or(0), pic: t(&p[4]), asked: 0 }).collect() }).collect() }

/// The series that lack a part which is already out.
fn lacking(mut l: Vec<Row>) -> Vec<Row> { l.retain(|r| !r.title.ends_with(tr("vollständig"))); l }
/// The missing parts themselves, those that are out and not yet requested; each says which series it completes.
fn missing(l: &[Row], year: i64) -> Vec<Item> {
    l.iter().flat_map(|r| r.items.iter().filter(|i| i.kind == Kind::Wish && i.asked == 0 && i.sub.parse().is_ok_and(|y: i64| y <= year)).map(|i| Item { sub: format!("{}  ·  {}", i.sub, r.title), ..i.clone() })).take(60).collect()
}
/// One row per series; own films and missing ones in their order.
pub fn rows(sets: &[Set], library: &[Item], year: i64) -> Vec<Row> {
    let mut own: HashMap<&str, &Item> = HashMap::new(); for i in library.iter().filter(|i| i.kind == Kind::Movie) { for k in [&i.tmdb_id, &i.imdb] { if !k.is_empty() { own.insert(k, i); } } }
    let mut out: Vec<(usize, Row)> = sets.iter().filter_map(|x| {
        let mut parts = x.parts.clone(); parts.sort_by_key(|p| if p.year == 0 { 9999 } else { p.year });
        let have = |p: &Part| own.get(p.tmdb.as_str()).or_else(|| own.get(p.imdb.as_str())).copied();
        let gone = parts.iter().filter(|p| have(p).is_none() && p.year > 0 && p.year <= year).count(); let there = parts.iter().filter(|p| have(p).is_some()).count(); if there == 0 { return None; }
        let items = parts.iter().map(|p| have(p).cloned().unwrap_or_else(|| { let mut i = discover::wish(false, p.tmdb.clone(), p.imdb.clone(), p.title.clone(), p.year, p.pic.clone(), String::new()); i.asked = p.asked; i.tag = if p.year == 0 { tr("Angekündigt").into() } else if p.year > year { tf("Kommt {}", &[&p.year]) } else { p.year.to_string() }; i })).collect();
        Some((gone, Row { title: format!("{}  ·  {}", x.name, if gone == 0 { tr("vollständig").into() } else if gone == 1 { tr("1 Teil fehlt").into() } else { tf("{} Teile fehlen", &[&gone]) }), items, shape: Shape::Poster, ..Row::default() }))
    }).collect();
    // Nearly complete ones first: there the least is missing.
    out.sort_by(|a, b| (a.0, &a.1.title).cmp(&(b.0, &b.1.title))); out.into_iter().map(|x| x.1).collect()
}
/// Only what is there, for series with at least two parts: collections for a library whose server keeps none.
pub fn owned(rows: Vec<Row>) -> Vec<Row> {
    let mut l: Vec<Row> = rows.into_iter().filter_map(|mut r| { r.items.retain(|i| i.kind != Kind::Wish); if let Some((n, _)) = r.title.split_once("  ·  ") { r.title = n.into(); } (r.items.len() > 1).then_some(r) }).collect(); l.sort_by_key(|r| r.title.to_lowercase()); l
}
fn year() -> i64 { day(crate::together::now() / 86_400_000)[..4].parse().unwrap_or(2026) }
/// Finds the series of a library; what was found stays good for two weeks.
pub fn page(library: &[Item], sv: &Services, at: &Path, tell: &dyn Fn(Vec<Row>)) -> Result<Vec<Row>, String> {
    // One film stands for each collection. Films TMDb knows no collection for have no series to complete.
    let mut one: BTreeMap<&str, &Item> = BTreeMap::new(); for i in library.iter().filter(|i| i.kind == Kind::Movie && !i.set.is_empty()) { one.entry(&i.set).or_insert(i); }
    let mut films: Vec<String> = one.values().map(|i| i.tmdb_id.clone()).collect(); if films.is_empty() { films = library.iter().filter(|i| i.kind == Kind::Movie).map(|i| i.tmdb_id.clone()).collect(); }
    films.retain(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())); let with = sv.0[discover::SEERR].is_some() && !one.is_empty(); let year = year();
    if with { let ids: Vec<String> = one.keys().filter(|k| k.bytes().all(|b| b.is_ascii_digit())).map(|k| k.to_string()).collect(); match seerr(sv, &ids) { Ok(l) => { log!("gaps: {} series from Seerr", l.len()); return Ok(rows(&l, library, year)); } Err(e) => log!("gaps: Seerr: {e}") } }
    let old = crate::read_json(at); let now = crate::together::now() / 1000; let sets = load(&old["sets"]);
    let done: Vec<&str> = old["films"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect(); let fresh = now - old["at"].as_i64().unwrap_or(0) < 14 * 86_400;
    if fresh && films.iter().all(|f| done.contains(&f.as_str())) { return Ok(rows(&sets, library, year)); }
    if !sets.is_empty() { tell(rows(&sets, library, year)); }
    log!("gaps: asking for {} films", films.len()); let mut all: Vec<Set> = vec![]; let mut bad = None;
    for (n, part) in films.chunks(60).enumerate() {
        if n > 0 { thread::sleep(Duration::from_secs(2)); }
        let r = wikidata(part).or_else(|e| if e == "HTTP 429" { log!("gaps: Wikidata asks for a pause"); thread::sleep(Duration::from_secs(62)); wikidata(part) } else { Err(e) });
        match r { Ok(l) => { all.extend(l); all = sensible(all); tell(rows(&all, library, year)); } Err(e) => { log!("gaps: {e}"); bad = Some(e); } }
    }
    if all.is_empty() { return bad.map_or(Ok(vec![]), |e| if sets.is_empty() { Err(format!("Wikidata: {e}")) } else { Ok(rows(&sets, library, year)) }); }
    let known: HashMap<&str, &Part> = sets.iter().flat_map(|x| &x.parts).filter(|p| !p.pic.is_empty()).map(|p| (p.tmdb.as_str(), p)).collect(); let mut asked = 0;
    for x in &mut all { if x.parts.iter().filter(|p| library.iter().any(|i| i.tmdb_id == p.tmdb)).count() == 0 { continue; }
        for p in x.parts.iter_mut().filter(|p| p.year > 0 && !library.iter().any(|i| i.tmdb_id == p.tmdb)) { if let Some(k) = known.get(p.tmdb.as_str()) { (p.pic, p.title) = (k.pic.clone(), k.title.clone()); } else if asked < 150 { asked += 1; dress(p); thread::sleep(Duration::from_millis(150)); } } }
    // With gaps in the answers it is asked again next time.
    let v = json!({ "at": now, "films": if bad.is_none() { films } else { vec![] }, "sets": save(&all) }); if let Err(e) = std::fs::write(at, v.to_string()) { log!("gaps not saved: {e}"); }
    Ok(rows(&all, library, year))
}
fn view(own: bool) -> View { if own { View::Collections } else { View::Gaps } }
impl App {
    /// What "Titel anfragen" offers at once; good for ten minutes.
    pub fn lack_load(&mut self) {
        if self.search.lack_at.is_some_and(|t| t.elapsed() < Duration::from_secs(600)) { return; }
        self.search.lack_at = Some(std::time::Instant::now());
        let (have, sv, at, tx) = (self.index.items.clone(), self.services.clone(), self.lines_at.with_file_name(file()), self.tx.clone());
        thread::spawn(move || { let r = page(&have, &sv, &at, &|r| { let _ = tx.send(Msg::Lack(missing(&r, year()))); }); match r { Ok(r) => { let _ = tx.send(Msg::Lack(missing(&r, year()))); } Err(e) => log!("gaps: {e}") } });
    }
    /// The page of missing parts, or the own series when the server knows no collections.
    pub fn gaps_load(&self, own: bool) -> impl FnOnce(&Client) -> Result<Msg, String> + Send + 'static {
        let (have, sv, at, tx) = (self.index.items.clone(), self.services.clone(), self.lines_at.with_file_name(file()), self.tx.clone());
        move |c: &Client| { let have = if have.is_empty() { c.index()? } else { have }; let r = page(&have, &sv, &at, &|r| { let r = if own { owned(r) } else { lacking(r) }; if !r.is_empty() { let _ = tx.send(Msg::Loaded(view(own), None, r)); } })?; let r = if own { owned(r) } else { lacking(r) }; log!("gaps: {} series", r.len()); Ok(Msg::Loaded(view(own), None, r)) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn p(id: &str, y: i64) -> Part { Part { tmdb: id.into(), title: id.into(), year: y, ..Part::default() } }
    #[test] fn missing_parts() {
        let lib = [Item { id: "x".into(), tmdb_id: "1".into(), title: "Eins".into(), ..Item::default() }, Item { id: "y".into(), imdb: "tt9".into(), ..Item::default() }];
        let sets = [Set { name: "A".into(), parts: vec![p("2", 2001), p("1", 1999), p("3", 2030), p("4", 0)] }, Set { name: "Voll".into(), parts: vec![Part { imdb: "tt9".into(), ..p("7", 2000) }, p("8", 2031)] }, Set { name: "Fremd".into(), parts: vec![p("70", 2000)] }];
        assert_eq!(rows(&sets, &lib, 2026).len(), 2); let r = lacking(rows(&sets, &lib, 2026)); assert_eq!(r.len(), 1); assert!(owned(r.clone()).is_empty()); assert_eq!(r[0].title, "A  ·  1 Teil fehlt"); assert_eq!(r[0].items.iter().map(|i| (i.kind == Kind::Wish, i.tag.as_str())).collect::<Vec<_>>(), [(false, ""), (true, "2001"), (true, "Kommt 2030"), (true, "Angekündigt")]);
        assert_eq!(missing(&r, 2026).iter().map(|i| (i.title.as_str(), i.sub.as_str())).collect::<Vec<_>>(), [("2", "2001  ·  A  ·  1 Teil fehlt")]);
        assert_eq!(load(&save(&sets)), sets);
    }
    #[test] fn sensible_series() {
        let x = |n: &str, l: &[&str]| Set { name: n.into(), parts: l.iter().map(|i| p(i, 2000)).collect() };
        let l = sensible(vec![x("Trilogie", &["1", "2"]), x("Batmanfilmreihe", &["1", "2", "3"]), x("100 Greatest Films", &["1", "9"]), x("", &["5", "6"]), x("Einer", &["5"])]); assert_eq!(l.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Batman"]);
    }
    #[test] fn answers() {
        let v = json!({"results":{"bindings":[{"s":{"value":"Q1"},"t":{"value":"603"},"en":{"value":"The Matrix"},"sde":{"value":"Matrix-Filmreihe"},"y":{"value":"1999"}},{"s":{"value":"Q1"},"t":{"value":"604"},"de":{"value":"Matrix Reloaded"},"en":{"value":"x"},"sde":{"value":"Matrix-Filmreihe"},"y":{"value":"2003"}}]}});
        let l = from_wikidata(&v); assert_eq!((l[0].name.as_str(), l[0].parts[0].title.as_str(), l[0].parts[1].title.as_str(), l[0].parts[1].year), ("Matrix", "The Matrix", "Matrix Reloaded", 2003));
        let x = from_seerr(&json!({"name":"Matrix Filmreihe","parts":[{"id":603,"title":"Matrix","releaseDate":"1999-03-30","posterPath":"/a.jpg"},{"id":5,"title":"Neu"}]})); assert_eq!((x.name.as_str(), x.parts[0].tmdb.as_str(), x.parts[0].year, x.parts[1].year), ("Matrix", "603", 1999, 0));
    }
}
