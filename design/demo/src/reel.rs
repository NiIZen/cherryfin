//! Recording only: plays a script and sends every finished picture to the computer.
use crate::{clock, dl::*, gfx::{H, W}, jellyfin::*, log, settings, subs, App, Key};
use serde_json::{json, Value};
use std::{collections::VecDeque, io::Write, sync::{mpsc::{sync_channel, SyncSender}, Arc, Mutex}, thread, time::Duration};

pub struct Out { tx: Vec<SyncSender<(usize, String, Arc<Vec<u8>>, Option<Arc<Vec<u8>>>)>>, last: Option<Arc<Vec<u8>>>, n: usize }
pub struct Reel { todo: VecDeque<Value>, ms: f64, half: bool, on: bool, still: Option<std::time::Instant>, wait: f64, cur: (f64, f64), way: Option<((f64, f64), (f64, f64), f64, f64)>, label: String, out: Out, pub done: bool, snap: bool }
fn key(n: &str) -> Key { match n { "up" => Key::Up, "down" => Key::Down, "left" => Key::Left, "right" => Key::Right, "back" => Key::Back, "toggle" => Key::Toggle, _ => Key::Ok } }

impl Reel {
    pub fn load(url: &str) -> Option<Self> {
        let host = url.trim_start_matches("http://").split('/').next()?.split(':').next()?.to_string();
        let v: Value = serde_json::from_str(&ureq::get(url).call().ok()?.into_string().ok()?).ok()?;
        let tx = (0..3).map(|_| { let (tx, rx) = sync_channel::<(usize, String, Arc<Vec<u8>>, Option<Arc<Vec<u8>>>)>(1); let host = host.clone();
            thread::spawn(move || for (n, head, pic, before) in rx {
                let d: Vec<u8> = match &before { Some(b) => pic.iter().zip(b.iter()).map(|(a, b)| a ^ b).collect(), None => pic.to_vec() };
                let z = miniz_oxide::deflate::compress_to_vec_zlib(&d, 1);
                for _ in 0..5 { if send(&host, n, &head, &z).is_ok() { break; } thread::sleep(Duration::from_millis(300)); }
            }); tx }).collect();
        clock::REEL.store(true, std::sync::atomic::Ordering::Relaxed);
        Some(Reel { todo: v.as_array()?.iter().cloned().collect(), ms: 0.0, half: false, on: false, still: None, wait: 0.0, cur: (960.0, 700.0), way: None, label: String::new(), out: Out { tx, last: None, n: 0 }, done: false, snap: false })
    }
}
fn send(host: &str, n: usize, head: &str, z: &[u8]) -> std::io::Result<()> {
    let mut c = std::net::TcpStream::connect((host, 8770))?; c.set_write_timeout(Some(Duration::from_secs(20)))?;
    c.write_all(&(n as u32).to_le_bytes())?; c.write_all(&(head.len() as u32).to_le_bytes())?; c.write_all(&(z.len() as u32).to_le_bytes())?; c.write_all(head.as_bytes())?; c.write_all(z)?;
    let mut b = [0u8; 1]; std::io::Read::read_exact(&mut c, &mut b)
}
impl App {
    /// Moves the clock and the script on; false while everything waits for the network.
    pub fn reel_step(&mut self, r: &mut Reel) -> bool {
        if let Some(t) = r.still {
            let idle = self.jobs.0.lock().unwrap().is_empty() && self.pics.values().all(|p| p.tex.is_some() || p.failed);
            if t.elapsed().as_secs_f64() * 1000.0 < r.wait || !idle && t.elapsed() < Duration::from_secs(12) { thread::sleep(Duration::from_millis(15)); return false; }
            r.still = None;
        }
        clock::step(16_667); r.ms += 16.667; r.half = !r.half;
        while r.todo.front().is_some_and(|a| a[0].as_f64().unwrap_or(0.0) <= r.ms) {
            let a = r.todo.pop_front().unwrap(); let s = a[2].as_str().unwrap_or("").to_string(); self.dirty = true;
            match a[1].as_str().unwrap_or("") {
                "snap" => { r.on = true; r.half = false; self.dirty = true; r.snap = true; } "on" => r.on = true, "off" => r.on = false, "label" => r.label = s,
                "hold" => { r.wait = a[2].as_f64().unwrap_or(500.0); r.still = Some(std::time::Instant::now()); return false; }
                "key" => { self.pointer = false; self.hover = None; self.on_key(key(&s)); }
                "type" => for c in s.chars() { self.on_letter(c as i32, false); },
                "move" => { r.way = Some((r.cur, (a[2].as_f64().unwrap_or(0.0), a[3].as_f64().unwrap_or(0.0)), r.ms, a[4].as_f64().unwrap_or(400.0))); }
                "press" => self.on_click(true), "release" => self.on_click(false),
                "wheel" => self.on_wheel(a[2].as_i64().unwrap_or(-1) as i32),
                "tab" => { self.over.clear(); self.go_tab(a[2].as_u64().unwrap_or(0) as usize); self.on_tabs = false; }
                "set" => settings::load(&a[2]), "id" => self.on_msg(crate::Msg::Open(s)), "arrive" => { let _ = ureq::get(&format!("{}/arrive", self.client.server)).call(); self.ready_soon(); }
                "film" => self.reel_film(), "context" => self.open_context(), "close" => { self.surprise = None; self.review = None; self.map = None; self.over.clear(); } "review" => self.review_open(), "kids" => { settings::set_kids(true); self.over.clear(); self.tab = 0; self.tab_at = 0; self.renew(); self.show_tab(); self.on_tabs = false; } "top" => { if let Some(p) = self.page_mut() { p.top(); } }
                "open" => { let i = self.items_mut().find(|i| i.title == s).cloned(); match i { Some(i) => self.open(i, false), None => log!("reel: no {s}") } }
                "map" => { let i = self.over.last().and_then(|p| p.head.clone()); self.map_open(i); }
                "end" => { r.done = true; self.quit = true; }
                x => log!("reel: {x}?"),
            }
        }
        if let Some((a, b, t, d)) = r.way {
            let k = ((r.ms - t) / d.max(1.0)).clamp(0.0, 1.0); let e = k * k * (3.0 - 2.0 * k);
            r.cur = (a.0 + (b.0 - a.0) * e, a.1 + (b.1 - a.1) * e); self.pointer = true; self.on_motion(r.cur.0 as i32, r.cur.1 as i32);
            if k >= 1.0 { r.way = None; }
        }
        if let Some(p) = &mut self.player { if p.pretend() { self.osd = clock::Instant::now(); } }
        true
    }
    pub fn reel_shoot(&mut self, r: &mut Reel) {
        if !r.on || r.half { return; }
        let p = self.player.as_ref().map(|p| { let d = p.shown(); json!({ "x": d.x, "y": d.y, "w": d.w, "h": d.h, "pos": p.exact_pos(), "on": p.started }) });
        let head = json!({ "n": r.out.n, "ms": r.ms, "label": r.label, "pointer": self.pointer, "cur": [r.cur.0, r.cur.1], "film": p }).to_string();
        let mut b = vec![0u8; (W * H * 4) as usize];
        if unsafe { (self.g.sdl.SDL_RenderReadPixels)(self.g.r, std::ptr::null(), 0x16762004, b.as_mut_ptr() as *mut _, W * 4) } != 0 { log!("reel: no picture"); return; }
        let b = Arc::new(b); let n = r.out.n; let before = if n % 60 == 0 { None } else { r.out.last.clone() };
        if std::mem::take(&mut r.snap) { r.on = false; } let _ = r.out.tx[n % 3].send((n, head, b.clone(), before)); r.out.last = Some(b); r.out.n += 1;
    }
    fn reel_film(&mut self) {
        let sub = |n: i64, t: &str, l: &str| Sub { index: n, title: t.into(), pgs: false, lang: l.into(), forced: false, external: false };
        let i = Item { id: "m0".into(), kind: Kind::Movie, source: "sm0".into(), title: "The Last Lighthouse".into(), sub: "2026  ·  1 h 38 min".into(), width: 3840, height: 1608, runtime_ms: 5_880_000, resume_ms: 0, badges: "4K  ·  HDR10  ·  Dolby Atmos".into(),
            audio: vec![(1, "English  ·  Dolby Atmos".into()), (2, "Deutsch  ·  Dolby Digital+ 5.1".into()), (3, "Français  ·  5.1".into())], subs: vec![sub(4, "English", "eng"), sub(5, "Deutsch", "ger"), sub(6, "Español", "spa")],
            trick: Some(Trick { w: 320, h: 134, cols: 10, rows: 10, count: 588, every: 10_000 }), ..Item::default() };
        self.play(i, Some("reel".into()), None);
        self.parts.chapters = [("The Storm", 0), ("Night Watch", 1_260_000), ("The Signal", 2_700_000), ("First Light", 4_320_000)].iter().map(|c| (c.1, c.0.to_string())).collect();
        if let Some(p) = &mut self.player { p.begin_at(4_560_000); p.sub = Some(0); }
        let line = |a: i64, b: i64, t: &str| subs::Line { from: 4_560_000 + a, to: 4_560_000 + b, text: vec![t.into()] };
        self.subs = Some(subs::Subs::Text(vec![line(1500, 4200, "Keep the light burning.")]));
    }
}
