//! Connecting Seerr, Sonarr and Radarr: address and API key, typed on a phone or with the remote.
use crate::lang::{tf, tr};
use crate::{discover::{self, Service, NAMES}, gfx::*, login::{Board, Typed}, ui::*, App, Key, Msg};
use std::{thread, time::Instant};

pub struct Form { pub n: usize, pub url: String, pub key: String, pub at_key: bool, pub busy: bool, pub note: String, born: Instant }

impl App {
    pub fn form_open(&mut self, n: usize) {
        let old = self.services.0[n].clone();
        // Usually it runs beside Jellyfin.
        let host = self.client.server.trim_start_matches("http://").split([':', '/']).next().unwrap_or("").to_string();
        self.login.board = Board { row: 1, ..Board::default() };
        self.form = Some(Form { n, url: old.map_or(format!("{host}:{}", discover::PORTS[n]), |s| s.url.trim_start_matches("http://").to_string()), key: String::new(), at_key: false, busy: false, note: String::new(), born: Instant::now() });
    }
    pub fn form_try(&mut self, url: String, key: String) {
        let Some(f) = self.form.as_mut().filter(|f| !f.busy) else { return };
        (f.url, f.key) = (url, key);
        if f.key.trim().is_empty() { f.note = tf("Ohne {} geht es nicht", &[&(discover::key_name(f.n))]); return; }
        f.busy = true; f.note = tf("Verbindung zu {} wird geprüft …", &[&(NAMES[f.n])]);
        let (n, u, k, tx) = (f.n, f.url.clone(), f.key.clone(), self.tx.clone());
        thread::spawn(move || { let r = discover::connect(n, &u, &k); let _ = tx.send(Msg::Service(n, r)); });
    }
    pub fn form_done(&mut self, n: usize, r: Result<Service, String>) {
        let Some(f) = self.form.as_mut().filter(|f| f.n == n) else { return };
        f.busy = false;
        match r {
            Ok(s) => { crate::log!("{} connected", NAMES[n]); self.services.0[n] = Some(s); self.keep_services(); self.form = None; self.say(&tf("{} ist verbunden", &[&(NAMES[n])])); }
            Err(e) => { f.key.clear(); f.note = e; }
        }
    }
    fn keep_services(&mut self) {
        if !self.quiet { self.services.save(&self.services_at); }
        for p in &mut self.tabs { if p.view == crate::jellyfin::View::Discover { p.asked = None; } }
    }
    pub fn form_drop(&mut self, n: usize) { self.services.0[n] = None; self.keep_services(); self.say(&tf("{} ist getrennt", &[&(NAMES[n])])); }
    pub fn form_type(&mut self, t: Typed) {
        let caps = self.login.board.page == 1;
        // An empty address ends the connection.
        if t == Typed::Done { if let Some(n) = self.form.as_ref().filter(|f| !f.at_key && f.url.is_empty()).map(|f| f.n) { self.form = None; if self.services.0[n].is_some() { self.form_drop(n); } return; } }
        let Some(f) = &mut self.form else { return };
        let to = if f.at_key { &mut f.key } else { &mut f.url };
        match t {
            Typed::Char(c) => { if to.chars().count() < 200 && c != ' ' { to.push(c); } f.note.clear(); if caps { self.login.board.page = 0; } }
            Typed::Delete => { to.pop(); }
            Typed::Done if !f.at_key => { f.at_key = true; f.note.clear(); }
            Typed::Done => { let (u, k) = (f.url.clone(), f.key.clone()); self.form_try(u, k); }
            Typed::Nothing => {}
        }
    }
    pub fn form_key(&mut self, k: Key) {
        match k {
            Key::Back => { let back = self.form.as_ref().is_some_and(|f| f.at_key); if back { if let Some(f) = &mut self.form { f.at_key = false; } } else { self.form = None; } }
            Key::Ok => { let t = self.login.board.press(); self.form_type(t); }
            Key::Play | Key::Toggle => self.form_type(Typed::Done),
            k => self.login.board.step(k),
        }
    }
    pub fn draw_form(&mut self) {
        let Some(f) = &self.form else { return };
        let (n, at_key, note, born) = (f.n, f.at_key, crate::lang::l(&f.note), f.born); let text = if at_key { f.key.clone() } else { f.url.clone() };
        let t = since(born, 0.25); if t < 1.0 { self.moving = true; }
        self.hits.clear(); self.g.rect(0, 0, W, H, crate::settings::bg());
        let title = tf("{} verbinden: {}", &[&(NAMES[n]), &(if at_key { discover::key_name(n) } else { tr("Adresse") })]);
        let help = if at_key { discover::key_place(n) } else if self.services.0[n].is_some() { tr("Leere Adresse und „Weiter“ trennt die Verbindung").into() } else { tr("Am einfachsten am Handy: Code rechts scannen, Text dort einfügen").into() };
        self.draw_board(&title, &help, &note, &text, if at_key { tr("Fertig") } else { tr("Weiter") });
    }
}
