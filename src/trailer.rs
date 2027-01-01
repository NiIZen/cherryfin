//! Trailers: from the library, else the German one KinoCheck knows, else what the server found. Those on YouTube play in YouTube's
//! own embedded player, in the window of a small second app (trailer/); without that one in the TV's YouTube app.
use crate::lang::tr;
use crate::{jellyfin::*, log, luna, web, App, Msg};
use serde_json::json;

const TUBE: &str = "youtube.leanback.v4";
/// The second app: a native one cannot show a web page itself.
const WINDOW: &str = "org.cherryfin.nativetv.trailer";
/// Bus tag of the answer to starting YouTube.
pub const LAUNCHED: usize = 9;
pub enum Found { Own(Box<Item>), Tube(String) }

pub fn good(id: &str) -> bool { id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') }
/// The video in a YouTube address.
pub fn number(url: &str) -> Option<String> {
    let r = url.split_once("youtu.be/").or_else(|| url.split_once("youtube.com/embed/")).or_else(|| url.split_once("youtube.com/").and_then(|x| x.1.split_once("v=")))?.1;
    r.get(..11).filter(|i| good(i)).map(String::from)
}
/// What the page says: done, or that YouTube does not let this one play outside its own app.
pub fn word(t: &str) -> Option<Msg> {
    if let Some(n) = t.strip_prefix("tube/") { return good(n).then(|| Msg::Tube(n.into())); }
    if t.len() < 20 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') { log!("trailer: {t}"); }
    (t == "done").then_some(Msg::Back)
}
impl Item { pub fn has_trailer(&self) -> bool { self.clips > 0 || !self.tube.is_empty() || !self.tmdb_id.is_empty() } }

pub fn find(c: &Client, i: &Item) -> Result<Found, String> {
    if i.clips > 0 {
        let v = c.get(&format!("/Items/{}/LocalTrailers?userId={}", i.id, c.user))?;
        if let Some(t) = v.as_array().and_then(|l| l.first()) {
            let mut t = parse_item(t); if t.source.is_empty() { t = c.details(&t.id)?; }
            if !t.source.is_empty() { return Ok(Found::Own(Box::new(Item { title: i.title.clone(), sub: tr("Trailer").into(), clip: true, resume_ms: 0, ..t }))); }
        }
    }
    let tv = i.kind == Kind::Series || i.series == "tv";
    if !i.tmdb_id.is_empty() && i.tmdb_id.bytes().all(|b| b.is_ascii_digit()) {
        match web::json(&format!("https://api.kinocheck.com/{}?tmdb_id={}&language={}", if tv { "shows" } else { "movies" }, i.tmdb_id, if crate::lang::now() == 0 { "de" } else { "en" })) {
            Ok(v) => if let Some(n) = v["trailer"]["youtube_video_id"].as_str().filter(|n| good(n)) { return Ok(Found::Tube(n.into())); },
            Err(e) => log!("KinoCheck: {e}"),
        }
    }
    i.tube.first().cloned().map(Found::Tube).ok_or(tr("Zu diesem Titel gibt es keinen Trailer").into())
}
impl App {
    pub fn trailer(&mut self, i: Item) {
        self.say(tr("Trailer wird gesucht …"));
        self.fetch(move |c| Ok(Msg::Trailer(find(c, &i))));
    }
    pub fn trailer_found(&mut self, r: Result<Found, String>) {
        self.note_at = None; self.notice.clear(); if self.full() { return; }
        match r {
            Err(e) => self.say(&e),
            Ok(Found::Own(i)) => { log!("trailer from the library"); self.play(*i, None, None); }
            Ok(Found::Tube(n)) => {
                if self.port == 0 { return self.tube_app(&n); }
                log!("trailer from YouTube"); self.say(tr("Trailer startet …")); self.tube = Some(n.clone());
                luna::ask("luna://com.webos.applicationManager/launch", &json!({ "id": WINDOW, "params": { "id": n, "port": self.port } }), LAUNCHED, false);
            }
        }
    }
    pub fn tube_app(&mut self, n: &str) {
        log!("trailer in the YouTube app"); self.tube = None; self.say(tr("Trailer startet in YouTube …"));
        luna::ask("luna://com.webos.applicationManager/launch", &json!({ "id": TUBE, "params": { "contentTarget": format!("https://www.youtube.com/tv?v={n}") } }), LAUNCHED, false);
    }
    /// The TV does not tell apps when another one closes, so nothing here can come back by itself. This app keeps its place meanwhile.
    pub fn trailer_news(&mut self, v: &serde_json::Value) { let n = self.tube.take(); if v["returnValue"] == false { log!("trailer: {}", v["errorText"]); if let Some(n) = n { return self.tube_app(&n); } self.say(tr("Die YouTube-App fehlt auf diesem Fernseher")); } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn words() {
        assert!(matches!(word("done"), Some(Msg::Back)) && matches!(word("tube/abcDEF12_-3"), Some(Msg::Tube(n)) if n == "abcDEF12_-3"));
        assert!(word("state1").is_none() && word("tube/x").is_none() && word("").is_none());
    }
    #[test] fn addresses() {
        for u in ["https://www.youtube.com/watch?v=abcDEF12_-3", "https://youtu.be/abcDEF12_-3?t=3", "http://www.youtube.com/watch?a=b&v=abcDEF12_-3&x=1", "https://www.youtube.com/embed/abcDEF12_-3"] { assert_eq!(number(u).as_deref(), Some("abcDEF12_-3"), "{u}"); }
        assert_eq!((number("https://vimeo.com/123"), number("https://youtu.be/kurz"), number("https://youtu.be/abc\"EF12_-3")), (None, None, None));
    }
}
