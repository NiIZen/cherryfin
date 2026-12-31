//! Subtitles drawn by us: PGS pictures (Blu-ray) and plain text. The server never has to burn them in.
use crate::gfx::Pixels;
use serde_json::Value;
use std::collections::HashMap;

pub enum Subs { Pgs(Pgs), Text(Vec<Line>), Live(std::sync::Arc<crate::mkv::Track>) }
impl Drop for Subs { fn drop(&mut self) { if let Subs::Live(t) = self { t.stop.store(true, std::sync::atomic::Ordering::Relaxed); } } }
pub struct Line { pub from: i64, pub to: i64, pub text: Vec<String> }

/// One picture of a PGS frame, placed on the disc's canvas.
pub struct Sprite { pub x: i32, pub y: i32, pub pic: Pixels }
pub struct Frame { pub canvas: (i32, i32), pub sprites: Vec<Sprite> }

struct Set { ms: i64, begin: usize, end: usize, fresh: bool }
/// A .sup file: display sets in time order. Pictures are decoded only when shown.
pub struct Pgs { data: Vec<u8>, sets: Vec<Set> }

fn be16(b: &[u8], o: usize) -> usize { b.get(o..o + 2).map_or(0, |b| (b[0] as usize) << 8 | b[1] as usize) }
fn be32(b: &[u8], o: usize) -> usize { be16(b, o) << 16 | be16(b, o + 2) }

/// Splits a run of segments into (type, body).
fn segments(d: &[u8]) -> impl Iterator<Item = (u8, usize, &[u8], usize)> {
    let mut at = 0;
    std::iter::from_fn(move || {
        if d.get(at..at + 2) != Some(b"PG") || at + 13 > d.len() { return None; }
        let (pts, kind, len, begin) = (be32(d, at + 2), d[at + 10], be16(d, at + 11), at);
        let body = d.get(at + 13..at + 13 + len)?;
        at += 13 + len;
        Some((kind, pts, body, begin))
    })
}

impl Pgs {
    pub fn parse(data: Vec<u8>) -> Result<Self, String> {
        let mut sets: Vec<Set> = vec![];
        for (kind, pts, body, begin) in segments(&data) {
            let end = begin + 13 + body.len();
            if kind == 0x16 { sets.push(Set { ms: pts as i64 / 90, begin, end, fresh: body.get(7).is_some_and(|s| *s != 0) }); }
            else if let Some(s) = sets.last_mut() { s.end = end; }
        }
        if sets.is_empty() { return Err("keine Bilder in der Untertiteldatei".into()); }
        Ok(Pgs { data, sets })
    }
    /// What the final set shows.
    pub fn last(&self) -> Shown { let f = self.render(self.sets.len() - 1); if f.sprites.is_empty() { Shown::Nothing } else { Shown::Picture(f) } }
    pub fn len(&self) -> usize { self.sets.len() }
    fn at(&self, ms: i64) -> Option<usize> { self.sets.partition_point(|s| s.ms <= ms).checked_sub(1) }

    fn render(&self, n: usize) -> Frame {
        // Later sets of an epoch build on earlier ones, so start where the state is complete.
        let first = (0..=n).rev().find(|i| self.sets[*i].fresh).unwrap_or(0);
        let mut palettes: HashMap<u8, [u32; 256]> = HashMap::new();
        let mut objects: HashMap<usize, (i32, i32, Vec<u8>)> = HashMap::new();
        let mut frame = Frame { canvas: (1920, 1080), sprites: vec![] };
        let mut shown: &[u8] = &[];
        for s in &self.sets[first..=n] { for (kind, _, b, _) in segments(&self.data[s.begin..s.end]) { match kind {
            0x16 => shown = b,
            0x14 if b.len() >= 2 => {
                let p = palettes.entry(b[0]).or_insert([0; 256]);
                for e in b[2..].chunks_exact(5) { p[e[0] as usize] = argb(e[1], e[2], e[3], e[4]); }
            }
            0x15 if b.len() >= 4 => {
                if b[3] & 0x80 != 0 { if b.len() >= 11 { objects.insert(be16(b, 0), (be16(b, 7) as i32, be16(b, 9) as i32, b[11..].to_vec())); } }
                else if let Some(o) = objects.get_mut(&be16(b, 0)) { o.2.extend_from_slice(&b[4..]); }
            }
            _ => {}
        } } }
        if shown.len() < 11 { return frame; }
        frame.canvas = ((be16(shown, 0) as i32).max(1), (be16(shown, 2) as i32).max(1));
        let Some(pal) = palettes.get(&shown[9]) else { return frame };
        let mut at = 11;
        for _ in 0..shown[10] {
            let Some(c) = shown.get(at..at + 8) else { break };
            let (x, y) = (be16(c, 4) as i32, be16(c, 6) as i32);
            at += 8;
            let crop = if c[3] & 0x80 != 0 { let v = shown.get(at..at + 8).map(|c| [be16(c, 0), be16(c, 2), be16(c, 4), be16(c, 6)].map(|v| v as i32)); at += 8; v } else { None };
            let Some((w, h, rle)) = objects.get(&be16(c, 0)) else { continue };
            if *w <= 0 || *h <= 0 || *w > 4096 || *h > 4096 { continue; }
            let mut pic = Pixels { w: *w, h: *h, data: unpack(rle, *w as usize, *h as usize).iter().map(|i| pal[*i as usize]).collect() };
            if let Some([cx, cy, cw, ch]) = crop { if cw > 0 && ch > 0 && cx + cw <= *w && cy + ch <= *h {
                pic = Pixels { w: cw, h: ch, data: (0..ch).flat_map(|r| { let o = ((cy + r) * *w + cx) as usize; pic.data[o..o + cw as usize].to_vec() }).collect() };
            } }
            frame.sprites.push(Sprite { x, y, pic });
        }
        frame
    }
}

/// BT.709 video levels to straight-alpha ARGB.
fn argb(y: u8, cr: u8, cb: u8, a: u8) -> u32 {
    let (y, r, b) = (1.1644 * (y as f32 - 16.0), cr as f32 - 128.0, cb as f32 - 128.0);
    let c = |v: f32| v.round().clamp(0.0, 255.0) as u32;
    (a as u32) << 24 | c(y + 1.7927 * r) << 16 | c(y - 0.2132 * b - 0.5329 * r) << 8 | c(y + 2.1124 * b)
}

/// Run-length data to palette indexes; broken input leaves the rest transparent (index 255).
fn unpack(d: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![255u8; w * h];
    let (mut i, mut row, mut x) = (0, 0, 0);
    let get = |i: usize| d.get(i).copied().unwrap_or(0) as usize;
    while i < d.len() && row < h {
        let (n, color);
        if d[i] != 0 { (n, color) = (1, d[i]); i += 1; }
        else {
            let f = get(i + 1); i += 2;
            if f == 0 { row += 1; x = 0; continue; }
            let long = f & 0x40 != 0;
            n = if long { (f & 0x3f) << 8 | get(i) } else { f & 0x3f }; if long { i += 1; }
            color = if f & 0x80 != 0 { i += 1; get(i - 1) as u8 } else { 0 };
        }
        let end = (x + n).min(w);
        out[row * w + x..row * w + end].fill(color); x = end;
    }
    out
}

/// Jellyfin's JSON subtitle format.
pub fn parse_text(v: &Value) -> Result<Vec<Line>, String> {
    let mut lines: Vec<Line> = v["TrackEvents"].as_array().ok_or("unbekanntes Untertitelformat")?.iter().map(|e| Line {
        from: e["StartPositionTicks"].as_i64().unwrap_or(0) / 10_000, to: e["EndPositionTicks"].as_i64().unwrap_or(0) / 10_000,
        text: clean(e["Text"].as_str().unwrap_or("")),
    }).filter(|l| !l.text.is_empty()).collect();
    lines.sort_by_key(|l| l.from);
    Ok(lines)
}
/// Drops markup ({\an8}, <i>) and wraps long lines at word boundaries.
pub fn clean(s: &str) -> Vec<String> {
    let mut plain = String::new(); let mut skip = None;
    let s = s.replace("\\N", "\n").replace("\\n", "\n").replace("<br>", "\n").replace("<br/>", "\n").replace("<br />", "\n");
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match (skip, c) {
            (Some(e), c) if c == e => skip = None,
            (Some(_), _) => {}
            (None, '{') if chars.peek() == Some(&'\\') => skip = Some('}'),
            (None, '<') if chars.peek().is_some_and(|n| n.is_ascii_alphabetic() || *n == '/') => skip = Some('>'),
            (None, '\r') => {}
            _ => plain.push(c),
        }
    }
    let mut out = vec![];
    for l in plain.lines() {
        let mut cur = String::new();
        for w in l.split_whitespace() {
            if !cur.is_empty() && cur.chars().count() + w.chars().count() > 58 { out.push(std::mem::take(&mut cur)); }
            if !cur.is_empty() { cur.push(' '); }
            cur.push_str(w);
        }
        if !cur.is_empty() { out.push(cur); }
    }
    out
}

pub enum Shown { Nothing, Picture(Frame), Text(Vec<String>) }
impl Subs {
    /// Identifies what belongs on screen at `ms`, so callers redraw only on change.
    pub fn key(&self, ms: i64) -> Option<usize> {
        match self {
            Subs::Pgs(p) => p.at(ms),
            Subs::Live(t) => t.key(ms),
            Subs::Text(l) => (0..l.partition_point(|x| x.from <= ms)).rev().take(4).find(|i| l[*i].to > ms),
        }
    }
    pub fn show(&self, key: Option<usize>) -> Shown {
        match (self, key) {
            (_, None) => Shown::Nothing,
            (Subs::Live(t), Some(n)) => t.show(n),
            (Subs::Pgs(p), Some(n)) => { let f = p.render(n); if f.sprites.is_empty() { Shown::Nothing } else { Shown::Picture(f) } }
            (Subs::Text(l), Some(n)) => Shown::Text(l[n].text.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn seg(ms: u32, kind: u8, body: &[u8]) -> Vec<u8> {
        let mut v = b"PG".to_vec(); v.extend((ms * 90).to_be_bytes()); v.extend([0; 4]); v.push(kind); v.extend((body.len() as u16).to_be_bytes()); v.extend(body); v
    }
    fn sample() -> Vec<u8> {
        let mut v = seg(1000, 0x16, &[7, 128, 4, 56, 0x10, 0, 0, 0x80, 0, 0, 1, 0, 5, 0, 0, 0, 100, 3, 132]);
        v.extend(seg(1000, 0x14, &[0, 0, 1, 235, 128, 128, 255]));
        // 4x2: a run of four, then one pixel and a run of three transparent ones; split over two segments
        v.extend(seg(1000, 0x15, &[0, 5, 0, 0x80, 0, 0, 13, 0, 4, 0, 2, 0, 0x84, 1, 0, 0]));
        v.extend(seg(1000, 0x15, &[0, 5, 0, 0x40, 1, 0, 3, 0, 0]));
        v.extend(seg(1000, 0x80, &[]));
        v.extend(seg(3000, 0x16, &[7, 128, 4, 56, 0x10, 0, 1, 0, 0, 0, 0])); v.extend(seg(3000, 0x80, &[]));
        v
    }
    #[test] fn pgs_shows_and_clears() {
        let s = Subs::Pgs(Pgs::parse(sample()).unwrap());
        assert_eq!((s.key(999), s.key(1000), s.key(2999), s.key(3000)), (None, Some(0), Some(0), Some(1)));
        let Shown::Picture(f) = s.show(Some(0)) else { panic!() };
        let p = &f.sprites[0];
        assert_eq!((f.canvas, p.x, p.y, p.pic.w, p.pic.h), ((1920, 1080), 100, 900, 4, 2));
        let w = 0xffffffff; assert_eq!(p.pic.data, [w, w, w, w, w, 0, 0, 0]);
        assert!(matches!(s.show(Some(1)), Shown::Nothing));
    }
    #[test] fn pgs_survives_damage() {
        let v = sample();
        for n in 0..v.len() { if let Ok(p) = Pgs::parse(v[..n].to_vec()) { for i in 0..p.len() { p.render(i); } } }
        for n in 13..v.len() { let mut d = v.clone(); d[n] ^= 0xff; if let Ok(p) = Pgs::parse(d) { for i in 0..p.len() { p.render(i); } } }
        assert!(Pgs::parse(b"<html>".to_vec()).is_err());
    }
    #[test] fn text_lines() {
        let v = serde_json::json!({"TrackEvents":[{"Text":"{\\an8}<i>Hallo</i>\nWelt 3 < 4","StartPositionTicks":10000000,"EndPositionTicks":20000000}]});
        let s = Subs::Text(parse_text(&v).unwrap());
        assert_eq!((s.key(500), s.key(1500), s.key(2000)), (None, Some(0), None));
        let Shown::Text(t) = s.show(Some(0)) else { panic!() }; assert_eq!(t, ["Hallo", "Welt 3 < 4"]);
    }
}
