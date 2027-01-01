//! "Now there": what was asked for at Seerr and can be watched. The app looks while it runs and tells the phone through Home
//! Assistant. With the TV off only Seerr itself can tell, so on request the app enters Home Assistant there once.
use crate::lang::{tf, tr};
use crate::{discover::{Service, HOME, SEERR}, jellyfin::s, log, settings::{kids, on, K}, web, App, Msg};
use serde_json::{json, Value};
use std::{collections::{BTreeMap, HashSet}, thread, time::{Duration, Instant}};

const EVERY: Duration = Duration::from_secs(300);
/// What is waited for: title and how far it was last time, as Seerr counts (4 partly there, 5 there).
pub type Waiting = BTreeMap<String, (String, i64)>;
#[derive(Default)]
pub struct Ready { pub wait: Waiting, looked: Option<Instant>, busy: bool }
impl Ready { pub fn new(v: &Value) -> Self { Ready { wait: load(v), ..Ready::default() } } }
/// One request: a film, a whole series or one season of it.
#[derive(Clone, PartialEq, Debug)]
struct Want { tv: bool, id: i64, season: Option<i64>, status: i64 }
impl Want { fn key(&self) -> String { format!("{}-{}{}", if self.tv { "tv" } else { "movie" }, self.id, self.season.map(|n| format!("-{n}")).unwrap_or_default()) } }

pub fn load(v: &Value) -> Waiting { v.as_object().into_iter().flatten().map(|(k, x)| (k.clone(), (s(x, "title"), x["at"].as_i64().unwrap_or(0)))).collect() }
fn save(w: &Waiting) -> Value { w.iter().map(|(k, (t, n))| (k.clone(), json!({ "title": t, "at": n }))).collect::<serde_json::Map<_, _>>().into() }
/// The requests that still count: declined and failed ones do not.
fn wants(v: &Value) -> Vec<Want> {
    let mut l: Vec<Want> = vec![];
    for r in v["results"].as_array().into_iter().flatten().filter(|r| !matches!(r["status"].as_i64(), Some(3 | 4))) {
        let (tv, Some(id)) = (r["type"] == "tv", r["media"]["tmdbId"].as_i64()) else { continue }; let status = r["media"]["status"].as_i64().unwrap_or(0);
        let seasons: Vec<i64> = r["seasons"].as_array().into_iter().flatten().filter_map(|x| x["seasonNumber"].as_i64()).collect();
        for season in if tv && !seasons.is_empty() { seasons.into_iter().map(Some).collect() } else { vec![None] } { let w = Want { tv, id, season, status }; if !l.iter().any(|o| o.key() == w.key()) { l.push(w); } }
    }
    l
}
/// Name and state of a request from what Seerr says about the title.
fn stand(v: &Value, w: &Want) -> (String, i64) {
    let name = s(v, if w.tv { "name" } else { "title" }); let m = &v["mediaInfo"];
    match w.season {
        Some(n) => (tf("{0}, Staffel {1}", &[&name, &n]), if m["status"] == 5 { 5 } else { m["seasons"].as_array().into_iter().flatten().find(|x| x["seasonNumber"] == n).and_then(|x| x["status"].as_i64()).unwrap_or(0) }),
        None => { let y: String = s(v, if w.tv { "firstAirDate" } else { "releaseDate" }).chars().take(4).collect(); (if y.len() == 4 { format!("{name} ({y})") } else { name }, m["status"].as_i64().unwrap_or(0)) }
    }
}
/// Takes in how things stand. Returns what has come since; the first look at something already there is no news.
fn step(wait: &mut Waiting, all: &HashSet<String>, now: &[(String, String, i64)]) -> Vec<(String, bool)> {
    wait.retain(|k, _| all.contains(k)); let mut news = vec![];
    for (k, title, n) in now {
        let n = if (4..=5).contains(n) { *n } else { 0 };
        match wait.get(k).map(|x| x.1) { Some(was) if n > was => news.push((title.clone(), n == 5)), None if n == 5 => continue, _ => {} }
        if n == 5 { wait.remove(k); } else { let was = wait.get(k).map_or(n, |x| x.1.max(n)); wait.insert(k.clone(), (title.clone(), was)); }
    }
    news
}
fn words(news: &[(String, bool)]) -> String { news.iter().map(|(t, whole)| if *whole { t.clone() } else { tf("{}: erste Folgen", &[t]) }).collect::<Vec<_>>().join("\n") }
/// Seerr tells Home Assistant by itself.
fn direct(v: &Value, home: &Service) -> bool { v["enabled"] == true && v["types"].as_i64().unwrap_or(0) & 8 != 0 && !home.key.is_empty() && s(&v["options"], "webhookUrl").ends_with(&format!("/api/webhook/{}", home.key)) }
fn payload() -> String { json!({ "ready": true, "kind": "{{notification_type}}", "title": tr("Jetzt zum Ansehen da"), "text": "{{subject}}" }).to_string() }
const HOOK: &str = "/api/v1/settings/notifications/webhook";

fn look(x: &Service, home: Option<&Service>, mut wait: Waiting) -> Result<(Waiting, Vec<(String, bool)>, bool), String> {
    let l = wants(&x.get("/api/v1/request?take=50&sort=added")?); let all = l.iter().map(Want::key).collect();
    // What is there already, or a film that has not moved, needs no second question.
    let ask: Vec<&Want> = l.iter().filter(|w| match wait.get(&w.key()) { Some(x) => w.tv || w.status.clamp(0, 5) > x.1 && w.status >= 4, None => w.status != 5 }).collect();
    let now: Vec<_> = ask.chunks(6).flat_map(|c| thread::scope(|t| c.iter().map(|w| t.spawn(move || x.get(&format!("/api/v1/{}/{}?language={}", if w.tv { "tv" } else { "movie" }, w.id, crate::lang::code())).ok().map(|v| { let (t, n) = stand(&v, w); (w.key(), t, n) }))).collect::<Vec<_>>().into_iter().filter_map(|h| h.join().ok().flatten()).collect::<Vec<_>>())).collect();
    let news = step(&mut wait, &all, &now);
    let by_itself = !news.is_empty() && home.is_some_and(|h| x.get(HOOK).is_ok_and(|v| direct(&v, h)));
    Ok((wait, news, by_itself))
}
/// Enters Home Assistant in Seerr and lets Seerr send a test. Somebody else's webhook stays as it is.
fn arrange(x: &Service, home: &Service) -> Result<(), String> {
    let no = |e: String| if e == "HTTP 403" { tr("Dafür braucht es den API-Schlüssel eines Seerr-Administrators").to_string() } else { format!("Seerr: {e}") };
    let old = x.get(HOOK).map_err(no)?; let at = s(&old["options"], "webhookUrl"); let ours = format!("{}/api/webhook/{}", home.url, home.key);
    if !at.is_empty() && !at.ends_with(&format!("/api/webhook/{}", home.key)) { return Err(tr("In Seerr ist schon ein anderer Webhook eingetragen. Er bleibt, wie er ist").into()); }
    let b = json!({ "enabled": true, "embedPoster": false, "types": old["types"].as_i64().filter(|_| !at.is_empty()).unwrap_or(0) | 8, "options": { "webhookUrl": ours, "jsonPayload": payload(), "authHeader": "", "customHeaders": [], "supportVariables": false } }).to_string();
    for p in [HOOK.to_string(), format!("{HOOK}/test")] { web::call(&format!("{}{p}", x.url), Some(&x.key), Some(&b), 15).map_err(no)?; }
    Ok(())
}

impl App {
    /// Every few minutes, and soon after the library has changed.
    pub fn ready_tick(&mut self) {
        if !self.signed_in || self.ready_for.busy { return; }
        let Some(x) = self.services.0[SEERR].clone() else { return };
        let every = if self.testing { Duration::from_secs(6) } else { EVERY };
        if self.ready_for.looked.is_some_and(|t| t.elapsed() < every) { return; }
        // The start itself has enough to do.
        if self.ready_for.looked.is_none() { self.ready_for.looked = Some(Instant::now() - every + Duration::from_secs(5)); return; }
        self.ready_for.looked = Some(Instant::now()); self.ready_for.busy = true;
        let (home, wait, tx) = (self.services.0[HOME].clone(), self.ready_for.wait.clone(), self.tx.clone());
        thread::spawn(move || { let _ = tx.send(Msg::There(look(&x, home.as_ref(), wait))); });
    }
    pub fn ready_came(&mut self, r: Result<(Waiting, Vec<(String, bool)>, bool), String>) {
        self.ready_for.busy = false;
        let (wait, news, by_itself) = match r { Ok(x) => x, Err(e) => return log!("requests: {e}") };
        if wait != self.ready_for.wait { if !self.client.readonly { if let Err(e) = std::fs::write(&self.wishes_at, save(&wait).to_string()) { log!("requests not saved: {e}"); } } self.ready_for.wait = wait; }
        if news.is_empty() { return; } log!("now there: {}, Seerr tells by itself: {by_itself}", news.len());
        if !on(K::Ready) { return; }
        if !kids() { let t = match &news[..] { [(t, true)] => tf("Jetzt zum Ansehen da: {}", &[t]), [(t, _)] => tf("Erste Folgen sind da: {}", &[t]), l => tf("{} angefragte Titel sind jetzt da", &[&l.len()]) }; self.tell(&t); }
        if !by_itself { self.push_call(json!({ "ready": true, "kind": "MEDIA_AVAILABLE", "title": tr("Jetzt zum Ansehen da"), "text": words(&news) })); }
    }
    pub fn ready_arrange(&mut self) {
        let (Some(x), Some(h)) = (self.services.0[SEERR].clone(), self.services.0[HOME].clone()) else { return self.say(tr("Dafür zuerst Seerr und Home Assistant verbinden")) };
        if self.client.readonly { return self.say("Testmodus: nichts geändert"); }
        self.say(tr("Seerr wird eingerichtet …")); let tx = self.tx.clone();
        thread::spawn(move || { let _ = tx.send(Msg::Say(match arrange(&x, &h) { Ok(()) => tr("Eingerichtet. Gleich kommt eine Testmitteilung aufs Handy").into(), Err(e) => { log!("Seerr webhook: {e}"); e } })); });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn requests_that_count() {
        let v = json!({ "results": [{ "type": "movie", "status": 2, "media": { "tmdbId": 1, "status": 3 } }, { "type": "movie", "status": 3, "media": { "tmdbId": 2, "status": 1 } }, { "type": "tv", "status": 2, "media": { "tmdbId": 3, "status": 4 }, "seasons": [{ "seasonNumber": 3 }, { "seasonNumber": 4 }] }, { "type": "movie", "status": 2, "media": { "tmdbId": 1, "status": 3 } }] });
        assert_eq!(wants(&v).iter().map(Want::key).collect::<Vec<_>>(), ["movie-1", "tv-3-3", "tv-3-4"]);
        let t = json!({ "name": "S", "firstAirDate": "2022-01-01", "mediaInfo": { "status": 4, "seasons": [{ "seasonNumber": 3, "status": 5 }, { "seasonNumber": 4, "status": 3 }] } }); let w = wants(&v);
        assert_eq!((stand(&t, &w[1]), stand(&t, &w[2])), (("S, Staffel 3".into(), 5), ("S, Staffel 4".into(), 3)));
        assert_eq!(stand(&json!({ "title": "F", "releaseDate": "2021-09-15", "mediaInfo": { "status": 5 } }), &w[0]), ("F (2021)".into(), 5));
    }
    #[test] fn told_once() {
        let all: HashSet<String> = ["a", "b", "c"].map(String::from).into(); let now = |k: &str, n: i64| (k.to_string(), k.to_uppercase(), n); let mut w = Waiting::new();
        // Already there when first seen: no news. Partly there counts from then on.
        assert!(step(&mut w, &all, &[now("a", 3), now("b", 5), now("c", 4)]).is_empty()); assert_eq!(w.len(), 2);
        assert!(step(&mut w, &all, &[now("a", 3), now("c", 4)]).is_empty());
        assert_eq!(step(&mut w, &all, &[now("a", 4)]), [("A".to_string(), false)]); assert!(step(&mut w, &all, &[now("a", 4)]).is_empty());
        let n = step(&mut w, &all, &[now("a", 5), now("c", 5)]); assert_eq!(words(&n), "A\nC"); assert!(w.is_empty()); assert!(step(&mut w, &all, &[now("a", 5)]).is_empty());
        // Removed once and asked for again (7): waited for like anything else.
        assert!(step(&mut w, &all, &[now("b", 7)]).is_empty()); assert_eq!(step(&mut w, &all, &[now("b", 5)]).len(), 1);
        step(&mut w, &all, &[now("a", 2)]); assert_eq!(load(&save(&w)), w); step(&mut w, &HashSet::new(), &[]); assert!(w.is_empty());
    }
    #[test] fn seerr_itself() {
        let h = Service { url: "http://h:8123".into(), key: "abc".into() }; let v = |t: i64, u: &str| json!({ "enabled": true, "types": t, "options": { "webhookUrl": u } });
        assert!(direct(&v(8, "http://h:8123/api/webhook/abc"), &h) && !direct(&v(4, "http://h:8123/api/webhook/abc"), &h) && !direct(&v(8, "http://h:8123/api/webhook/other"), &h));
        let p: Value = serde_json::from_str(&payload()).unwrap(); assert!(p["ready"] == true && p["text"] == "{{subject}}");
    }
}
