//! Everything on screen: tab bar, pages, search, player overlay. Fills `hits`, which the pointer uses.
use crate::frost::liquid;
use crate::lang::{tf, tr};
use crate::{dl::*, gfx::*, jellyfin::*, page::*, clock, App, Ctl, Hit, How, What, tab_of, Bar, ORDER, SEARCH, SETUP, TABS, WHATS};
use crate::ratings::By;
use crate::settings::{self, accent, bg, get, ink, on, Line, Panel, K};
use crate::motion::{blend, mix, ramp, Spring};
use std::time::{Duration, Instant};

pub fn fade(c: Color, a: f32) -> Color { Color { a: (c.a as f32 * a.clamp(0.0, 1.0)) as u8, ..c } }
pub fn box_at(x: i32, y: i32, w: i32, h: i32) -> Rect { Rect { x, y, w, h } }
pub fn grow(d: Rect, k: f32) -> Rect { let (w, h) = ((d.w as f32 * k) as i32, (d.h as f32 * k) as i32); Rect { x: d.x - (w - d.w) / 2, y: d.y - (h - d.h) / 2, w, h } }
/// Focus colour for something lit up by `l`, and what is written on it.
pub fn lit(l: f32) -> Color { let (c, l) = (accent(), l.clamp(0.0, 1.0)); Color { r: mix(70.0, c.r as f32, l) as u8, g: mix(70.0, c.g as f32, l) as u8, b: mix(76.0, c.b as f32, l) as u8, a: mix(170.0, 255.0, l) as u8 } }
pub fn blend_ink(k: f32) -> Color { let v = mix(255.0, ink().r as f32, k.clamp(0.0, 1.0)) as u8; Color { r: v, g: v, b: v, a: 255 } }
pub fn ink_on(l: f32) -> Color { blend_ink(ramp(l, 0.3, 0.7)) }
/// Local time as "22:41" and in minutes; `ms` from now.
pub fn local(ms: i64) -> (String, i64) {
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) + ms / 1000;
    unsafe { let t = at as libc::time_t; let mut o: libc::tm = std::mem::zeroed(); libc::localtime_r(&t, &mut o); (format!("{}:{:02}", o.tm_hour, o.tm_min), at / 60) }
}
/// Number of the local day.
pub fn today() -> i64 { unsafe { let t = libc::time(std::ptr::null_mut()); let mut o: libc::tm = std::mem::zeroed(); libc::localtime_r(&t, &mut o); o.tm_year as i64 * 1000 + o.tm_yday as i64 } }
/// Moving parts of the settings page.
#[derive(Default)]
pub struct PanelView { part: Spring, line: Spring, scroll: Spring, open: Spring, row: Spring, goal: f32, list: Option<(K, usize)>, from: Rect, seen: usize, turned: Option<Instant> }
/// The page before, kept as a picture until the new one is ready, then fading.
pub struct Turn { asked: Instant, begun: Option<Instant>, bar: bool }
const TURN: f32 = 0.34;
const WAIT: Duration = Duration::from_millis(350);
pub fn since(t: Instant, secs: f32) -> f32 { if get(K::Motion) == 2 { return 1.0; } let x = (t.elapsed().as_secs_f32() / secs / crate::motion::slow()).min(1.0); 1.0 - (1.0 - x) * (1.0 - x) }
/// Whether a picture or text would give something away.
fn hidden(i: &Item) -> bool { on(K::Spoiler) && i.kind == Kind::Episode && !i.played && i.resume_ms == 0 }
/// Picture for a card: cache key and server path.
fn art(i: &Item, s: Shape) -> Option<(String, String)> {
    if i.kind == Kind::Picture { return Some((format!("o{}", i.other), i.other.clone())); }
    if matches!(i.kind, Kind::Wish | Kind::Soon) { if !i.other.is_empty() || i.backdrop_of.is_empty() { return (!i.other.is_empty()).then(|| (format!("{}o{}", s as u8, i.other), i.other.clone())); } }
    if i.kind == Kind::Scene && s == Shape::Wide { if let Some(t) = &i.trick { return Some((format!("w{}-{}", i.series, i.resume_ms), format!("/Videos/{}/Trickplay/{}/{}.jpg?mediaSourceId={}", i.series, t.w, t.tile(i.resume_ms).0, i.source))); } }
    let [w, h, _, _] = size(s);
    let (w, h) = (w * 11 / 10, h * 11 / 10);
    let at = |id: &str, kind: &str| Some((format!("{}{kind}{id}", s as u8), format!("/Items/{id}/Images/{kind}?fillWidth={w}&fillHeight={h}&quality=88&format=Jpg")));
    match (s, i.kind) {
        (Shape::Tile, _) | (_, Kind::Genre) => None,
        (Shape::Poster, Kind::Episode | Kind::Scene) => at(&i.poster_of, "Primary"),
        (Shape::Wide, k) if k != Kind::Episode && !i.backdrop_of.is_empty() => at(&i.backdrop_of, "Backdrop"),
        (Shape::Wide, Kind::Episode) if hidden(i) => if i.backdrop_of.is_empty() { None } else { at(&i.backdrop_of, "Backdrop") },
        _ if i.still => at(&i.id, "Primary"),
        _ if !i.backdrop_of.is_empty() => at(&i.backdrop_of, "Backdrop"),
        _ => None,
    }
}
fn minutes(ms: i64) -> String { let m = (ms / 60_000).max(1); if m >= 60 { tf("{} Std. {} Min.", &[&(m / 60), &(m % 60)]) } else { tf("{} Min.", &[&m]) } }

/// A sample for choices that are colours.
fn swatch(k: K, n: usize) -> Option<Color> { match k { K::Accent => Some(settings::accent_of(n)), K::SubColor => Some(settings::sub_color_of(n)), K::Back => Some(settings::bg_of(n)), _ => None } }
impl App {
    /// Eases a value per element between 0 and 1.
    pub fn lift(&mut self, key: (usize, usize, usize), on: bool) -> f32 {
        let to = if on { 1.0 } else { 0.0 };
        let s = self.lifts.entry(key).or_default();
        if s.x != to && s.go(to, self.dt, 19.0, 0.85) { self.moving = true; }
        let v = s.x; if v == 0.0 && !on { self.lifts.remove(&key); } v
    }
    fn level(&self) -> usize { 10 + self.over.len() * 10 + self.tab }

    pub fn draw(&mut self) {
        self.tick += 1; self.moving = false; self.hits.clear();
        // Few uploads per frame keep scrolling even.
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_millis(3) { let Some((id, p)) = self.ready.pop_front() else { break };
            let t = self.g.upload(&p);
            if let Some(e) = self.pics.get_mut(&id) { if let Some(old) = e.tex.replace(t) { self.g.free(old); } e.born = Instant::now(); } else { self.g.free(t); }
        }
        if !self.ready.is_empty() { self.moving = true; }
        if self.full() { self.turn = None; self.draw_player(); }
        else if !self.signed_in { self.draw_login(); }
        else {
            self.g.clear(255);
            self.turn_on(); let apart = self.turn.as_ref().is_none_or(|t| t.bar); self.scene(Some(apart));
        }
        if self.setup() && !self.full() { let l = settings::lines(self.panel.part, &self.facts()); let (n, p) = (self.panel.line, self.panel.pick); self.draw_choices(&l, n, p); }
        if !self.full() { self.draw_menu(); }
        self.draw_sheet();
        if !self.full() { self.draw_surprise(); self.draw_review(); self.draw_map(); self.draw_form(); self.draw_mini(); self.draw_who(); }
        self.draw_context(); self.draw_pin(); self.draw_pairing();
        // Without signing in there is nothing to stand in front of, but the house may still show its camera.
        self.draw_cam();
        self.g.present();
        self.trim();
    }
    /// Pages, the old one fading out above, and the bar: over both of them, or under the old one if it goes as well.
    fn scene(&mut self, bar: Option<bool>) {
        self.g.stage_begin();
        if self.over.is_empty() && self.tab == SEARCH { self.draw_search(); }
        else if self.over.is_empty() && self.tab == SETUP { self.draw_setup(); }
        else { let mut p = std::mem::take(self.page_mut().unwrap()); self.draw_rows(&mut p); (self.g.ox, self.g.oy) = (0.0, 0.0); *self.page_mut().unwrap() = p; }
        self.g.slide = 0.0; if bar == Some(false) { self.g.stage_end(); self.draw_bar(); }
        if let Some(t) = &self.turn {
            let a = t.begun.map_or(1.0, |b| 1.0 - ramp(1.0 - (1.0 - since(b, TURN)).sqrt(), 0.0, 1.0));
            self.moving = true; if a > 0.0 { self.g.kept(a); } else { self.turn = None; }
        // Back from something that covered everything: out of the dark.
        } else { let t = since(self.page_at, 0.28); if t < 1.0 { self.g.rect(0, 0, W, H, fade(bg(), 0.8 * (1.0 - t))); self.moving = true; } }
        // Does nothing if the bar was drawn before.
        self.g.stage_end(); if bar == Some(true) { self.draw_bar(); }
    }
    fn draw_bar(&mut self) {
        if !self.over.is_empty() { return; }
        if settings::kids() { if get(K::Season) > 0 { self.draw_season(); } return self.draw_lock(); }
        if get(K::Season) > 0 && self.tab != SETUP { self.draw_season(); }
        self.draw_tabs(); let y = self.tabs.get(self.tab).map_or(0, |p| p.y as i32); self.draw_me(32 - y); if on(K::Clock) { let t = local(0).0; self.g.print(&t, W - LEFT - 84, 48 - y, 30, true, fade(WHITE, 0.85), 2); }
    }
    /// Keeps a picture of the page before another one takes its place. `bar`: the bar stays.
    pub fn keep(&mut self, bar: bool) {
        if get(K::Motion) == 2 || !self.signed_in || self.full() { self.turn = None; return; }
        // Still showing the page before: that one it is.
        if let Some(t) = self.turn.as_mut().filter(|t| t.begun.is_none()) { t.bar &= bar; return; }
        // Nothing moves on for this one picture, and what the pointer can hit stays.
        let (dt, moving, hits) = (std::mem::take(&mut self.dt), self.moving, std::mem::take(&mut self.hits));
        let done = self.g.keep_begin(); if done { self.scene((!bar).then_some(false)); self.g.clip(None); self.g.keep_end(); }
        (self.dt, self.moving, self.hits) = (dt, moving, hits);
        self.turn = done.then(|| Turn { asked: Instant::now(), begun: None, bar }); self.dirty = true;
    }
    /// The old page goes once the new one is there, or takes too long.
    fn turn_on(&mut self) {
        if self.turn.as_ref().is_none_or(|t| t.begun.is_some()) { return; }
        let ready = self.page_mut().is_none_or(|p| p.loaded); let now = Instant::now(); let Some(t) = &mut self.turn else { return };
        if ready || t.asked.elapsed() > WAIT { t.begun = Some(now); if self.side.0 == self.page_at { self.side.0 = now; } self.page_at = now; }
    }
    /// A new page rises into place, one from the bar comes in from its side. Returns how far down it still is.
    fn arrive(&mut self) -> f32 {
        let left = 1.0 - since(self.page_at, 0.4); if left > 0.0 { self.moving = true; }
        if self.side.0 == self.page_at && self.side.1 != 0.0 && get(K::Motion) == 0 { self.g.slide = 80.0 * left * self.side.1; 0.0 } else { 34.0 * left }
    }
    fn draw_tabs(&mut self) {
        // The settings are a gear at the end.
        let widths: Vec<i32> = TABS.iter().enumerate().map(|(n, t)| if !App::tab_shown(n) { 0 } else if n == SETUP || n == SEARCH { 68 } else { self.g.label(crate::lang::tr(t), 28, true, 0).map_or(0, |t| t.w) + 56 }).collect();
        // The search is a round button of its own to the left.
        let total: i32 = widths.iter().sum::<i32>() - widths[SEARCH] + 16;
        let at = self.tabs.get(self.tab).map_or(0.0, |t| t.y);
        let y = 32 - at as i32;
        if y < -80 { return; }
        self.g.oy = -at.fract();
        let x0 = (W - total + 68 + 14) / 2; let loupe = x0 - 14 - 68;
        for (x, w) in [(x0, total), (loupe, 68)] { self.g.pane(box_at(x, y, w, 68), 34, Color { r: 60, g: 60, b: 66, a: 150 }, 1.0); }
        let mark = if self.on_tabs { self.tab_at } else { self.tab };
        let to = if mark == SEARCH { loupe + 6 } else { x0 + 8 + ORDER[1..].iter().take_while(|n| **n != mark).map(|n| widths[*n]).sum::<i32>() } as f32;
        let wide = if mark == SEARCH { 56.0 } else { widths[mark] as f32 };
        if self.pill.1.x == 0.0 { self.pill = (Spring::at(to), Spring::at(wide)); }
        if self.pill.0.go(to, self.dt, 22.0, 0.85) | self.pill.1.go(wide, self.dt, 22.0, 1.0) { self.moving = true; }
        let here = self.on_tabs && !self.face && !self.mini_focus(); let on = self.lift((1, 0, 0), here);
        let d = box_at(self.pill.0.x as i32, y + 6, self.pill.1.x.round() as i32, 56); self.g.ox = self.pill.0.x.fract();
        if on > 0.0 { self.g.shadow(d, 0.45 * on); }
        let c = accent(); let m = |v: u8| mix(255.0, v as f32, on) as u8; self.g.round(d, 28, Color { r: m(c.r), g: m(c.g), b: m(c.b), a: (50.0 + 205.0 * on) as u8 }); self.g.rim(d, 28, 1.0); self.g.ox = 0.0;
        let mut x = x0 + 8;
        for n in ORDER {
            if widths[n] == 0 { continue; }
            // Letters change colour exactly where the mark lies on them, while it glides past as well.
            let left = if n == SEARCH { loupe } else { x }; let (l, r) = (d.x.clamp(left, left + widths[n]), (d.x + d.w).clamp(left, left + widths[n]));
            let near = (r - l).max(0) as f32 / widths[n] as f32; let plain = fade(WHITE, mix(0.72, 1.0, near));
            for (from, to, c) in [(left, l, plain), (l, r, ink_on(on)), (r, left + widths[n], plain)] {
                if to <= from { continue; } self.g.clip(Some(box_at(from, y - 32, to - from, 132)));
                match n { SEARCH => self.g.icon(Icon::Search, loupe + 34, y + 34, 30, c), SETUP => self.g.icon(Icon::Gear, x + 34, y + 34, 32, c), _ => { self.g.print(tr(TABS[n]), x + widths[n] / 2, y + 16, 28, true, c, 1); } }
            }
            self.g.clip(None); self.hits.push((box_at(left, y - 32, widths[n], 106), Hit::Tab(n)));
            if n == SEARCH { continue; }
            x += widths[n];
        }
        self.g.oy = 0.0;
    }

    /// Backdrop behind a page. `sharp` fades from the clear picture to the blurred one.
    pub fn draw_back(&mut self, item: Option<&Item>, sharp: f32) {
        let sharp = if get(K::Art) == 0 { sharp } else { 0.0 };
        if let Some(i) = item.filter(|i| !i.backdrop_of.is_empty()) {
            let id = i.backdrop_of.clone();
            if self.back.0 != id && self.focus_at.elapsed() < Duration::from_millis(180) { self.moving = true; }
            else if self.back.0 != id {
                let soft = self.picture(&format!("B{id}"), || format!("/Items/{id}/Images/Backdrop?fillWidth=320&fillHeight=180&quality=70&format=Jpg"), How::Blur).is_some();
                let clear = sharp < 0.05 || self.picture(&format!("b{id}"), || format!("/Items/{id}/Images/Backdrop?fillWidth=1600&fillHeight=900&quality=82&format=Jpg"), How::Whole).is_some();
                if soft && clear { self.back = (id, std::mem::take(&mut self.back.0)); self.back_at = Instant::now(); }
            }
        }
        if get(K::Art) == 2 { return; }
        let (now, before) = self.back.clone();
        let t = since(self.back_at, 0.5); if t < 1.0 { self.moving = true; }
        let full = box_at(0, 0, W, H);
        for (id, a) in [(before, 1.0), (now, t)] {
            if id.is_empty() || (a == 1.0 && t >= 1.0 && id != self.back.0) { continue; }
            if sharp < 1.0 { if let Some(p) = self.picture(&format!("B{id}"), || format!("/Items/{id}/Images/Backdrop?fillWidth=320&fillHeight=180&quality=70&format=Jpg"), How::Blur) { self.g.tex(p, full, a); } }
            if sharp > 0.0 { if let Some(p) = self.picture(&format!("b{id}"), || format!("/Items/{id}/Images/Backdrop?fillWidth=1600&fillHeight=900&quality=82&format=Jpg"), How::Whole) { self.g.tex(p, full, a * sharp); } }
        }
        self.g.rect(0, 0, W, H, shade((get(K::Shade) as f32 * (1.0 - sharp)) as u8));
        if sharp > 0.0 { self.g.fade_right_from(0, 1350, 0.9 * sharp); self.g.fade_down(330, H - 330, sharp); self.g.tex_flip(180, 0.6 * sharp); }
    }
    /// Title logo or, without one, the name. `y` is the lower edge.
    pub fn draw_name(&mut self, i: &Item, y: i32) {
        let id = i.logo_of.clone();
        if !id.is_empty() {
            let key = format!("L{id}");
            if let Some(t) = self.picture(&key, || format!("/Items/{id}/Images/Logo?maxWidth=620&maxHeight=190&format=Png"), How::Whole) {
                let k = (620.0 / t.w as f32).min(180.0 / t.h as f32).min(1.6);
                let (w, h) = ((t.w as f32 * k) as i32, (t.h as f32 * k) as i32);
                let a = since(self.pics[&key].born, 0.25); if a < 1.0 { self.moving = true; }
                self.g.tex(t, box_at(LEFT, y - h, w, h), a); return;
            }
            if self.pics.get(&key).is_some_and(|p| !p.failed) { return; }
        }
        let size = if i.title.chars().count() > 30 { 56 } else { 76 };
        let t = self.g.cut(&i.title, size, true, 1300); self.g.print(&t, LEFT, y - size - 24, size, true, WHITE, 0);
    }

    fn draw_rows(&mut self, page: &mut Page) {
        let y = page.y as i32;
        let hero = (page.view == View::Home && get(K::Hero) == 0) || page.detail();
        let item = if page.detail() { page.head.clone() } else if hero { page.rows.first().and_then(|r| r.items.get(page.cols[0])).cloned() } else { page.focused().cloned() };
        let sharp = if hero { (1.0 - page.y / 420.0).clamp(0.0, 1.0) } else { 0.0 };
        self.draw_back(item.as_ref(), sharp);
        // A new page rises into place.
        let up = self.arrive();
        let oy = up - page.y.fract(); self.g.oy = oy;
        if !page.title.is_empty() && !hero { let t = self.g.cut(&page.title, 52, true, 1500); self.g.print(&t, LEFT, 96 - y, 52, true, WHITE, 0); }
        if let View::Pictures(..) = page.view { let mut x = LEFT; for (n, k) in KINDS.iter().enumerate() { x += self.pill_button((3, self.level(), n), x, 182 - y, [Icon::Picture, Icon::Wide, Icon::Text][n], tr(k.1), page.on_buttons && page.button == n && !self.on_tabs, false, Hit::Button(n), if matches!(&page.view, View::Pictures(_, v) if *v == k.0) { 1.0 } else { 0.6 }) + 22; } }
        if !page.loaded || (page.rows.is_empty() && page.head.is_none()) {
            // Most pages are there before one could read this.
            if self.notice.is_empty() && !page.loaded && self.page_at.elapsed() < Duration::from_millis(400) { self.moving = true; return; }
            let t = if !self.notice.is_empty() { tf("{}  ·  OK drücken zum Wiederholen", &[&crate::lang::l(&self.notice)]) } else if page.loaded { if matches!(page.view, View::Pictures(..)) { tr("Keine Bilder gefunden").into() } else if page.view == View::Calendar { if self.services.0[1..3].iter().all(Option::is_none) { tr("Verbinde Sonarr oder Radarr: Einstellungen, Entdecken").into() } else { tr("In nächster Zeit ist nichts geplant").into() } } else if page.view == View::Gaps { tr("Alle deine Filmreihen sind vollständig").into() } else { tr("Hier ist noch nichts").into() } } else { tr("Lade …").into() };
            self.g.print(&t, W / 2, H / 2 - 20, 34, false, DIM, 1); return;
        }
        if hero && y < 900 { if let Some(i) = &item { self.draw_hero(page, i, y); } }


        let level = self.level();
        for r in 0..page.rows.len() {
            let [w, h, gap, cap] = size(page.rows[r].shape);
            let top = page.tops[r] - y;
            let y0 = top + heading(&page.rows[r]);
            if top > H || y0 + h + cap < -40 { continue; }
            let row_on = r == page.row && page.rail.is_none() && !page.on_buttons && !self.on_tabs && !self.mini_focus() && !self.rolls();
            let title = page.rows[r].title.clone();
            self.g.print(&title, LEFT, top + 4, 32, true, if row_on { WHITE } else { fade(WHITE, 0.75) }, 0);
            // The raised card last, so its shadow lies on its neighbours.
            let focus = page.cols[r];
            let n = page.rows[r].items.len();
            let shift = page.x[r] as i32; self.g.ox = -page.x[r].fract();
            let from = ((shift - LEFT - w) / (w + gap)).max(0) as usize;
            let to = (((shift + W) / (w + gap)) as usize + 1).min(n);
            for c in (from..to).filter(|c| *c != focus).chain((from..to).contains(&focus).then_some(focus)) {
                let d = box_at(LEFT + c as i32 * (w + gap) - shift, y0, w, h);
                if d.x > W || d.x + w < 0 { continue; }
                let l = self.lift((level, r, c), row_on && c == focus);
                self.hits.push((d, Hit::Card(r, c)));
                let row = &page.rows[r];
                let i = row.items[c].clone();
                self.draw_card(&i, row.shape, row.direct, page.detail(), d, l);
            }
            self.g.ox = 0.0;
            if self.pointer && !page.rows[r].grid && self.mouse.1 >= y0 && self.mouse.1 < y0 + h {
                let max = page.limit_x(r, i32::MAX);
                for (dir, x, icon) in [(-1, 0, Icon::Left), (1, W - 84, Icon::Right)] {
                    if (dir < 0 && page.to_x[r] < 1.0) || (dir > 0 && page.to_x[r] > max - 1.0) { continue; }
                    let d = box_at(x, y0, 84, h); let on = self.hover == Some(Hit::Edge(r, dir));
                    self.g.pane(box_at(x + 14, y0 + h / 2 - 32, 64, 64), 32, Color { r: 40, g: 40, b: 46, a: 220 }, 1.0); if on { self.g.round(box_at(x + 14, y0 + h / 2 - 32, 64, 64), 32, WHITE); }
                    self.g.icon(icon, x + 46, y0 + h / 2, 30, if on { BLACK } else { WHITE });
                    self.hits.push((d, Hit::Edge(r, dir)));
                }
            }
        }
        self.g.oy = 0.0;
        self.draw_strip(page);
        if !self.notice.is_empty() { let n = self.notice.clone(); self.toast(&n, 1.0); }
    }
    fn toast(&mut self, t: &str, a: f32) { self.toast_at(t, H - 120, a) }
    fn toast_at(&mut self, t: &str, y: i32, a: f32) {
        let t = &crate::lang::l(t);
        let w = self.g.label(t, 28, true, 0).map_or(0, |t| t.w) + 64;
        self.g.pane(box_at(W / 2 - w / 2, y, w, 64), 32, Color { r: 50, g: 50, b: 56, a: 235 }, a); self.g.print(t, W / 2, y + 14, 28, true, fade(WHITE, a), 1);
    }

    fn draw_hero(&mut self, page: &Page, i: &Item, y: i32) {
        let detail = page.detail();
        let mut at = if detail { 400 } else { 370 } - y;
        // On the start page the text changes with the card in focus: the new one slides in.
        if !detail {
            if self.hero.0 != i.id { self.hero = (i.id.clone(), Instant::now()); }
            let t = since(self.hero.1, 0.45); if t < 1.0 { self.moving = true; }
            self.g.dim = t; self.g.ox = 36.0 * (1.0 - t);
        }
        self.draw_name(i, at); at += 22;
        let sub = if detail { crate::lang::genres(&i.genres) } else { i.sub.clone() };
        let rated = detail && page.stars();
        if !sub.is_empty() { let t = self.g.cut(&sub, 32, true, if rated { 800 } else { 1200 }); let w = self.g.print(&t, LEFT, at, 32, true, WHITE, 0); if rated { self.draw_stars(&i.id, LEFT + w + 40, at); } at += 48; }
        // The score of the server moves over to the others once they are there.
        let shown = if rated && self.stars.get(&i.id).is_some_and(|l| l.as_ref().is_some_and(|l| !l.is_empty())) { let word = tf("Wertung {}", &[&""]); i.badges.split("   ·   ").filter(|p| !p.starts_with(word.trim())).collect::<Vec<_>>().join("   ·   ") } else { i.badges.clone() };
        let badges = self.g.cut(&shown, 26, false, 1500);
        let w = self.g.print(&badges, LEFT, at, 26, false, DIM, 0);
        if rated && sub.is_empty() { self.draw_stars(&i.id, LEFT + w + 40, at - 3); }
        let (text, come) = if hidden(i) { (tr("Handlung verborgen, bis du die Folge gesehen hast.").to_string(), 1.0) } else { self.told(i) };
        if detail || on(K::HeroText) { self.g.paragraph(&text, LEFT, at + 48, 27, 980, 3 * 36 + 6, fade(WHITE, 0.9 * come)); }
        (self.g.dim, self.g.ox) = (1.0, 0.0);
        if !detail { return; }
        const Y: i32 = 690;
        let mut x = LEFT;
        for (n, a) in page.buttons().into_iter().enumerate() {
            let on = page.on_buttons && page.button == n;
            let (icon, text, lit) = match a {
                Act::Play => { let p = page.playable(); let go = p.is_some_and(|p| p.resume_ms > 0);
                    let t = match p { Some(p) if p.kind == Kind::Episode => { let e = p.sub.split(" · ").next().unwrap_or(""); if go { tf("{} fortsetzen", &[&e]) } else { tf("{} abspielen", &[&e]) } }, _ => if go { tr("Fortsetzen") } else { tr("Abspielen") }.into() };
                    x += self.pill_button((3, self.level(), n), x, Y - y, Icon::Play, &t, on, false, Hit::Button(n), 1.0) + 20; continue; }
                Act::Restart => (Icon::Restart, tr("Von vorn"), false), Act::Trailer => (Icon::Film, tr("Trailer"), false),
                Act::Seen => (Icon::Check, if i.played { tr("Gesehen") } else { tr("Als gesehen markieren") }, i.played),
                Act::Rate => { let t = i.mine.map_or(tr("Bewerten").to_string(), |v| crate::ratings::named(crate::ratings::stars(Some(v)))); self.look.from[7] = box_at(x, Y - y, 68, 68); self.icon_button(n, Icon::Star, &t, x, Y - y, on, i.mine.is_some()); x += 68 + 20; continue; }
                _ => (Icon::Heart, if i.favorite { tr("Favorit") } else { tr("Zu Favoriten") }, i.favorite),
            };
            self.icon_button(n, icon, text, x, Y - y, on, lit); x += 68 + 20;
        }
        if page.corner() { let n = page.all_buttons().len() - 1; self.corner_button(n, 48 - y, page.on_buttons && page.button == n); }
        // Sound, subtitles and quality: one round button, the window unfolds from it.
        if page.options() {
            let n = page.buttons().len(); let d = box_at(x, Y - y, 68, 68); for w in 0..7 { self.look.from[w] = d; }
            self.icon_button(n, Icon::Tune, tr("Ton, Untertitel, Qualität"), x, Y - y, page.on_buttons && page.button == n, false);
        }
    }
    /// Changing pictures: a quiet button in the corner, its name comes out beside it.
    fn corner_button(&mut self, n: usize, y: i32, on: bool) {
        const S: i32 = 60; let on = on && !self.on_tabs && !self.mini_focus();
        let l = self.lift((3, self.level(), n), on); let d = box_at(W - LEFT - S, y, S, S);
        if l > 0.0 { let t = tr("Bilder ändern"); let x = d.x - 22 + ((1.0 - l) * 16.0) as i32; self.g.print(t, x, y + 14, 25, true, fade(WHITE, 0.9 * l), 2); self.g.shadow(grow(d, 1.0 + 0.1 * l), 0.5 * l); }
        self.g.zoom(d, 1.0 + 0.1 * l);
        let c = accent(); let m = |a: f32, b: u8| mix(a, b as f32, l.clamp(0.0, 1.0)) as u8;
        self.g.lit_pane(d, S / 2, Color { r: m(20.0, c.r), g: m(20.0, c.g), b: m(24.0, c.b), a: m(95.0, 255) }, l, 1.0);
        self.g.icon(Icon::Photo, d.x + S / 2, d.y + S / 2, 30, fade(ink_on(l), mix(0.85, 1.0, l)));
        self.g.zoom(d, 1.0); self.hits.push((d, Hit::Button(n)));
    }
    /// Round button; its name appears below while it has the focus.
    fn icon_button(&mut self, n: usize, icon: Icon, text: &str, x: i32, y: i32, on: bool, set: bool) {
        let level = self.level(); let l = self.lift((3, level, n), on);
        let d = box_at(x, y, 68, 68);
        self.g.zoom(d, 1.0 + 0.1 * l);
        if l > 0.0 { self.g.shadow(d, 0.5 * l); }
        self.g.lit_pane(d, 34, lit(l), l, 1.0);
        // On a coloured focus the mark takes the colour of the writing.
        let plain = get(K::Accent) == 0; let own = set && (plain || l < 0.5);
        let c = if own && icon == Icon::Heart { CHERRY } else if own && icon == Icon::Star { STAR } else if own { Color { r: mix(120.0, 20.0, l) as u8, g: mix(220.0, 140.0, l) as u8, b: mix(150.0, 70.0, l) as u8, a: 255 } } else { ink_on(l) };
        // The mark jumps when it is set.
        let key = (5, level, n); let t = self.lift(key, set); let hop = if set && t < 1.0 { (t * std::f32::consts::PI).sin() * 0.35 } else { 0.0 };
        self.g.icon(icon, x + 34, y + 34, (32.0 * (1.0 + hop)) as i32, c);
        self.g.zoom(d, 1.0);
        let tip = self.lift((6, level, n), on);
        if tip > 0.0 {
            let tw = self.g.label(text, 24, true, 0).map_or(0, |t| t.w);
            let cx = (x + 34).max(LEFT + tw / 2).min(W - LEFT - tw / 2);
            let oy = self.g.oy; self.g.oy = oy - 12.0 * (1.0 - tip); self.g.print(text, cx, y + 84, 24, true, fade(WHITE, 0.85 * tip), 1); self.g.oy = oy;
        }
        self.hits.push((d, Hit::Button(n)));
    }
    /// What others think, quietly behind the genres: the mark of every site in its colour, then the value.
    fn draw_stars(&mut self, id: &str, x: i32, y: i32) {
        let mut x = x as f32; let ox = self.g.ox; let mid = y + 21;
        for r in self.stars.get(id).cloned().flatten().unwrap_or_default() {
            // A late one makes room for itself instead of pushing the others aside.
            let l = self.lift((7, self.level(), r.by as usize), true).clamp(0.0, 1.0); let a = ramp(l, 0.3, 1.0);
            let c = |r: u8, g: u8, b: u8| Color { r, g, b, a: (204.0 * a) as u8 };
            let at = x as i32; self.g.ox = ox + x.fract();
            let mark = match r.by {
                By::Imdb => { self.badge("IMDb", at, mid, 54, 28, c(245, 197, 24), c(16, 16, 16)); 54 }
                By::Tmdb => { self.badge("TMDB", at, mid, 58, 28, c(30, 190, 200), c(8, 32, 54)); 58 }
                By::Tvmaze => { self.badge("tv", at, mid, 30, 30, c(60, 148, 139), c(255, 255, 255)); 30 }
                By::Metacritic => { self.g.round(box_at(at, mid - 15, 30, 30), 15, c(255, 204, 51)); self.badge("M", at + 3, mid, 24, 24, c(20, 20, 22), c(255, 255, 255)); 30 }
                By::Server => { self.g.icon(Icon::Jelly, at + 16, mid, 32, c(172, 132, 240)); 32 }
                // From 60 per cent on it is fresh there.
                By::Tomatoes if r.text.trim_end_matches(" %").parse::<i32>().is_ok_and(|n| n < 60) => { self.g.icon(Icon::Splat, at + 16, mid, 32, c(110, 180, 50)); 32 }
                By::Tomatoes => { self.g.icon(Icon::Tomato, at + 17, mid, 34, c(236, 60, 40)); self.g.icon(Icon::Leaf, at + 17, mid, 34, c(80, 170, 60)); 34 }
            };
            let w = self.g.print(&r.text, at + mark + 9, mid - 16, 25, true, fade(WHITE, 0.8 * a), 0);
            x += (mark + 9 + w + 30) as f32 * l;
        }
        self.g.ox = ox;
    }
    /// A small sign with a word in it.
    #[allow(clippy::too_many_arguments)]
    fn badge(&mut self, t: &str, x: i32, mid: i32, w: i32, h: i32, back: Color, ink: Color) {
        self.g.round(box_at(x, mid - h / 2, w, h), if w == h { h / 2 } else { 7 }, back);
        let high = self.g.label(t, 18, true, 0).map_or(0, |t| t.h); self.g.print(t, x + w / 2, mid - high / 2, 18, true, ink, 1);
    }
    /// Round button with icon and text; returns its width.
    #[allow(clippy::too_many_arguments)]
    pub fn pill_button(&mut self, key: (usize, usize, usize), x: i32, y: i32, icon: Icon, text: &str, on: bool, set: bool, hit: Hit, a: f32) -> i32 {
        let l = self.lift(key, on);
        let w = self.g.label(text, 28, true, 0).map_or(0, |t| t.w) + 96;
        let base = box_at(x, y, w, 68); let d = grow(base, 1.0 + 0.05 * l);
        if l > 0.0 { self.g.shadow(d, 0.5 * l * a); }
        self.g.lit_pane(d, d.h / 2, lit(l), l, a);
        let c = ink_on(l);
        self.g.icon(icon, x + 42, y + 34, 30, fade(if set && l <= 0.5 && icon == Icon::Heart { CHERRY } else if set && l <= 0.5 { Color { r: 120, g: 220, b: 150, a: 255 } } else { c }, a));
        self.g.print(text, x + 68, y + 17, 28, true, fade(c, a), 0);
        self.hits.push((base, hit)); w
    }

    fn draw_card(&mut self, i: &Item, shape: Shape, direct: bool, detail: bool, at: Rect, l: f32) {
        if shape == Shape::About { return self.draw_about(i, at, l); }
        let edge = get(K::Corners); let round = if shape == Shape::Face { at.h / 2 } else { edge };
        let big = 1.0 + get(K::Zoom) as f32 / if shape == Shape::Poster { 100.0 } else { 125.0 } * l;
        // The card grows as a whole and without steps.
        let d = at; self.g.zoom(at, big);
        if l > 0.0 {
            if on(K::Shadow) { self.g.shadow(d, 0.8 * l); }
            if on(K::Frame) { self.g.round(box_at(d.x - 4, d.y - 4, d.w + 8, d.h + 8), round + 4, fade(accent(), if liquid() { 0.5 } else { 0.92 } * l)); self.g.rim(box_at(d.x - 4, d.y - 4, d.w + 8, d.h + 8), round + 4, l); }
        }
        let pic = art(i, shape).and_then(|(id, path)| {
            let r = if shape == Shape::Face { at.h as f32 / 2.0 } else { edge as f32 };
            let t = self.picture(&id, || path, if i.kind == Kind::Picture && i.badges == "Logo" { How::Fit(at.w, at.h) } else if let (Kind::Scene, Shape::Wide, Some(t)) = (i.kind, shape, &i.trick) { How::Tile(t.tile(i.resume_ms).1) } else { How::Card(at.w, at.h, r) })?; Some((t, since(self.pics[&id].born, 0.22)))
        });
        let a = pic.map_or(0.0, |p| p.1); if a > 0.0 && a < 1.0 { self.moving = true; }
        if a < 1.0 {
            if shape == Shape::Tile || i.kind == Kind::Genre {
                const C: [(u8, u8, u8); 8] = [(148, 52, 72), (44, 92, 140), (52, 118, 92), (134, 84, 40), (96, 62, 146), (38, 112, 124), (150, 62, 40), (78, 88, 104)];
                let c = C[i.id.bytes().fold(7usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % C.len()];
                self.g.round(d, round, Color { r: c.0, g: c.1, b: c.2, a: 255 });
                let t = self.g.cut(&if i.kind == Kind::Genre { crate::lang::genre(&i.title) } else { i.title.clone() }, 34, true, d.w - 48); self.g.print(&t, d.x + 24, d.y + d.h - 62, 34, true, WHITE, 0); if !i.tag.is_empty() { self.g.print(&i.tag, d.x + 24, d.y + 22, 24, true, fade(WHITE, 0.8), 0); } self.g.zoom(at, 1.0);
                return;
            }
            self.g.round(d, round, Color { r: 38, g: 38, b: 43, a: 255 });
            if shape == Shape::Face && i.kind == Kind::Door { self.g.round(d, round, Color { r: 38, g: 114, b: 122, a: 255 }); self.g.icon(Icon::People, d.x + d.w / 2, d.y + d.h / 2, d.h / 2, WHITE); } else if shape == Shape::Face { let c: String = i.title.split(' ').filter_map(|w| w.chars().next()).take(2).collect(); self.g.print(&c, d.x + d.w / 2, d.y + d.h / 2 - 34, 56, true, DIM, 1); }
            else {
                // Small enough for the longest word: broken words are drawn over each other.
                let w = d.w - if i.kind == Kind::Wish || i.played { 72 } else { 36 }; let long = i.title.split([' ', '-']).max_by_key(|x| x.chars().count()).unwrap_or(""); let size = (16..=25).rev().find(|s| self.g.label(long, *s, false, 0).is_none_or(|t| t.w < w - 4)).unwrap_or(16);
                self.g.paragraph(&i.title, d.x + 18, d.y + 20, size, w, d.h - 40, fade(DIM, 1.0 - a)); }
        }
        if let Some((t, a)) = pic { self.g.tex(t, d, a); }
        if on(K::Progress) && i.resume_ms > 0 && i.runtime_ms > 0 && shape != Shape::Face && i.kind != Kind::Scene {
            let (x, w, y) = (d.x + 18, d.w - 36, d.y + d.h - 24);
            self.g.round(box_at(x, y, w, 8), 4, Color { r: 90, g: 90, b: 96, a: 190 });
            self.g.round(box_at(x, y, ((w as i64 * i.resume_ms.min(i.runtime_ms) / i.runtime_ms) as i32).max(8), 8), 4, accent());
        } else if i.kind == Kind::Wish { let (x, y) = (d.x + d.w - 30, d.y + 30); self.g.round(box_at(x - 18, y - 18, 36, 36), 18, shade(185)); self.g.icon(if i.asked > 0 { Icon::Check } else { Icon::Plus }, x, y, 20, WHITE); }
        else if on(K::Seen) && i.played && matches!(shape, Shape::Poster | Shape::Wide) {
            self.g.round(box_at(d.x + d.w - 48, d.y + 12, 36, 36), 18, shade(165)); self.g.icon(Icon::Check, d.x + d.w - 30, d.y + 30, 22, WHITE);
        }
        // When it is over, or where the scene lies.
        if !i.tag.is_empty() && shape != Shape::Face { let w = self.g.label(&i.tag, 21, true, 0).map_or(0, |t| t.w) + 26; let y = d.y + d.h - if i.resume_ms > 0 && i.kind != Kind::Scene { 76 } else { 50 }; self.g.round(box_at(d.x + 12, y, w, 38), 19, shade(200)); self.g.print(&i.tag, d.x + 12 + w / 2, y + 6, 21, true, WHITE, 1); }
        self.g.zoom(at, 1.0);
        let (mid, y, oy) = (at.x + at.w / 2, at.y + at.h + 12, self.g.oy);
        self.g.oy = oy + at.h as f32 * (big - 1.0) / 2.0;
        match shape {
            Shape::Poster | Shape::Wide if i.kind == Kind::Picture => if l > 0.02 { let t = self.g.cut(&i.title, 23, true, at.w + 34); self.g.print(&t, mid, y, 23, true, fade(WHITE, l), 1); if shape == Shape::Wide { self.g.print(&i.sub, mid, y + 32, 22, false, fade(DIM, l), 1); } },
            Shape::Poster if get(K::Labels) == 2 => {}
            Shape::Poster if get(K::Labels) == 1 && l <= 0.02 => { let t = self.g.cut(&i.title, 25, true, at.w); self.g.print(&t, mid, y, 25, true, fade(WHITE, 0.7), 1); }
            Shape::Poster if l > 0.02 || get(K::Labels) == 1 => { let a = if get(K::Labels) == 1 { mix(0.7, 1.0, l) } else { l }; let t = self.g.cut(&i.title, 25, true, at.w + 30); self.g.print(&t, mid, y, 25, true, fade(WHITE, a), 1); }
            Shape::Face => for (n, s) in [&i.title, &i.sub].into_iter().enumerate() { let t = self.g.cut(s, 24, n == 0, at.w + 50); self.g.print(&t, mid, y + n as i32 * 32, 24, n == 0, if n == 0 { WHITE } else { DIM }, 1); },
            Shape::Wide => {
                let (a, b) = if detail && i.kind != Kind::Soon { let (n, t) = i.sub.split_once(" · ").unwrap_or(("", &i.sub)); (t.to_string(), format!("{n}  ·  {}", minutes(i.runtime_ms))) }
                    else if matches!(i.kind, Kind::Episode | Kind::Soon | Kind::Scene) { (i.title.clone(), i.sub.clone()) }
                    else if direct && i.resume_ms > 0 { (i.title.clone(), tf("Noch {}", &[&minutes(i.runtime_ms - i.resume_ms)])) } else { (i.title.clone(), String::new()) };
                let (a, b) = (self.g.cut(&a, 26, true, at.w - 8), self.g.cut(&b, 24, false, at.w - 8));
                self.g.print(&a, at.x + 4, y, 26, true, if l > 0.4 { WHITE } else { fade(WHITE, 0.8) }, 0); self.g.print(&b, at.x + 4, y + 34, 24, false, DIM, 0);
            }
            _ => {}
        }
        self.g.oy = oy;
    }
    /// A card with facts: as many as fit, the rest after OK.
    fn draw_about(&mut self, i: &Item, at: Rect, l: f32) {
        self.g.zoom(at, 1.0 + 0.04 * l);
        if l > 0.0 { self.g.shadow(at, 0.7 * l); }
        let c = |a: f32, b: f32| mix(a, b, l.clamp(0.0, 1.0)) as u8;
        self.g.pane(at, 26, Color { r: c(52.0, 78.0), g: c(52.0, 78.0), b: c(58.0, 86.0), a: c(150.0, 240.0) }, 1.0); if liquid() { self.g.round(at, 26, fade(WHITE, 0.1 * l)); }
        let (x, w) = (at.x + 34, at.w - 68);
        self.g.print(&i.title, x, at.y + 26, 31, true, WHITE, 0);
        let (mut y, end) = (at.y + 84, at.y + at.h - 28);
        let mut more = false;
        if !i.overview.contains('\t') {
            if !i.sub.is_empty() { let t = self.g.cut(&i.sub, 25, true, w); self.g.print(&t, x, y, 25, true, fade(WHITE, 0.75), 0); y += 44; }
            more = self.g.block(&i.overview, 0, 0, 26, w, None) > end - 34 - y;
            self.g.paragraph(&i.overview, x, y, 26, w, end - y - if more { 34 } else { 0 }, fade(WHITE, 0.9));
        } else {
            let n = i.overview.lines().map(|f| f.matches('\x0b').count() + 1).sum::<usize>();
            let end = if n as i32 * 40 > end - y { more = true; end - 34 } else { end };
            for f in i.overview.lines() {
                let (k, v) = f.split_once('\t').unwrap_or(("", f));
                if y + 34 > end { break; }
                self.g.print(k, x, y + 1, 23, false, DIM, 0);
                for v in v.split('\x0b') { if y + 34 > end { break; } let t = self.g.cut(v, 25, false, w - 196); more |= t != v; self.g.print(&t, x + 196, y, 25, false, fade(WHITE, 0.95), 0); y += 40; }
            }
        }
        if more { self.g.print(tr("Mehr"), at.x + at.w - 34, at.y + at.h - 52, 23, true, fade(WHITE, mix(0.55, 1.0, l)), 2); }
        self.g.zoom(at, 1.0);
    }
    /// The same card in full, unfolding from its place.
    fn draw_sheet(&mut self) {
        let Some(i) = self.sheet.item.clone() else { return };
        let (dt, on) = (self.dt, self.sheet.on);
        let s = &mut self.sheet;
        let moving = if on { s.open.go(1.0, dt, 18.0, 0.85) } else { s.open.go(0.0, dt, 25.0, 1.0) } | s.y.go(s.to, dt, 16.0, 1.0);
        let (e, scroll, from) = (s.open.x, s.y.x, s.from);
        if moving { self.moving = true; }
        if !on && e < 0.01 { self.sheet.item = None; self.moving = true; return; }
        if on { self.hits.clear(); }
        const PAD: i32 = 60; const NAME: i32 = 270;
        let w = 1240; let facts = i.overview.contains('\t');
        // Measured first, then drawn: name, value, height.
        let lines: Vec<(String, String, i32)> = if facts { i.overview.lines().map(|f| { let (k, v) = f.split_once('\t').unwrap_or(("", f)); let v = v.replace('\x0b', "\n"); let h = self.g.block(&v, 0, 0, 29, w - 2 * PAD - NAME, None); (k.to_string(), v, h + 20) }).collect() }
            else { let h = self.g.block(&i.overview, 0, 0, 31, w - 2 * PAD, None); vec![(String::new(), i.overview.clone(), h)] };
        let line = if i.sub.is_empty() { 0 } else { 60 };
        let all = line + lines.iter().map(|l| l.2).sum::<i32>();
        let body = all.min(H - 160 - 170); let h = 124 + body + 46;
        self.sheet.max = (all - body) as f32;
        let full = box_at((W - w) / 2, (H - h) / 2, w, h);
        let d = blend(from, full, e); let a = ramp(e, 0.4, 0.95);
        self.g.rect(0, 0, W, H, fade(bg(), 0.72 * e));
        self.g.shadow(d, 0.8 * e); self.g.pane(d, 32, Color { r: 50, g: 50, b: 56, a: 250 }, ramp(e, 0.0, 0.2));
        self.g.clip(Some(d));
        self.g.print(&i.title, d.x + PAD, d.y + 44, 42, true, fade(WHITE, a), 0);
        let top = d.y + 124; let area = box_at(d.x, top, d.w, (d.y + d.h - 46 - top).clamp(1, body.max(1)));
        self.g.clip(Some(area)); self.g.oy = -scroll.fract();
        let mut y = top - scroll as i32;
        if line > 0 { self.g.print(&i.sub, d.x + PAD, y, 31, true, fade(WHITE, 0.75 * a), 0); y += line; }
        for (k, v, h) in &lines {
            if y + h > top && y < top + body {
                if facts { self.g.print(k, d.x + PAD, y, 29, false, fade(DIM, a), 0); }
                self.g.block(v, d.x + PAD + if facts { NAME } else { 0 }, y, if facts { 29 } else { 31 }, w - 2 * PAD - if facts { NAME } else { 0 }, Some(fade(WHITE, a)));
            }
            y += h;
        }
        self.g.clip(None); self.g.oy = 0.0;
        // Where in a long text the view is.
        if all > body { let len = body * body / all; self.g.round(box_at(d.x + d.w - 24, top + (scroll * (body - len) as f32 / (all - body) as f32) as i32, 6, len), 3, fade(WHITE, 0.4 * a)); }
    }

    /// Snow, petals or fireflies: every flake follows from the time alone.
    fn draw_season(&mut self) {
        self.moving = true;
        let t = (self.tick as f64 / 60.0) as f32; let kind = get(K::Season);
        for n in 0..44u32 {
            let rnd = |k: u32| { let mut v = (n * 31 + k + 1).wrapping_mul(2_654_435_761); for m in [0x45d9_f3b1u32, 0x119d_e1f3] { v = (v ^ (v >> 15)).wrapping_mul(m); } ((v ^ (v >> 16)) % 10_000) as f32 / 10_000.0 };
            let depth = 0.35 + 0.65 * rnd(1);
            let (x, y, w, h, c) = match kind {
                3 => { let (a, b) = (t * (0.12 + 0.2 * rnd(2)) + 6.28 * rnd(3), t * (0.1 + 0.17 * rnd(4)) + 6.28 * rnd(5));
                    let glow = ((t * (0.6 + rnd(6)) + 6.28 * rnd(7)).sin() * 0.5 + 0.5).powi(2); let s = 5.0 + 5.0 * depth;
                    (W as f32 * rnd(8) + 130.0 * a.sin(), H as f32 * rnd(9) + 90.0 * b.sin(), s, s, Color { r: 255, g: 226, b: 120, a: (210.0 * glow) as u8 }) }
                k => {
                    let fall = (if k == 1 { 55.0 } else { 38.0 }) * depth * 1.6; let s = if k == 1 { 4.0 + 7.0 * depth } else { 9.0 + 8.0 * depth };
                    let y = (H as f32 * rnd(2) + t * fall).rem_euclid(H as f32 + 40.0) - 20.0; let sway = (t * (0.5 + 0.6 * rnd(3)) + 6.28 * rnd(4)).sin();
                    let turn = if k == 1 { 1.0 } else { 0.45 + 0.55 * (t * (0.8 + rnd(6)) + 6.28 * rnd(7)).sin().abs() };
                    (W as f32 * rnd(5) + 38.0 * sway, y, s, s * turn, if k == 1 { Color { r: 255, g: 255, b: 255, a: (190.0 * depth) as u8 } } else { Color { r: 255, g: 176, b: 200, a: (200.0 * depth) as u8 } })
                }
            };
            (self.g.ox, self.g.oy) = (x.fract(), y.fract()); let d = box_at(x as i32, y as i32, w as i32, (h as i32).max(3)); self.g.round(d, d.w.min(d.h) / 2, c);
        }
        (self.g.ox, self.g.oy) = (0.0, 0.0);
    }
    fn draw_setup(&mut self) {
        const TOP: i32 = 140; const X: i32 = LEFT + 440; const WIDTH: i32 = W - LEFT - X;
        self.draw_back(None, 0.0);
        let p = &self.panel; let (part, right, focus, pick, sure) = (p.part, p.right, p.line, p.pick, p.sure);
        let here = !self.on_tabs && !self.mini_focus(); let dt = self.dt;
        let up = self.arrive();
        // Parts on the left.
        let v = &mut self.view; if v.part.x == 0.0 && part == 0 && v.seen == 0 { v.part = Spring::at(0.0); }
        let mut moving = v.part.go(part as f32, dt, 24.0, 0.85);
        let y = v.part.x * 82.0; self.g.oy = up + y.fract();
        let l = self.lift((8, 0, 0), here && !right);
        let bar = box_at(LEFT, TOP + y as i32, 380, 70); if l > 0.0 { self.g.shadow(bar, 0.4 * l); }
        let c = accent(); let m = |v: u8| mix(255.0, v as f32, l) as u8; self.g.round(bar, 22, Color { r: m(c.r), g: m(c.g), b: m(c.b), a: mix(34.0, 255.0, l) as u8 }); self.g.rim(bar, 22, 1.0);
        self.g.oy = up; let at = self.view.part.x;
        for (n, t) in settings::PARTS.iter().enumerate() {
            let near = ramp(1.0 - (n as f32 - at).abs(), 0.3, 0.7); let d = box_at(LEFT, TOP + n as i32 * 82, 380, 70);
            self.g.print(tr(t), d.x + 28, d.y + 17, 30, true, fade(blend_ink(near * l), mix(0.72, 1.0, near)), 0); self.hits.push((d, Hit::Part(n)));
        }
        // Lines on the right.
        let lines = settings::lines(part, &self.facts()); let tops = settings::tops(&lines);
        let total = tops.last().map_or(0, |t| t + settings::PITCH);
        let words = part == 7; let view = H - TOP - 40 - if words { 170 } else { 0 };
        let focus = if right { focus.min(lines.len() - 1) } else { Panel::first(&lines) };
        // The first line shows its heading as well.
        let (top, end) = (if focus == Panel::first(&lines) { 0 } else { tops[focus] }, tops[focus] + settings::PITCH);
        // Under the pointer the list stays put as long as the line is on screen.
        let goal = if self.pointer && self.view.seen == part + 1 { let g = self.view.goal as i32; if top < g { top } else if end > g + view { end - view } else { g } }
            else if top == 0 { 0 } else { top + settings::PITCH / 2 - view / 2 }.clamp(0, (total - view).max(0)) as f32;
        self.view.goal = goal;
        let v = &mut self.view;
        // Another part: only its lines come in, quickly and in place; everything else stands still.
        if v.seen != part + 1 { if v.seen > 0 { v.turned = Some(Instant::now()); } v.seen = part + 1; v.scroll = Spring::at(goal); v.line = Spring::at(tops[focus] as f32); }
        moving |= v.scroll.go(goal, dt, 17.0, 1.0) | v.line.go(tops[focus] as f32, dt, 26.0, 0.86);
        let (scroll, line) = (v.scroll.x, v.line.x);
        let come = self.view.turned.map_or(1.0, |t| since(t, 0.2)); if come < 1.0 { moving = true; }
        let fresh = since(self.page_at, 0.4) * mix(0.35, 1.0, come);
        let area = box_at(X - 30, TOP - 14, WIDTH + 60, view + 28);
        self.g.clip(Some(area)); self.g.dim = fresh; self.g.oy = up + (line - scroll).fract();
        let l = self.lift((8, 0, 1), here && right);
        if l > 0.0 { self.g.round(box_at(X, TOP + (line - scroll) as i32, WIDTH, settings::PITCH - 8), 22, fade(accent(), l)); self.g.rim(box_at(X, TOP + (line - scroll) as i32, WIDTH, settings::PITCH - 8), 22, l); }
        self.g.oy = up - scroll.fract();
        for (n, x) in lines.iter().enumerate() {
            let y = TOP + tops[n] - scroll as i32;
            if y > TOP + view + 20 || y < TOP - 110 { continue; }
            let near = ramp(1.0 - (tops[n] as f32 - line).abs() / settings::PITCH as f32, 0.35, 0.65) * l;
            let c = blend_ink(near); let soft = fade(c, mix(0.6, 0.75, near));
            let d = box_at(X, y, WIDTH, settings::PITCH - 8);
            let (title, hint) = match x {
                Line::Head(t) => { self.g.print(t, X + 4, y + 24, 25, true, fade(WHITE, 0.55), 0); continue; }
                Line::Info(a, b) => { let b = self.g.cut(b, 28, false, 820); self.g.print(a, X + 28, y + 22, 29, true, WHITE, 0); self.g.print(&b, X + WIDTH - 28, y + 23, 28, false, DIM, 2); continue; }
                Line::Link(_, t, h) => (*t, h.as_str()),
                Line::Do(j) => if sure == Some(*j) { (tr("Wirklich? Nochmal OK drücken"), tr("Mit Zurück oder den Pfeilen abbrechen")) } else { j.text() },
                Line::Set(k) => (settings::title(*k), tr(settings::def(*k).hint)),
            };
            self.g.round(d, 22, glass((14.0 * (1.0 - near)) as u8));
            if hint.is_empty() { self.g.print(title, X + 28, y + 21, 30, true, c, 0); } else { self.g.print(title, X + 28, y + 8, 29, true, c, 0); self.g.print(hint, X + 28, y + 44, 22, false, soft, 0); }
            if let Line::Link(..) = x { self.g.icon(Icon::Right, X + WIDTH - 36, y + 40, 20, soft); }
            if let Line::Set(k) = x {
                let end = X + WIDTH - 28;
                if settings::def(*k).options.len() == 2 && settings::def(*k).options[0].1 == "An" {
                    // A switch whose knob glides.
                    let s = self.lift((9, *k as usize, 0), on(*k)); let t = box_at(end - 74, y + 19, 74, 42);
                    let off = mix(90.0, 170.0, near); let m = |v: f32| mix(off, v, s.clamp(0.0, 1.0)) as u8;
                    self.g.round(t, 21, Color { r: m(48.0), g: m(200.0), b: m(88.0), a: 255 }); self.g.round(box_at(t.x + 4 + (32.0 * s) as i32, t.y + 4, 34, 34), 17, WHITE);
                } else {
                    let name = self.g.cut(settings::name(*k), 28, false, 520); let mut x = end - 30;
                    self.g.icon(Icon::Right, end - 8, y + 40, 20, soft);
                    let w = self.g.print(&name, x, y + 22, 28, false, fade(c, 0.85), 2); x -= w + 26;
                    if let Some(c) = swatch(*k, settings::index(*k)) { self.g.round(box_at(x - 26, y + 24, 32, 32), 16, WHITE); self.g.round(box_at(x - 24, y + 26, 28, 28), 14, c); }
                }
            }
            if n == focus && pick.is_none() && self.view.list.is_none() { self.view.from = box_at(X + WIDTH - 420, y, 420, settings::PITCH - 8); }
            if y >= TOP - 40 && y < TOP + view { self.hits.push((d, Hit::Line(n))); }
        }
        self.g.clip(None); self.g.dim = 1.0; self.g.oy = 0.0;
        if words {
            let d = box_at(X, H - 196, WIDTH, 156); self.g.round(d, 26, Color { r: 74, g: 84, b: 98, a: 255 });
            self.g.dim = get(K::SubAlpha) as f32 / 100.0; self.draw_words(&[tr("So sehen deine Untertitel aus.").to_string()], X + WIDTH / 2, H - 118 + get(K::SubSize) * 13 / 20); self.g.dim = 1.0;
        }
        if moving { self.moving = true; }
        if !self.notice.is_empty() { let n = self.notice.clone(); self.toast(&n, 1.0); }
    }
    /// The choices of a setting, unfolding from its value.
    fn draw_choices(&mut self, lines: &[Line], focus: usize, pick: Option<usize>) {
        if let (Some(at), Some(Line::Set(k))) = (pick, lines.get(focus)) { if self.view.list.is_none_or(|l| l.0 != *k) { self.view.row = Spring::at(at as f32); } self.view.list = Some((*k, at)); }
        let Some((k, at)) = self.view.list else { return };
        let (dt, open) = (self.dt, pick.is_some()); let v = &mut self.view;
        let moving = if open { v.open.go(1.0, dt, 21.0, 0.8) } else { v.open.go(0.0, dt, 28.0, 1.0) } | v.row.go(at as f32, dt, 30.0, 0.86);
        let (e, row, from) = (v.open.x, v.row.x, v.from);
        if moving { self.moving = true; }
        if !open && e < 0.01 { self.view.list = None; self.view.open = Spring::default(); self.moving = true; return; }
        let o = settings::def(k).options; let (w, h) = (640, 44 + o.len() as i32 * 64);
        let full = box_at(W - LEFT - w, (from.y + from.h / 2 - h / 2).clamp(30, (H - 30 - h).max(30)), w, h);
        let d = blend(from, full, e); let a = ramp(e, 0.35, 0.85);
        self.g.rect(0, 0, W, H, fade(bg(), 0.55 * e)); self.g.shadow(d, 0.8 * e); self.g.pane(d, 30, Color { r: 48, g: 48, b: 54, a: 250 }, ramp(e, 0.0, 0.18));
        self.g.clip(Some(d));
        let y0 = full.y + 22 + ((1.0 - e) * 40.0) as i32; let bar = row * 64.0; self.g.oy = bar.fract();
        self.g.round(box_at(full.x + 18, y0 + bar as i32, w - 36, 60), 20, fade(accent(), a)); self.g.rim(box_at(full.x + 18, y0 + bar as i32, w - 36, 60), 20, a); self.g.oy = 0.0;
        if open { self.hits.clear(); }
        for n in 0..o.len() {
            let t = settings::choice(k, n); let y = y0 + n as i32 * 64; let near = ramp(1.0 - (n as f32 - row).abs(), 0.35, 0.65);
            let c = fade(blend_ink(near), ramp(e, 0.35 + 0.02 * n as f32, 0.8 + 0.015 * n as f32));
            if n == settings::index(k) { self.g.icon(Icon::Check, full.x + 52, y + 30, 26, c); }
            self.g.print(t, full.x + 86, y + 13, 29, true, c, 0);
            if let Some(s) = swatch(k, n) { self.g.round(box_at(full.x + w - 72, y + 13, 34, 34), 17, fade(WHITE, a)); self.g.round(box_at(full.x + w - 70, y + 15, 30, 30), 15, fade(s, a)); }
            if open { self.hits.push((box_at(full.x + 18, full.y + 22 + n as i32 * 64, w - 36, 64), Hit::Opt(n))); }
        }
        self.g.clip(None);
    }

    fn draw_search(&mut self) {
        let s = std::mem::take(&mut self.search);
        let here = !self.on_tabs && !self.mini_focus();
        let item = s.hit.and_then(|h| s.hits.get(h)).cloned();
        self.draw_back(item.as_ref(), 0.0); self.arrive();
        let level = self.level();
        for (n, i) in s.hits.iter().enumerate().filter(|x| Some(x.0) != s.hit).chain(s.hit.and_then(|h| s.hits.get(h).map(|i| (h, i)))) {
            let d = box_at(684 + (n % HIT_COLS) as i32 * 236, 260 + (n / HIT_COLS) as i32 * HIT_PITCH - s.scroll as i32, 200, 300); self.g.oy = -s.scroll.fract();
            if d.y > H || d.y < -260 { continue; }
            let l = self.lift((level, 1, n), here && s.hit == Some(n));
            if d.y > 150 { self.hits.push((d, Hit::Found(n))); }
            self.draw_card(i, Shape::Poster, false, false, d, l);
            if i.kind == Kind::Person && l < 0.5 { let t = self.g.cut(&i.title, 23, true, 220); self.g.print(&t, d.x + 100, d.y + 312, 23, true, fade(DIM, 1.0 - 2.0 * l), 1); }
        }
        self.g.oy = 0.0;
        let x = LEFT + 6 * 84 - 8;
        self.g.round(box_at(LEFT, 146, x - LEFT, 76), 22, glass(28)); self.g.rim(box_at(LEFT, 146, x - LEFT, 76), 22, 1.0);
        self.g.icon(Icon::Search, LEFT + 40, 184, 32, DIM);
        let shown = if s.text.is_empty() { if s.wish.is_some() { tr("Was fehlt dir?") } else { tr("Titel, Person, Zitat") }.to_string() } else { s.text.chars().rev().take(19).collect::<Vec<_>>().into_iter().rev().collect() };
        let w = self.g.print(&shown, LEFT + 74, 163, 32, true, if s.text.is_empty() { DIM } else { WHITE }, 0);
        if !s.text.is_empty() {
            self.g.rect(LEFT + 78 + w, 166, 3, 36, WHITE);
            let l = self.lift((level, 0, CLEAR), here && s.hit.is_none() && s.key == CLEAR); let base = box_at(x - 64, 158, 52, 52); let d = grow(base, 1.0 + 0.1 * l);
            self.g.round(d, 26, if l > 0.0 { lit(l) } else { glass(46) }); self.g.icon(Icon::Close, base.x + 26, base.y + 26, 22, ink_on(l)); self.hits.push((base, Hit::Key(CLEAR)));
        }
        // Lit keys lead to a title of the library; if there is nothing to tell apart, all look the same.
        let some = s.useful.iter().any(|u| *u) && s.useful.contains(&false);
        let small = if crate::lang::now() == 0 { 24 } else { 19 };
        for (n, c) in keys().chars().enumerate() {
            let on = here && s.hit.is_none() && n == s.key;
            let base = box_at(LEFT + (n % KEY_COLS) as i32 * 84, 246 + (n / KEY_COLS) as i32 * 84, 76, 76);
            let l = self.lift((level, 0, n), on); let d = grow(base, 1.0 + 0.1 * l);
            if l > 0.0 { self.g.shadow(d, 0.5 * l); }
            let plain = !s.useful.get(n).copied().unwrap_or(true) || c == '<' && s.text.is_empty();
            let f = accent(); let m = |v: u8| mix(255.0, v as f32, l) as u8; self.g.round(d, 18, Color { r: m(f.r), g: m(f.g), b: m(f.b), a: ((if plain { 22.0 } else if some { 64.0 } else { 40.0 }) * (1.0 - l) + 255.0 * l) as u8 }); self.g.rim(d, 18, if plain { 0.5 } else { 0.9 });
            let (t, size) = match c { ' ' => (tr("Leer").to_string(), small), '<' => (tr("Entf").to_string(), small), 'ß' => ("ß".into(), 34), c => (c.to_uppercase().collect(), 34) };
            self.g.print(&t, base.x + 38, base.y + 38 - size * 3 / 5, size, true, if l > 0.5 { ink() } else if plain { fade(WHITE, 0.55) } else { WHITE }, 1);
            self.hits.push((base, Hit::Key(n)));
        }
        if some && !s.text.is_empty() { self.g.print(tr("Hell: führt zu einem Titel. Alle Tasten gehen."), LEFT, 836, 24, false, fade(WHITE, 0.6), 0); }
        if self.phone.is_some() { self.draw_qr(LEFT, 880, 170); self.g.print(tr("Am Handy tippen"), LEFT + 206, 920, 28, true, WHITE, 0); self.g.print(tr("Code mit der Kamera scannen"), LEFT + 206, 960, 24, false, DIM, 0); }
        if s.wish.is_some() { self.draw_wishing(&s, item.is_none()); self.search = s; return; }
        if s.text.is_empty() && item.is_none() && !s.hits.is_empty() { self.g.print(tr("Zuletzt gesucht und neu"), 684, 172, 30, true, fade(WHITE, 0.8), 0); }
        let note = if !self.notice.is_empty() { crate::lang::l(&self.notice) } else if s.searched && s.hits.is_empty() { tr("Keine Treffer").into() } else { String::new() };
        // Never across the covers.
        if s.hits.is_empty() { self.g.print(&note, 1254, 500, 34, false, DIM, 1); } else if !note.is_empty() { self.toast_at(&note, H - 120, 1.0); }
        if let Some(i) = item { let t = match i.kind { Kind::Series => tr("Serie").to_string(), Kind::Episode => i.sub.clone(), Kind::Collection => tr("Sammlung").into(), Kind::Person => tr("Person").into(), Kind::Scene => format!("{}  ·  {}", i.sub, i.tag), _ => i.badges.clone() }; let t = self.g.cut(&t, 26, false, 1140); self.g.print(&t, 684, 176, 26, false, if s.scroll > 1.0 { fade(DIM, 0.0) } else { DIM }, 0); }
        self.search = s;
    }

    /// What stands beside the keys when only missing titles are wanted.
    fn draw_wishing(&mut self, s: &Search, free: bool) {
        if s.scroll <= 1.0 {
            if let Some(i) = s.hit.and_then(|h| s.hits.get(h)) { let t = [i.badges.as_str(), i.sub.as_str(), if s.text.trim().is_empty() && i.asked == 0 { "" } else { crate::discover::state_name(i.asked) }].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("  ·  "); self.g.print(&t, 684, 176, 26, false, DIM, 0); }
            if free { self.g.print(tr("Titel anfragen"), 684, 160, 34, true, WHITE, 0); }
            if free && s.text.trim().is_empty() && !s.hits.is_empty() { self.g.print(tr("Das fehlt in deinen Filmreihen. Tippe, um etwas anderes zu suchen."), 684, 210, 24, false, fade(WHITE, 0.7), 0); }
            if free && !s.have.is_empty() { let t = tf("Schon in deiner Bibliothek: {}", &[&s.have.join(", ")]); let t = self.g.cut(&t, 24, false, 1140); self.g.print(&t, 684, 210, 24, false, fade(WHITE, 0.7), 0); }
        }
        if !s.hits.is_empty() { if !self.notice.is_empty() { let t = crate::lang::l(&self.notice); self.toast_at(&t, H - 120, 1.0); } return; }
        let (head, text) = if !self.notice.is_empty() { (crate::lang::l(&self.notice), "") } else if s.text.trim().is_empty() { (tr("Welcher Film oder welche Serie fehlt dir?").into(), tr("Hier erscheint nur, was du noch nicht hast. OK auf einem Titel fragt ihn bei Seerr an.")) }
            else if !s.searched { (tr("Wird gesucht …").into(), "") } else if s.have.is_empty() { (tr("Keine Treffer").into(), "") } else { (tr("Das hast du schon").into(), "") };
        self.g.print(&head, 1254, 470, 36, true, WHITE, 1); self.g.print(text, 1254, 526, 26, false, DIM, 1);
    }

    /// Menu after a long press on a card.
    fn draw_context(&mut self) {
        let Some((i, acts, at)) = self.context.clone() else { return };
        let t = since(self.context_at, 0.18); if t < 1.0 { self.moving = true; }
        self.hits.clear();
        self.g.rect(0, 0, W, H, shade((150.0 * t) as u8));
        let (w, h) = (620, 110 + acts.len() as i32 * 78);
        let (x, y) = ((W - w) / 2, (H - h) / 2);
        self.g.shadow(box_at(x, y, w, h), 0.8 * t);
        self.g.pane(box_at(x, y, w, h), 34, Color { r: 44, g: 44, b: 50, a: 250 }, t);
        let title = if i.kind == Kind::Episode { i.sub.clone() } else { i.title.clone() };
        let title = self.g.cut(&title, 30, true, w - 80); self.g.print(&title, x + 40, y + 28, 30, true, fade(WHITE, t), 0);
        let season = tf("Staffel {} anfragen", &[&i.set]);
        for (n, a) in acts.iter().enumerate() {
            let d = box_at(x + 20, y + 88 + n as i32 * 78, w - 40, 70); let on = n == at;
            if on { self.g.round(d, 22, fade(accent(), t)); self.g.rim(d, 22, t); }
            let (icon, text) = match a { Act::Play => (Icon::Play, if i.resume_ms > 0 { tr("Fortsetzen") } else { tr("Abspielen") }), Act::Restart => (Icon::Restart, tr("Von vorn abspielen")), Act::Details => (Icon::Text, if i.kind == Kind::Episode { tr("Zur Serie") } else { tr("Details") }),
                Act::Seen => (Icon::Check, if i.played { tr("Als ungesehen markieren") } else { tr("Als gesehen markieren") }), Act::Pictures => (Icon::Photo, tr("Bilder ändern")), Act::Wish => (Icon::Plus, if crate::fresh::known(&i) { season.as_str() } else { tr("Bei Seerr anfragen") }), Act::Trailer => (Icon::Film, tr("Trailer ansehen")), Act::Info => (Icon::Info, tr("Worum geht es?")), Act::Rate | Act::Options => (Icon::Tune, tr("Einstellungen")), Act::Drop => (Icon::Check, tr("Szene entfernen")), Act::Use => (Icon::Check, tr("Dieses Bild verwenden")), Act::Favorite => (Icon::Heart, if i.favorite { tr("Aus Favoriten entfernen") } else { tr("Zu Favoriten") }) };
            let c = if on { ink() } else { WHITE };
            self.g.icon(icon, d.x + 42, d.y + 35, 30, fade(c, t)); self.g.print(text, d.x + 82, d.y + 17, 29, true, fade(c, t), 0);
            self.hits.push((d, Hit::Act(n)));
        }
    }

    // ---- player overlay
    /// Subtitle lines above `bottom`, the way the settings want them.
    pub fn draw_words(&mut self, l: &[String], x: i32, bottom: i32) {
        let (size, bold, edge, boxed) = (get(K::SubSize), on(K::SubBold), get(K::SubEdge), get(K::SubBox));
        let pitch = size * 13 / 10; let mut y = bottom - l.len() as i32 * pitch;
        for s in l {
            if boxed > 0 { let w = self.g.label(s, size, bold, 0).map_or(0, |t| t.w); self.g.round(box_at(x - w / 2 - 18, y - 2, w + 36, pitch), 10, shade(boxed as u8)); }
            if edge > 0 { let e = edge; let c = (e * 7 + 5) / 10; for (dx, dy) in [(-e, 0), (e, 0), (0, -e), (0, e), (-c, -c), (c, -c), (-c, c), (c, c), (0, e + 2)] { self.g.print(s, x + dx, y + dy, size, bold, BLACK, 1); } }
            self.g.print(s, x, y, size, bold, settings::sub_color_of(get(K::SubColor) as usize), 1); y += pitch;
        }
    }
    /// The menu unfolds from its button, its parts glide instead of jumping, and it folds back up.
    fn draw_menu(&mut self) {
        const PITCH: f32 = 72.0;
        // On the page of a film the menu hangs on its button like it does in the film.
        let film = self.full(); let page = !film && self.over.last().is_some_and(|p| p.options()); let most: usize = if film || page { 6 } else { 9 };
        if self.look.film != film { self.look.film = film; self.look.shown = None; self.look.open = Spring::default(); }
        let was = self.look.shown.as_ref().map(|s| s.0.what);
        let now = self.menu.and_then(|m| Some((m, self.choices(m.what)?)));
        let open = now.is_some();
        match now {
            Some((m, (on, names))) => self.look.shown = Some((m, on, names)),
            // Folding up: the check mark still moves to what was picked.
            None => { let w = was; if let Some((on, l)) = w.and_then(|w| self.choices(w)) { if let Some(s) = &mut self.look.shown { if on < l.len() && l.len() == s.2.len() { s.1 = on; } } } }
        }
        let Some((m, on, names)) = self.look.shown.clone() else { return };
        let dt = self.dt;
        let all: Vec<(What, &str)> = if m.what == What::Rate { vec![(What::Rate, tr("Deine Bewertung"))] } else { let l = self.lists(); WHATS.into_iter().filter(|w| l.contains(&w.0)).map(|w| (w.0, tr(w.1))).collect() };
        let tab = |w| all.iter().position(|x| x.0 == tab_of(w)).unwrap_or(0);
        let button = |w| if w == What::Rate { 7 } else { WHATS.iter().position(|x| x.0 == tab_of(w)).unwrap_or(0) };
        let rate = m.what == What::Rate; let shown = names.len().min(most);
        let first = m.at.saturating_sub(most / 2).min(names.len() - shown) as f32;
        let tall_of = |n: usize| 112.0 + n as f32 * PITCH; let h = if rate { 292.0 } else { tall_of(shown) };
        // The headings stay where they are, however long the lists are: the pointer may be on one of them.
        // Above a button they are at the bottom, and the lists grow upwards from there.
        let longest = if rate { h } else { all.iter().filter_map(|x| self.choices(x.0)).map(|c| tall_of(c.1.len().min(most))).fold(0.0, f32::max) } as i32;
        let from = self.look.from[button(m.what)];
        let foot = if rate { None } else if film { Some(H - 270) } else if page { Some(from.y - 24).filter(|f| f - longest >= 30 && *f < H) } else { None }; let feet = foot.is_some(); self.look.feet = feet;
        let mut tabs = vec![]; let mut tx = 40;
        for (what, title) in all.iter().copied() { let tw = self.g.label(title, 32, true, 0).map_or(0, |t| t.w); tabs.push((what, title, tx, tw)); tx += tw + 44; }
        let w = if rate { 640 } else { tx.max(760) };
        let (goal_x, goal_w) = (tabs[tab(m.what)].2 as f32, tabs[tab(m.what)].3 as f32);
        let l = &mut self.look;
        if open && was.is_none() { l.row = Spring::at(m.at as f32); l.scroll = Spring::at(first); l.tall = Spring::at(h); l.tab = Spring::at(goal_x); l.tab_w = Spring::at(goal_w); l.slide = Spring::at(0.0); }
        // Another list comes in from its side.
        if let Some(x) = was.filter(|x| *x != m.what) { l.slide = Spring::at(if tab(m.what) > tab(x) { 90.0 } else { -90.0 }); l.row = Spring::at(m.at as f32); l.scroll = Spring::at(first); }
        let mut moving = if open { l.open.go(1.0, dt, 21.0, 0.8) } else { l.open.go(0.0, dt, 27.0, 1.0) };
        moving |= l.row.go(m.at as f32, dt, 30.0, 0.86) | l.scroll.go(first, dt, 24.0, 1.0) | l.tall.go(h, dt, 23.0, 0.88) | l.tab.go(goal_x, dt, 25.0, 0.86) | l.tab_w.go(goal_w, dt, 25.0, 1.0) | l.slide.go(0.0, dt, 24.0, 1.0);
        let (e, row, scroll, tall, tab_x, tab_w, slide, from) = (l.open.x, l.row.x, l.scroll.x, l.tall.x as i32, l.tab.x as i32, l.tab_w.x as i32, l.slide.x, from);
        if moving { self.moving = true; }
        if !open && e < 0.01 { self.look.shown = None; self.look.open = Spring::default(); self.moving = true; return; }
        if !feet { self.g.rect(0, 0, W, H, fade(bg(), 0.6 * e)); }
        let full = box_at(if film { W - w - LEFT } else if feet { (from.x + from.w / 2 - w / 2).clamp(LEFT, W - LEFT - w) } else { (W - w) / 2 }, menu_top(foot, longest, tall), w, tall);
        let d = blend(from, full, e);
        let solid = ramp(e, 0.0, 0.18);
        self.g.shadow(d, 0.7 * ramp(e, 0.1, 0.8));
        self.g.pane(d, mix(from.h as f32 / 2.0, 34.0, ramp(e, 0.0, 0.9)) as i32, Color { r: 44, g: 44, b: 50, a: 246 }, solid);
        // The contents rise a little while the panel grows around them.
        self.g.clip(Some(d));
        let y = full.y + ((1.0 - e) * 46.0) as i32; let x = full.x;
        let a = ramp(e, 0.35, 0.85);
        if rate { self.draw_rate(&m, on, &names, full, y, a, open); return; }
        // From the panel's top to the headings and to the first row; both hold still while the panel grows.
        let (head, list) = menu_parts(feet, tall, shown as i32); let hy = y + head;
        self.g.round(box_at(x + tab_x - 20, hy, tab_w + 40, 56), 28, fade(glass(38), a)); self.g.rim(box_at(x + tab_x - 20, hy, tab_w + 40, 56), 28, a);
        for (what, title, tx, _) in &tabs {
            let c = if *what == tab_of(m.what) { 1.0 } else if self.hover == Some(Hit::Ctl(Ctl::Pick(*what))) { 0.85 } else { 0.45 };
            self.g.print(title, x + tx, hy + 8, 32, true, fade(WHITE, c * a), 0);
        }
        let place = |n: f32| y + list + (menu_slot(feet, shown, n - scroll) * PITCH) as i32;
        // Lists slide sideways and fade in as they arrive.
        let (dx, come) = (slide as i32, 1.0 - (slide.abs() / 90.0).min(1.0));
        self.g.round(box_at(x + 18, place(row), w - 36, 66), 20, fade(accent(), a * ramp(come, 0.0, 0.7)));
        for (n, name) in names.iter().enumerate() {
            let at = n as f32 - scroll;
            // Rows beyond the edge fade; the others follow each other closely.
            let edge = (1.0 + at).min(shown as f32 - at).clamp(0.0, 1.0);
            let b = edge * ramp(e, 0.35 + 0.03 * at.max(0.0), 0.8 + 0.02 * at.max(0.0)) * come;
            if b <= 0.0 { continue; }
            // Turns dark as the white bar passes.
            let near = ramp(1.0 - (n as f32 - row).abs(), 0.35, 0.65);
            let c = fade(blend_ink(near), b);
            let top = place(n as f32);
            if n == on { self.g.icon(Icon::Check, x + 52 + dx, top + 33, 26, c); }
            let t = self.g.cut(name, 28, true, w - 130); self.g.print(&t, x + 84 + dx, top + 16, 28, true, c, 0);
        }
        self.g.clip(None);
        if !open { return; }
        self.hits.clear();
        for (what, _, tx, tw) in &tabs { self.hits.push((box_at(full.x + tx - 20, full.y + head - 4, tw + 40, 62), Hit::Ctl(Ctl::Pick(*what)))); }
        for r in 0..shown { self.hits.push((box_at(full.x + 18, full.y + list + menu_slot(feet, shown, r as f32) as i32 * 72, w - 36, 72), Hit::Row(first as usize + r))); }
    }
    /// Five stars side by side instead of a list.
    #[allow(clippy::too_many_arguments)]
    fn draw_rate(&mut self, m: &crate::Menu, on: usize, names: &[String], full: Rect, y: i32, a: f32, open: bool) {
        const STEP: i32 = 96; let (mid, x0) = (full.x + full.w / 2, full.x + full.w / 2 - 2 * STEP);
        self.g.print(tr("Deine Bewertung"), mid, y + 28, 32, true, fade(WHITE, a), 1);
        for n in 1..=5 {
            let l = self.lift((16, 0, n), n <= m.at); let here = self.lift((16, 1, n), n == m.at); let x = x0 + (n as i32 - 1) * STEP;
            self.g.icon(Icon::Star, x, y + 140, 62, fade(glass(60), a));
            if l > 0.0 { self.g.icon(Icon::Star, x, y + 140, (62.0 * (0.6 + 0.4 * l) + 12.0 * here) as i32, fade(STAR, a * l.min(1.0))); }
        }
        let t = if self.pointer && on > 0 && m.at == on { tr("Klick entfernt die Bewertung") } else { names.get(m.at).map_or("", |t| t) };
        self.g.print(t, mid, y + 212, 27, true, fade(WHITE, 0.7 * a), 1); self.g.clip(None);
        if open { self.hits.clear(); for n in 1..=5 { self.hits.push((box_at(x0 + (n - 1) * STEP - STEP / 2, full.y + 88, STEP, 104), Hit::Row(n as usize))); } }
    }
    /// A round button in a film: the settings, or the bookmark for a scene. Its name appears while it has the focus.
    fn round_button(&mut self, icon: Icon, c: Ctl, x: i32, y: i32, a: f32) {
        const S: i32 = 76;
        let hit = Hit::Ctl(c); let keep = c == Ctl::Keep; let (n, bar) = if keep { (1, Bar::Keep) } else { (0, Bar::Set) }; let open = !keep && self.menu.is_some();
        let over = if self.pointer { self.hover == Some(hit) } else { self.bar == Some(bar) };
        let l = self.lift((3, 1, n), over || open); let kept = keep && self.kept_here(); let full = if keep { self.lift((3, 5, 0), kept) } else { 0.0 };
        // It swells for a moment while it fills.
        let pop = if keep { 0.3 * full * (1.0 - full).max(0.0) } else { self.look.pop.x };
        let base = box_at(x, y, S, S); let d = grow(base, 1.0 + 0.08 * l + pop);
        self.g.film_disc(d, l, a);
        self.g.icon(icon, d.x + d.w / 2, d.y + d.h / 2, d.w * 36 / S, fade(ink_on(l), a));
        if full > 0.0 { self.g.icon(Icon::Marked, d.x + d.w / 2, d.y + d.h / 2, d.w * 36 / S, fade(STAR, a * full.min(1.0))); }
        self.hits.push((base, hit)); if !keep { for n in 0..7 { self.look.from[n] = base; } }
        let tip = self.lift((3, 2, n), over && self.menu.is_none());
        if tip > 0.0 {
            let t = if kept { tr("Szene gemerkt") } else if keep { tr("Diese Szene merken") } else { tr("Einstellungen") }; let tw = self.g.label(t, 25, true, 0).map_or(0, |t| t.w) + 44;
            let (cx, ty) = ((x + S / 2).min(W - 30 - tw / 2), y - 66 + ((1.0 - tip) * 14.0) as i32);
            self.g.pane(box_at(cx - tw / 2, ty, tw, 50), 25, Color { r: 44, g: 44, b: 50, a: 240 }, tip * a); self.g.print(t, cx, ty + 10, 25, true, fade(WHITE, tip * a), 1);
        }
    }
    fn draw_offer(&mut self, y: i32) {
        let Some(n) = self.next.clone() else { return };
        let d = box_at(W - LEFT - 760, y, 760, 176);
        self.g.shadow(d, 0.6); self.g.pane(d, 30, Color { r: 44, g: 44, b: 50, a: 246 }, 1.0);
        let pic = art(&n, Shape::Wide).and_then(|(id, path)| self.picture(&format!("n{id}"), || path, How::Card(249, 140, 16.0)));
        let p = box_at(d.x + 18, d.y + 18, 249, 140);
        match pic { Some(t) => self.g.tex(t, p, 1.0), None => self.g.round(p, 16, glass(20)) }
        self.g.print(tr("Nächste Folge"), d.x + 292, d.y + 24, 25, false, DIM, 0);
        let name = self.g.cut(&n.sub, 30, true, 440); self.g.print(&name, d.x + 292, d.y + 58, 30, true, WHITE, 0);
        self.g.print(tr("OK startet sofort  ·  Runter blendet aus"), d.x + 292, d.y + 116, 22, false, DIM, 0);
        self.hits.push((d, Hit::Ctl(Ctl::Next)));
    }
    fn draw_player(&mut self) {
        self.g.clear(0);
        let show = self.osd_visible();
        let a = self.lift((0, 0, 0), show);
        self.draw_both(show);
        if self.tech || self.menu.is_some_and(|m| m.what == What::Tech) { self.draw_tech(); }
        if let Some((t, at)) = self.hint.clone() { let k = since(at, 0.35); if k < 1.0 { self.moving = true; } self.toast_at(&t, 48, k); }
        if let Some((n, _)) = self.sub_note.clone() { self.g.print(&n, W - LEFT, 60, 28, true, WHITE, 2); }
        let lower = if show { H - 270 } else { H - 90 };
        if self.offering() { self.draw_offer(lower - 176); }
        else if let Some(c) = self.cut() { let t = match c.0 { K::Intro => tr("Intro überspringen"), K::Recap => tr("Rückblick überspringen"), K::Preview => tr("Vorschau überspringen"), _ => tr("Werbung überspringen") }; let w = self.g.label(t, 28, true, 0).map_or(0, |t| t.w) + 96; self.pill_button((3, 0, 0), W - LEFT - w, lower - 68, Icon::Next, t, true, false, Hit::Ctl(Ctl::Intro), 1.0); }
        if a <= 0.0 { return; }
        let a = a * (1.0 - get(K::Dim) as f32 / 100.0);
        let Some(p) = &self.player else { return };
        let (pos, dur, paused, busy, scrub) = (p.shown_pos(), p.dur, p.paused, p.busy(), p.scrubbing());
        let mut i = p.item.clone(); let hold = p.hold && p.ready;
        let converted = p.level.is_some(); let with = self.group_line(); if !with.is_empty() { i.sub = if i.sub.is_empty() { with } else { format!("{}  ·  {with}", i.sub) }; }
        let (y, w) = (H - 124, W - 2 * LEFT);
        let bar_on = self.hover == Some(Hit::Ctl(Ctl::Bar)) && self.pointer;
        let held = self.fine.held();
        let look = if held.is_some() { held } else if scrub { Some(pos) } else if bar_on && dur > 0 { Some(((self.mouse.0 - LEFT).clamp(0, w) as i64) * dur / w as i64) } else { None };
        let line = self.bar == Some(Bar::Line) && !self.pointer; let thick = self.lift((3, 3, 0), line);
        let flat = if scrub { 14 } else { 10 + (4.0 * thick) as i32 }; let come = self.lift((3, 13, 0), bar_on || held.is_some());
        let place = |t: i64| if dur > 0 { (w as i64 * t.clamp(0, dur) / dur) as i32 } else { 0 };
        self.draw_line(y, flat, come, look.map(|t| LEFT + place(t)), pos, dur, a);
        self.hits.push((box_at(LEFT, y - 34, w, 68), Hit::Ctl(Ctl::Bar)));
        let tall = mix(flat as f32, crate::fine::TALL as f32, come) as i32; let under = y + 24 + (tall - 14).max(0) / 3;
        let gone = self.draw_way_back(y, tall, dur, a);
        self.g.print_over(&clock(pos), LEFT, under, 26, true, fade(WHITE, a), 0);
        let end = match get(K::Time) { 1 if dur > 0 => tf("Endet um {}", &[&(local(dur - pos).0)]), 2 => clock(dur), _ => format!("-{}", clock(dur - pos)) };
        self.g.print_over(&end, W - LEFT, under, 26, true, fade(WHITE, a), 2);
        if gone.is_none_or(|g| g.1 < W / 2 - 260 || g.0 > W / 2 + 260) { self.g.print_over(if (bar_on || held.is_some()) && self.fine.hint() { tr("OK halten und hochziehen: genauer") } else if hold { tr("Warte auf die anderen …") } else if busy && converted { tr("Server rechnet um …") } else if busy { tr("Lädt …") } else if paused { tr("Pause") } else { "" }, W / 2, under, 26, true, fade(WHITE, a), 1); }
        if let Some(t) = look {
            let x = LEFT + place(t);
            let (h, up) = ((tall + 6).max(40), self.fine.risen()); self.g.round(box_at(x - 4, y - h / 2 - up, 8, h + up), 4, fade(WHITE, a));
            self.draw_thumb(&i, t, x, y - 48 - up, a); self.draw_dots();
        } else {
            self.draw_dots();
            if thick > 0.0 { let r = (15.0 * thick) as i32; self.g.round(box_at(LEFT + place(pos) - r, y - r, 2 * r, 2 * r), r, fade(WHITE, a * thick)); }
            let mut x = W - LEFT;
            // The button comes with the bar or the pointer: what is on screen can be reached.
            let come = { let c = self.pointer || self.bar.is_some() || self.menu.is_some(); self.lift((3, 4, 0), c) };
            if come > 0.0 {
                let sink = ((1.0 - come) * 24.0) as i32;
                if self.look.pop.go(0.0, self.dt, 24.0, 0.42) { self.moving = true; }
                if let Some(w) = self.lists().first().copied() { x -= 76; self.round_button(Icon::Tune, Ctl::Pick(w), x, y - 116 + sink, a * come); x -= 22; }
                if self.can_keep() { x -= 76; self.round_button(Icon::Mark, Ctl::Keep, x, y - 116 + sink, a * come); x -= 22; }
            }
            let room = x - LEFT - 30;
            if !i.sub.is_empty() { let t = self.g.cut(&i.sub, 28, false, room); self.g.print_over(&t, LEFT, y - 134, 28, false, fade(WHITE, 0.85 * a), 0); }
            if paused && self.menu.is_none() && self.draw_fact(y - 160, a) {} else if paused && on(K::PauseText) && self.menu.is_none() { let (text, come) = self.told(&i); for (d, c) in [(2, BLACK), (0, WHITE)] { self.g.paragraph(&text, LEFT + d, y - 288 + d, 27, 1050, 3 * 36 + 6, fade(c, 0.9 * a * come)); } }
            let t = self.g.cut(&i.title, 46, true, room); self.g.print_over(&t, LEFT, y - 96, 46, true, fade(WHITE, a), 0);
        }
        // Large buttons in the middle: for the pointer, and always for children.
        self.draw_rounds(paused, a);
        self.draw_menu();
    }
    /// Back, pause and on. They light up softly, give way under a press and swing back; the arrows turn with the jump.
    fn draw_rounds(&mut self, paused: bool, a: f32) {
        let kids = settings::kids(); let come = self.lift((3, 6, 0), (self.pointer || kids) && self.fine.open() < 0.3);
        let sign = if paused { 0.0 } else { 1.0 };
        if come <= 0.0 { self.look.rounds = Default::default(); self.look.swap = Spring::at(sign); return; }
        let a = a * come.min(1.0); let dt = self.dt; let far = if kids { 260 } else { 190 };
        let swap = { let s = &mut self.look.swap; if s.go(sign, dt, 20.0, 0.72) { self.moving = true; } s.x };
        for (n, icon, c) in [(0, Icon::Back10, Ctl::Back), (1, Icon::Play, Ctl::Toggle), (2, Icon::On30, Ctl::On)] {
            let (hit, mid) = (Hit::Ctl(c), n == 1); let over = self.hover == Some(hit) && self.pointer || kids && !self.pointer && mid;
            let down = self.pressed == Some(hit) && self.hover == Some(hit);
            let size = match (mid, kids) { (true, false) => 132.0, (false, false) => 104.0, (true, true) => 210.0, _ => 150.0 };
            let r = &mut self.look.rounds[n];
            // Down at once, back up with a swing.
            let live = [r.over.go(if over { 1.0 } else { 0.0 }, dt, 15.0, 0.78), r.press.go(if down { 1.0 } else { 0.0 }, dt, if down { 38.0 } else { 19.0 }, if down { 1.0 } else { 0.42 }), r.spin(dt)];
            let (l, press, turn) = (r.over.x, r.press.x, r.turn.x);
            if live.contains(&true) { self.moving = true; }
            let (cx, cy) = (W / 2 + (n as i32 - 1) * far, H / 2);
            // Even sizes keep the middle where it is.
            let disc = |k: f32| { let h = (size * k / 2.0).round() as i32; box_at(cx - h, cy - h, 2 * h, 2 * h) };
            let k = (0.86 + 0.14 * come) * (1.0 + 0.09 * l - 0.13 * press);
            // Nothing around the disc: over a film every glow or shadow looks like a dark smear.
            let (d, lc) = (disc(k), l.clamp(0.0, 1.0));
            self.g.film_disc(d, lc, a);
            let ink = { let v = mix(255.0, 0.0, ramp(lc, 0.3, 0.7)) as u8; Color { r: v, g: v, b: v, a: 255 } }; let i = size * k / 2.0;
            if mid {
                // One sign shrinks away while the other grows in its place.
                for (icon, on) in [(Icon::Play, 1.0 - swap), (Icon::Pause, swap)] { if on > 0.02 { self.g.icon(icon, cx, cy, (i * (0.45 + 0.55 * on)) as i32, fade(ink, a * ramp(on, 0.25, 0.9))); } }
            } else {
                self.g.icon_turned(icon, cx, cy, i as i32, fade(ink, a), turn);
                self.g.print(&get(if n == 0 { K::JumpBack } else { K::JumpOn }).to_string(), cx, cy - 10, 17, true, fade(ink, a), 1);
            }
            if self.pointer || kids { let base = disc(1.0); self.hits.push((base, hit)); }
        }
    }
    /// What is playing, how, and how far ahead it is loaded.
    fn draw_tech(&mut self) {
        let Some(p) = &self.player else { return };
        let way = match p.level { None => tr("Original, direkt vom Server").to_string(), Some(REPACK) => tr("Original, vom Server neu verpackt").into(), Some(l) => tf("Umgerechnet auf {}p mit {} Mbit/s", &[&l.h, &l.mbit]) };
        let mut l = vec![(tr("Wiedergabe"), way)]; l.extend(p.item.tech.iter().cloned());
        if let Some(a) = p.item.audio.get(p.audio) { l.push((tr("Ton"), a.1.clone())); }
        l.push((tr("Untertitel"), p.sub.and_then(|s| p.item.subs.get(s)).map_or(tr("Aus").into(), |s| s.title.clone())));
        if let Some(n) = p.ahead { l.push((tr("Vorgeladen"), tf("{} Sekunden", &[&n]))); }
        let d = box_at(LEFT, 60, 900, 44 + l.len() as i32 * 42);
        self.g.pane(d, 26, Color { r: 20, g: 20, b: 24, a: 205 }, 1.0);
        for (n, (k, v)) in l.iter().enumerate() {
            let y = d.y + 22 + n as i32 * 42;
            self.g.print(k, d.x + 30, y, 25, false, fade(WHITE, 0.6), 0); let v = self.g.cut(v, 25, true, d.w - 250); self.g.print(&v, d.x + 220, y, 25, true, WHITE, 0);
        }
    }
    /// Preview picture above the seek bar; the last one stays until the next has arrived.
    fn draw_thumb(&mut self, i: &Item, t: i64, x: i32, bottom: i32, a: f32) {
        let mut top = bottom;
        if let Some(k) = i.trick.as_ref().filter(|_| on(K::Thumbs)) {
            let (sheet, r) = k.tile(t);
            let id = format!("t{}-{sheet}-{}-{}", i.id, r.x, r.y);
            let path = format!("/Videos/{}/Trickplay/{}/{sheet}.jpg?mediaSourceId={}", i.id, k.w, i.source);
            if self.picture(&id, || path, How::Tile(r)).is_some() { self.thumb = id; }
            let id = self.thumb.clone();
            if let Some(p) = self.pics.get(&id).and_then(|p| p.tex) {
                self.pics.get_mut(&id).unwrap().used = self.tick;
                let (w, h) = (400, 400 * p.h / p.w.max(1));
                let d = box_at((x - w / 2).clamp(LEFT, W - LEFT - w), bottom - h, w, h);
                self.g.shadow(d, 0.7 * a); self.g.round(box_at(d.x - 3, d.y - 3, w + 6, h + 6), 19, fade(WHITE, a)); self.g.tex(p, d, a);
                top = d.y;
            }
        }
        // The time, and the chapter it lies in; the pill changes its width softly from one name to the next.
        let name = crate::fine::chapter(&self.parts.chapters, t).map(|n| self.parts.chapters[n].1.clone()).unwrap_or_default(); let name = self.g.cut(&name, 25, false, 380);
        let time = clock(t); let wide = self.g.label(&time, 27, true, 0).map_or(0, |t| t.w); let more = if name.is_empty() { 0 } else { self.g.label(&name, 25, false, 0).map_or(0, |t| t.w) + 20 } as f32;
        let tag = &mut self.fine.tag; if tag.x != more && tag.go(more, self.dt, 20.0, 1.0) { self.moving = true; }
        let room = tag.x.max(0.0); let all = wide + room as i32; let w = (all + 56).max(140); let x = x.clamp(LEFT + w / 2, W - LEFT - w / 2);
        self.g.pane(box_at(x - w / 2, top - 62, w, 50), 25, Color { r: 40, g: 40, b: 46, a: 235 }, a); self.g.print(&time, x - all / 2, top - 53, 27, true, fade(WHITE, a), 0);
        let near = 1.0 - ((room - more).abs() / 60.0).min(1.0); if !name.is_empty() { self.g.print(&name, x - all / 2 + wide + 20, top - 51, 25, false, fade(WHITE, 0.72 * a * near), 0); }
    }
}

/// Top edge of the menu: standing on `foot` right above its button, else where the longest list is centred.
fn menu_top(foot: Option<i32>, longest: i32, tall: i32) -> i32 { if let Some(f) = foot { f - tall } else { ((H - longest) / 2).min(H - 30 - tall) } }
/// Headings and first row, measured from the top edge of a menu that is `tall` right now.
fn menu_parts(feet: bool, tall: i32, rows: i32) -> (i32, i32) { if feet { (tall - 76, tall - 88 - rows * 72) } else { (20, 88) } }

/// Which place from the top the entry `at` has, of `shown` in view: on a button the first one is the lowest.
fn menu_slot(feet: bool, shown: usize, at: f32) -> f32 { if feet { shown as f32 - 1.0 - at } else { at } }

#[cfg(test)]
mod menu_tests {
    use super::{menu_parts, menu_slot, menu_top, H};
    #[test]
    fn the_first_entry_is_next_to_the_headings() {
        for shown in 1..=6 {
            let (head, list) = menu_parts(true, 112 + shown as i32 * 72, shown as i32);
            assert_eq!(list + (menu_slot(true, shown, 0.0) as i32 + 1) * 72, head - 12);
            assert_eq!(menu_slot(true, shown, shown as f32 - 1.0), 0.0); assert_eq!(menu_slot(false, shown, 0.0), 0.0);
        }
    }
    #[test]
    fn headings_hold_still_above_the_button() {
        let at = |rows: i32| { let tall = 112 + rows * 72; let top = menu_top(Some(H - 270), 0, tall); let (head, list) = menu_parts(true, tall, rows); (top, top + head, top + list, top + tall) };
        for rows in 1..=6 {
            let (top, head, list, end) = at(rows);
            assert_eq!((head, end), (H - 346, H - 270)); // The same for every list.
            assert!(top > 0 && list == top + 24 && list + rows * 72 <= head);
        }
        // Halfway through growing, the rows are already where they end up.
        let half = menu_top(Some(H - 270), 0, 300) + menu_parts(true, 300, 6).1; assert_eq!(half, at(6).2);
        assert_eq!((menu_parts(false, 400, 4), menu_top(None, 760, 400)), ((20, 88), (H - 760) / 2));
    }
}
