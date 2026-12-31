//! "Überrasch mich": a few questions, then one title from the library.
use crate::lang::tr;
use crate::{gfx::*, jellyfin::*, page::{Act, LEFT}, settings::{accent, bg}, ui::*, App, Hit, Key};
use std::time::Instant;

pub const ASK: [(&str, &[&str]); 5] = [
    ("Was soll es sein?", &["Ein Film", "Eine Serie", "Egal"]),
    ("Wonach ist dir?", &["Lustig", "Spannend", "Fantastisch", "Gefühlvoll", "Gruselig", "Für alle", "Etwas lernen", "Egal"]),
    ("Wie viel Zeit hast du?", &["Bis 90 Minuten", "Bis 2 Stunden", "Den ganzen Abend"]),
    ("Kennst du es schon?", &["Etwas Neues", "Nochmal ansehen", "Egal"]),
    ("Aus welcher Zeit?", &["Aktuelles", "2000 bis 2015", "Klassiker", "Egal"]),
];
pub const THEN: [&str; 4] = ["Ansehen", "Etwas anderes", "Mehr dazu", "Neue Fragen"];
const MOODS: [&[&str]; 6] = [&["komödie", "comedy", "comédie", "comedia", "commedia", "komedie"], &["thriller", "krimi", "crime", "action", "mystery", "policier", "policíac", "crimen", "giallo", "misdaad", "acción", "azione", "actie", "misterio", "mistero"], &["fiction", "sci-fi", "fantasy", "abenteuer", "adventure", "ficción", "fantas", "aventur", "avventur", "avontuur"], &["drama", "romanze", "romance", "liebe", "musik", "music", "roman", "sentimental", "musique", "música", "muziek"], &["horror", "grusel", "horreur", "épouvante", "terror", "orrore"], &["famil", "animation", "kinder", "kids", "famigl", "gezin", "animación", "animazione", "animatie"]];

#[derive(Default)]
pub struct Surprise { pub step: usize, pub at: usize, answers: [usize; 5], pub pick: Option<Item>, exact: bool, shown: Vec<String>, since: Option<Instant> }
#[derive(PartialEq, Debug)]
pub enum Did { Nothing, Moved, Close, Pick, Then(usize) }

fn year(i: &Item) -> i32 { i.badges.get(..4).and_then(|y| y.parse().ok()).unwrap_or(0) }
/// Whether a title answers question `n`.
fn suits(i: &Item, n: usize, a: usize) -> bool {
    let g = i.genres.to_lowercase();
    match (n, a) {
        (0, 0) => i.kind == Kind::Movie, (0, 1) => i.kind == Kind::Series, (0, _) => matches!(i.kind, Kind::Movie | Kind::Series),
        (1, 6) => g.contains("dokument") || g.contains("documenta"), (1, a) => MOODS.get(a).is_none_or(|m| m.iter().any(|w| g.contains(w))),
        (2, a) => i.kind != Kind::Movie || a > 1 || (i.runtime_ms > 0 && i.runtime_ms <= [92, 122][a] * 60_000),
        (3, 0) => !i.played, (3, 1) => i.played,
        (4, 0) => year(i) > 2015, (4, 1) => (2000..=2015).contains(&year(i)), (4, 2) => (1..2000).contains(&year(i)),
        _ => true,
    }
}
/// One title, better rated ones more often. When nothing fits, the later questions count less than the earlier ones.
fn choose(all: &[Item], answers: &[usize; 5], shown: &[String], mut rnd: u64) -> Option<(Item, bool)> {
    for keep in (1..=5).rev() {
        let l: Vec<&Item> = all.iter().filter(|i| !shown.contains(&i.id) && (0..keep).all(|n| suits(i, n, answers[n]))).collect();
        if l.is_empty() { continue; }
        let w = |i: &Item| { let r = i.crowd.unwrap_or(5.5).clamp(2.0, 10.0); ((r - 1.5).powi(2) * 10.0) as u64 + 1 };
        rnd %= l.iter().map(|i| w(i)).sum::<u64>();
        for i in &l { if rnd < w(i) { return Some(((*i).clone(), keep == 5)); } rnd -= w(i); }
    }
    None
}
fn dice() -> u64 { let mut b = [0u8; 8]; if let Ok(mut f) = std::fs::File::open("/dev/urandom") { let _ = std::io::Read::read_exact(&mut f, &mut b); } u64::from_le_bytes(b) }
impl Surprise {
    /// The time matters for films only.
    fn next(&self, from: usize) -> usize { if from == 1 && self.answers[0] == 1 { 3 } else { from + 1 } }
    fn before(&self) -> usize { if self.step == 3 && self.answers[0] == 1 { 1 } else { self.step - 1 } }
    fn options(&self) -> &'static [&'static str] { ASK.get(self.step).map_or(&THEN, |a| a.1) }
    pub fn key(&mut self, k: Key) -> Did {
        let n = self.options().len(); let done = self.step >= ASK.len(); let line = if done { n } else { 4 };
        match k {
            Key::Left if self.at > 0 => self.at -= 1, Key::Right if self.at + 1 < n => self.at += 1,
            Key::Up if self.at >= line => self.at -= line, Key::Down if self.at / line < (n - 1) / line => self.at = (self.at + line).min(n - 1),
            Key::Back if self.step == 0 || done => return Did::Close,
            Key::Back => { self.step = self.before(); self.at = self.answers[self.step]; self.since = None; }
            Key::Ok | Key::Play | Key::Toggle if done => return if self.at == 3 { *self = Surprise::default(); Did::Moved } else { Did::Then(self.at) },
            Key::Ok => { self.answers[self.step] = self.at; self.step = self.next(self.step); self.at = 0; self.since = None; if self.step >= ASK.len() { return Did::Pick; } }
            _ => return Did::Nothing,
        }
        Did::Moved
    }
    pub fn draw_from(&mut self, all: &[Item]) {
        let mut r = choose(all, &self.answers, &self.shown, dice());
        // Seen them all: start over.
        if r.is_none() && !self.shown.is_empty() { self.shown.clear(); r = choose(all, &self.answers, &[], dice()); }
        self.exact = r.as_ref().is_some_and(|r| r.1); self.pick = r.map(|r| r.0); if let Some(i) = &self.pick { self.shown.push(i.id.clone()); } self.since = None; self.at = 0;
    }
}
impl App {
    pub fn surprise_key(&mut self, k: Key) {
        let Some(x) = &mut self.surprise else { return };
        match x.key(k) {
            Did::Close => { self.surprise = None; self.page_at = Instant::now(); }
            Did::Pick | Did::Then(1) => x.draw_from(&self.index.items),
            Did::Then(n) => if let Some(i) = x.pick.clone() { self.surprise = None; if n == 0 && i.kind == Kind::Movie { self.act(Act::Play, i); } else { self.open(i, false); } },
            _ => {}
        }
    }
    pub fn draw_surprise(&mut self) {
        let Some(mut x) = self.surprise.take() else { return };
        let t = since(*x.since.get_or_insert_with(Instant::now), 0.35); if t < 1.0 { self.moving = true; }
        self.hits.clear(); self.g.rect(0, 0, W, H, bg());
        let up = ((1.0 - t) * 40.0) as i32; let c = fade(WHITE, t);
        if let Some((ask, options)) = ASK.get(x.step) {
            self.g.print(tr(ask), W / 2, 300 + up, 66, true, c, 1);
            for n in 0..ASK.len() { let on = n <= x.step; self.g.round(box_at(W / 2 - 110 + n as i32 * 46, 214, 34, 8), 4, fade(if on { accent() } else { glass(50) }, 1.0)); }
            for (r, line) in options.chunks(4).enumerate() {
                let w = 330; let x0 = (W - (line.len() as i32 * (w + 30) - 30)) / 2;
                for (k, name) in line.iter().enumerate() {
                    let n = r * 4 + k; let l = self.lift((13, x.step, n), n == x.at); let d = box_at(x0 + k as i32 * (w + 30), 470 + r as i32 * 170 + up, w, 136);
                    self.g.zoom(d, 1.0 + 0.06 * l); if l > 0.0 { self.g.shadow(d, 0.5 * l); } self.g.lit_pane(d, 34, lit(l), l, t); self.g.print(tr(name), d.x + w / 2, d.y + 48, 33, true, fade(ink_on(l), t), 1); self.g.zoom(d, 1.0);
                    self.hits.push((d, Hit::Pick(n)));
                }
            }
            self.g.print(tr("Zurück geht eine Frage zurück"), W / 2, 930, 24, false, DIM, 1);
        } else if let Some(i) = x.pick.clone() {
            self.draw_back(Some(&i), 1.0);
            self.g.print(if x.exact { tr("Wie wäre es damit?") } else { tr("Genau passend war nichts da. Wie wäre es damit?") }, LEFT, 110, 32, true, fade(WHITE, 0.8 * t), 0);
            self.draw_name(&i, 470 + up);
            self.g.print(&crate::lang::genres(&i.genres), LEFT, 496 + up, 32, true, c, 0); let b = self.g.cut(&i.badges, 26, false, 1500); self.g.print(&b, LEFT, 544 + up, 26, false, fade(DIM, t), 0);
            let (text, come) = self.told(&i); self.g.paragraph(&text, LEFT, 594 + up, 27, 980, 4 * 36 + 8, fade(WHITE, 0.9 * t * come));
            let mut at = LEFT; for (n, name) in THEN.iter().enumerate() { at += self.pill_button((13, 9, n), at, 800, [Icon::Play, Icon::Restart, Icon::Info, Icon::Tune][n], tr(name), n == x.at, false, Hit::Pick(n), t) + 20; }
        } else {
            self.g.print(tr("In deiner Bibliothek ist dafür noch nichts"), W / 2, 420, 44, true, c, 1);
            for (n, name) in THEN.iter().enumerate().skip(3) { x.at = n; self.pill_button((13, 9, n), W / 2 - 130, 560, Icon::Tune, tr(name), true, false, Hit::Pick(n), t); }
        }
        self.surprise = Some(x);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn i(id: &str, kind: Kind, genres: &str, mins: i64, year: &str, played: bool) -> Item { Item { id: id.into(), kind, genres: genres.into(), runtime_ms: mins * 60_000, badges: format!("{year}   ·   x"), played, ..Item::default() } }
    #[test] fn choosing() {
        let l = [i("a", Kind::Movie, "Komödie", 85, "2020", false), i("b", Kind::Movie, "Komödie", 150, "2020", false), i("c", Kind::Series, "Drama", 45, "1990", true), i("d", Kind::Collection, "Komödie", 80, "2020", false)];
        let pick = |a, shown: &[String], r| choose(&l, &a, shown, r).map(|x| (x.0.id, x.1));
        for r in 0..50 { assert_eq!(pick([0, 0, 0, 0, 0], &[], r), Some(("a".into(), true))); assert_eq!(pick([1, 3, 2, 1, 2], &[], r), Some(("c".into(), true))); }
        // Nothing short and funny is left: the next best thing.
        assert_eq!(pick([0, 0, 0, 0, 0], &["a".into()], 3), Some(("b".into(), false))); assert_eq!(pick([1, 0, 0, 0, 0], &["c".into()], 3), None);
    }
    #[test] fn questions() {
        let mut x = Surprise::default(); x.key(Key::Right); assert_eq!(x.key(Key::Ok), Did::Moved); x.key(Key::Down); assert_eq!((x.step, x.at), (1, 4)); x.key(Key::Ok);
        assert_eq!(x.step, 3); x.key(Key::Back); assert_eq!((x.step, x.at), (1, 4)); x.key(Key::Ok); x.key(Key::Ok); assert_eq!(x.key(Key::Ok), Did::Pick); assert_eq!(x.key(Key::Back), Did::Close);
    }
}
