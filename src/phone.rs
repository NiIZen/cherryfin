//! Typing on a phone: a tiny web page served by the TV, opened through a QR code. Also finds Jellyfin servers in the home network.
//! The address contains a random key; requests only count while the sign-in or search screen is open, or once the phone was linked in the settings.
use crate::{log, Key, Msg};
use serde_json::{json, Value};
use std::{io::{Read, Write}, net::{TcpListener, TcpStream, UdpSocket}, sync::{atomic::{AtomicUsize, Ordering}, mpsc::Sender, Arc, Mutex}, thread, time::{Duration, Instant}};

pub enum Cmd { Login { server: String, user: String, password: String }, Text(String), Open(String), Service { url: String, key: String },
    /// From a linked phone.
    Press(Key), Play { id: String, over: bool }, Seek(i64), Track(bool, usize), Skip, Next, Volume(i32),
    /// Words from a scene, a scene found that way, and keeping the running one.
    Quote(String), Scene(String), Keep }
pub struct Phone { pub url: String, base: String, key: Arc<Mutex<String>>, pub state: Arc<Mutex<Value>>, titles: Arc<Mutex<String>>, /// Opens the typing page only, never the remote control.
    guest: String, seen: Arc<Mutex<Option<Instant>>> }
fn press(k: &str) -> Option<Key> { Some(match k { "up" => Key::Up, "down" => Key::Down, "left" => Key::Left, "right" => Key::Right, "ok" => Key::Ok, "back" => Key::Back, "toggle" => Key::Toggle, "stop" => Key::Stop, "rewind" => Key::Rewind, "forward" => Key::Forward, _ => return None }) }
/// Whether a command counts on the screen the TV shows.
fn fits(c: &Cmd, mode: &str, linked: bool) -> bool { match c { Cmd::Login { .. } => mode == "login", Cmd::Service { .. } => mode == "service", Cmd::Text(_) => mode == "search", Cmd::Open(_) => mode == "search" || linked, _ => linked } }

/// This TV's address in the home network.
fn own_ip() -> Option<String> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.168.0.1:9").ok()?; // sends nothing, only picks the route
    Some(s.local_addr().ok()?.ip().to_string()).filter(|i| i != "0.0.0.0")
}
/// Asks the network for Jellyfin servers: (name, address).
pub fn discover() -> Vec<(String, String)> {
    let Ok(s) = UdpSocket::bind("0.0.0.0:0") else { return vec![] };
    let _ = s.set_broadcast(true); let _ = s.set_read_timeout(Some(Duration::from_millis(400)));
    let mut found: Vec<(String, String)> = vec![];
    let begun = Instant::now(); let mut asked = 0;
    while begun.elapsed() < Duration::from_millis(2500) {
        if asked < 3 { let _ = s.send_to(b"Who is JellyfinServer?", "255.255.255.255:7359"); asked += 1; }
        let mut b = [0u8; 2000];
        if let Ok((n, _)) = s.recv_from(&mut b) { if let Some(x) = answer(&b[..n]) { if !found.contains(&x) { found.push(x); } } }
    }
    found
}
fn answer(b: &[u8]) -> Option<(String, String)> {
    let v: Value = serde_json::from_slice(b).ok()?;
    let a = v["Address"].as_str()?.trim_end_matches('/');
    (a.starts_with("http://") && a.len() < 200).then(|| (v["Name"].as_str().unwrap_or("Jellyfin").chars().take(40).collect(), a.to_string()))
}
/// Addresses to try for what somebody typed.
pub fn candidates(t: &str) -> Vec<String> {
    let t = t.trim().trim_end_matches('/');
    let t = t.split("/web").next().unwrap_or(t);
    if t.is_empty() || t.contains(char::is_whitespace) { return vec![]; }
    if t.contains("://") { return vec![t.to_string()]; }
    if t.contains(':') { vec![format!("http://{t}")] } else { vec![format!("http://{t}:8096"), format!("http://{t}")] }
}

/// Splits a request into method, path and body. `None` while incomplete.
fn parse(b: &[u8]) -> Option<(String, String, Vec<u8>)> {
    let end = b.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&b[..end]);
    let mut lines = head.lines(); let mut first = lines.next()?.split(' ');
    let len = lines.filter_map(|l| l.split_once(':')).find(|h| h.0.eq_ignore_ascii_case("content-length")).and_then(|h| h.1.trim().parse::<usize>().ok()).unwrap_or(0);
    let body = &b[end + 4..];
    (body.len() >= len).then(|| (first.next().unwrap_or("").into(), first.next().unwrap_or("").into(), body[..len].to_vec()))
}
fn command(path: &str, v: &Value) -> Option<Cmd> {
    let s = |k: &str, max: usize| v[k].as_str().map(|t| t.chars().filter(|c| !c.is_control()).take(max).collect::<String>());
    match path {
        "login" => Some(Cmd::Login { server: s("server", 200)?, user: s("user", 100)?, password: s("password", 300)? }),
        "service" => Some(Cmd::Service { url: s("url", 200)?, key: s("key", 200)? }),
        "text" => Some(Cmd::Text(s("text", 80)?)),
        "open" => Some(Cmd::Open(s("id", 40)?)),
        "key" => press(v["k"].as_str()?).map(Cmd::Press),
        "play" => Some(Cmd::Play { id: s("id", 40)?, over: v["over"] == true }),
        "seek" => Some(Cmd::Seek(v["to"].as_i64()?.max(0))),
        "audio" => Some(Cmd::Track(true, v["n"].as_u64()? as usize)), "subs" => Some(Cmd::Track(false, v["n"].as_u64()? as usize)),
        "quote" => Some(Cmd::Quote(s("text", 120)?)), "scene" => Some(Cmd::Scene(s("id", 50)?)), "keep" => Some(Cmd::Keep),
        "skip" => Some(Cmd::Skip), "next" => Some(Cmd::Next), "volume" => Some(Cmd::Volume(v["n"].as_i64()?.clamp(-1, 1) as i32)),
        _ => None,
    }
}
/// Whose request it is: Some(true) for the key on the screen, Some(false) for the one from a note on the phone.
fn whose<'a>(path: &'a str, key: &str, guest: &str) -> Option<(bool, &'a str)> {
    let (k, rest) = path.strip_prefix('/')?.split_once('/').map_or_else(|| (&path[1..], ""), |x| (x.0, &path[x.0.len() + 1..]));
    if !key.is_empty() && k == key { Some((true, rest)) } else if !guest.is_empty() && k == guest { Some((false, rest)) } else { None }
}
/// A guest does not learn what else is going on.
fn shown(v: &Value, full: bool) -> Value { let mut v = v.clone(); if !full { if let Some(o) = v.as_object_mut() { for k in ["linked", "lib", "now", "quotes"] { o.remove(k); } } } v }
fn serve(mut c: TcpStream, (key, guest, seen): (&str, &str, &Mutex<Option<Instant>>), state: &Mutex<Value>, titles: &Mutex<String>, tx: &Sender<Msg>) {
    let _ = c.set_read_timeout(Some(Duration::from_secs(5))); let _ = c.set_write_timeout(Some(Duration::from_secs(5)));
    let (mut b, mut part) = (vec![], [0u8; 2048]);
    let (method, path, body) = loop {
        match c.read(&mut part) { Ok(n) if n > 0 => b.extend_from_slice(&part[..n]), _ => return }
        if let Some(r) = parse(&b) { break r; }
        if b.len() > 16_000 { return; }
    };
    let who = whose(&path, key, guest); let full = who.is_some_and(|w| w.0);
    let (mode, linked) = { let s = state.lock().unwrap(); (s["mode"].as_str().unwrap_or("off").to_string(), full && s["linked"] == true) };
    let (code, kind, out) = match who.map(|w| w.1) {
        Some("" | "/") if method == "GET" => ("200 OK", "text/html; charset=utf-8", crate::lang::page(include_str!("phone.html"))),
        Some("/state") if method == "GET" => ("200 OK", "application/json", { *seen.lock().unwrap() = Some(Instant::now()); shown(&state.lock().unwrap(), full).to_string() }),
        Some("/library") if method == "GET" && linked => ("200 OK", "application/json", titles.lock().unwrap().clone()),
        Some(p) if method == "POST" && (mode != "off" || linked) => match serde_json::from_slice(&body).ok().and_then(|v| command(&p[1..], &v)) {
            Some(cmd) if fits(&cmd, &mode, linked) => { let _ = tx.send(Msg::Phone(cmd)); ("200 OK", "application/json", "{}".into()) }
            _ => ("400 Bad Request", "text/plain", String::new()),
        },
        Some(_) => ("403 Forbidden", "text/plain", String::new()),
        None => ("404 Not Found", "text/plain", String::new()),
    };
    let _ = write!(c, "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\nConnection: close\r\n\r\n{out}", out.len());
}
impl Phone {
    pub fn start(key: String, tx: Sender<Msg>) -> Option<Self> {
        let l = TcpListener::bind("0.0.0.0:8097").or_else(|_| TcpListener::bind("0.0.0.0:0")).map_err(|e| log!("phone page: {e}")).ok()?;
        let base = format!("http://{}:{}", own_ip()?, l.local_addr().ok()?.port()); let url = format!("{base}/{key}");
        let (key, titles) = (Arc::new(Mutex::new(key)), Arc::new(Mutex::new("{}".to_string()))); let (k, ti) = (key.clone(), titles.clone());
        let state = Arc::new(Mutex::new(json!({ "mode": "off" })));
        let st = state.clone(); let (guest, seen) = (crate::new_device()[4..24].to_string(), Arc::new(Mutex::new(None))); let (gu, se) = (guest.clone(), seen.clone()); let busy = Arc::new(AtomicUsize::new(0));
        thread::spawn(move || for c in l.incoming().flatten() {
            if busy.load(Ordering::Relaxed) > 8 { continue; }
            busy.fetch_add(1, Ordering::Relaxed);
            let (st, tx, key, busy) = (st.clone(), tx.clone(), k.lock().unwrap().clone(), busy.clone()); let (ti, gu, se) = (ti.clone(), gu.clone(), se.clone());
            thread::spawn(move || { serve(c, (&key, &gu, &se), &st, &ti, &tx); busy.fetch_sub(1, Ordering::Relaxed); });
        });
        Some(Phone { url, base, key, state, titles, guest, seen })
    }
    pub fn guest_url(&self) -> String { format!("{}/{}", self.base, self.guest) }
    /// Somebody has the page open right now.
    pub fn watched(&self) -> bool { self.seen.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(4)) }
    pub fn set_key(&mut self, k: String) { self.url = format!("{}/{k}", self.base); *self.key.lock().unwrap() = k; }
    /// Changes whenever the page should load the titles again.
    pub fn version(&self) -> u64 { let t = self.titles.lock().unwrap(); t.len() as u64 * 31 + t.bytes().step_by(97).fold(7u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64)) % 1_000_000 }
    pub fn library(&self, t: String) { *self.titles.lock().unwrap() = t; }
    pub fn set(&self, v: Value) { let mut s = self.state.lock().unwrap(); if *s != v { *s = v; } }
}

/// Title id in "/open/<id>".
pub fn title_id(path: &str) -> Option<String> { path.strip_prefix("/open/").filter(|i| !i.is_empty() && i.len() < 40 && i.bytes().all(|b| b.is_ascii_alphanumeric())).map(String::from) }
/// Lets the launcher on this TV open a title while the app is already running, where launch parameters do not arrive.
/// Only reachable from the TV itself, and all it can do is show a title's page.
/// The page for trailers comes from here as well and says when it is done. Returns the port, 0 without one.
pub fn local(tx: Sender<Msg>) -> u16 {
    let l = match TcpListener::bind("127.0.0.1:8098").or_else(|_| TcpListener::bind("127.0.0.1:0")) { Ok(l) => l, Err(e) => { log!("launcher port: {e}"); return 0; } };
    let port = l.local_addr().map_or(0, |a| a.port());
    thread::spawn(move || for mut c in l.incoming().flatten() {
        let _ = c.set_read_timeout(Some(Duration::from_millis(700)));
        let (mut b, mut part) = (vec![], [0u8; 1024]);
        let r = loop {
            match c.read(&mut part) { Ok(n) if n > 0 => b.extend_from_slice(&part[..n]), _ => break None }
            if let Some(r) = parse(&b) { break Some(r); }
            if b.len() > 8000 { break None; }
        };
        if let Some((m, rest)) = r.as_ref().and_then(|r| Some((r.0.as_str(), r.1.strip_prefix("/trailer/")?))) {
            let page = if m == "GET" && crate::trailer::good(rest) { include_str!("trailer.html") } else { "" };
            let _ = write!(c, "HTTP/1.1 {}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{page}", if m == "GET" && page.is_empty() { "404 Not Found" } else { "200 OK" }, page.len());
            if m == "POST" { if let Some(m) = crate::trailer::word(rest) { if tx.send(m).is_err() { return; } } }
            continue;
        }
        let id = r.filter(|r| r.0 == "POST").and_then(|r| title_id(&r.1));
        let _ = write!(c, "HTTP/1.1 {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", if id.is_some() { "204 No Content" } else { "404 Not Found" });
        if let Some(id) = id { if tx.send(Msg::Open(id)).is_err() { return; } }
    });
    port
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn requests() {
        assert!(parse(b"POST /k/text HTTP/1.1\r\nContent-Length: 9\r\n\r\n{\"text\"").is_none());
        let (m, p, b) = parse(b"POST /k/text HTTP/1.1\r\ncontent-length: 2\r\n\r\n{}x").unwrap(); assert_eq!((m.as_str(), p.as_str(), b.as_slice()), ("POST", "/k/text", &b"{}"[..]));
        assert!(matches!(command("text", &json!({"text":"ab\ncd"})), Some(Cmd::Text(t)) if t == "abcd"));
        assert!(command("login", &json!({"user":"a"})).is_none() && command("x", &json!({})).is_none());
    }
    #[test] fn linked() {
        let c = |p: &str, v: Value| command(p, &v);
        assert!(matches!(c("key", json!({"k":"up"})), Some(Cmd::Press(Key::Up))) && c("key", json!({"k":"x"})).is_none() && matches!(c("volume", json!({"n":9})), Some(Cmd::Volume(1))) && matches!(c("seek", json!({"to":-5})), Some(Cmd::Seek(0))));
        let play = c("play", json!({"id":"a"})).unwrap(); assert!(fits(&play, "off", true) && !fits(&play, "search", false) && !fits(&Cmd::Text("a".into()), "off", true) && !fits(&Cmd::Next, "login", false));
        assert!(matches!(c("quote", json!({"text":"ich bin"})), Some(Cmd::Quote(t)) if t == "ich bin") && matches!(c("keep", json!({})), Some(Cmd::Keep)) && fits(&Cmd::Keep, "film", true) && !fits(&Cmd::Scene("a".into()), "search", false));
        let login = c("login", json!({"server":"s","user":"u","password":"p"})).unwrap(); assert!(fits(&login, "login", false) && !fits(&login, "off", true));
    }
    #[test] fn guests() {
        assert_eq!((whose("/abc/state", "abc", "xyz"), whose("/abc", "abc", "xyz"), whose("/xyz/text", "abc", "xyz")), (Some((true, "/state")), Some((true, "")), Some((false, "/text"))));
        assert!(whose("/abcd/state", "abc", "xyz").is_none() && whose("//state", "", "").is_none() && whose("/", "", "").is_none() && whose("x", "a", "b").is_none());
        let v = json!({ "mode": "search", "linked": true, "now": 1, "lib": 2 }); assert_eq!((shown(&v, false), shown(&v, true)), (json!({ "mode": "search" }), v.clone()));
    }
    #[test] fn launcher() { assert_eq!((title_id("/open/ab12"), title_id("/open/"), title_id("/open/a/b"), title_id("/x")), (Some("ab12".into()), None, None, None)); }
    #[test] fn addresses() {
        assert_eq!(candidates(" 192.168.1.5 "), ["http://192.168.1.5:8096", "http://192.168.1.5"]);
        assert_eq!((candidates("nas:8097/"), candidates("http://nas/web/#/home"), candidates("a b")), (vec!["http://nas:8097".to_string()], vec!["http://nas".to_string()], vec![]));
        assert_eq!(answer(br#"{"Address":"http://1.2.3.4:8096/","Name":"J"}"#), Some(("J".into(), "http://1.2.3.4:8096".into()))); assert_eq!(answer(b"x"), None);
    }
}
