//! Keeps a WebSocket to Jellyfin open, which reports new, changed and removed titles and what was watched elsewhere.
use crate::{jellyfin::Client, log, Msg};
use serde_json::Value;
use std::{io::{ErrorKind, Read, Write}, net::{TcpStream, ToSocketAddrs}, sync::{atomic::{AtomicUsize, Ordering}, mpsc::Sender}, thread, time::{Duration, Instant}};

static TURN: AtomicUsize = AtomicUsize::new(0);

/// What changed: titles added, and titles whose pictures may be out of date.
#[derive(Debug, PartialEq, Default)]
pub struct News { pub added: usize, pub changed: Vec<String> }

pub fn news(v: &Value) -> Option<News> {
    let ids = |k: &str| v["Data"][k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(|s| s.replace('-', ""))).collect::<Vec<_>>();
    match v["MessageType"].as_str()? {
        "LibraryChanged" => { let n = News { added: ids("ItemsAdded").len(), changed: ids("ItemsUpdated") }; (n.added > 0 || !n.changed.is_empty() || !ids("ItemsRemoved").is_empty()).then_some(n) }
        "UserDataChanged" => Some(News::default()),
        _ => None,
    }
}
/// Takes one complete frame off the buffer: (final, opcode, payload).
fn frame(b: &mut Vec<u8>) -> Option<(bool, u8, Vec<u8>)> {
    if b.len() < 2 { return None; }
    let (mut at, mut len) = (2, (b[1] & 127) as u64);
    let more = match len { 126 => 2, 127 => 8, _ => 0 };
    if b.len() < at + more { return None; }
    if more > 0 { len = b[2..2 + more].iter().fold(0, |a, x| a << 8 | *x as u64); at += more; }
    if b[1] & 128 != 0 { at += 4; } // servers never mask, but skip it properly
    if len > 8 << 20 { b.clear(); return Some((true, 8, vec![])); }
    if b.len() < at + len as usize { return None; }
    let head = b[0]; let body = b[at..at + len as usize].to_vec(); b.drain(..at + len as usize);
    Some((head & 128 != 0, head & 15, body))
}
fn send(s: &mut TcpStream, op: u8, body: &[u8]) -> std::io::Result<()> {
    let mask = [0x5a, 0x13, 0xc4, 0x77];
    let mut f = vec![0x80 | op, 0x80 | body.len().min(125) as u8]; f.extend(mask);
    f.extend(body.iter().take(125).enumerate().map(|(i, b)| b ^ mask[i % 4])); s.write_all(&f)
}
/// Host with port, and the path in front of Jellyfin's own ones.
fn split(server: &str) -> Option<(String, String)> {
    let r = server.strip_prefix("http://")?;
    let (h, p) = r.split_once('/').map_or((r, String::new()), |(h, p)| (h, format!("/{p}")));
    Some((if h.contains(':') { h.into() } else { format!("{h}:80") }, p))
}
fn listen(c: &Client, tx: &Sender<Msg>, on: &dyn Fn() -> bool, again: bool) -> Result<(), String> {
    let (host, base) = split(&c.server).ok_or("no plain address")?;
    let to = host.to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("unknown host")?;
    let mut s = TcpStream::connect_timeout(&to, Duration::from_secs(6)).map_err(|e| e.to_string())?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    write!(s, "GET {base}/socket?deviceId={} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: Y2hlcnJ5ZmluLW5hdGl2ZQ==\r\nSec-WebSocket-Version: 13\r\nAuthorization: {}\r\n\r\n", c.device, c.auth()).map_err(|e| e.to_string())?;
    let (mut b, mut part, mut text, mut open) = (vec![], [0u8; 8192], vec![], false);
    let (mut beat, mut every, mut heard) = (Instant::now(), Duration::from_secs(30), Instant::now());
    while on() {
        match s.read(&mut part) {
            Ok(0) => return Err("closed".into()),
            Ok(n) => { b.extend_from_slice(&part[..n]); heard = Instant::now(); }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
            Err(e) => return Err(e.to_string()),
        }
        if !open {
            let Some(end) = b.windows(4).position(|w| w == b"\r\n\r\n") else { if heard.elapsed() > Duration::from_secs(10) { return Err("no answer".into()); } continue };
            let head = String::from_utf8_lossy(&b[..end]).to_string(); b.drain(..end + 4);
            if head.split(' ').nth(1) != Some("101") { return Err(head.lines().next().unwrap_or("").to_string()); }
            log!("sync: connected"); open = true;
            // Something may have changed while the connection was down.
            if again { let _ = tx.send(Msg::News(News::default())); }
        }
        while let Some((last, op, body)) = frame(&mut b) {
            match op {
                0..=2 => {
                    text.extend(body); if !last { continue; }
                    let v: Value = serde_json::from_slice(&std::mem::take(&mut text)).unwrap_or(Value::Null);
                    if v["MessageType"] == "ForceKeepAlive" { every = Duration::from_secs(v["Data"].as_u64().unwrap_or(60).clamp(10, 600) / 2); beat = Instant::now() - every; }
                    // Wishes of other devices and of a group watching together.
                    if matches!(v["MessageType"].as_str(), Some("Play" | "Playstate" | "GeneralCommand" | "SyncPlayCommand" | "SyncPlayGroupUpdate")) { if tx.send(Msg::Remote(v)).is_err() { return Ok(()); } continue; }
                    if let Some(n) = news(&v) { log!("sync: {} {} added, {} changed", v["MessageType"], n.added, n.changed.len()); if tx.send(Msg::News(n)).is_err() { return Ok(()); } }
                }
                8 => return Err("closed by server".into()),
                9 => send(&mut s, 10, &body).map_err(|e| e.to_string())?,
                _ => {}
            }
        }
        if beat.elapsed() >= every { beat = Instant::now(); send(&mut s, 1, br#"{"MessageType":"KeepAlive"}"#).map_err(|e| e.to_string())?; }
        if heard.elapsed() > every * 4 { return Err("silent".into()); }
    }
    Ok(())
}
pub fn stop() { TURN.fetch_add(1, Ordering::SeqCst); }
pub fn start(c: Client, tx: Sender<Msg>) {
    let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
    thread::spawn(move || {
        let on = || TURN.load(Ordering::SeqCst) == turn;
        let (mut wait, mut again) = (5, false);
        while on() {
            let begun = Instant::now();
            if let Err(e) = listen(&c, &tx, &on, again) { log!("sync: {e}"); }
            again = true;
            wait = if begun.elapsed() > Duration::from_secs(60) { 5 } else { (wait * 2).min(60) };
            for _ in 0..wait { if !on() { return; } thread::sleep(Duration::from_secs(1)); }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test] fn frames() {
        let mut b = vec![0x81, 3, b'a', b'b', b'c', 0x01, 126, 1, 0]; assert_eq!(frame(&mut b), Some((true, 1, b"abc".to_vec()))); assert_eq!(frame(&mut b), None);
        b.extend(vec![7u8; 256]); let f = frame(&mut b).unwrap(); assert_eq!((f.0, f.1, f.2.len(), b.len()), (false, 1, 256, 0));
    }
    #[test] fn messages() {
        assert_eq!(news(&json!({"MessageType":"LibraryChanged","Data":{"ItemsAdded":["a"],"ItemsUpdated":["0-1"]}})), Some(News { added: 1, changed: vec!["01".into()] }));
        assert_eq!(news(&json!({"MessageType":"LibraryChanged","Data":{"ItemsAdded":[],"ItemsUpdated":[]}})), None); assert_eq!(news(&json!({"MessageType":"Sessions"})), None);
        assert_eq!((split("http://a:1/jf"), split("http://a"), split("https://a")), (Some(("a:1".into(), "/jf".into())), Some(("a:80".into(), String::new())), None));
    }
}
