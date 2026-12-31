//! Finding a scene by what is said in it. The text subtitles of the library are read once, while no film runs, and kept on the TV.
//! Blu-ray subtitles are pictures and cannot be searched.
use crate::lang::{tf, tr};
use crate::{clock, find::fold, jellyfin::*, log, settings::{get, on, speaks, K}, App, Msg};
use serde_json::json;
use std::{path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}, Arc}, thread, time::{Duration, Instant}};

/// Shared with the thread that reads: whether to hold still, how many titles are ready and how many could be.
#[derive(Default)]
pub struct Reader { pub hold: AtomicBool, pub stop: AtomicBool, pub have: AtomicUsize, pub all: AtomicUsize }

/// The track worth reading: complete rather than forced, in the subtitle language, else English, else any.
fn tracks(l: &[Sub], lang: i32) -> Vec<&Sub> {
    let part = |s: &Sub| s.forced || { let t = s.title.to_lowercase(); ["forced", "erzwungen", "zwangs"].iter().any(|w| t.contains(w)) };
    let mut l: Vec<&Sub> = l.iter().filter(|s| !s.pgs).collect(); l.sort_by_key(|s| (part(s), !speaks(&s.lang, lang), s.lang != "eng")); l
}
/// All that is said in a title. Many a track holds only the foreign parts without saying so; then the next one is tried.
fn read(c: &Client, i: &Item, wait: &(dyn Fn() -> bool + Sync)) -> Result<Vec<(i64, String)>, String> {
    let mut best: Result<Vec<(i64, String)>, String> = Err("kein Text".into());
    for s in tracks(&i.subs, get(K::SubLang)).into_iter().take(4) { match c.lines(i, s, wait) { Ok(l) => { let enough = l.len() as i64 >= i.runtime_ms / 60_000 * 2; if best.as_ref().map_or(true, |b| b.len() < l.len()) { best = Ok(l); } if enough { break; } } Err(e) => if best.is_err() { best = Err(e); } } }
    best
}
/// A title's file: a line about the title, then time, words and the words made comparable.
fn write(at: &Path, i: &Item, l: &[(i64, String)]) -> std::io::Result<()> {
    let mut t = json!({ "t": i.title, "s": i.sub, "p": i.poster_of, "b": i.backdrop_of, "d": i.runtime_ms }).to_string(); t.push('\n');
    for (ms, w) in l { let w = w.replace(['\t', '\n', '\r'], " "); let f = fold(&w); if !f.trim().is_empty() { t += &format!("{ms}\t{w}\t{}\n", f.trim()); } }
    let new = at.with_extension("new"); std::fs::write(&new, t)?; std::fs::rename(new, at)
}
/// Reads what is still missing, films first.
pub fn read_all(c: &Client, dir: &Path, r: &Reader) -> Result<(), String> {
    let mut l = c.items(&format!("/Items?userId={}&recursive=true&includeItemTypes=Movie,Episode&isMissing=false&sortBy=DateCreated&sortOrder=Descending&enableTotalRecordCount=false&fields=MediaSources,MediaStreams", c.user))?;
    let total = l.len(); l.retain(|i| i.id.bytes().all(|b| b.is_ascii_alphanumeric()) && i.subs.iter().any(|s| !s.pgs)); l.sort_by_key(|i| i.kind != Kind::Movie);
    let _ = std::fs::create_dir_all(dir);
    // Titles that left the library take their lines with them.
    if !l.is_empty() { for f in std::fs::read_dir(dir).into_iter().flatten().flatten() { let n = f.file_name(); if !l.iter().any(|i| Some(i.id.as_str()) == n.to_str()) { let _ = std::fs::remove_file(f.path()); } } }
    let missing: Vec<&Item> = l.iter().filter(|i| !dir.join(&i.id).exists()).collect();
    r.all.store(l.len(), Relaxed); r.have.store(l.len() - missing.len(), Relaxed);
    log!("quotes: {} of {total} titles have text subtitles, {} to read", l.len(), missing.len());
    let wait = || { while r.hold.load(Relaxed) && !r.stop.load(Relaxed) { thread::sleep(Duration::from_millis(400)); } !r.stop.load(Relaxed) };
    let mut bad = 0;
    for (n, i) in missing.into_iter().enumerate() {
        if !wait() { return Ok(()); }
        let t = Instant::now(); let got = read(c, i, &wait); if r.stop.load(Relaxed) { return Ok(()); }
        match got {
            Ok(w) => { if n < 5 || n % 25 == 0 { log!("quotes: {} lines of {} after {:?}", w.len(), i.container, t.elapsed()); } if let Err(e) = write(&dir.join(&i.id), i, &w) { return Err(e.to_string()); } r.have.fetch_add(1, Relaxed); bad = 0; }
            // Will not get better: remembered as empty. Anything else is tried again next time.
            Err(e) if e == "kein Text" || e == "zu groß" => { log!("quotes: {e}"); let _ = write(&dir.join(&i.id), i, &[]); r.have.fetch_add(1, Relaxed); }
            Err(e) => { log!("quotes: {e}"); bad += 1; if bad > 4 { return Err(e); } }
        }
    }
    log!("quotes: ready"); Ok(())
}
/// Whether a text is long enough to be a quote rather than a title being typed.
pub fn is_quote(t: &str) -> bool { let f = fold(t); let f = f.trim(); f.len() >= 9 || (f.len() >= 6 && f.contains(' ')) }
/// Lines that hold the words asked for, as (how far off, ms, what is said). Words may run over into the next line.
fn matches(file: &str, q: &str) -> Vec<(usize, i64, String)> {
    let words: Vec<&str> = q.split(' ').filter(|w| w.len() > 2).collect(); let may = words.len() / 4;
    let mut out: Vec<(usize, i64, String)> = vec![]; let mut last: (i64, &str, String) = (0, "", String::new());
    for l in file.lines().skip(1) {
        let mut p = l.splitn(3, '\t'); let (Some(ms), Some(raw), Some(f)) = (p.next().and_then(|m| m.parse::<i64>().ok()), p.next(), p.next()) else { continue };
        let f = format!(" {f}");
        let far = |t: &str| if t.contains(q) { Some(0) } else if words.len() < 3 { None } else { let miss = words.iter().filter(|w| !t.contains(&format!(" {w}"))).count(); (miss <= may).then_some(miss + 1) };
        let near = ms - last.0 < 12_000;
        let hit = match far(&f) { Some(0) => Some((0, ms, raw.to_string())), alone => { let both = if near && !last.1.is_empty() { far(&format!("{}{f}", last.2)).map(|n| (n, last.0, format!("{} {raw}", last.1))) } else { None }; match (alone, both) { (Some(a), Some(b)) if b.0 < a => Some(b), (Some(a), _) => Some((a, ms, raw.to_string())), (None, b) => b } } };
        if let Some(h) = hit { match out.last_mut() { Some(o) if h.1 - o.1 < 12_000 => if h.0 < o.0 { *o = h; }, _ => out.push(h) } }
        last = (ms, raw, f);
    }
    out
}
fn scene(id: &str, head: &serde_json::Value, ms: i64, said: &str) -> Item {
    Item { id: format!("{id}{}", ms / 1000), series: id.into(), title: s(head, "t"), sub: crate::lang::quoted(said.trim()), other: s(head, "s"), poster_of: s(head, "p"), backdrop_of: s(head, "b"), runtime_ms: head["d"].as_i64().unwrap_or(0), resume_ms: ms, tag: clock(ms), kind: Kind::Scene, ..Item::default() }
}
/// The best scenes for a quote, at most three from one title.
pub fn find(dir: &Path, text: &str) -> Vec<Item> {
    let q = fold(text); let q = q.trim(); if q.len() < 4 { return vec![]; }
    let files: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_none()).collect();
    let mut l: Vec<(usize, usize, Item)> = thread::scope(|t| files.chunks(files.len().div_ceil(3).max(1)).map(|part| t.spawn(move || {
        let mut l = vec![];
        for p in part { let (Some(id), Ok(file)) = (p.file_name().and_then(|n| n.to_str()), std::fs::read_to_string(p)) else { continue };
            let mut m = matches(&file, q); if m.is_empty() { continue; } m.sort_by_key(|x| x.0); m.truncate(3);
            let head = file.lines().next().and_then(|h| serde_json::from_str(h).ok()).unwrap_or_default();
            l.extend(m.into_iter().map(|(far, ms, said)| (far, said.len(), scene(id, &head, ms, &said)))); }
        l
    })).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().unwrap_or_default()).collect());
    // Exact ones first; among those the line that says little else.
    l.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then_with(|| a.2.id.cmp(&b.2.id))); if l.first().is_some_and(|x| x.0 == 0) { l.retain(|x| x.0 < 2); }
    l.truncate(24); l.into_iter().map(|x| x.2).collect()
}
/// What is said at a moment, if the title has been read.
pub fn said(dir: &Path, id: &str, ms: i64) -> Option<String> {
    let f = std::fs::read_to_string(dir.join(id)).ok()?;
    f.lines().skip(1).filter_map(|l| { let mut p = l.splitn(3, '\t'); Some((p.next()?.parse::<i64>().ok()?, p.next()?)) }).take_while(|x| x.0 <= ms + 500).last().filter(|x| ms - x.0 < 8000).map(|x| x.1.trim().to_string())
}

impl App {
    /// Starts reading in the background, once the start is over.
    pub fn quotes_start(&mut self) {
        self.reader.stop.store(true, Relaxed); if !on(K::Quotes) || !self.signed_in { return; }
        let r = Arc::new(Reader::default()); self.reader = r.clone(); let (c, dir) = (self.client.clone(), self.lines_at.clone());
        thread::spawn(move || { for _ in 0..40 { thread::sleep(Duration::from_millis(500)); if r.stop.load(Relaxed) { return; } } if let Err(e) = read_all(&c, &dir, &r) { log!("quotes: stopped, {e}"); } });
    }
    pub fn quotes_fact(&self) -> String { let (h, a) = (self.reader.have.load(Relaxed), self.reader.all.load(Relaxed)); if !on(K::Quotes) { tr("Aus").into() } else if a == 0 { tr("Beginnt kurz nach dem Start").into() } else if h == a { tf("{} Titel durchsuchbar", &[&a]) } else { tf("{} von {} Titeln durchsuchbar", &[&h, &a]) } }
    /// Starts a film at one scene. Where it was left off before stays as it is.
    pub fn play_scene(&mut self, i: &Item) {
        self.tell(tr("Szene wird gestartet …")); let (id, ms) = (i.series.clone(), i.resume_ms);
        self.fetch(move |c| c.details(&id).map(|mut d| { if d.source.is_empty() { return Msg::Say("Keine Videodatei gefunden".into()); } d.resume_ms = (ms - 1500).max(0); d.visit = true; Msg::Begin(Box::new(d)) }));
    }
    /// A quote from the phone.
    pub fn quote_asked(&self, text: String) { let (dir, tx) = (self.lines_at.clone(), self.tx.clone()); thread::spawn(move || { let t = Instant::now(); let l = find(&dir, &text); log!("quotes: {} scenes in {:?}", l.len(), t.elapsed()); let _ = tx.send(Msg::Quotes(text, l)); }); }
}
#[cfg(test)]
mod tests {
    use super::*;
    const FILE: &str = "{\"t\":\"Film\"}\n1000\tIch bin dein Vater.\tich bin dein vater\n5000\tDas ist nicht\tdas ist nicht\n7000\twahr! Das ist unmöglich!\twahr das ist unmoglich\n90000\tNein.\tnein\n";
    #[test] fn finds_lines() {
        let m = |q: &str| matches(FILE, &fold(q)).into_iter().map(|x| (x.0, x.1)).collect::<Vec<_>>();
        assert_eq!(m("bin dein Vater"), [(0, 1000)]); assert_eq!(m("nicht wahr"), [(0, 5000)]); assert_eq!(m("ist das unmöglich wahr"), [(1, 7000)]); assert!(m("ganz etwas anderes").is_empty());
        assert_eq!(matches(FILE, "nicht wahr")[0].2, "Das ist nicht wahr! Das ist unmöglich!");
    }
    #[test] fn picks_the_track() {
        let s = |l: &str, pgs, forced| Sub { index: 0, title: String::new(), pgs, lang: l.into(), forced, external: false };
        let l = [s("ger", true, false), s("ger", false, true), s("eng", false, false), s("fre", false, false)]; assert_eq!(tracks(&l, 0).iter().map(|s| s.lang.as_str()).collect::<Vec<_>>(), ["eng", "fre", "ger"]);
        assert!(tracks(&l[..1], 0).is_empty()); assert!(is_quote("ich bin") && is_quote("unmöglich!") && !is_quote("matrix") && !is_quote("der"));
    }
    #[test] fn keeps_and_finds() {
        let d = std::env::temp_dir().join(format!("cfn-lines-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
        let i = Item { id: "ab".into(), title: "Film".into(), poster_of: "ab".into(), ..Item::default() }; write(&d.join("ab"), &i, &[(3_000, "Möge die\tMacht mit dir sein".into()), (9_000, "…".into())]).unwrap();
        let l = find(&d, "moege die macht"); assert_eq!((l.len(), l[0].series.as_str(), l[0].resume_ms, l[0].sub.as_str(), l[0].id.as_str()), (1, "ab", 3000, "„Möge die Macht mit dir sein“", "ab3"));
        assert_eq!((said(&d, "ab", 4000).as_deref(), said(&d, "ab", 60_000)), (Some("Möge die Macht mit dir sein"), None)); std::fs::remove_dir_all(&d).unwrap();
    }
}
