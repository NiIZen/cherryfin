//! Instant start: while a film's page is open, or its card to go on with is chosen, the player already loads it, silently and at the right place.
use crate::{jellyfin::*, log, player::{Note, Player}, settings::{get, on, K}, App, APP};
use std::{thread, time::{Duration, Instant}};

/// How long the focus has to rest on the page before anything is loaded.
const REST: Duration = Duration::from_millis(900);
/// A decoder nobody uses is given back after this time.
const KEEP: Duration = Duration::from_secs(300);
#[derive(Default)]
pub struct Warm { pub film: Option<Player>, since: Option<Instant>, looked: Option<Instant>, /// When a film last ran.
    ran: Option<Instant>, /// Not tried again until another page opens.
    done: String }

impl App {
    /// The title the open page would play untouched, and its sound track.
    fn warm_for(&self) -> Option<(&Item, usize)> {
        if get(K::Instant) == 0 || self.player.is_some() || !self.signed_in || self.group.is_some() || self.wanted.is_some() { return None; }
        if self.who.is_some() || self.surprise.is_some() || self.review.is_some() || self.map.is_some() || self.form.is_some() || self.pin.is_some() || self.pairing.is_some() { return None; }
        let page = self.over.last().or_else(|| self.tabs.get(self.tab))?;
        let card = || page.rows.get(page.row).filter(|r| r.direct && !self.on_tabs).and_then(|_| page.current()).filter(|i| matches!(i.kind, Kind::Movie | Kind::Episode));
        let i = if page.detail() { page.playable() } else { card() }.filter(|i| !i.source.is_empty() && !i.clip)?;
        let converted = self.wanted_level(i).is_some() || self.rescued.contains_key(&i.id) || self.spare.is_some() || i.doubled && on(K::Rescue);
        (!converted && !self.kids_done(&i.id)).then(|| (i, self.tracks(i).0))
    }
    pub fn warm_tick(&mut self) {
        if self.warm.looked.is_some_and(|t| t.elapsed() < Duration::from_millis(150)) { return; }
        self.warm.looked = Some(Instant::now()); if self.player.is_some() { self.warm.ran = self.warm.looked; }
        let want = self.warm_for().map(|(i, a)| (i.id.clone(), a, i.hdr));
        if let Some(p) = &self.warm.film {
            let same = want.as_ref().is_some_and(|w| w.0 == p.item.id && w.1 == p.item.default_audio);
            if same && self.warm.since.is_none_or(|t| t.elapsed() < KEEP) { return; }
            if same { self.warm.done = p.item.id.clone(); }
            return self.warm_drop();
        }
        let Some((id, audio, hdr)) = want else { self.warm.done.clear(); return };
        // On a page the play button must be near; a card has to be looked at a little longer.
        let (top, rest) = match self.over.last() { Some(p) if p.detail() => (p.on_buttons, REST), _ => (true, REST * 2) };
        if self.warm.done == id || !top || self.page_at.elapsed() < rest || self.focus_at.elapsed() < rest || self.warm.ran.is_some_and(|t| t.elapsed() < REST * 3) { return; }
        let Some(mut i) = self.warm_for().map(|w| w.0.clone()) else { return };
        self.warm.done = id;
        // Some screens would change their picture mode while the page is still open: there only the disk is woken.
        if hdr && get(K::Instant) == 2 { let c = self.client.clone(); log!("waking the disk"); thread::spawn(move || c.touch(&i)); return; }
        i.default_audio = audio; if i.resume_ms > 0 { i.resume_ms = (i.resume_ms - get(K::Resume) as i64 * 1000).max(0); }
        self.generation += 1; let url = self.client.stream_url(&i);
        match Player::start(self.g.sdl, &self.luna, APP, &url, i, None, self.generation) {
            Ok(mut p) => { log!("loading ahead"); p.hold = true; self.warm.film = Some(p); self.warm.since = Some(Instant::now()); }
            Err(e) => log!("loading ahead: {e}"),
        }
    }
    pub fn warm_drop(&mut self) { if let Some(mut p) = self.warm.film.take() { log!("loaded in vain"); p.stop(self.g.sdl, &self.luna); } }
    /// Bus news about the film in waiting; false when it is not about that.
    pub fn warm_news(&mut self, tag: usize, v: &serde_json::Value) -> bool {
        let Some(p) = self.warm.film.as_mut().filter(|p| p.owns(tag)) else { return false };
        // The usual way still has its rescue for files that do not play.
        if p.on_reply(&self.luna, tag, v).iter().any(|n| matches!(n, Note::Failed(_))) { log!("loading ahead failed"); self.warm_drop(); }
        true
    }
    /// The waiting player, if it holds exactly what is asked for now; anything else makes way.
    pub fn warm_take(&mut self, i: &Item, plain: bool) -> Option<Player> {
        if plain && self.group.is_none() && self.warm.film.as_ref().is_some_and(|p| p.item.id == i.id && p.item.source == i.source && p.item.default_audio == i.default_audio) { return self.warm.film.take(); }
        self.warm_drop(); None
    }
}
