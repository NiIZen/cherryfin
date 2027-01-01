//! Finding something to watch: lists from JustWatch, TMDb and IMDb, wishes through Seerr, the calendar of Sonarr and Radarr.
//! The lists need no account. Seerr, Sonarr and Radarr are asked at the addresses the user entered, nothing else learns their keys.
use crate::lang::{tf, tr};
use crate::{jellyfin::*, log, settings::{get, on, K}, web};
use serde_json::{json, Value};
use std::{collections::HashMap, path::Path, thread};

pub const SEERR: usize = 0; pub const SONARR: usize = 1; pub const RADARR: usize = 2; pub const HOME: usize = 3;
pub const NAMES: [&str; 4] = ["Seerr", "Sonarr", "Radarr", "Home Assistant"];
/// What the second field is called.
pub fn key_name(n: usize) -> &'static str { if n == HOME { tr("Webhook-ID") } else { tr("API-Schlüssel") } }
pub fn key_place(n: usize) -> String { if n == HOME { tr("Steht in der Automation, die die Mitteilung schickt, beim Auslöser „Webhook“").into() } else { tf("Steht in {} unter Einstellungen  ·  Allgemein", &[&(NAMES[n])]) } }
pub const PORTS: [u16; 4] = [5055, 8989, 7878, 8123];
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Service { pub url: String, pub key: String }
impl Service {
    pub fn get(&self, path: &str) -> Result<Value, String> { serde_json::from_slice(&web::call(&format!("{}{path}", self.url), Some(&self.key), None, 8)?).map_err(|_| "Unerwartete Antwort".into()) }
}
#[derive(Clone, Default)]
pub struct Services(pub [Option<Service>; 4]);
impl Services {
    pub fn load(p: &Path) -> Self {
        let v = crate::read_json(p); let mut s = Services::default();
        for (n, name) in NAMES.iter().enumerate() { let (u, k) = (crate::jellyfin::s(&v[*name], "url"), crate::jellyfin::s(&v[*name], "key")); if !u.is_empty() && !k.is_empty() { s.0[n] = Some(Service { url: u, key: k }); } }
        s
    }
    /// Readable for this app only, like the sign-in.
    pub fn save(&self, p: &Path) {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt}; use std::io::Write;
        let v: serde_json::Map<_, _> = self.0.iter().zip(NAMES).filter_map(|(s, n)| s.as_ref().map(|s| (n.to_string(), json!({ "url": s.url, "key": s.key })))).collect();
        let r = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(p).and_then(|mut f| { f.set_permissions(std::fs::Permissions::from_mode(0o600))?; f.write_all(Value::Object(v).to_string().as_bytes()) });
        if let Err(e) = r { log!("services not saved: {e}"); }
    }
}
/// Addresses worth trying for what was typed.
fn places(t: &str, port: u16) -> Vec<String> {
    let t = t.trim().trim_end_matches('/'); if t.is_empty() || t.contains(char::is_whitespace) { return vec![]; }
    if t.contains("://") { return vec![t.into()]; }
    if t.contains(':') { vec![format!("http://{t}")] } else { vec![format!("http://{t}:{port}"), format!("http://{t}")] }
}
/// Tries address and key; the working one comes back.
pub fn connect(n: usize, url: &str, key: &str) -> Result<Service, String> {
    let mut why = tr("Bitte eine Adresse eingeben").to_string();
    if n == HOME && !key.trim().bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) { return Err(tr("Bitte nur die Webhook-ID eingeben, nicht die ganze Adresse").into()); }
    for u in places(url, PORTS[n]) {
        let s = Service { url: u, key: key.trim().into() };
        match s.get(if n == SEERR { "/api/v1/auth/me" } else if n == HOME { "/manifest.json" } else { "/api/v3/system/status" }) {
            Ok(v) if if n == SEERR { v["id"].is_number() } else if n == HOME { v["name"] == "Home Assistant" } else { v["appName"].as_str() == Some(NAMES[n]) } => return Ok(s),
            Ok(_) => why = tf("Dort antwortet nicht {}", &[&(NAMES[n])]),
            Err(e) => { log!("{}: {e}", NAMES[n]); why = match e.as_str() { "HTTP 401" | "HTTP 403" => "Der API-Schlüssel stimmt nicht".into(), e if e.starts_with("HTTP") || e == "Unerwartete Antwort" => tf("Dort antwortet nicht {}", &[&(NAMES[n])]), _ => tf("{} ist unter dieser Adresse nicht erreichbar", &[&(NAMES[n])]) }; if e == "HTTP 401" || e == "HTTP 403" { break; } }
        }
    }
    Err(why)
}

/// The library by the numbers other services use.
struct Own<'a>(HashMap<(bool, &'a str), &'a Item>);
impl<'a> Own<'a> {
    fn new(l: &'a [Item]) -> Self {
        let mut m = HashMap::new();
        for i in l.iter().filter(|i| matches!(i.kind, Kind::Movie | Kind::Series)) { for id in [&i.imdb, &i.tmdb_id] { if !id.is_empty() { m.entry((i.kind == Kind::Series, id.as_str())).or_insert(i); } } }
        Own(m)
    }
    fn find(&self, i: &Item) -> Option<&'a Item> { let s = i.series == "tv"; [&i.imdb, &i.tmdb_id].into_iter().filter(|x| !x.is_empty()).find_map(|x| self.0.get(&(s, x.as_str())).copied()) }
}
/// A title that is not in the library. `series` tells films ("movie") from series ("tv").
pub fn wish(tv: bool, tmdb: String, imdb: String, title: String, year: i64, poster: String, about: String) -> Item {
    let kind = if tv { "tv" } else { "movie" };
    Item { id: format!("wish-{kind}-{}", if tmdb.is_empty() { &imdb } else { &tmdb }), title, sub: if year > 0 { year.to_string() } else { String::new() }, badges: if tv { tr("Serie") } else { tr("Film") }.into(), overview: about, other: poster, imdb, tmdb_id: tmdb, series: kind.into(), kind: Kind::Wish, ..Item::default() }
}
fn number(v: &Value) -> String { v.as_i64().map(|n| n.to_string()).or(v.as_str().map(String::from)).unwrap_or_default() }

fn justwatch(tv: bool, sort: &str) -> Result<Vec<Item>, String> {
    let land = crate::lang::land(); let q = format!("query{{popularTitles(country:{land},first:40,sortBy:{sort},filter:{{objectTypes:[{}]}}){{edges{{node{{content(country:{land},language:\"{}\"){{title originalReleaseYear shortDescription posterUrl externalIds{{imdbId tmdbId}}}}}}}}}}}}", if tv { "SHOW" } else { "MOVIE" }, crate::lang::code());
    let b = web::call("https://apis.justwatch.com/graphql", None, Some(&json!({ "query": q }).to_string()), 12)?;
    let v: Value = serde_json::from_slice(&b).map_err(|e| e.to_string())?;
    let l = from_justwatch(&v, tv); if l.is_empty() { Err("keine Titel".into()) } else { Ok(l) }
}
fn from_justwatch(v: &Value, tv: bool) -> Vec<Item> {
    v["data"]["popularTitles"]["edges"].as_array().into_iter().flatten().map(|e| &e["node"]["content"]).filter(|c| c["title"].is_string()).map(|c| {
        let p = c["posterUrl"].as_str().filter(|p| p.starts_with("/poster/")).map(|p| format!("https://images.justwatch.com{}", p.replace("{profile}", "s332").replace("{format}", "jpg"))).unwrap_or_default();
        wish(tv, number(&c["externalIds"]["tmdbId"]), s(&c["externalIds"], "imdbId"), s(c, "title"), c["originalReleaseYear"].as_i64().unwrap_or(0), p, s(c, "shortDescription"))
    }).collect()
}
fn mdblist(path: &str) -> Result<Vec<Item>, String> { Ok(from_mdblist(&web::json(&format!("https://mdblist.com/lists/{path}/json"))?)) }
fn from_mdblist(v: &Value) -> Vec<Item> {
    v.as_array().into_iter().flatten().filter(|x| x["title"].is_string()).map(|x| wish(x["mediatype"] == "show", number(&x["id"]), s(x, "imdb_id"), s(x, "title"), x["release_year"].as_i64().unwrap_or(0), String::new(), String::new())).collect()
}
/// Own titles first, then those that are missing, both in the order of the list.
fn sorted(l: Vec<Item>, own: &Own) -> Vec<Item> {
    let mut have: Vec<Item> = vec![]; let mut miss = vec![];
    for i in l { match own.find(&i) { Some(o) => if !have.iter().any(|h| h.id == o.id) { have.push(o.clone()); }, None => miss.push(i) } }
    if on(K::Missing) { have.extend(miss); }
    have.truncate(60); have
}
pub const LISTS: [K; 7] = [K::ListWatchMovies, K::ListWatchSeries, K::ListTopMovies, K::ListTopSeries, K::ListMeter, K::ListTmdbMovies, K::ListTmdbSeries];
fn list(k: K) -> Result<Vec<Item>, String> { match k {
    K::ListWatchMovies => justwatch(false, "POPULAR"), K::ListWatchSeries => justwatch(true, "POPULAR"),
    K::ListTmdbMovies => justwatch(false, "TMDB_POPULARITY"), K::ListTmdbSeries => justwatch(true, "TMDB_POPULARITY"),
    K::ListTopMovies => mdblist("snoak/imdb-top-250-movies"), K::ListTopSeries => mdblist("snoak/imdb-top-250-shows"), _ => mdblist("linaspurinis/imdb-moviemeter-top-100"),
} }
/// The tiles on top: what the bar has no room for, and ways to find something for tonight.
pub fn doors() -> Vec<Row> {
    let door = |(id, title): (&str, &str)| Item { id: id.into(), title: title.into(), kind: Kind::Door, ..Item::default() };
    let mut own: Vec<_> = [(K::TabGenres, "genres", tr("Genres")), (K::TabCollections, "collections", tr("Sammlungen")), (K::TabFavorites, "favorites", tr("Favoriten"))].into_iter().filter(|x| !on(x.0)).map(|x| (x.1, x.2)).collect();
    own.extend([("gaps", tr("Filmreihen ergänzen")), ("review", tr("Dein Jahr"))]);
    let now = [("surprise", tr("Überrasch mich")), ("until", tr("Muss aus sein um …")), ("map", tr("Filmkarte")), ("wishes", tr("Titel anfragen")), ("together", tr("Gemeinsam schauen")), ("calendar", tr("Kalender"))];
    [(tr("Deine Bibliothek"), own), (tr("Was schauen wir?"), now.to_vec())].into_iter().map(|(t, l)| Row { title: t.into(), items: l.into_iter().map(door).collect(), shape: Shape::Tile, ..Row::default() }).collect()
}
/// The page "Entdecken".
pub fn page(library: &[Item], sv: &Services) -> Vec<Row> {
    let own = Own::new(library);
    let mut rows = doors();
    let (lists, asked) = thread::scope(|t| {
        let asked = sv.0[SEERR].as_ref().map(|x| t.spawn(|| requests(x)));
        let l: Vec<_> = LISTS.into_iter().filter(|k| on(*k)).map(|k| (k, t.spawn(move || list(k)))).collect();
        (l.into_iter().map(|(k, h)| (k, h.join().unwrap_or(Err("Fehler".into())))).collect::<Vec<_>>(), asked.and_then(|a| a.join().ok()))
    });
    let mut add = |title: &str, items: Vec<Item>| if !items.is_empty() { rows.push(Row { title: title.into(), items, shape: Shape::Poster, ..Row::default() }); };
    let mut state = HashMap::new();
    match asked { Some(Ok(l)) => { for i in &l { state.insert(i.id.clone(), i.asked); } add(tr("Zuletzt angefragt"), l.into_iter().map(|i| own.find(&i).cloned().unwrap_or(i)).collect()); } Some(Err(e)) => log!("Seerr: {e}"), None => {} }
    for (k, l) in lists { match l { Ok(l) => { let mut l = sorted(l, &own); for i in &mut l { i.asked = state.get(&i.id).copied().unwrap_or(0); } add(crate::settings::title(k), l); } Err(e) => log!("{k:?}: {e}") } }
    rows
}

// ---- Seerr
/// How far a wish is: 0 nothing, 2 waiting for approval, 3 on its way, 4 partly there, 5 there.
fn state(media: &Value) -> i32 { media["status"].as_i64().filter(|s| (2..=5).contains(s)).unwrap_or(0) as i32 }
pub fn state_name(n: i32) -> &'static str { match n { 2 => tr("Wartet auf Freigabe"), 3 => tr("Angefragt"), 4 => tr("Teilweise da"), 5 => tr("Bald in deiner Bibliothek"), _ => tr("Nicht in deiner Bibliothek") } }
pub fn from_seerr(v: &Value, tv: bool) -> Item {
    let date = if tv { s(v, "firstAirDate") } else { s(v, "releaseDate") };
    let p = v["posterPath"].as_str().map(|p| format!("http://image.tmdb.org/t/p/w342{p}")).unwrap_or_default();
    let title = v[if tv { "name" } else { "title" }].as_str().unwrap_or("").to_string();
    let mut i = wish(tv, number(&v["id"]), v["imdbId"].as_str().or(v["externalIds"]["imdbId"].as_str()).unwrap_or("").into(), title, date.get(..4).and_then(|y| y.parse().ok()).unwrap_or(0), p, s(v, "overview"));
    i.asked = state(&v["mediaInfo"]); i
}
fn requests(x: &Service) -> Result<Vec<Item>, String> {
    let v = x.get("/api/v1/request?take=20&sort=added")?;
    let mut ids: Vec<(bool, String, i32)> = vec![];
    for r in v["results"].as_array().into_iter().flatten().filter(|r| r["status"] != 3) { let id = (r["type"] == "tv", number(&r["media"]["tmdbId"]), state(&r["media"])); if !id.1.is_empty() && !ids.iter().any(|o| o.0 == id.0 && o.1 == id.1) { ids.push(id); } }
    Ok(thread::scope(|t| ids.iter().map(|(tv, id, st)| t.spawn(move || x.get(&format!("/api/v1/{}/{id}?language={}", if *tv { "tv" } else { "movie" }, crate::lang::code())).ok().map(|v| { let mut i = from_seerr(&v, *tv); i.asked = *st; i }))).collect::<Vec<_>>().into_iter().filter_map(|h| h.join().ok().flatten()).collect()))
}
/// What `asked` says of a title that Seerr knows to be in Jellyfin.
pub const HERE: i32 = 9;
/// Titles for a search text; those that Jellyfin has come only with `all`, marked as `HERE`.
pub fn find(sv: &Services, text: &str, all: bool) -> Vec<Item> {
    let Some(x) = &sv.0[SEERR] else { return vec![] };
    match x.get(&format!("/api/v1/search?query={}&page=1&language={}", encode(text.trim()), crate::lang::code())) {
        Ok(v) => v["results"].as_array().into_iter().flatten().filter(|r| r["mediaType"] == "movie" || r["mediaType"] == "tv").map(|r| { let mut i = from_seerr(r, r["mediaType"] == "tv"); if !r["mediaInfo"]["jellyfinMediaId"].as_str().unwrap_or("").is_empty() { i.asked = HERE; } i }).filter(|i| all || i.asked != HERE).filter(|i| !i.title.is_empty()).collect(),
        Err(e) => { log!("Seerr: {e}"); vec![] }
    }
}
/// Whether the library has a title already.
pub fn owned<'a>(library: &'a [Item], i: &Item) -> Option<&'a Item> { library.iter().find(|o| matches!(o.kind, Kind::Movie | Kind::Series) && (o.kind == Kind::Series) == (i.series == "tv") && ((!i.imdb.is_empty() && o.imdb == i.imdb) || (!i.tmdb_id.is_empty() && o.tmdb_id == i.tmdb_id))) }
pub fn request(sv: &Services, i: &Item) -> Result<(), String> {
    let x = sv.0[SEERR].as_ref().ok_or("Seerr ist nicht verbunden")?;
    let id: i64 = i.tmdb_id.parse().map_err(|_| "Seerr kennt diesen Titel nicht")?;
    let mut b = json!({ "mediaType": i.series, "mediaId": id }); if i.series == "tv" { b["seasons"] = i.set.parse::<i64>().map_or(json!("all"), |n| json!([n])); }
    web::call(&format!("{}/api/v1/request", x.url), Some(&x.key), Some(&b.to_string()), 20).map(|_| ()).map_err(|e| match e.as_str() { "HTTP 409" => "Ist schon angefragt".into(), "HTTP 403" => "Seerr erlaubt dir das nicht (Rechte oder Kontingent)".into(), _ => format!("Seerr: {e}") })
}

// ---- calendar
pub fn days(y: i64, m: i64, d: i64) -> i64 { let y = if m <= 2 { y - 1 } else { y }; let era = y.div_euclid(400); let yoe = y - era * 400; let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1; era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468 }
/// Seconds since 1970 for "2026-12-29T20:15:00Z".
pub fn seconds(t: &str) -> Option<i64> { let n: Vec<i64> = t.split(['-', 'T', ':', 'Z', '.']).take(5).map(|x| x.parse().ok()).collect::<Option<_>>()?; let [y, m, d, h, min] = n[..] else { return None }; Some(days(y, m, d) * 86_400 + h * 3600 + min * 60) }
/// Local day number and time of day.
pub fn place(at: i64) -> (i64, String) { unsafe { let t = at as libc::time_t; let mut o: libc::tm = std::mem::zeroed(); libc::localtime_r(&t, &mut o); (days(o.tm_year as i64 + 1900, o.tm_mon as i64 + 1, o.tm_mday as i64), format!("{}:{:02}", o.tm_hour, o.tm_min)) } }
fn day_name(day: i64, today: i64) -> String {
    match day - today { -1 => return tr("Gestern").into(), 0 => return tr("Heute").into(), 1 => return tr("Morgen").into(), _ => {} }
    let t = crate::jellyfin::day(day); let n: Vec<usize> = t.split('-').filter_map(|x| x.parse().ok()).collect();
    tf("{}, {}. {}", &[&([tr("Donnerstag"), tr("Freitag"), tr("Samstag"), tr("Sonntag"), tr("Montag"), tr("Dienstag"), tr("Mittwoch")][day.rem_euclid(7) as usize]), &(n[2]), &(tr(crate::about::MONTHS[n[1] - 1]))])
}
fn image(v: &Value, kinds: [&str; 2]) -> String { let l = v["images"].as_array(); kinds.into_iter().find_map(|k| l?.iter().find(|i| i["coverType"] == k)?["remoteUrl"].as_str()).map(|u| if u.contains("image.tmdb.org") { u.replace("/original/", "/w780/").replacen("https://", "http://", 1) } else { u.into() }).unwrap_or_default() }
fn soon(title: String, sub: String, picture: String, about: String, there: bool, own: Option<&Item>) -> Item { Item { id: format!("soon-{title}-{sub}"), title, sub, other: picture, overview: about, played: there, poster_of: own.map(|o| o.id.clone()).unwrap_or_default(), kind: Kind::Soon, ..Item::default() } }
/// Episodes from Sonarr with the day they belong to.
fn episodes(v: &Value, own: &Own) -> Vec<(i64, String, Item)> {
    v.as_array().into_iter().flatten().filter_map(|e| {
        let (day, time) = place(seconds(e["airDateUtc"].as_str()?)?); let x = &e["series"];
        let o = own.find(&Item { imdb: s(x, "imdbId"), tmdb_id: number(&x["tmdbId"]), series: "tv".into(), ..Item::default() });
        let n = |k: &str| e[k].as_i64().unwrap_or(0);
        Some((day, time.clone(), Item { tmdb_id: number(&x["tmdbId"]), series: "tv".into(), ..soon(s(x, "title"), format!("S{} E{}  ·  {}  ·  {time}", n("seasonNumber"), n("episodeNumber"), s(e, "title")), image(x, ["fanart", "poster"]), Some(s(e, "overview")).filter(|t| !t.is_empty()).unwrap_or(s(x, "overview")), e["hasFile"] == true, o) }))
    }).collect()
}
/// Films from Radarr, once for every kind of release within the time asked for.
fn films(v: &Value, own: &Own, from: i64, to: i64) -> Vec<(i64, String, Item)> {
    v.as_array().into_iter().flatten().flat_map(|m| {
        let o = own.find(&Item { imdb: s(m, "imdbId"), tmdb_id: number(&m["tmdbId"]), series: "movie".into(), ..Item::default() });
        [("inCinemas", tr("Im Kino")), ("digitalRelease", tr("Digital")), ("physicalRelease", tr("Auf Disc"))].into_iter().filter_map(move |(k, name)| {
            // Only the date counts here.
            let day = seconds(m[k].as_str()?)?.div_euclid(86_400);
            (from..=to).contains(&day).then(|| (day, "~".into(), Item { tmdb_id: number(&m["tmdbId"]), series: "movie".into(), ..soon(s(m, "title"), tf("Film  ·  {}", &[&name]), image(m, ["fanart", "poster"]), s(m, "overview"), m["hasFile"] == true, o) }))
        }).collect::<Vec<_>>()
    }).collect()
}
pub fn calendar(library: &[Item], sv: &Services) -> Result<Vec<Row>, String> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let today = place(now).0; let (from, to) = (today - 2, today + get(K::Ahead) as i64); let own = Own::new(library);
    let span = format!("start={}&end={}&unmonitored=false", crate::jellyfin::day(from), crate::jellyfin::day(to + 1));
    let (a, b) = thread::scope(|t| {
        let a = sv.0[SONARR].as_ref().map(|x| t.spawn(|| x.get(&format!("/api/v3/calendar?{span}&includeSeries=true")))); let b = sv.0[RADARR].as_ref().map(|x| t.spawn(|| x.get(&format!("/api/v3/calendar?{span}"))));
        (a.map(|h| h.join().unwrap_or(Err("Fehler".into()))), b.map(|h| h.join().unwrap_or(Err("Fehler".into()))))
    });
    let mut l = vec![]; let mut bad = None; let mut good = false;
    match a { Some(Ok(v)) => { good = true; l.extend(episodes(&v, &own)); } Some(Err(e)) => bad = Some(format!("Sonarr: {e}")), None => {} }
    match b { Some(Ok(v)) => { good = true; l.extend(films(&v, &own, from, to)); } Some(Err(e)) => bad = Some(format!("Radarr: {e}")), None => {} }
    if let Some(e) = bad { log!("{e}"); if !good { return Err(e); } }
    l.retain(|x| (from..=to).contains(&x.0)); l.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    let mut rows: Vec<Row> = vec![]; let mut last = None;
    for (d, _, i) in l { if last != Some(d) { last = Some(d); rows.push(Row { title: day_name(d, today), shape: Shape::Wide, direct: d >= today, ..Row::default() }); } if let Some(r) = rows.last_mut() { r.items.push(i); } }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn have() -> Vec<Item> { vec![Item { id: "a".into(), imdb: "tt1".into(), ..Item::default() }, Item { id: "b".into(), tmdb_id: "7".into(), kind: Kind::Series, ..Item::default() }] }
    #[test] fn lists() {
        let l = from_mdblist(&json!([{"id":5,"title":"Fehlt","mediatype":"movie","release_year":1999},{"id":6,"imdb_id":"tt1","title":"Da","mediatype":"movie"},{"id":7,"title":"Film gleicher Nummer","mediatype":"movie"},{"id":7,"title":"Serie","mediatype":"show"}]));
        let own = have(); let r = sorted(l, &Own::new(&own));
        assert_eq!(r.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["a", "b", "wish-movie-5", "wish-movie-7"]); assert_eq!(r[2].sub, "1999");
        let j = from_justwatch(&json!({"data":{"popularTitles":{"edges":[{"node":{"content":{"title":"X","originalReleaseYear":2026,"posterUrl":"/poster/1/{profile}/x.{format}","externalIds":{"imdbId":"tt2","tmdbId":"9"}}}}]}}}), true);
        assert_eq!((j[0].other.as_str(), j[0].id.as_str(), j[0].series.as_str()), ("https://images.justwatch.com/poster/1/s332/x.jpg", "wish-tv-9", "tv"));
    }
    #[test] fn dates() {
        assert_eq!((days(1970, 1, 1), days(2026, 12, 28), days(2024, 2, 29), seconds("1970-01-02T01:30:00Z")), (0, 20_815, 19_782, Some(91_800))); assert_eq!(seconds("x"), None);
        assert_eq!((day_name(20_815, 20_815), day_name(20_817, 20_815)), ("Heute".into(), "Mittwoch, 30. Dezember".into()));
    }
    #[test] fn coming() {
        let own = have(); let own = Own::new(&own);
        let e = episodes(&json!([{"title":"Pilot","seasonNumber":1,"episodeNumber":2,"airDateUtc":"2026-12-30T12:00:00Z","hasFile":true,"series":{"title":"S","tmdbId":7,"images":[{"coverType":"fanart","remoteUrl":"https://image.tmdb.org/t/p/original/x.jpg"}]}}]), &own);
        assert_eq!((e[0].0, e[0].2.poster_of.as_str(), e[0].2.played, e[0].2.other.as_str()), (20_817, "b", true, "http://image.tmdb.org/t/p/w780/x.jpg")); assert!(e[0].2.sub.starts_with("S1 E2  ·  Pilot  ·  "));
        let f = films(&json!([{"title":"F","inCinemas":"2026-01-01T00:00:00Z","digitalRelease":"2026-12-29T00:00:00Z"}]), &own, 20_813, 20_830); assert_eq!((f.len(), f[0].0, f[0].2.sub.as_str()), (1, 20_816, "Film  ·  Digital"));
    }
    #[test] fn seerr() {
        let i = from_seerr(&json!({"id":3,"name":"N","firstAirDate":"2020-05-01","posterPath":"/p.jpg","mediaInfo":{"status":3}}), true);
        assert_eq!((i.title.as_str(), i.sub.as_str(), i.asked, i.other.as_str()), ("N", "2020", 3, "http://image.tmdb.org/t/p/w342/p.jpg"));
        assert_eq!((places("nas", 5055), places("nas:1/", 5055), places("https://x.de/seerr", 1)), (vec!["http://nas:5055".to_string(), "http://nas".into()], vec!["http://nas:1".to_string()], vec!["https://x.de/seerr".to_string()]));
        assert_eq!(owned(&have(), &wish(true, "7".into(), String::new(), String::new(), 0, String::new(), String::new())).map(|i| i.id.as_str()), Some("b"));
    }
}
