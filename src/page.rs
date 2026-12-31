//! Focus, layout and scrolling for all pages and the search screen. No drawing here.
use crate::lang::tr;
use crate::{gfx::H, jellyfin::{Item, Kind, Row, Shape, View}, motion::glide, settings::{get, kids, K}, Key};

pub const LEFT: i32 = 80;
pub const WIDE: i32 = 1760;
/// The row whose random picks stay put when a page reloads.
const PICKS: &str = "Für dich ausgesucht";

/// Card width, height, gap and the room for the caption below.
pub fn size(s: Shape) -> [i32; 4] { match (s, if kids() { 2 } else { get(K::Cards) }) {
    (Shape::Poster, 0) => [188, 282, 36, 74], (Shape::Poster, 2) => [263, 394, 36, 74], (Shape::Wide, 0) => [322, 181, 37, 84], (Shape::Wide, 2) => [562, 316, 37, 84],
    (s, _) => match s { Shape::Poster => [220, 330, 36, 74], Shape::Wide => [412, 232, 37, 84], Shape::Face => [190, 190, 71, 84], Shape::Tile => [412, 180, 37, 38], Shape::About => [562, 500, 37, 50] } } }
pub fn heading(r: &Row) -> i32 { if r.title.is_empty() { 0 } else if kids() || get(K::Cards) == 2 { 74 } else { 64 } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act { Play, Restart, Details, Seen, Favorite, Pictures, Use, Options, Rate, Wish, Info, Trailer, /// Lets go of a kept scene.
    Drop }
/// Kinds of pictures that can be exchanged.
pub const KINDS: [(&str, &str); 3] = [("Primary", "Poster"), ("Backdrop", "Hintergrund"), ("Logo", "Schriftzug")];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step { Nothing, Moved, Leave }

#[derive(Default)]
pub struct Page {
    pub view: View, pub title: String, pub head: Option<Item>, pub rows: Vec<Row>, pub tops: Vec<i32>,
    pub on_buttons: bool, pub button: usize, pub row: usize, pub cols: Vec<usize>,
    /// Current and wanted scroll positions.
    pub x: Vec<f32>, pub to_x: Vec<f32>, pub y: f32, pub to_y: f32,
    /// How fast they move.
    vx: Vec<f32>, vy: f32, still: bool,
    /// The account may change the library.
    pub admin: bool,
    /// Letters beside an A-Z list with their first line, and the one in focus.
    pub letters: Vec<(char, usize)>, pub rail: Option<usize>,
    pub loaded: bool, pub asked: Option<std::time::Instant>,
}

/// Where to continue a series: a started episode, else the first unseen one after the last seen one.
pub fn continue_at(rows: &[Row]) -> Option<(usize, usize)> {
    let all: Vec<_> = rows.iter().enumerate().flat_map(|(r, x)| x.items.iter().enumerate().map(move |(c, i)| ((r, c), i))).filter(|x| x.1.kind == Kind::Episode).collect();
    if let Some(x) = all.iter().find(|x| x.1.resume_ms > 0) { return Some(x.0); }
    let from = all.iter().rposition(|x| x.1.played).map_or(0, |n| n + 1);
    all.get(from).or(all.first()).map(|x| x.0)
}

impl Page {
    pub fn new(view: View, title: &str) -> Self { Page { on_buttons: matches!(view, View::Detail(_) | View::Pictures(..)), button: if let View::Pictures(_, k) = &view { KINDS.iter().position(|x| x.0 == *k).unwrap_or(0) } else { 0 }, view, title: title.into(), ..Page::default() } }
    pub fn detail(&self) -> bool { matches!(self.view, View::Detail(_)) }
    /// Top of the first row.
    fn start(&self) -> i32 { match self.view { View::Home => if get(K::Hero) == 1 { 140 } else if get(K::Cards) == 2 { 610 } else { 690 }, View::Detail(_) => 850, View::Kids | View::Calendar | View::Genre(_) | View::Collection(_) | View::Person(_) => 200, View::Pictures(..) => 290, _ if !self.title.is_empty() => 200, _ => 160 } }
    pub fn focused(&self) -> Option<&Item> { self.rows.get(self.row)?.items.get(*self.cols.get(self.row)?) }
    /// The card in focus; none while a button is.
    pub fn current(&self) -> Option<&Item> { if self.on_buttons { None } else { self.focused() } }
    pub fn buttons(&self) -> Vec<Act> {
        if matches!(self.view, View::Pictures(..)) { return vec![Act::Pictures; KINDS.len()]; }
        let Some(h) = &self.head else { return vec![] };
        let mut b = vec![];
        if self.playable().is_some() { b.push(Act::Play); }
        // Children only need the one button.
        if kids() { return b; }
        if self.playable().is_some_and(|i| i.resume_ms > 0) { b.push(Act::Restart); }
        if matches!(h.kind, Kind::Movie | Kind::Series) && h.has_trailer() { b.push(Act::Trailer); }
        if matches!(h.kind, Kind::Movie | Kind::Series | Kind::Episode) { b.push(Act::Seen); b.push(Act::Favorite); if h.kind != Kind::Episode { b.push(Act::Rate); } }
        b
    }
    /// Whether there is something to choose for playing: sound, subtitles, quality.
    pub fn options(&self) -> bool {
        self.detail() && !kids() && self.playable().is_some_and(|i| !i.source.is_empty())
    }
    /// Whether ratings are shown.
    pub fn stars(&self) -> bool { self.detail() && !kids() && self.head.as_ref().is_some_and(|h| matches!(h.kind, Kind::Movie | Kind::Series)) }
    /// The button in the upper right corner.
    pub fn corner(&self) -> bool { self.admin && !kids() && self.detail() && self.head.as_ref().is_some_and(|h| matches!(h.kind, Kind::Movie | Kind::Series)) }
    /// All of them; `button` counts through this list.
    pub fn all_buttons(&self) -> Vec<Act> { let mut b = self.buttons(); if self.options() { b.push(Act::Options); } if self.corner() { b.push(Act::Pictures); } b }
    /// What the play button starts.
    pub fn playable(&self) -> Option<&Item> {
        let h = self.head.as_ref()?;
        if h.kind == Kind::Series { let (r, c) = continue_at(&self.rows)?; self.rows[r].items.get(c) } else { Some(h).filter(|h| !h.source.is_empty()) }
    }

    /// Takes new content without moving the focus away from what the user looked at.
    pub fn refresh(&mut self, head: Option<Item>, mut rows: Vec<Row>, played: Option<&str>) {
        if kids() && self.detail() { rows.retain(|r| r.shape == Shape::Wide); }
        let name = |rows: &[Row], n: usize| (rows[n].title.clone(), rows[..n].iter().filter(|r| r.title == rows[n].title).count());
        let old: Vec<_> = (0..self.rows.len()).map(|n| (name(&self.rows, n), self.cols[n], self.x[n])).collect();
        let was = old.get(self.row).map(|o| o.0.clone());
        let focus = self.focused().map(|i| i.id.clone());
        for r in rows.iter_mut().filter(|r| r.title == tr(PICKS)) { if let Some(o) = self.rows.iter().find(|o| o.title == tr(PICKS)) { r.items = o.items.clone(); } }
        let find = |n: usize| { let k = name(&rows, n); old.iter().find(|o| o.0 == k) };
        self.cols = (0..rows.len()).map(|n| find(n).map_or(0, |o| o.1.min(rows[n].items.len().saturating_sub(1)))).collect();
        self.x = (0..rows.len()).map(|n| find(n).map_or(0.0, |o| o.2)).collect();
        self.row = was.and_then(|t| (0..rows.len()).find(|n| name(&rows, *n) == t)).unwrap_or(self.row.min(rows.len().saturating_sub(1)));
        let first = !self.loaded;
        self.rows = rows; self.loaded = true; self.to_x = self.x.clone(); self.vx.resize(self.x.len(), 0.0);
        if head.is_some() { self.head = head; }
        let mut y = self.start();
        self.tops = self.rows.iter().map(|r| { let t = y; let [_, h, _, cap] = size(r.shape); y += heading(r) + h + cap + if r.grid { 0 } else { 18 }; t }).collect();
        self.letters.clear();
        if (self.view == View::Movies && get(K::SortMovies) == 0) || (self.view == View::Series && get(K::SortSeries) == 0) { for (n, r) in self.rows.iter().enumerate() { for i in &r.items { if !self.letters.iter().any(|l| l.0 == i.letter) { self.letters.push((i.letter, n)); } } } }
        let place = |id: &str| self.rows.iter().enumerate().find_map(|(r, x)| x.items.iter().position(|i| i.id == id).map(|c| (r, c)));
        let here = |id: &str| self.rows.get(self.row).and_then(|x| x.items.iter().position(|i| i.id == id)).map(|c| (self.row, c));
        let grid = self.rows.first().is_some_and(|r| r.grid);
        let to = if self.detail() { played.and_then(place).filter(|p| self.rows[p.0].items[p.1].kind == Kind::Episode).or(first.then(|| continue_at(&self.rows)).flatten()).or(focus.as_deref().and_then(here)) }
            else if grid { focus.as_deref().and_then(place) } else { played.and_then(here).or(focus.as_deref().and_then(here)) };
        if let Some((r, c)) = to { self.row = r; self.cols[r] = c; }
        // The calendar opens at today; the days before lie above.
        if first && self.view == View::Calendar { self.row = self.rows.iter().position(|r| r.direct).unwrap_or(0); }
        // The times lie above what fits.
        if first && matches!(self.view, View::Until(_)) && self.rows.len() > 1 { self.row = 1; }
        self.button = self.button.min(self.all_buttons().len().saturating_sub(1));
        if self.buttons().is_empty() { self.on_buttons = false; }
        self.aim();
        if first { self.x = self.to_x.clone(); if self.view == View::Calendar { self.y = self.to_y; } }
    }

    /// Scrolls so the focus is comfortably visible.
    pub fn aim(&mut self) {
        let Some(r) = self.rows.get(self.row) else { self.to_y = 0.0; return };
        let [w, h, gap, _] = size(r.shape);
        self.to_y = if self.on_buttons || (self.row == 0 && self.view == View::Home) { 0.0 } else { self.limit_y(self.tops[self.row] + heading(r) + h / 2 - 560) };
        let x = self.cols[self.row] as i32 * (w + gap); let here = x - self.to_x[self.row] as i32;
        if !(self.still && here >= 0 && here + w <= WIDE) { self.to_x[self.row] = self.limit_x(self.row, x - (WIDE - w) / 2); }
    }
    fn limit_y(&self, y: i32) -> f32 {
        let end = self.rows.last().map_or(0, |r| { let [_, h, _, cap] = size(r.shape); self.tops[self.tops.len() - 1] + heading(r) + h + cap + 30 });
        y.clamp(0, (end - H).max(0)) as f32
    }
    pub fn limit_x(&self, r: usize, x: i32) -> f32 {
        let [w, _, gap, _] = size(self.rows[r].shape);
        x.clamp(0, (self.rows[r].items.len() as i32 * (w + gap) - gap - WIDE).max(0)) as f32
    }
    /// Turns a row by one screen; the focus follows into view.
    pub fn turn(&mut self, r: usize, dir: i32) {
        let [w, _, gap, _] = size(self.rows[r].shape);
        let step = WIDE / (w + gap) * (w + gap);
        self.to_x[r] = self.limit_x(r, self.to_x[r] as i32 + dir * step);
        let first = (self.to_x[r] as i32 + w + gap - 1) / (w + gap);
        self.cols[r] = self.cols[r].clamp(first as usize, ((first + WIDE / (w + gap) - 1).max(0) as usize).min(self.rows[r].items.len() - 1).max(first as usize));
    }
    /// Rolls a row sideways or the whole page by some pixels; the focus stays within sight. False at the end.
    pub fn roll(&mut self, row: Option<usize>, by: f32) -> bool {
        // At least a pixel, or slow rolling would stand still.
        let step = if by.abs() < 1.0 { by.signum() } else { by.round() } as i32;
        if let Some(r) = row {
            if r >= self.rows.len() || self.rows[r].items.is_empty() { return false; }
            let to = self.limit_x(r, self.to_x[r] as i32 + step); if to == self.to_x[r] { return false; }
            self.to_x[r] = to; let [w, _, gap, _] = size(self.rows[r].shape); let p = w + gap;
            let first = (to as i32 + p - 1) / p; let last = ((to as i32 + WIDE + gap) / p - 1).max(first);
            self.cols[r] = self.cols[r].clamp(first as usize, last as usize).min(self.rows[r].items.len() - 1);
        } else {
            if self.rows.is_empty() { return false; }
            let to = self.limit_y(self.to_y as i32 + step); if to == self.to_y { return false; }
            self.to_y = to; self.follow();
        }
        true
    }
    /// The row at this height, the gaps between its cards included.
    pub fn row_at(&self, y: i32) -> Option<usize> {
        (0..self.rows.len()).find(|r| { let [_, h, _, _] = size(self.rows[*r].shape); let t = self.tops[*r] + heading(&self.rows[*r]) - self.to_y as i32; y >= t && y < t + h })
    }
    /// After scrolling without the keys the focus goes to a row on screen, and no row moves sideways for it.
    fn follow(&mut self) {
        if self.to_y == 0.0 { if self.detail() && !self.buttons().is_empty() { self.on_buttons = true; } else if self.view == View::Home { self.row = 0; } }
        let y = self.to_y as i32;
        let seen = |r: usize| { let [_, h, _, _] = size(self.rows[r].shape); let t = self.tops[r] + heading(&self.rows[r]) - y; t > -20 && t + h < H + 20 };
        if y > 0 && (self.on_buttons || !seen(self.row)) { if let Some(r) = (0..self.rows.len()).filter(|r| seen(*r)).min_by_key(|r| r.abs_diff(self.row)) { self.on_buttons = false; self.rail = None; self.vertical(r); } }
        // A card that is on screen in its row.
        let r = self.row; if self.rows[r].items.is_empty() { return; }
        let [w, _, gap, _] = size(self.rows[r].shape); let (p, x) = (w + gap, self.to_x[r] as i32);
        let first = (x + p - 1) / p; let last = ((x + WIDE + gap) / p - 1).max(first);
        self.cols[r] = self.cols[r].clamp(first as usize, last as usize).min(self.rows[r].items.len() - 1);
    }
    /// The wheel: on by one row, whatever has the focus.
    pub fn wheel(&mut self, dir: i32) -> bool {
        if self.rows.is_empty() { return false; }
        let at = |r: usize| { let [_, h, _, _] = size(self.rows[r].shape); if r == 0 && self.view == View::Home { 0.0 } else { self.limit_y(self.tops[r] + heading(&self.rows[r]) + h / 2 - 560) } };
        let now = self.to_y; let all = (0..self.rows.len()).map(at);
        let to = if dir > 0 { all.filter(|y| *y > now + 1.0).reduce(f32::min) } else { all.chain([0.0]).filter(|y| *y < now - 1.0).reduce(f32::max) };
        let Some(to) = to else { return false }; self.to_y = to; self.follow(); true
    }
    /// Focus by pointer: nothing scrolls away under it.
    pub fn hover(&mut self, r: usize, c: usize) -> bool {
        if r >= self.rows.len() || c >= self.rows[r].items.len() || (!self.on_buttons && self.rail.is_none() && self.row == r && self.cols[r] == c) { return false; }
        self.on_buttons = false; self.rail = None; self.row = r; self.cols[r] = c; true
    }

    /// Focuses the first title of a letter.
    pub fn jump(&mut self, n: usize) {
        let Some((l, r)) = self.letters.get(n).copied() else { return };
        self.rail = Some(n); self.row = r; self.cols[r] = self.rows[r].items.iter().position(|i| i.letter == l).unwrap_or(0); self.aim();
    }
    pub fn step(&mut self, k: Key) -> Step {
        if let Some(n) = self.rail {
            match k { Key::Up if n > 0 => self.jump(n - 1), Key::Down if n + 1 < self.letters.len() => self.jump(n + 1), Key::Left => self.rail = None, _ => return Step::Nothing }
            return Step::Moved;
        }
        if k == Key::Right && self.letters.len() > 1 && !self.on_buttons && self.rows.get(self.row).is_some_and(|r| self.cols[self.row] + 1 == r.items.len()) {
            let l = self.focused().map(|i| i.letter); self.rail = self.letters.iter().position(|x| Some(x.0) == l); return Step::Moved;
        }
        let before = (self.on_buttons, self.button, self.row, self.cols.get(self.row).copied());
        let main = self.buttons().len(); let line = main + self.options() as usize; let corner = self.corner();
        if self.on_buttons {
            match k {
                Key::Left if self.button > 0 && self.button < line => self.button -= 1,
                Key::Right if self.button + 1 < line => self.button += 1,
                Key::Up if corner && self.button < line => self.button = line,
                Key::Down if self.button == line => self.button = 0,
                Key::Down if !self.rows.is_empty() => { self.on_buttons = false; }
                Key::Up => return Step::Leave,
                _ => {}
            }
        } else if self.rows.is_empty() { return if k == Key::Up { Step::Leave } else { Step::Nothing }; }
        else {
            let (len, at) = (self.rows[self.row].items.len(), self.cols[self.row]);
            match k {
                Key::Left if at > 0 => self.cols[self.row] -= 1,
                Key::Right if at + 1 < len => self.cols[self.row] += 1,
                Key::Up if self.row > 0 => self.vertical(self.row - 1),
                Key::Up if main > 0 => { self.on_buttons = true; if self.button >= main { self.button = 0; } }
                Key::Up => return Step::Leave,
                Key::Down if self.row + 1 < self.rows.len() => self.vertical(self.row + 1),
                _ => {}
            }
        }
        self.still = matches!(k, Key::Up | Key::Down); self.aim(); self.still = false;
        if before == (self.on_buttons, self.button, self.row, self.cols.get(self.row).copied()) { Step::Nothing } else { Step::Moved }
    }
    fn vertical(&mut self, to: usize) {
        if self.rows[to].grid { self.cols[to] = self.cols[self.row].min(self.rows[to].items.len() - 1); }
        self.row = to;
    }
    /// Back to the top; false when already there.
    pub fn top(&mut self) -> bool {
        self.rail = None;
        if self.row == 0 && self.to_y == 0.0 { return false; }
        self.row = 0; if let Some(c) = self.cols.first_mut() { *c = 0; } self.aim(); self.to_y = 0.0; true
    }
    pub fn animate(&mut self, dt: f32) -> bool {
        let mut moving = glide(&mut self.y, &mut self.vy, self.to_y, dt);
        for ((x, v), to) in self.x.iter_mut().zip(&mut self.vx).zip(&self.to_x) { moving |= glide(x, v, *to, dt); }
        moving
    }
}

pub use crate::lang::keys;
pub const KEY_COLS: usize = 6;
pub const HIT_COLS: usize = 5;
pub const HIT_PITCH: i32 = 380;

#[derive(Default)]
pub struct Search { pub text: String, pub key: usize, pub hits: Vec<Item>, pub hit: Option<usize>, pub scroll: f32, speed: f32, pub serial: usize, pub searched: bool, pub useful: Vec<bool>,
    /// Only for titles to be requested: the tab to go back to, and what turned out to be in the library already.
    pub wish: Option<usize>, pub have: Vec<String>,
    /// Missing parts of the own film series: offered there before anything is typed.
    pub lack: Vec<Item>, pub lack_at: Option<std::time::Instant> }
/// The button in the search line that empties it; above the keys.
pub const CLEAR: usize = 99;
#[derive(PartialEq, Debug)]
pub enum Did { Nothing, Moved, Typed, Open, Leave }

impl Search {
    pub fn clear(&mut self) { self.text.clear(); self.key = 0; self.hit = None; self.serial += 1; }
    pub fn step(&mut self, k: Key) -> Did {
        let n = keys().chars().count();
        if self.key == CLEAR && self.text.is_empty() { self.key = 0; }
        if self.key == CLEAR && self.hit.is_none() {
            match k {
                Key::Ok => { self.clear(); return Did::Typed; }
                Key::Up => return Did::Leave, Key::Down | Key::Left => { self.key = KEY_COLS - 1; return Did::Moved; }
                Key::Right if !self.hits.is_empty() => { self.hit = Some(0); return Did::Moved; } _ => return Did::Nothing,
            }
        }
        if let Some(h) = self.hit {
            match k {
                Key::Left if h % HIT_COLS == 0 => self.hit = None,
                Key::Left => self.hit = Some(h - 1),
                Key::Right if h % HIT_COLS + 1 < HIT_COLS && h + 1 < self.hits.len() => self.hit = Some(h + 1),
                Key::Up if h >= HIT_COLS => self.hit = Some(h - HIT_COLS),
                Key::Up => return Did::Leave,
                Key::Down if h / HIT_COLS < (self.hits.len() - 1) / HIT_COLS => self.hit = Some((h + HIT_COLS).min(self.hits.len() - 1)),
                Key::Ok | Key::Play | Key::Toggle => return Did::Open,
                _ => return Did::Nothing,
            }
            return Did::Moved;
        }
        match k {
            Key::Left if self.key % KEY_COLS > 0 => self.key -= 1,
            Key::Right if self.key % KEY_COLS + 1 < KEY_COLS => self.key += 1,
            Key::Right if !self.hits.is_empty() => { self.hit = Some(((self.scroll / HIT_PITCH as f32).round() as usize * HIT_COLS).min(self.hits.len() - 1)); }
            Key::Up if self.key >= KEY_COLS => self.key -= KEY_COLS,
            Key::Up if !self.text.is_empty() => self.key = CLEAR,
            Key::Up => return Did::Leave,
            Key::Down if self.key + KEY_COLS < n => self.key += KEY_COLS,
            Key::Ok => {
                match keys().chars().nth(self.key) {
                    Some('<') => { if self.text.pop().is_none() { return Did::Nothing; } }
                    Some(' ') if self.text.is_empty() || self.text.ends_with(' ') => return Did::Nothing,
                    Some(c) if self.text.chars().count() < 40 => self.text.push(c),
                    _ => return Did::Nothing,
                }
                self.serial += 1;
                return Did::Typed;
            }
            _ => return Did::Nothing,
        }
        Did::Moved
    }
    /// Results for an older text than the current one are dropped.
    pub fn results(&mut self, serial: usize, hits: Vec<Item>) {
        if serial != self.serial { return; }
        self.hits = hits; self.searched = !self.text.trim().is_empty(); self.scroll = 0.0;
        self.hit = self.hit.filter(|_| !self.hits.is_empty()).map(|_| 0);
    }
    pub fn animate(&mut self, dt: f32) -> bool {
        let Some(h) = self.hit else { return false };
        glide(&mut self.scroll, &mut self.speed, (h / HIT_COLS) as f32 * HIT_PITCH as f32, dt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(t: &str, items: &[(&str, bool, i64)]) -> Row { Row { title: t.into(), items: items.iter().map(|x| Item { id: x.0.into(), played: x.1, resume_ms: x.2, kind: Kind::Episode, ..Item::default() }).collect(), ..Row::default() } }
    fn id(p: &Page) -> &str { &p.focused().unwrap().id }

    #[test] fn continues_a_series() {
        let s = |a: bool, r: i64| vec![row("1", &[("a", true, 0), ("b", a, 0)]), row("2", &[("c", false, 0), ("d", false, r)])];
        assert_eq!((continue_at(&s(false, 0)), continue_at(&s(true, 0)), continue_at(&s(true, 9)), continue_at(&[])), (Some((0, 1)), Some((1, 0)), Some((1, 1)), None));
        assert_eq!(continue_at(&[row("1", &[("a", true, 0)])]), Some((0, 0)));
    }
    #[test] fn refresh_keeps_the_place() {
        let mut p = Page::default();
        p.refresh(None, vec![row("A", &[("a", false, 0)]), row("Z", &[("x", false, 0), ("y", false, 0)])], None);
        p.step(Key::Down); p.step(Key::Right); assert_eq!(id(&p), "y");
        p.refresh(None, vec![row("A", &[("y", false, 5), ("a", false, 0)]), row("Z", &[("x", false, 0), ("y", false, 5)])], Some("y"));
        assert_eq!((p.row, id(&p)), (1, "y"));
        p.refresh(None, vec![row("A", &[("a", false, 0)])], None); assert_eq!(id(&p), "a");
        p.refresh(None, vec![], None); assert!(p.focused().is_none()); assert_eq!(p.step(Key::Up), Step::Leave);
    }
    #[test] fn series_page() {
        let mut p = Page::new(View::Detail("s".into()), ""); let rows = || vec![row("1", &[("a", true, 0), ("b", false, 0)]), row("2", &[("c", false, 0)])];
        let head = || Some(Item { kind: Kind::Series, ..Item::default() });
        p.refresh(head(), rows(), None); assert!(p.on_buttons && p.current().is_none()); assert_eq!((id(&p), p.playable().unwrap().id.as_str()), ("b", "b"));
        assert_eq!(p.buttons(), [Act::Play, Act::Seen, Act::Favorite, Act::Rate]);
        let mut o = Page::new(View::Detail("x".into()), ""); o.refresh(Some(Item { id: "x".into(), source: "s".into(), audio: vec![(1, "D".into())], ..Item::default() }), vec![], None);
        assert!(o.options() && o.all_buttons()[4] == Act::Options);
        for (k, n) in [(Key::Right, 1), (Key::Right, 2), (Key::Right, 3), (Key::Right, 4), (Key::Right, 4), (Key::Left, 3)] { o.step(k); assert_eq!(o.button, n); }
        assert_eq!(o.step(Key::Up), Step::Leave); o.admin = true;
        for (k, n) in [(Key::Up, 5), (Key::Left, 5), (Key::Right, 5), (Key::Down, 0)] { o.step(k); assert_eq!(o.button, n); }
        assert_eq!(p.step(Key::Down), Step::Moved); assert_eq!(p.current().unwrap().id, "b");
        p.refresh(head(), rows(), Some("c")); assert_eq!(id(&p), "c");
        p.step(Key::Up); assert_eq!(p.step(Key::Up), Step::Moved); assert!(p.on_buttons); assert_eq!(p.step(Key::Up), Step::Leave);
    }
    #[test] fn grids_and_scrolling() {
        let items = (0..40).map(|n| Item { id: n.to_string(), ..Item::default() }).collect::<Vec<_>>();
        let mut p = Page::new(View::Movies, ""); p.refresh(None, crate::jellyfin::grid(items.clone(), Shape::Poster), None);
        assert_eq!(p.letters, [('\0', 0)]);
        let mut az = Page::new(View::Movies, ""); az.refresh(None, crate::jellyfin::grid((0..26).map(|n| Item { id: n.to_string(), letter: (b'A' + n) as char, ..Item::default() }).collect(), Shape::Poster), None);
        for _ in 0..7 { az.step(Key::Right); } assert_eq!(az.rail, Some(6)); for _ in 0..3 { az.step(Key::Down); } assert_eq!((id(&az), az.rail), ("9", Some(9))); az.step(Key::Left); assert_eq!((id(&az), az.rail), ("9", None));
        for _ in 0..3 { p.step(Key::Right); } p.step(Key::Down); assert_eq!(id(&p), "10");
        for _ in 0..9 { p.step(Key::Down); } assert_eq!((p.row, id(&p)), (5, "38")); assert!(p.to_y > 0.0);
        p.refresh(None, crate::jellyfin::grid(items.clone(), Shape::Poster), None); assert_eq!(id(&p), "38");
        assert!(p.top() && !p.top());
        let mut p = Page::default(); p.refresh(None, vec![Row { title: "A".into(), items, ..Row::default() }], None);
        p.turn(0, 1); assert_eq!((p.to_x[0], p.cols[0]), (6.0 * 256.0, 6)); p.turn(0, -1); assert_eq!((p.to_x[0], p.cols[0]), (0.0, 5));
        assert!(!p.roll(Some(0), -5.0) && p.roll(Some(0), 0.2)); assert_eq!(p.to_x[0], 1.0); for _ in 0..200 { p.roll(Some(0), 10.0); } assert_eq!((p.to_x[0], p.cols[0]), (2001.0, 8)); while p.roll(Some(0), 40.0) {} assert_eq!(p.cols[0], 33); while p.roll(Some(0), -40.0) {} assert_eq!((p.to_x[0], p.cols[0]), (0.0, 6)); p.cols[0] = 5;
        assert!(p.hover(0, 3) && !p.hover(0, 3) && !p.hover(5, 0)); assert_eq!(p.to_x[0], 0.0);
    }
    #[test] fn the_wheel_moves_no_row_sideways() {
        let r = |t: &str| Row { title: t.into(), items: (0..30).map(|n| Item { id: format!("{t}{n}"), ..Item::default() }).collect(), ..Row::default() };
        let mut p = Page::new(View::Home, ""); p.refresh(None, vec![r("a"), r("b"), r("c"), r("d")], None);
        // The pointer lay on cards at the right end of their rows.
        p.hover(1, 6); p.hover(2, 5); p.turn(2, 1); let x = p.to_x.clone();
        for _ in 0..9 { p.wheel(1); } assert!(!p.wheel(1) && p.to_y > 0.0); assert_eq!(p.to_x, x);
        for _ in 0..9 { p.wheel(-1); } assert_eq!((p.to_y, p.row, &p.to_x), (0.0, 0, &x)); assert!(!p.wheel(-1));
        p.step(Key::Down); assert_eq!((p.row, &p.to_x), (1, &x)); p.step(Key::Right); assert!(p.to_x[1] > 0.0);
    }
    #[test] fn typing_and_results() {
        let mut s = Search::default();
        assert_eq!(keys().chars().count() % KEY_COLS, 0);
        assert_eq!(s.step(Key::Ok), Did::Typed); assert_eq!(s.text, "a");
        s.results(0, vec![Item::default()]); assert!(s.hits.is_empty());
        s.results(1, vec![Item::default(); 7]);
        for _ in 0..KEY_COLS { s.step(Key::Right); } assert_eq!(s.hit, Some(0));
        s.step(Key::Right); s.step(Key::Down); assert_eq!(s.hit, Some(6)); assert_eq!(s.step(Key::Down), Did::Nothing);
        assert_eq!(s.step(Key::Ok), Did::Open);
        s.step(Key::Left); s.step(Key::Left); assert_eq!(s.hit, None);
        assert_eq!(Search::default().step(Key::Up), Did::Leave);
        s.key = 41; s.step(Key::Ok); assert_eq!(s.text, ""); assert_eq!(s.step(Key::Ok), Did::Nothing);
        // Above the keys lies the button that empties the line, but only if there is something in it.
        s.key = 2; s.step(Key::Ok); s.step(Key::Ok); assert_eq!(s.step(Key::Up), Did::Moved); assert_eq!((s.text.as_str(), s.key), ("cc", CLEAR));
        s.step(Key::Down); assert_eq!(s.key, KEY_COLS - 1); s.step(Key::Up); assert_eq!(s.step(Key::Ok), Did::Typed); assert_eq!(s.text, ""); assert_eq!(s.step(Key::Up), Did::Leave);
    }
}
