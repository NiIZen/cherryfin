//! A note on the phone when the TV wants something typed. Home Assistant delivers it: this side only calls a webhook in the
//! house. The link in it opens the typing page and nothing else, because the note travels through the phone maker's servers.
use crate::lang::tr;
use crate::{discover::HOME, log, settings::{on, K}, web, App};
use serde_json::{json, Value};
use std::{thread, time::{Duration, Instant}};

#[derive(Default)]
pub struct Push { field: &'static str, since: Option<Instant>, done: bool, sent: bool }
#[derive(PartialEq, Debug)]
enum Do { Nothing, Send, Clear }
impl Push {
    /// `field` is what can be typed right now, "" for nothing. Passing by does not count, and nobody needs a note while the page is open.
    fn step(&mut self, field: &'static str, now: Instant, busy: bool) -> Do {
        if field != self.field { let clear = std::mem::take(&mut self.sent); *self = Push { field, since: Some(now), ..Push::default() }; if clear { return Do::Clear; } }
        if field.is_empty() || self.done || self.since.is_some_and(|t| now.duration_since(t) < Duration::from_millis(1200)) { return Do::Nothing; }
        self.done = true; if busy { return Do::Nothing; } self.sent = true; Do::Send
    }
}
fn note(field: &str, url: &str) -> Value {
    let (title, text) = match field { "login" => (tr("Am Fernseher anmelden"), tr("Tippe hier und gib Name und Passwort am Handy ein.")), "service" => (tr("Dienst verbinden"), tr("Tippe hier und füge Adresse und Schlüssel am Handy ein.")), _ => (tr("Am Fernseher suchen"), tr("Tippe hier und schreib am Handy.")) };
    json!({ "open": true, "title": title, "text": text, "url": url })
}
impl App {
    /// What the phone page could fill in at the moment.
    pub fn field(&self) -> &'static str { if !self.signed_in { "login" } else if self.form.is_some() { "service" } else if self.searching() && !self.full() && self.review.is_none() { "search" } else { "" } }
    pub fn push_tick(&mut self) {
        if self.services.0[HOME].is_none() || !on(K::Push) { return; }
        let (Some(url), field) = (self.phone.as_ref().map(|p| p.guest_url()), self.field()) else { return };
        let busy = self.phone.as_ref().is_some_and(|p| p.watched()) || field == "search" && !self.search.text.is_empty();
        match self.push.step(field, Instant::now(), busy) { Do::Send => self.push_call(note(field, &url)), Do::Clear => self.push_call(json!({ "open": false })), Do::Nothing => {} }
    }
    pub fn push_call(&self, v: Value) {
        let Some(s) = self.services.0[HOME].clone() else { return };
        log!("phone note: {}", if v["open"] == true || v["ready"] == true { v["title"].as_str().unwrap_or("") } else { "taken back" });
        thread::spawn(move || if let Err(e) = web::call(&format!("{}/api/webhook/{}", s.url, s.key), None, Some(&v.to_string()), 5) { log!("phone note: {e}"); });
    }
    /// The app closes: no note stays behind.
    pub fn push_end(&mut self) { if std::mem::take(&mut self.push.sent) { self.push_call(json!({ "open": false })); thread::sleep(Duration::from_millis(250)); } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn once_per_visit() {
        let (mut p, t) = (Push::default(), Instant::now()); let at = |n: u64| t + Duration::from_millis(n);
        assert_eq!((p.step("", at(0), false), p.step("search", at(10), false), p.step("", at(500), false)), (Do::Nothing, Do::Nothing, Do::Nothing));
        assert_eq!((p.step("search", at(1000), false), p.step("search", at(2300), false), p.step("search", at(9000), false)), (Do::Nothing, Do::Send, Do::Nothing));
        assert_eq!((p.step("", at(9100), false), p.step("", at(9200), false)), (Do::Clear, Do::Nothing));
        assert_eq!((p.step("search", at(10_000), true), p.step("search", at(12_000), true), p.step("", at(13_000), false)), (Do::Nothing, Do::Nothing, Do::Nothing));
        assert_eq!(note("login", "u")["title"], "Am Fernseher anmelden");
    }
}
