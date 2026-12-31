//! Reads single subtitles straight out of a Matroska file, using its index (Cues).
//! That needs a few kilobytes instead of having the server scan the whole film.
use crate::{log, subs::{clean, Pgs, Shown}};
use std::sync::{atomic::{AtomicBool, AtomicI64, Ordering::Relaxed}, Arc, Mutex};

/// Returns up to `len` bytes at `offset`.
pub type Read = dyn Fn(u64, usize) -> Result<Vec<u8>, String> + Send + Sync;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Pgs, Text, Ass }
#[derive(Clone, PartialEq, Debug)]
enum Packing { None, Zlib, Strip(Vec<u8>) }
#[derive(Debug)]
struct Entry { ms: i64, cluster: u64, rel: u64, dur: i64 }
/// `whole`: a PGS set that does not depend on earlier ones.
struct Loaded { data: Vec<u8>, dur: i64, whole: bool }

pub struct Track {
    kind: Kind, packing: Packing, number: u64, scale: i64, entries: Vec<Entry>, loaded: Mutex<Vec<Option<Loaded>>>,
    pub now: AtomicI64, pub stop: AtomicBool,
}

fn vint(d: &[u8], at: usize, keep_marker: bool) -> Option<(u64, usize)> {
    let b = *d.get(at)?;
    let n = b.leading_zeros() as usize + 1;
    if n > 8 { return None; }
    let mut v = if keep_marker { b as u64 } else { b as u64 & ((1u64 << (8 - n)) - 1) };
    for x in d.get(at + 1..at + n)? { v = v << 8 | *x as u64; }
    Some((v, n))
}
/// (id, body size, header size)
fn head(d: &[u8], at: usize) -> Option<(u64, u64, usize)> { let (id, a) = vint(d, at, true)?; let (size, b) = vint(d, at + a, false)?; Some((id, size, a + b)) }
fn children(d: &[u8]) -> impl Iterator<Item = (u64, &[u8])> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let (id, size, h) = head(d, at)?;
        let end = (at + h).checked_add(usize::try_from(size).ok()?)?;
        let body = d.get(at + h..end)?; at = end; Some((id, body))
    })
}
fn uint(d: &[u8]) -> u64 { d.iter().take(8).fold(0, |v, b| v << 8 | *b as u64) }

fn element(read: &Read, at: u64, want: u64) -> Result<Vec<u8>, String> {
    let h = read(at, 16)?;
    let (id, size, n) = head(&h, 0).ok_or("Index beschädigt")?;
    if id != want || size > 32 << 20 { return Err("Index nicht gefunden".into()); }
    let b = read(at + n as u64, size as usize)?;
    if b.len() as u64 != size { return Err("Index unvollständig".into()); }
    Ok(b)
}

impl Track {
    /// `stream`: position of the track in the file, which is Jellyfin's stream index.
    pub fn open(read: &Read, stream: usize) -> Result<Self, String> {
        let start = read(0, 4096)?;
        let (id, size, n) = head(&start, 0).ok_or("kein Matroska")?;
        if id != 0x1A45DFA3 { return Err("kein Matroska".into()); }
        let seg = usize::try_from(size).ok().and_then(|s| s.checked_add(n)).ok_or("kein Matroska")?;
        let (id, _, n) = head(&start, seg).ok_or("kein Matroska")?;
        if id != 0x18538067 { return Err("kein Matroska".into()); }
        let base = seg + n;
        let (mut tracks, mut cues, mut info) = (None, None, None);
        for (id, b) in children(&start[base..]) {
            if id == 0x114D9B74 { for (_, s) in children(b).filter(|c| c.0 == 0x4DBB) {
                let get = |k| children(s).find(|c| c.0 == k).map(|c| uint(c.1));
                if let (Some(k), Some(p)) = (get(0x53AB), get(0x53AC)) { let p = Some(base as u64 + p); match k { 0x1654AE6B => tracks = p, 0x1C53BB6B => cues = p, 0x1549A966 => info = p, _ => {} } }
            } break; }
        }
        let (Some(tracks), Some(cues)) = (tracks, cues) else { return Err("Datei ohne Index".into()) };
        let scale = match info { Some(p) => children(&element(read, p, 0x1549A966)?).find(|c| c.0 == 0x2AD7B1).map_or(1_000_000, |c| uint(c.1) as i64), None => 1_000_000 };
        let tracks = element(read, tracks, 0x1654AE6B)?;
        let t = children(&tracks).filter(|c| c.0 == 0xAE).nth(stream).ok_or("Spur fehlt")?.1;
        let get = |k| children(t).find(|c| c.0 == k).map(|c| c.1);
        let number = get(0xD7).map(uint).ok_or("Spur fehlt")?;
        let kind = match get(0x86).unwrap_or(b"").strip_suffix(b"\0").unwrap_or(get(0x86).unwrap_or(b"")) {
            b"S_HDMV/PGS" => Kind::Pgs, b"S_TEXT/UTF8" => Kind::Text, b"S_TEXT/ASS" | b"S_TEXT/SSA" | b"S_ASS" | b"S_SSA" => Kind::Ass,
            c => return Err(format!("Format {}", String::from_utf8_lossy(c))),
        };
        let mut packing = Packing::None;
        for (_, e) in children(get(0x6D80).unwrap_or(b"")).filter(|c| c.0 == 0x6240) {
            let c = children(e).find(|c| c.0 == 0x5034).ok_or("verschlüsselte Spur")?.1;
            let algo = children(c).find(|c| c.0 == 0x4254).map_or(0, |c| uint(c.1));
            packing = match algo { 0 => Packing::Zlib, 3 => Packing::Strip(children(c).find(|c| c.0 == 0x4255).map_or(vec![], |c| c.1.to_vec())), _ => return Err("unbekannte Kompression".into()) };
        }
        let mut entries = vec![];
        for (_, p) in children(&element(read, cues, 0x1C53BB6B)?).filter(|c| c.0 == 0xBB) {
            let Some(time) = children(p).find(|c| c.0 == 0xB3).map(|c| uint(c.1) as i64) else { continue };
            for (_, q) in children(p).filter(|c| c.0 == 0xB7) {
                let get = |k| children(q).find(|c| c.0 == k).map(|c| uint(c.1));
                if get(0xF7) != Some(number) { continue; }
                let (Some(c), Some(r)) = (get(0xF1), get(0xF0)) else { continue };
                entries.push(Entry { ms: time * scale / 1_000_000, cluster: base as u64 + c, rel: r, dur: get(0xB2).map_or(0, |d| d as i64 * scale / 1_000_000) });
            }
        }
        if entries.is_empty() { return Err("Untertitel stehen nicht im Index".into()); }
        entries.sort_by_key(|e| e.ms);
        log!("mkv: {kind:?}, {packing:?}, {} subtitles in the index", entries.len());
        let loaded = Mutex::new(entries.iter().map(|_| None).collect());
        Ok(Track { kind, packing, number, scale, entries, loaded, now: AtomicI64::new(0), stop: AtomicBool::new(false) })
    }

    fn load(&self, read: &Read, n: usize) -> Result<Loaded, String> {
        let e = &self.entries[n];
        let (id, _, h) = head(&read(e.cluster, 16)?, 0).ok_or("Cluster beschädigt")?;
        if id != 0x1F43B675 { return Err("Cluster nicht gefunden".into()); }
        let at = e.cluster + h as u64 + e.rel;
        let mut b = read(at, 24 << 10)?;
        let (id, size, h) = head(&b, 0).ok_or("Block beschädigt")?;
        if size > 8 << 20 { return Err("Block zu groß".into()); }
        let end = h + size as usize;
        if b.len() < end { let more = read(at + b.len() as u64, end - b.len())?; b.extend(more); }
        self.unwrap(id, b.get(h..end).ok_or("Block unvollständig")?, e.dur)
    }
    fn unwrap(&self, id: u64, body: &[u8], known: i64) -> Result<Loaded, String> {
        let (block, dur) = match id {
            0xA3 => (body, known),
            0xA0 => (children(body).find(|c| c.0 == 0xA1).ok_or("Block fehlt")?.1, children(body).find(|c| c.0 == 0x9B).map_or(known, |d| uint(d.1) as i64 * self.scale / 1_000_000)),
            _ => return Err("Block nicht gefunden".into()),
        };
        let (track, v) = vint(block, 0, false).ok_or("Block beschädigt")?;
        if track != self.number || block.get(v + 2).is_none_or(|f| f & 6 != 0) { return Err("falsche Spur im Block".into()); }
        let raw = &block[v + 3..];
        let data = match &self.packing {
            Packing::None => raw.to_vec(),
            Packing::Zlib => miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(raw, 16 << 20).map_err(|e| e.to_string())?,
            Packing::Strip(p) => [p, raw].concat(),
        };
        let whole = self.kind != Kind::Pgs || data.first() == Some(&0x16) && data.get(10).is_some_and(|s| *s != 0);
        Ok(Loaded { data, dur, whole })
    }

    /// Like `load` with a single small request: the length of the cluster's header is found by trying.
    fn quick(&self, read: &Read, n: usize) -> Option<Loaded> {
        let e = &self.entries[n]; let b = read(e.cluster + 5 + e.rel, 1500).ok()?;
        (0..8).find_map(|o| { let (id, size, h) = head(&b, o)?; if !matches!(id, 0xA0 | 0xA3) { return None; } self.unwrap(id, b.get(o + h..(o + h).checked_add(usize::try_from(size).ok()?)?)?, e.dur).ok() })
    }
    fn words(&self, data: &[u8]) -> Vec<String> {
        let t = String::from_utf8_lossy(data).into_owned();
        clean(&if self.kind == Kind::Ass { t.splitn(9, ',').nth(8).unwrap_or("").to_string() } else { t })
    }
    /// Every line of a text track, read by three hands at once.
    pub fn lines(&self, read: &Read, wait: &(dyn Fn() -> bool + Sync)) -> Result<Vec<(i64, String)>, String> {
        if self.kind == Kind::Pgs { return Err("kein Text".into()); }
        let (next, bad, out) = (AtomicI64::new(0), AtomicI64::new(0), Mutex::new(vec![]));
        std::thread::scope(|s| for _ in 0..3 { s.spawn(|| loop {
            let n = next.fetch_add(1, Relaxed) as usize; if n >= self.entries.len() || bad.load(Relaxed) > 20 { return; }
            if !wait() { bad.store(1000, Relaxed); return; }
            match self.quick(read, n).map_or_else(|| self.load(read, n), Ok) { Ok(l) => { let t = self.words(&l.data).join(" "); if !t.is_empty() { out.lock().unwrap().push((self.entries[n].ms, t)); } } Err(_) => { bad.fetch_add(1, Relaxed); } }
        }); });
        if bad.load(Relaxed) > 20 { return Err("Server nicht erreichbar".into()); }
        let mut l = out.into_inner().unwrap(); l.sort(); l.dedup(); Ok(l)
    }
    fn at(&self, ms: i64) -> Option<usize> { self.entries.partition_point(|e| e.ms <= ms).checked_sub(1) }
    /// First set needed to draw `n`, or the one still missing.
    fn chain(l: &[Option<Loaded>], n: usize) -> Result<usize, usize> {
        for i in (n.saturating_sub(200)..=n).rev() { match &l[i] { None => return Err(i), Some(x) if x.whole => return Ok(i), _ => {} } }
        Ok(n.saturating_sub(200))
    }
    fn next(&self) -> Option<usize> {
        let l = self.loaded.lock().unwrap();
        let n = self.at(self.now.load(Relaxed)).unwrap_or(0);
        if let Err(i) = Self::chain(&l, n) { return Some(i); }
        (n..(n + 24).min(l.len())).find(|i| l[*i].is_none())
    }
    /// Keeps the next couple of dozen subtitles ready until `stop` is set.
    pub fn serve(self: Arc<Self>, read: Box<Read>) {
        let mut errors = 0;
        while !self.stop.load(Relaxed) {
            let Some(n) = self.next() else { std::thread::sleep(std::time::Duration::from_millis(150)); continue };
            let r = self.load(&*read, n);
            if let Err(e) = &r { errors += 1; if errors <= 5 { log!("mkv: subtitle {n}: {e}"); } if errors < 4 { std::thread::sleep(std::time::Duration::from_millis(400)); continue; } }
            self.loaded.lock().unwrap()[n] = Some(r.unwrap_or(Loaded { data: vec![], dur: 0, whole: true }));
        }
    }

    pub fn key(&self, ms: i64) -> Option<usize> {
        self.now.store(ms, Relaxed);
        let n = self.at(ms)?;
        let l = self.loaded.lock().unwrap();
        if Self::chain(&l, n).is_err() { return None; }
        let d = l[n].as_ref()?.dur;
        if self.kind != Kind::Pgs && ms >= self.entries[n].ms + if d > 0 { d } else { 4000 } { return None; }
        Some(n)
    }
    pub fn show(&self, n: usize) -> Shown {
        let l = self.loaded.lock().unwrap();
        let Ok(first) = Self::chain(&l, n) else { return Shown::Nothing };
        if self.kind != Kind::Pgs {
            let t = l[n].as_ref().map_or(vec![], |x| self.words(&x.data)); return if t.is_empty() { Shown::Nothing } else { Shown::Text(t) };
        }
        // Matroska drops the "PG" + timestamp prefix of each segment; put it back.
        let mut sup = vec![];
        for x in l[first..=n].iter().flatten() {
            let mut at = 0;
            while let Some(h) = x.data.get(at..at + 3) {
                let end = (at + 3 + ((h[1] as usize) << 8 | h[2] as usize)).min(x.data.len());
                sup.extend(b"PG\0\0\0\0\0\0\0\0"); sup.extend(&x.data[at..end]); at = end;
            }
        }
        match Pgs::parse(sup) { Ok(p) => p.last(), Err(_) => Shown::Nothing }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn el(id: u32, b: &[u8]) -> Vec<u8> {
        let mut v: Vec<u8> = id.to_be_bytes().into_iter().skip_while(|x| *x == 0).collect();
        v.extend((0x1000_0000u32 | b.len() as u32).to_be_bytes()); v.extend(b); v
    }
    fn num(id: u32, n: u32) -> Vec<u8> { el(id, &n.to_be_bytes()) }
    fn file(cue_track: u32) -> Vec<u8> { built(cue_track, b"S_HDMV/PGS", None) }
    fn built(cue_track: u32, codec: &[u8], texts: Option<[&[u8]; 2]>) -> Vec<u8> {
        let pgs = |objects: bool| { let mut d = vec![0x16, 0, if objects { 19 } else { 11 }, 7, 128, 4, 56, 0x10, 0, 0, 0x80, 0, 0, objects as u8];
            if objects { d.extend([0, 5, 0, 0, 0, 100, 3, 132]); d.extend([0x14, 0, 7, 0, 0, 1, 235, 128, 128, 255]); d.extend([0x15, 0, 15, 0, 5, 0, 0xC0, 0, 0, 8, 0, 2, 0, 1, 1, 1, 0, 0]); } d.extend([0x80, 0, 0]); d };
        let block = |d: &[u8]| { let mut b = vec![0x82, 0, 0, 0]; b.extend(miniz_oxide::deflate::compress_to_vec_zlib(d, 6)); el(0xA0, &el(0xA1, &b)) };
        let (one, two) = texts.map_or_else(|| (block(&pgs(true)), block(&pgs(false))), |t| (block(t[0]), block(t[1])));
        let ts = num(0xE7, 0);
        let rel = (ts.len(), ts.len() + one.len());
        let cluster = el(0x1F43B675, &[ts, one, two].concat());
        let track = |n, codec: &[u8]| el(0xAE, &[num(0xD7, n), el(0x86, codec), el(0x6D80, &el(0x6240, &el(0x5034, &num(0x4254, 0))))].concat());
        let tracks = el(0x1654AE6B, &[track(1, b"V_MPEGH"), track(2, codec)].concat());
        let seek = |id: u32, p: usize| el(0x4DBB, &[num(0x53AB, id), num(0x53AC, p as u32)].concat());
        let sl = el(0x114D9B74, &[seek(0x1654AE6B, 0), seek(0x1C53BB6B, 0)].concat()).len();
        let cue = |t, r: usize| el(0xBB, &[num(0xB3, t), el(0xB7, &[num(0xF7, cue_track), num(0xF1, (sl + tracks.len()) as u32), num(0xF0, r as u32)].concat())].concat());
        let cues = el(0x1C53BB6B, &[cue(1000, rel.0), cue(3000, rel.1)].concat());
        let sh = el(0x114D9B74, &[seek(0x1654AE6B, sl), seek(0x1C53BB6B, sl + tracks.len() + cluster.len())].concat());
        [el(0x1A45DFA3, b""), el(0x18538067, &[sh, tracks, cluster, cues].concat())].concat()
    }
    fn reader(f: Vec<u8>) -> Box<Read> { Box::new(move |o, n| Ok(f.get(o as usize..).map_or(vec![], |d| d[..n.min(d.len())].to_vec()))) }

    #[test] fn finds_single_subtitles() {
        let r = reader(file(2));
        let t = Track::open(&*r, 1).unwrap();
        assert_eq!((t.key(500), t.key(1500), t.next()), (None, None, Some(0)));
        for n in 0..2 { let l = t.load(&*r, n).unwrap(); t.loaded.lock().unwrap()[n] = Some(l); }
        assert_eq!((t.key(500), t.key(1500), t.key(3500), t.next()), (None, Some(0), Some(1), None));
        let Shown::Picture(f) = t.show(0) else { panic!() };
        assert_eq!((f.sprites[0].x, f.sprites[0].y, &f.sprites[0].pic.data[..]), (100, 900, &[0xffffffffu32, 0xffffffff][..]));
        assert!(matches!(t.show(1), Shown::Nothing));
    }
    #[test] fn reads_all_lines() {
        let r = reader(built(2, b"S_TEXT/ASS", Some([b"0,0,Default,,0,0,0,,{\\i1}Eins,\\Nzwei", b"1,0,Default,,0,0,0,,Drei"])));
        let t = Track::open(&*r, 1).unwrap(); assert!(t.quick(&*r, 0).is_some());
        assert_eq!(t.lines(&*r, &|| true).unwrap(), [(1000, "Eins, zwei".to_string()), (3000, "Drei".into())]); assert!(t.lines(&*r, &|| false).is_err());
        assert!(Track::open(&*reader(file(2)), 1).unwrap().lines(&*reader(file(2)), &|| true).is_err());
    }
    #[test] fn refuses_what_it_cannot_read() {
        assert!(Track::open(&*reader(file(1)), 1).is_err()); // not in the index
        assert!(Track::open(&*reader(file(2)), 0).is_err()); // a video track
        let f = file(2);
        for n in 0..f.len() { let _ = Track::open(&*reader(f[..n].to_vec()), 1); }
        for n in 0..f.len() { let mut d = f.clone(); d[n] ^= 0xff; let r = reader(d); if let Ok(t) = Track::open(&*r, 1) { for i in 0..t.entries.len() { if let Ok(l) = t.load(&*r, i) { t.loaded.lock().unwrap()[i] = Some(l); t.show(i); } } } }
    }
}
