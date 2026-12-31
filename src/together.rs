//! Watching together: Jellyfin's SyncPlay groups. The server decides when everybody plays, pauses and jumps;
//! this side loads the film, says when it is ready, and carries out commands at the agreed time.
use crate::lang::{tf, tr};
use crate::{discover::days, jellyfin::*, log, App, Msg, What};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Do { Play, Pause, Seek, Stop }
#[derive(Default)]
pub struct Group { pub people: Vec<String>, entry: String, /// Started the last film, so it also chooses the next one.
    lead: bool, /// Ready to be reported for this place once the film stands there.
    answer: Option<i64>, due: Option<(i64, Do, i64)>, /// When (server time) and where the group last started to play.
    base: Option<(i64, i64)>, /// Ahead of the others until then.
    wait: Option<i64>, tries: usize, stalled: Option<Instant>, slow: bool, asked: Option<Instant> }
#[derive(Clone, Debug, PartialEq)]
pub struct Listed { pub id: String, pub name: String, pub people: Vec<String> }

pub fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) }
/// Milliseconds since 1970 for the server's "2026-12-28T10:00:00.1234567Z".
fn ms(t: &str) -> Option<i64> {
    let (d, h) = t.trim_end_matches('Z').split_once('T')?; let h = h.split('+').next()?;
    let n = |t: &str| t.parse::<i64>().ok(); let mut d = d.split('-'); let (y, m, day) = (n(d.next()?)?, n(d.next()?)?, n(d.next()?)?);
    let (h, frac) = h.split_once('.').unwrap_or((h, "0")); let mut h = h.split(':'); let (hh, mm, ss) = (n(h.next()?)?, n(h.next()?)?, n(h.next()?)?);
    Some((days(y, m, day) * 86_400 + hh * 3600 + mm * 60 + ss) * 1000 + n(&format!("{frac:0<3}")[..3])?)
}
fn iso(t: i64) -> String { let (d, r) = (t.div_euclid(86_400_000), t.rem_euclid(86_400_000)); format!("{}T{:02}:{:02}:{:02}.{:03}0000Z", day(d), r / 3_600_000, r / 60_000 % 60, r / 1000 % 60, r % 1000) }
fn plain(v: &Value) -> String { v.as_str().unwrap_or("").replace('-', "") }
fn people(v: &Value) -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|p| p.as_str().map(String::from)).collect() }
fn listed(v: &Value) -> Vec<Listed> { v.as_array().into_iter().flatten().map(|g| Listed { id: s(g, "GroupId"), name: s(g, "GroupName"), people: people(&g["Participants"]) }).filter(|g| !g.id.is_empty()).collect() }
fn refused(e: String) -> String { if e == "HTTP 403" || e == "HTTP 401" { tr("Dein Konto darf nicht gemeinsam schauen. Das erlaubt der Server unter Benutzer, SyncPlay").into() } else { tf("Gemeinsam schauen: {}", &[&e]) } }

#[derive(Debug, PartialEq)] enum Step { Fine, Wait, Jump(i64) }
/// What brings this TV level with the others, `away` ms from them and `left` ms before the end.
fn step(away: i64, tries: usize, left: i64) -> Step {
    if left < 30_000 { return Step::Fine; }
    if away > 600 && away < 20_000 { return Step::Wait; }
    if away.abs() <= 1000 { return Step::Fine; }
    [2500, 7000, 13_000].get(tries).map_or(Step::Fine, |b| Step::Jump(*b))
}

impl App {
    pub fn group_names(&self) -> (usize, Vec<String>) {
        if let Some(g) = &self.group { let l: Vec<&str> = g.people.iter().map(String::as_str).filter(|p| *p != self.me).collect(); return (0, vec![if l.is_empty() { tr("Noch ist niemand dazugekommen").into() } else { tf("Du schaust mit {}", &[&l.join(", ")]) }, tr("Gruppe verlassen").into()]); }
        let mut l = vec![tr("Neue Gruppe starten").to_string()];
        match &self.groups { None => l.push(tr("Gruppen werden gesucht …").into()), Some(g) => l.extend(g.iter().map(|g| tf("Beitreten: {}  ({})", &[&g.name, &g.people.join(", ")]))) }
        (usize::MAX, l)
    }
    /// Who else is there, for the line below the title.
    pub fn group_line(&self) -> String { self.group.as_ref().map_or(String::new(), |g| { let l: Vec<&str> = g.people.iter().map(String::as_str).filter(|p| *p != self.me).collect(); if l.is_empty() { tr("Gruppe offen").into() } else { tf("Gemeinsam mit {}", &[&l.join(", ")]) } }) }
    pub fn group_look(&mut self) {
        if self.group.is_some() { return; }
        // Commands arrive over the open connection.
        if !self.linked { self.linked = true; crate::sync::start(self.client.clone(), self.tx.clone()); }
        self.group_clock(); self.groups = None; let (c, tx) = (self.client.clone(), self.tx.clone());
        std::thread::spawn(move || { let _ = tx.send(match c.get("/SyncPlay/List") { Ok(v) => Msg::Groups(listed(&v)), Err(e) => Msg::Say(refused(e)) }); });
    }
    fn group_ask(&self, path: &'static str, body: Value) {
        let (c, tx) = (self.client.clone(), self.tx.clone());
        std::thread::spawn(move || if let Err(e) = c.post(path, &body) { log!("{path}: {e}"); let _ = tx.send(Msg::Say(refused(e))); });
    }
    /// In the order they happen, on the thread that also reports progress.
    fn group_post(&self, what: &str, body: Value) { let _ = self.reports.send((format!("/SyncPlay/{what}"), body)); }
    pub fn group_pick(&mut self, n: usize) {
        if self.group.is_some() { if n == 1 { self.group_leave(); self.tell(tr("Gruppe verlassen")); } return; }
        // A film on the screen comes along.
        self.group_want = self.player.as_ref().filter(|p| !p.item.clip && !p.item.source.is_empty()).map(|p| (p.item.id.clone(), p.shown_pos())).or_else(|| self.subject().map(|i| (i.id.clone(), i.resume_ms)));
        if n == 0 { self.group_ask("/SyncPlay/New", json!({ "GroupName": if self.me.is_empty() { tr("Fernseher").into() } else { tf("{} am Fernseher", &[&self.me]) } })); }
        else if let Some(g) = self.groups.as_ref().and_then(|g| g.get(n - 1)) { self.group_want = None; self.group_ask("/SyncPlay/Join", json!({ "GroupId": g.id })); }
    }
    pub fn group_leave(&mut self) { if self.group.take().is_some() { log!("left the group"); self.group_post("Leave", json!({})); if let Some(p) = &mut self.player { p.hold = false; } self.dirty = true; } }
    /// Everybody gets this film.
    pub fn group_queue(&mut self, id: &str, at: i64) {
        if let Some(g) = &mut self.group { g.lead = true; g.asked = Some(Instant::now()); }
        self.group_post("SetNewQueue", json!({ "PlayingQueue": [id], "PlayingItemPosition": 0, "StartPositionTicks": at * 10_000 }));
    }
    pub fn group_pause(&mut self, on: bool) { let on = on || self.group.as_ref().is_some_and(|g| g.wait.is_some()); self.group_post(if on { "Pause" } else { "Unpause" }, json!({})); }
    /// Another quality or sound track: the others wait until this side is back.
    pub fn group_reload(&mut self, at: i64) {
        let Some(g) = &mut self.group else { return };
        g.answer = Some(at); g.due = None; g.base = None; let entry = g.entry.clone();
        if let Some(p) = &mut self.player { p.hold = true; }
        self.group_post("Buffering", json!({ "When": iso(now() + self.offset), "PositionTicks": at * 10_000, "IsPlaying": false, "PlaylistItemId": entry }));
    }
    /// How far the server's clock is ahead, and how long a message takes.
    fn group_clock(&self) {
        let (c, tx, there) = (self.client.clone(), self.tx.clone(), self.group.is_some());
        std::thread::spawn(move || {
            let best = (0..4).filter_map(|_| { let a = now(); let v = c.get("/GetUtcTime").ok()?; let b = now(); let (r, t) = (ms(v["RequestReceptionTime"].as_str()?)?, ms(v["ResponseTransmissionTime"].as_str()?)?); Some(((b - a) - (t - r), ((r - a) + (t - b)) / 2)) }).min();
            if let Some((trip, off)) = best { if there { let _ = c.post("/SyncPlay/Ping", &json!({ "Ping": trip.max(1) })); } let _ = tx.send(Msg::Clock(off)); }
        });
    }
    pub fn on_group(&mut self, v: &Value) {
        self.dirty = true; let d = &v["Data"];
        if v["MessageType"] == "SyncPlayCommand" {
            let what = match d["Command"].as_str() { Some("Unpause") => Do::Play, Some("Pause") => Do::Pause, Some("Seek") => Do::Seek, Some("Stop") => Do::Stop, _ => return };
            let Some(at) = d["When"].as_str().and_then(ms) else { return };
            let off = self.offset; let Some(g) = &mut self.group else { return };
            if !g.entry.is_empty() && plain(&d["PlaylistItemId"]) != g.entry { log!("group: command for another film"); return; }
            let pos = d["PositionTicks"].as_i64().unwrap_or(0) / 10_000; log!("group: {what:?} at {pos} ms, in {} ms", at - off - now());
            g.due = Some((at, what, pos)); return;
        }
        let x = &d["Data"]; let kind = d["Type"].as_str().unwrap_or("");
        if kind != "StateUpdate" { log!("group: {kind}"); }
        match kind {
            "GroupJoined" => {
                self.group = Some(Group { people: people(&x["Participants"]), ..Group::default() }); self.groups = None; self.group_clock(); self.clock_at = Some(Instant::now());
                match self.group_want.take() { Some((id, at)) => { self.group_queue(&id, at); self.tell(tr("Gruppe gestartet. Andere finden sie in Jellyfin unter SyncPlay")); } None => self.tell(tr("Du bist in der Gruppe")) }
            }
            "UserJoined" | "UserLeft" => { let n = x.as_str().unwrap_or(tr("Jemand")).to_string(); if let Some(g) = &mut self.group { g.people.retain(|p| *p != n); if kind == "UserJoined" { g.people.push(n.clone()); } } self.tell(&format!("{n} {}", if kind == "UserJoined" { tr("schaut jetzt mit") } else { tr("ist gegangen") })); }
            "GroupLeft" | "NotInGroup" | "GroupDoesNotExist" => { if self.group.take().is_some() { if let Some(p) = &mut self.player { p.hold = false; } self.tell(tr("Die Gruppe ist beendet")); } else if kind == "GroupDoesNotExist" { self.tell(tr("Diese Gruppe gibt es nicht mehr")); } }
            "LibraryAccessDenied" => self.tell(tr("Jemand in der Gruppe darf diesen Titel nicht sehen")),
            "PlayQueue" => {
                let e = &x["Playlist"][x["PlayingItemIndex"].as_i64().unwrap_or(0).max(0) as usize]; let (item, entry) = (plain(&e["ItemId"]), plain(&e["PlaylistItemId"])); if item.is_empty() { return; }
                let pos = x["StartPositionTicks"].as_i64().unwrap_or(0) / 10_000; let Some(g) = &mut self.group else { return };
                if g.entry == entry { return; }
                // Somebody else chose: they also choose what follows.
                if g.asked.take().is_none_or(|t| t.elapsed() > Duration::from_secs(20)) { g.lead = false; }
                (g.entry, g.answer, g.due, g.base, g.slow, g.stalled) = (entry.clone(), Some(pos), None, None, false, None);
                if let Some(p) = self.player.as_mut().filter(|p| p.item.id == item) { p.set_paused(&self.luna, true); if !p.ready { p.hold = true; } if (p.shown_pos() - pos).abs() > 1000 { p.seek_now(&self.luna, pos); } return; }
                if self.player.is_some() { self.finish(); }
                self.surprise = None; self.review = None; self.context = None; self.menu = None; self.sheet.on = false; self.say(tr("Film der Gruppe wird geladen …"));
                let (c, tx) = (self.client.clone(), self.tx.clone());
                std::thread::spawn(move || { let _ = tx.send(match c.details(&item) { Ok(i) => Msg::Together(entry, pos, Box::new(i)), Err(e) => Msg::Say(refused(e)) }); });
            }
            _ => {}
        }
    }
    pub fn group_film(&mut self, entry: String, pos: i64, mut i: Item) {
        if self.group.as_ref().is_none_or(|g| g.entry != entry) || self.player.is_some() { return; }
        self.note_at = None; self.notice.clear(); i.resume_ms = 0;
        self.play(i, None, None);
        if let Some(p) = &mut self.player { p.hold = true; p.begin_at(pos); }
    }
    pub fn group_tick(&mut self) {
        let off = self.offset; let Some(g) = &mut self.group else { return };
        if self.clock_at.is_some_and(|t| t.elapsed() > Duration::from_secs(60)) { self.clock_at = Some(Instant::now()); self.group_clock(); return; }
        let Some(p) = &mut self.player else { return };
        // Everything here counts in the server's time, so a better measurement of its clock helps at once.
        let t = now() + off;
        let mut post: Vec<(&str, Value)> = vec![]; let state = |pos: i64, playing: bool, entry: &str| json!({ "When": iso(now() + off), "PositionTicks": pos * 10_000, "IsPlaying": playing, "PlaylistItemId": entry });
        if let Some(to) = p.take_seek() { post.push(("Seek", json!({ "PositionTicks": to * 10_000 }))); }
        if let Some(pos) = g.answer.filter(|_| p.settled() && (p.hold || p.paused)) { log!("group: ready at {pos} ms"); post.push(("Ready", state(pos, false, &g.entry))); g.answer = None; }
        let mut stop = false;
        if let Some((_, what, pos)) = g.due.filter(|d| t >= d.0 && p.ready) {
            let at = g.due.take().map_or(t, |d| d.0); self.dirty = true; self.osd = Instant::now();
            (g.wait, g.tries) = (None, 0);
            match what {
                Do::Play => { let to = pos + (t - at).max(0); if (p.exact_pos() - to).abs() > 1500 { p.seek_now(&self.luna, to); } p.set_paused(&self.luna, false); g.base = Some((at, pos)); g.answer = None; }
                Do::Pause => { if !p.hold { p.set_paused(&self.luna, true); if (p.exact_pos() - pos).abs() > 10_000 { p.seek_now(&self.luna, pos); } } g.base = None; }
                Do::Seek => { if !p.hold { p.set_paused(&self.luna, true); } p.seek_now(&self.luna, pos); g.answer = Some(pos); g.base = None; }
                Do::Stop => stop = true,
            }
        }
        if g.wait.is_some_and(|w| t >= w) { g.wait = None; p.set_paused(&self.luna, false); p.told = false; }
        // Too slow for the film: the others wait, and go on once it flows again.
        if g.base.is_some() && !p.paused && p.started {
            if p.busy() { let s = *g.stalled.get_or_insert_with(Instant::now); if s.elapsed() > Duration::from_secs(3) && !g.slow { log!("group: this side is loading"); g.slow = true; post.push(("Buffering", state(p.pos, true, &g.entry))); } }
            else { g.stalled = None; if g.slow { g.slow = false; post.push(("Ready", state(p.exact_pos(), true, &g.entry))); }
                // Jumps land early, so whoever is behind jumps past the others and waits there for them.
                else if let Some((at, pos)) = g.base.filter(|b| t - b.0 > 1500 && p.told) {
                    let there = pos + t - at; let away = p.exact_pos() - there;
                    match step(away, g.tries, if p.dur > 0 { p.dur - there } else { i64::MAX }) {
                        Step::Wait => { log!("group: {away} ms ahead, waiting"); p.set_paused(&self.luna, true); g.wait = Some(t + away - 150); }
                        Step::Jump(by) => { log!("group: {away} ms off, jumping {by} ms past the others"); g.tries += 1; p.seek_now(&self.luna, there + by); }
                        Step::Fine => if away.abs() <= 1000 { g.tries = 0; }
                    }
                } }
        }
        for (w, b) in post { self.group_post(w, b); }
        if stop { if let Some(g) = &mut self.group { g.entry.clear(); } self.finish(); self.say(tr("Die Gruppe hat den Film beendet")); }
    }
    /// The end of a film in a group: whoever started it brings the next episode.
    pub fn group_end(&mut self) {
        let next = self.next.take().map(|n| n.id); let lead = self.group.as_ref().is_some_and(|g| g.lead);
        match next { Some(n) if lead => self.group_queue(&n, 0), Some(_) => { self.finish(); self.say(tr("Gleich geht es mit der nächsten Folge weiter")); } None => self.stop() }
    }
    pub fn group_open(&mut self) { self.group_look(); self.open_menu(What::Group); }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn times() {
        assert_eq!(ms("1970-01-02T00:00:01.5Z"), Some(86_401_500)); assert_eq!(ms("2026-12-28T10:00:00.1234567Z"), ms("2026-12-28T10:00:00.123+00:00")); assert_eq!((ms("2026-12-28"), ms("")), (None, None));
        let t = 1_798_452_000_123; assert_eq!(ms(&iso(t)), Some(t)); assert_eq!(iso(86_401_500), "1970-01-02T00:00:01.5000000Z");
    }
    #[test] fn level() {
        assert_eq!((step(-300, 0, 1 << 40), step(700, 0, 1 << 40), step(-3500, 0, 1 << 40), step(-3500, 1, 1 << 40)), (Step::Fine, Step::Wait, Step::Jump(2500), Step::Jump(7000)));
        assert_eq!((step(-3500, 3, 1 << 40), step(-3500, 0, 20_000), step(60_000, 0, 1 << 40)), (Step::Fine, Step::Fine, Step::Jump(2500)));
    }
    #[test] fn lists() { assert_eq!(listed(&json!([{"GroupId":"a","GroupName":"G","Participants":["x","y"]},{}])), [Listed { id: "a".into(), name: "G".into(), people: vec!["x".into(), "y".into()] }]); assert!(refused("HTTP 403".into()).contains("SyncPlay")); }
}
