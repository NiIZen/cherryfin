//! "Dein Jahr": what was watched, told in a few full-screen pages. Only reads; nothing leaves the house.
use crate::lang::{tf, tr};
use crate::{about::MONTHS, dl::*, discover::{place, seconds}, gfx::*, jellyfin::*, log, page::LEFT, settings::{accent, bg}, ui::*, App, Hit, How, Key, Msg};

use std::{collections::HashMap, time::Instant};

const WEEK: [&str; 7] = ["Donnerstag", "Freitag", "Samstag", "Sonntag", "Montag", "Dienstag", "Mittwoch"];
#[derive(Clone)]
pub struct Play { item: Item, day: i64, time: i64, at: i64 }
#[derive(Default, Clone)]
struct Year { films: Vec<Item>, episodes: usize, mins: i64, months: [i64; 12], week: [i64; 7], series: Vec<(Item, usize, i64)>, genres: Vec<(String, i64)>, people: Vec<(Item, usize)>, longest: Option<Item>, big: Option<(i64, i64)>, first: Option<(i64, Item)>, last: Option<(i64, Item)>, oldest: Option<Item>, late: usize }
#[derive(Default)]
pub struct Review { plays: Option<Vec<Play>>, years: Vec<i64>, at: usize, slide: usize, slides: Vec<Slide>, year: Year, since: Option<Instant>, error: String }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Slide { Hello, Time, Months, Series, Genres, People, Records, Films }

fn year_of(d: i64) -> i64 { day(d)[..4].parse().unwrap_or(0) }
fn month_of(d: i64) -> usize { day(d)[5..7].parse::<usize>().unwrap_or(1) - 1 }
fn date(d: i64) -> String { let t = day(d); tf("{}. {}", &[&t[8..].trim_start_matches('0'), &crate::lang::tr(MONTHS[month_of(d)])]) }
/// 1234567 as "1.234.567".
fn dots(n: i64) -> String { let t = n.to_string(); let mut o = String::new(); for (i, c) in t.chars().enumerate() { if i > 0 && (t.len() - i) % 3 == 0 { o.push(crate::lang::group()); } o.push(c); } o }
fn long(mins: i64) -> String { if mins >= 600 { tf("{} Std.", &[&(dots((mins + 30) / 60))]) } else if mins >= 60 { tf("{} Std. {} Min.", &[&(mins / 60), &(mins % 60)]) } else { tf("{} Min.", &[&mins]) } }
fn count(n: usize, one: &str, many: &str) -> String { format!("{} {}", dots(n as i64), if n == 1 { one } else { many }) }

/// Everything ever watched, with the time it last ran. Whole seasons ticked off at once were not watched just then and are left out.
pub fn history(c: &Client) -> Result<Vec<Play>, String> {
    let v = c.get(&format!("/Items?userId={}&recursive=true&includeItemTypes=Movie,Episode&isPlayed=true&fields=Genres&enableTotalRecordCount=false&enableImageTypes=Primary,Backdrop,Logo", c.user))?;
    let mut l: Vec<Play> = v["Items"].as_array().into_iter().flatten().filter_map(|x| { let at = seconds(x["UserData"]["LastPlayedDate"].as_str()?)?; let (day, t) = place(at); let (h, m) = t.split_once(':')?; Some(Play { item: parse_item(x), day, time: h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?, at }) }).collect();
    let all = l.len(); l = honest(l);
    // Who played in the films of the last years.
    let since = l.iter().map(|p| year_of(p.day)).max().unwrap_or(0) - 1;
    let ids: Vec<String> = l.iter().filter(|p| p.item.kind == Kind::Movie && year_of(p.day) >= since).map(|p| p.item.id.clone()).take(400).collect();
    let mut cast: HashMap<String, Vec<Item>> = HashMap::new();
    for part in ids.chunks(60) { if let Ok(v) = c.get(&format!("/Items?userId={}&ids={}&fields=People&enableTotalRecordCount=false", c.user, part.join(","))) { for x in v["Items"].as_array().into_iter().flatten() { cast.insert(s(x, "Id"), x["People"].as_array().into_iter().flatten().filter(|p| p["Type"] == "Actor").take(8).map(person).collect()); } } }
    for p in &mut l { if let Some(c) = cast.remove(&p.item.id) { p.item.people = c; } }
    log!("review: {} of {all} titles count", l.len()); Ok(l)
}
fn honest(mut l: Vec<Play>) -> Vec<Play> {
    l.sort_by_key(|p| p.at); let t: Vec<i64> = l.iter().map(|p| p.at).collect();
    let bulk = |n: usize| { let a = t.partition_point(|x| *x < t[n] - 120); let b = t.partition_point(|x| *x <= t[n] + 120); b - a >= 4 };
    l.into_iter().enumerate().filter(|(n, _)| !bulk(*n)).map(|x| x.1).collect()
}
fn sum(plays: &[Play], y: i64, library: &[Item]) -> Year {
    let mut o = Year::default(); let mut series: HashMap<String, (Item, usize, i64)> = HashMap::new(); let mut genres: HashMap<String, i64> = HashMap::new(); let mut people: HashMap<String, (Item, usize)> = HashMap::new(); let mut by_day: HashMap<i64, i64> = HashMap::new();
    for p in plays.iter().filter(|p| year_of(p.day) == y) {
        let (i, m) = (&p.item, p.item.runtime_ms / 60_000);
        o.mins += m; o.months[month_of(p.day)] += m; o.week[p.day.rem_euclid(7) as usize] += m; *by_day.entry(p.day).or_default() += m;
        if !(300..1380).contains(&p.time) { o.late += 1; }
        if o.first.is_none() { o.first = Some((p.day, i.clone())); } o.last = Some((p.day, i.clone()));
        let own = library.iter().find(|x| x.id == i.series);
        for g in if i.kind == Kind::Episode { own.map_or("", |x| x.genres.as_str()) } else { i.genres.as_str() }.split(", ").filter(|g| !g.is_empty()) { *genres.entry(g.into()).or_default() += m; }
        if i.kind == Kind::Episode {
            o.episodes += 1; let e = series.entry(i.series.clone()).or_insert_with(|| (own.cloned().unwrap_or(Item { id: i.series.clone(), title: i.title.clone(), poster_of: i.series.clone(), backdrop_of: i.backdrop_of.clone(), kind: Kind::Series, ..Item::default() }), 0, 0)); e.1 += 1; e.2 += m;
        } else {
            if o.longest.as_ref().is_none_or(|l| l.runtime_ms < i.runtime_ms) { o.longest = Some(i.clone()); }
            let born = |i: &Item| i.badges.get(..4).and_then(|y| y.parse::<i64>().ok()).unwrap_or(9999); if o.oldest.as_ref().is_none_or(|l| born(i) < born(l)) { o.oldest = Some(i.clone()); }
            for a in &i.people { people.entry(a.id.clone()).or_insert_with(|| (a.clone(), 0)).1 += 1; }
            o.films.push(i.clone());
        }
    }
    o.series = series.into_values().collect(); o.series.sort_by(|a, b| (b.2, &a.0.title).cmp(&(a.2, &b.0.title))); o.series.truncate(5);
    o.genres = genres.into_iter().collect(); o.genres.sort_by(|a, b| (b.1, &a.0).cmp(&(a.1, &b.0))); o.genres.truncate(6);
    o.people = people.into_values().filter(|p| p.1 > 1).collect(); o.people.sort_by(|a, b| (b.1, &a.0.title).cmp(&(a.1, &b.0.title))); o.people.truncate(6);
    o.big = by_day.into_iter().max_by_key(|d| (d.1, -d.0)); o
}
impl Review {
    pub fn fill(&mut self, r: Result<Vec<Play>, String>, library: &[Item]) {
        match r { Err(e) => self.error = e, Ok(l) => {
            self.years = l.iter().map(|p| year_of(p.day)).filter(|y| *y > 1990).collect(); self.years.sort_unstable(); self.years.dedup(); self.years.reverse();
            // In the first weeks of a year the last one is the interesting one.
            let t = days_now(); self.at = if self.years.len() > 1 && self.years[0] == year_of(t) && month_of(t) == 0 { 1 } else { 0 };
            self.plays = Some(l); self.turn(library);
        } }
    }
    fn turn(&mut self, library: &[Item]) {
        let Some(l) = &self.plays else { return }; let y = &mut self.year;
        *y = self.years.get(self.at).map(|n| sum(l, *n, library)).unwrap_or_default();
        self.slides = [(Slide::Hello, true), (Slide::Time, y.mins > 0), (Slide::Months, y.mins > 0), (Slide::Series, !y.series.is_empty()), (Slide::Genres, y.genres.len() > 1), (Slide::People, y.people.len() > 2), (Slide::Records, y.mins > 0), (Slide::Films, !y.films.is_empty())].into_iter().filter(|s| s.1).map(|s| s.0).collect();
        self.slide = self.slide.min(self.slides.len() - 1); self.since = None;
    }
    /// False when it should close.
    pub fn key(&mut self, k: Key, library: &[Item]) -> bool {
        match k {
            Key::Back => return false,
            Key::Right | Key::Ok | Key::Play | Key::Toggle => if self.slide + 1 < self.slides.len() { self.slide += 1; self.since = None; } else if k == Key::Ok { return false; },
            Key::Left if self.slide > 0 => { self.slide -= 1; self.since = None; }
            Key::Up if self.at + 1 < self.years.len() => { self.at += 1; self.turn(library); } Key::Down if self.at > 0 => { self.at -= 1; self.turn(library); }
            _ => {}
        }
        true
    }
}
fn days_now() -> i64 { place(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)).0 }

impl App {
    pub fn review_open(&mut self) { self.fill_index(); self.review = Some(Review::default()); self.fetch(|c| Ok(Msg::Review(history(c)))); }
    pub fn review_key(&mut self, k: Key) { let Some(mut r) = self.review.take() else { return }; if r.key(k, &self.index.items) { self.review = Some(r); } else { self.page_at = Instant::now(); } }
    fn poster(&mut self, i: &Item, d: Rect, a: f32) {
        let (id, of) = (format!("y{}", i.poster_of), i.poster_of.clone()); let (w, h) = (220, 330);
        match self.picture(&id, || format!("/Items/{of}/Images/Primary?fillWidth={w}&fillHeight={h}&quality=85&format=Jpg"), How::Card(w, h, 16.0)) { Some(t) => self.g.tex(t, d, a), None => self.g.round(d, 16, fade(glass(26), a)) }
    }
    pub fn draw_review(&mut self) {
        let Some(mut r) = self.review.take() else { return };
        let t = since(*r.since.get_or_insert_with(Instant::now), 1.1); if t < 1.0 { self.moving = true; }
        self.hits.clear(); self.g.rect(0, 0, W, H, bg()); self.hits.push((box_at(0, 0, W / 3, H), Hit::Turn(false))); self.hits.push((box_at(W / 3, 0, W - W / 3, H), Hit::Turn(true)));
        // Parts arrive one after another.
        let come = |n: f32| crate::motion::ramp(t, 0.06 * n, 0.06 * n + 0.4); let up = |n: f32| ((1.0 - come(n)) * 36.0) as i32;
        if r.plays.is_none() || r.years.is_empty() {
            let m = if !r.error.is_empty() { crate::lang::l(&r.error) } else if r.plays.is_none() { tr("Dein Jahr wird zusammengestellt …").into() } else { tr("Noch hast du hier nichts zu Ende geschaut").into() };
            self.g.print(&m, W / 2, 500, 44, true, WHITE, 1); self.review = Some(r); return;
        }
        let y = r.year.clone(); let n = r.years[r.at]; let slide = r.slides[r.slide];
        let back = match slide { Slide::Hello | Slide::Time => y.series.first().map(|s| s.0.clone()).filter(|s| !s.backdrop_of.is_empty()).or(y.films.last().cloned()), Slide::Records => y.longest.clone(), _ => None };
        if let Some(b) = &back { self.draw_back(Some(b), if slide == Slide::Hello { 1.0 } else { 0.0 }); }
        let head = |s: &mut Self, t: &str, sub: &str| { s.g.print(t, LEFT, 130 + up(0.0), 60, true, fade(WHITE, come(0.0)), 0); if !sub.is_empty() { s.g.print(sub, LEFT, 214 + up(1.0), 30, false, fade(DIM, come(1.0)), 0); } };
        match slide {
            Slide::Hello => {
                self.g.print(tr("Dein Jahr"), LEFT, 400 + up(0.0), 60, true, fade(WHITE, come(0.0)), 0); self.g.print(&n.to_string(), LEFT, 460 + up(1.0), 200, true, fade(WHITE, come(1.0)), 0);
                self.g.print(&tf("{} und {}", &[&(count(y.films.len(), tr("Film"), tr("Filme"))), &count(y.episodes, tr("Folge"), tr("Folgen"))]), LEFT, 720 + up(3.0), 38, true, fade(WHITE, come(3.0)), 0);
                let more = match (r.at + 1 < r.years.len(), r.at > 0) { (true, true) => tf("Hoch: {}  ·  Runter: {}", &[&(r.years[r.at + 1]), &(r.years[r.at - 1])]), (true, _) => tf("Hoch: {}", &[&(r.years[r.at + 1])]), (_, true) => tf("Runter: {}", &[&(r.years[r.at - 1])]), _ => String::new() };
                self.g.print(&more, LEFT, 786, 26, false, fade(DIM, come(4.0)), 0);
            }
            Slide::Time => {
                let k = crate::motion::ramp(t, 0.0, 0.9); let h = (y.mins + 30) / 60;
                self.g.print(tr("So lange lief etwas"), LEFT, 290 + up(0.0), 44, true, fade(WHITE, 0.85 * come(0.0)), 0);
                self.g.print(&if h > 0 { dots((h as f32 * k) as i64) } else { y.mins.to_string() }, LEFT, 340, 240, true, WHITE, 0); self.g.print(if h == 1 { tr("Stunde") } else if h > 0 { tr("Stunden") } else { tr("Minuten") }, LEFT + 6, 626, 60, true, WHITE, 0);
                let d = y.mins as f32 / 1440.0; let text = if d >= 1.5 { tf("Das sind {} Tage am Stück.", &[&crate::lang::decimal(&format!("{d:.1}"))]) } else { tr("Du hast dir gut ausgesucht, was sich lohnt.").into() };
                self.g.print(&text, LEFT, 730 + up(5.0), 36, false, fade(WHITE, 0.85 * come(5.0)), 0);
            }
            Slide::Months => {
                let best = (0..12).max_by_key(|m| (y.months[*m], 12 - *m)).unwrap_or(0); let wd = (0..7).max_by_key(|d| y.week[*d]).unwrap_or(0);
                head(self, &tf("Im {} lief am meisten", &[&tr(MONTHS[best])]), &tf("Stunden je Monat. Dein stärkster Wochentag ist der {}.", &[&tr(WEEK[wd])]));
                let (base, tall, step) = (900, 520, WIDE_ALL / 12); self.g.rect(LEFT, base, WIDE_ALL, 2, glass(40));
                for m in 0..12 { let k = come(1.0 + m as f32 * 0.6); let h = (y.months[m] as f32 / y.months[best].max(1) as f32 * tall as f32 * k) as i32; let x = LEFT + m as i32 * step + (step - 76) / 2;
                    let c = if m == best { accent() } else { fade(accent(), 0.38) };
                    if h > 0 { let h = h.max(10); self.g.clip(Some(box_at(x, base - h, 76, h))); self.g.round(box_at(x, base - h, 76, h + 12), 8, c); self.g.clip(None); }
                    if m == best { self.g.print(&long(y.months[m]), x + 38, base - h - 48, 28, true, fade(WHITE, k), 1); }
                    let name: String = tr(MONTHS[m]).chars().take(3).collect(); self.g.print(&name, x + 38, base + 18, 26, m == best, if m == best { WHITE } else { DIM }, 1); }
            }
            Slide::Series => {
                head(self, &tf("Deine Serie: {}", &[&self_cut(&y.series[0].0.title)]), tr("Nach gesehener Zeit"));
                let (mut x, w0) = (LEFT, 400); for (k, (i, e, m)) in y.series.iter().enumerate() { let w = if k == 0 { w0 } else { 280 }; let h = w * 3 / 2; let c = come(1.0 + k as f32); let d = box_at(x, 300 + 600 - h + up(1.0 + k as f32), w, h); self.g.shadow(d, 0.5 * c); self.poster(i, d, c);
                    let t = self.g.cut(&i.title, 27, true, w); self.g.print(&t, x, 918, 27, true, fade(WHITE, c), 0); self.g.print(&format!("{}  ·  {}", count(*e, tr("Folge"), tr("Folgen")), long(*m)), x, 956, 23, false, fade(DIM, c), 0); x += w + 50; }
            }
            Slide::Genres => {
                head(self, &tf("Am liebsten {}", &[&crate::lang::genre(&y.genres[0].0)]), tr("Nach gesehener Zeit. Ein Titel kann in mehreren Genres zählen."));
                for (k, (g, m)) in y.genres.iter().enumerate() { let c = come(1.0 + k as f32); let top = 320 + k as i32 * 104; self.g.print(&crate::lang::genre(g), LEFT, top, 34, k == 0, fade(WHITE, c), 0);
                    let w = ((*m as f32 / y.genres[0].1.max(1) as f32) * 1020.0 * c) as i32; let (x, h) = (LEFT + 430, 34); self.g.clip(Some(box_at(x, top + 6, w.max(6), h))); self.g.round(box_at(x - 12, top + 6, w.max(6) + 12, h), 8, if k == 0 { accent() } else { fade(accent(), 0.38) }); self.g.clip(None);
                    self.g.print(&long(*m), x + w.max(6) + 22, top + 4, 28, true, fade(WHITE, 0.85 * c), 0); }
            }
            Slide::People => {
                head(self, &tf("{} war oft bei dir", &[&(y.people[0].0.title)]), tr("In so vielen Filmen des Jahres"));
                for (k, (p, n)) in y.people.iter().enumerate() { let c = come(1.0 + k as f32); let d = box_at(LEFT + k as i32 * 298, 400 + up(1.0 + k as f32), 250, 250); let id = p.id.clone();
                    let pic = if p.still { self.picture(&format!("Y{id}"), || format!("/Items/{id}/Images/Primary?fillWidth=250&fillHeight=250&quality=85&format=Jpg"), How::Card(250, 250, 125.0)) } else { None };
                    match pic { Some(t) => self.g.tex(t, d, c), None => { self.g.round(d, 125, fade(glass(28), c)); let l: String = p.title.chars().take(1).collect(); self.g.print(&l, d.x + 125, d.y + 78, 76, true, fade(WHITE, 0.6 * c), 1); } }
                    let t = self.g.cut(&p.title, 28, true, 270); self.g.print(&t, d.x + 125, 676, 28, true, fade(WHITE, c), 1); self.g.print(&count(*n, tr("Film"), tr("Filme")), d.x + 125, 716, 25, false, fade(DIM, c), 1); }
            }
            Slide::Records => {
                head(self, tr("Was in Erinnerung bleibt"), "");
                let mut l: Vec<(String, String, String)> = vec![];
                if let Some((d, m)) = y.big { l.push((tr("Dein längster Tag").into(), date(d), tf("{} an einem Tag", &[&long(m)]))); }
                if let Some(i) = &y.longest { l.push((tr("Der längste Film").into(), i.title.clone(), long(i.runtime_ms / 60_000))); }
                if let Some(i) = y.oldest.as_ref().filter(|i| i.badges.get(..4).is_some_and(|y| y.parse::<i64>().is_ok())) { l.push((tr("Der älteste Film").into(), i.title.clone(), tf("aus dem Jahr {}", &[&(&i.badges[..4])]))); }
                if let Some((d, i)) = &y.first { l.push((tr("Damit fing es an").into(), i.title.clone(), date(*d))); }
                if let Some((d, i)) = y.last.as_ref().filter(|_| y.films.len() + y.episodes > 1) { l.push((if n == year_of(days_now()) { tr("Zuletzt gesehen") } else { tr("Damit hörte es auf") }.into(), i.title.clone(), date(*d))); }
                if y.late > 0 { l.push((tr("Nach 23 Uhr begonnen").into(), if y.late == 1 { tr("1-mal").to_string() } else { tf("{}-mal", &[&y.late]) }, tr("Hoffentlich hast du ausgeschlafen").into())); }
                for (k, (a, b, c)) in l.iter().enumerate() { let e = come(1.0 + k as f32); let d = box_at(LEFT + (k as i32 % 3) * 598, 290 + (k as i32 / 3) * 300 + up(1.0 + k as f32), 564, 264); self.g.pane(d, 28, Color { r: 40, g: 40, b: 46, a: 215 }, e);
                    self.g.print(a, d.x + 32, d.y + 34, 26, true, fade(DIM, e), 0); let b = self.g.cut(b, 40, true, 500); self.g.print(&b, d.x + 32, d.y + 92, 40, true, fade(WHITE, e), 0); self.g.print(c, d.x + 32, d.y + 166, 28, false, fade(WHITE, 0.8 * e), 0); }
            }
            Slide::Films => {
                head(self, &tf("{} in {}", &[&(count(y.films.len(), tr("Film"), tr("Filme"))), &n]), if y.films.len() > 24 { tr("Die letzten 24") } else { "" });
                for (k, i) in y.films.iter().rev().take(24).enumerate() { let c = come(1.0 + k as f32 * 0.35); let d = box_at(LEFT + (k as i32 % 12) * 148, 300 + (k as i32 / 12) * 250 + up(1.0 + k as f32 * 0.35), 132, 198); self.poster(i, d, c); }
                self.g.print(tr("Gezählt wird, wann ein Titel zuletzt lief. Wer etwas zweimal sah, findet es nur einmal."), LEFT, 900, 24, false, fade(DIM, come(8.0)), 0);
            }
        }
        let k = r.slides.len() as i32; for m in 0..k { self.g.round(box_at(W / 2 - k * 23 + m * 46, 1016, 34, 8), 4, if m as usize <= r.slide { accent() } else { glass(50) }); }
        self.review = Some(r);
    }
}
const WIDE_ALL: i32 = 1760;
fn self_cut(t: &str) -> String { if t.chars().count() > 34 { t.chars().take(33).collect::<String>().trim_end().to_string() + "…" } else { t.into() } }

#[cfg(test)]
mod tests {
    use crate::discover::days;
    use super::*;
    fn p(id: &str, y: i64, m: i64, d: i64, min: i64, mins: i64, series: &str) -> Play { let day = days(y, m, d); Play { item: Item { id: id.into(), title: id.into(), runtime_ms: mins * 60_000, series: series.into(), kind: if series.is_empty() { Kind::Movie } else { Kind::Episode }, genres: "Drama".into(), badges: "1999   ·   x".into(), people: vec![Item { id: "a".into(), title: "A".into(), ..Item::default() }], ..Item::default() }, day, time: min, at: day * 86_400 + min * 60 } }
    #[test] fn adding_up() {
        let lib = [Item { id: "s".into(), title: "Serie".into(), kind: Kind::Series, genres: "Krimi, Drama".into(), ..Item::default() }];
        let l = [p("f", 2026, 3, 1, 1200, 120, ""), p("g", 2026, 3, 1, 1390, 90, ""), p("e1", 2026, 5, 4, 1200, 50, "s"), p("e2", 2026, 5, 5, 1200, 50, "s"), p("old", 2025, 5, 5, 1200, 50, "")];
        let y = sum(&l, 2026, &lib);
        assert_eq!((y.films.len(), y.episodes, y.mins, y.months[2], y.months[4], y.late), (2, 2, 310, 210, 100, 1)); assert_eq!(y.big, Some((days(2026, 3, 1), 210)));
        assert_eq!((y.series[0].0.title.as_str(), y.series[0].1, y.series[0].2), ("Serie", 2, 100)); assert_eq!(y.genres, [("Drama".to_string(), 310), ("Krimi".into(), 100)]); assert_eq!((y.people[0].1, y.longest.unwrap().id.as_str()), (2, "f"));
        let mut r = Review::default(); r.fill(Ok(l.to_vec()), &lib); assert_eq!(r.years, [2026, 2025]); assert!(r.slides.contains(&Slide::Genres) && !r.slides.contains(&Slide::People)); r.key(Key::Up, &lib); assert_eq!((r.years[r.at], r.slides.contains(&Slide::Series)), (2025, false)); assert!(!r.key(Key::Back, &lib));
    }
    #[test] fn ticked_off() { let mut l: Vec<Play> = (0..6).map(|n| Play { at: 1000 + n, ..p("x", 2026, 1, 1, 0, 40, "s") }).collect(); l.push(Play { at: 90_000, ..p("y", 2026, 1, 2, 0, 40, "") }); assert_eq!(honest(l).iter().map(|p| p.item.id.as_str()).collect::<Vec<_>>(), ["y"]); }
    #[test] fn words() { assert_eq!((dots(1234567), long(45), long(125), long(6000), date(days(2026, 3, 9))), ("1.234.567".into(), "45 Min.".into(), "2 Std. 5 Min.".into(), "100 Std.".into(), "9. März".into())); }
}
