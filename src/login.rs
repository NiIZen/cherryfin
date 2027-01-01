//! Signing in: phone (QR code), Quick Connect, or profile and password with the remote. The password is never stored or logged.
use crate::lang::{tf, tr};
use crate::{dl::*, gfx::*, jellyfin::*, log, page::LEFT, phone, ui::*, App, Hit, How, Key, Msg};
use std::{sync::atomic::{AtomicUsize, Ordering}, thread, time::{Duration, Instant}};

/// Counts sign-in attempts; workers of an older one stop.
static TURN: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Field { Name, Password, Address }
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Stage { #[default] Main, Servers, Type(Field) }

/// On-screen keyboard: three pages of 4 x 10 characters and a line of action keys.
#[derive(Default)]
pub struct Board { pub page: usize, pub row: usize, pub col: usize }
type Pages = [[&'static str; 4]; 3];
const GERMAN: Pages = [["1234567890", "qwertzuiop", "asdfghjkl@", "yxcvbnm.-_"], ["1234567890", "QWERTZUIOP", "ASDFGHJKL@", "YXCVBNM.-_"], [SIGNS[0], SIGNS[1], SIGNS[2], "äöüßÄÖÜ`´µ"]];
const FRENCH: Pages = [["1234567890", "azertyuiop", "qsdfghjklm", "wxcvbn@.-_"], ["1234567890", "AZERTYUIOP", "QSDFGHJKLM", "WXCVBN@.-_"], [SIGNS[0], SIGNS[1], SIGNS[2], "éèàçùâêîôû"]];
const OTHERS: Pages = [["1234567890", "qwertyuiop", "asdfghjkl@", "zxcvbnm.-_"], ["1234567890", "QWERTYUIOP", "ASDFGHJKL@", "ZXCVBNM.-_"], [SIGNS[0], SIGNS[1], SIGNS[2], "éèàáìíòóùñ"]];
const SIGNS: [&str; 3] = ["!\"§$%&/()=", "?+*#'<>|~^", "{}[]\\:;,€°"];
/// The keyboard people of a language are used to.
pub fn pages() -> &'static Pages { match crate::lang::now() { 0 => &GERMAN, 2 => &FRENCH, _ => &OTHERS } }
#[derive(PartialEq, Debug)]
pub enum Typed { Nothing, Char(char), Delete, Done }
impl Board {
    pub fn step(&mut self, k: Key) {
        let cols = if self.row == 4 { 5 } else { 10 };
        match k {
            Key::Left => self.col = (self.col + cols - 1) % cols, Key::Right => self.col = (self.col + 1) % cols,
            Key::Up if self.row == 4 => { self.row = 3; self.col = self.col * 2; } Key::Up if self.row > 0 => self.row -= 1,
            Key::Down if self.row == 3 => { self.row = 4; self.col /= 2; } Key::Down if self.row < 3 => self.row += 1,
            _ => {}
        }
    }
    pub fn press(&mut self) -> Typed {
        if self.row < 4 {
            let c = pages()[self.page][self.row].chars().nth(self.col);
            return c.map_or(Typed::Nothing, Typed::Char);
        }
        match self.col {
            0 => { self.page = if self.page == 1 { 0 } else { 1 }; Typed::Nothing } 1 => { self.page = if self.page == 2 { 0 } else { 2 }; Typed::Nothing }
            2 => Typed::Char(' '), 3 => Typed::Delete, _ => Typed::Done,
        }
    }
}

#[derive(Default)]
pub struct Login { pub stage: Stage, pub at: usize, pub server: String, pub servers: Vec<(String, String)>, pub users: Vec<(Item, bool)>, pub name: String, pub password: String, pub address: String, pub board: Board, pub busy: bool }

impl Login {
    /// Entries of the list the remote moves through.
    fn entries(&self) -> usize { match self.stage { Stage::Servers => self.servers.len() + 1, _ => self.users.len().min(4) + 2 } }
    pub fn field(&mut self) -> Option<&mut String> { match self.stage { Stage::Type(Field::Name) => Some(&mut self.name), Stage::Type(Field::Password) => Some(&mut self.password), Stage::Type(Field::Address) => Some(&mut self.address), _ => None } }
}

impl App {
    /// Shows the sign-in screen for the current server and starts Quick Connect there.
    pub fn sign_in(&mut self) {
        let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
        self.code.clear(); self.login.busy = false; self.login.users.clear(); self.login.at = 0; self.login.stage = Stage::Main;
        let tx = self.tx.clone();
        thread::spawn(move || { let _ = tx.send(Msg::Servers(phone::discover())); });
        if self.client.server.is_empty() { return; }
        let (c, tx) = (self.client.clone(), self.tx.clone());
        thread::spawn(move || {
            let on = || TURN.load(Ordering::SeqCst) == turn;
            loop {
                match c.server_name() {
                    Ok(n) => { if on() { let _ = tx.send(Msg::Server(n, c.profiles().unwrap_or_default())); } break; }
                    Err(e) => { if !on() { return; } let _ = tx.send(Msg::Failed(e)); thread::sleep(Duration::from_secs(5)); }
                }
            }
            while on() {
                let (code, secret) = match c.quick_start() {
                    Ok(x) => x,
                    Err(e) => { log!("quick connect: {e}"); let _ = tx.send(Msg::Code("–".into())); thread::sleep(Duration::from_secs(20)); continue; }
                };
                let _ = tx.send(Msg::Code(code));
                let begun = Instant::now();
                while on() && begun.elapsed() < Duration::from_secs(540) {
                    thread::sleep(Duration::from_secs(3));
                    match c.quick_finish(&secret) {
                        Ok(Some((t, u))) => { if on() { let _ = tx.send(Msg::SignedIn(t, u)); } return; }
                        Ok(None) => {}
                        Err(e) => { log!("quick connect: {e}"); if e.starts_with("HTTP") { break; } }
                    }
                }
            }
        });
    }
    pub fn signed_in(&mut self, token: String, user: String) {
        if self.signed_in { return; }
        TURN.fetch_add(1, Ordering::SeqCst);
        log!("signed in"); self.client.token = token; self.client.user = user; self.signed_in = true; self.notice.clear();
        self.login = crate::login::Login::default();
        *self.shared.lock().unwrap() = self.client.clone();
        self.who_in(String::new(), false);
        self.begin();
    }
    /// Signs in with a name and password, on another server if an address is given.
    pub fn password_login(&mut self, server: String, name: String, password: String) {
        if self.login.busy { return; }
        if name.trim().is_empty() { self.notice = tr("Bitte einen Benutzernamen eingeben").into(); return; }
        self.login.busy = true; self.notice = tr("Anmeldung läuft …").into();
        let (mut c, tx) = (self.client.clone(), self.tx.clone());
        let try_at = if server.is_empty() || server == c.server { vec![c.server.clone()] } else { phone::candidates(&server) };
        thread::spawn(move || {
            let r = (|| {
                c.server = reach(&c, &try_at)?;
                let (t, u) = c.password_login(name.trim(), &password)?;
                Ok::<_, String>((c.server.clone(), t, u))
            })();
            let _ = tx.send(Msg::Login(r));
        });
    }
    pub fn use_server(&mut self, address: String) {
        self.notice = tr("Server wird gesucht …").into(); self.login.busy = true;
        let (c, tx) = (self.client.clone(), self.tx.clone());
        thread::spawn(move || { let r = reach(&c, &phone::candidates(&address)); let _ = tx.send(Msg::UseServer(r)); });
    }
    pub fn set_server(&mut self, address: String) { self.client.server = address; *self.shared.lock().unwrap() = self.client.clone(); }

    // ---- input
    pub fn edit(&mut self, f: Field) { self.login.stage = Stage::Type(f); self.login.board = Board { row: 1, ..Board::default() }; self.notice.clear(); }
    pub fn login_done(&mut self) {
        match self.login.stage {
            Stage::Type(Field::Name) => if !self.login.name.trim().is_empty() { self.login.password.clear(); self.edit(Field::Password) },
            Stage::Type(Field::Password) => { let (n, p) = (self.login.name.clone(), self.login.password.clone()); self.password_login(String::new(), n, p); }
            Stage::Type(Field::Address) => { let a = self.login.address.clone(); if !self.login.busy { self.use_server(a); } }
            _ => {}
        }
    }
    pub fn login_type(&mut self, t: Typed) {
        match t {
            Typed::Char(c) => { let caps = self.login.board.page == 1; if let Some(f) = self.login.field() { if f.chars().count() < 200 { f.push(c); } } if caps { self.login.board.page = 0; } self.notice.clear(); }
            Typed::Delete => { if let Some(f) = self.login.field() { f.pop(); } }
            Typed::Done => self.login_done(), Typed::Nothing => {}
        }
    }
    pub fn login_key(&mut self, k: Key) {
        let n = self.login.entries();
        match (self.login.stage, k) {
            (Stage::Main, Key::Back) => if self.profiles.is_empty() { self.quit = true; } else { self.who_open(); },
            (Stage::Type(Field::Password), Key::Back) if !self.login.users.iter().any(|u| u.0.title == self.login.name) => self.edit(Field::Name),
            (Stage::Type(Field::Address), Key::Back) => { self.login.stage = Stage::Servers; self.notice.clear(); }
            (_, Key::Back) => { self.login.stage = Stage::Main; self.login.at = 0; self.notice.clear(); }
            (Stage::Type(_), Key::Ok) => { let t = self.login.board.press(); self.login_type(t); }
            (Stage::Type(_), Key::Play | Key::Toggle) => self.login_done(),
            (Stage::Type(_), k) => self.login.board.step(k),
            (_, Key::Up) => self.login.at = self.login.at.saturating_sub(1), (_, Key::Down) => self.login.at = (self.login.at + 1).min(n - 1),
            (Stage::Servers, Key::Ok) => match self.login.servers.get(self.login.at).cloned() {
                Some(s) => self.use_server(s.1), None => { self.login.address = self.client.server.trim_start_matches("http://").into(); self.edit(Field::Address); }
            },
            (Stage::Main, Key::Ok) => {
                let users = n - 2;
                if self.login.at < users {
                    let (u, locked) = self.login.users[self.login.at].clone();
                    self.login.name = u.title.clone(); self.login.password.clear();
                    if locked { self.edit(Field::Password); } else { self.password_login(String::new(), u.title, String::new()); }
                } else if self.login.at == users { self.edit(Field::Name); } else { self.login.stage = Stage::Servers; self.login.at = 0; }
            }
            _ => {}
        }
    }

    // ---- drawing
    /// QR code of the phone page on a white card.
    pub fn draw_qr(&mut self, x: i32, y: i32, size: i32) {
        let Some(url) = self.phone.as_ref().map(|p| p.url.clone()) else { return };
        if self.qr.is_none() {
            let Ok(q) = qrcodegen::QrCode::encode_text(&url, qrcodegen::QrCodeEcc::Medium) else { return };
            // Eight pixels a module keep the edges sharp.
            let (n, k) = (q.size(), 8);
            self.qr = Some(self.g.upload(&Pixels { w: n * k, h: n * k, data: (0..n * n * k * k).map(|i| if q.get_module(i % (n * k) / k, i / (n * k) / k) { 0xff000000 } else { 0xffffffff }).collect() }));
        }
        let edge = size / 11;
        self.g.round(box_at(x, y, size, size), size / 14, Color { r: 255, g: 255, b: 255, a: 255 });
        if let Some(t) = self.qr { self.g.tex(t, box_at(x + edge, y + edge, size - 2 * edge, size - 2 * edge), 1.0); }
    }
    pub fn draw_login(&mut self) {
        self.g.clear(255);
        self.g.print("Cherryfin", W / 2, 70, 64, true, CHERRY, 1);
        if let Stage::Type(f) = self.login.stage { return self.draw_typing(f); }
        let found = !self.login.server.is_empty();
        let host = self.client.server.trim_start_matches("http://").to_string();
        let t = if found { tf("Anmelden bei {}  ·  {}", &[&self.login.server, &host]) } else if host.is_empty() { tr("Jellyfin wird im Heimnetz gesucht …").into() } else { tf("Verbinde mit {} …", &[&host]) };
        self.g.print(&t, W / 2, 164, 32, false, WHITE, 1);
        let card = Color { r: 30, g: 30, b: 35, a: 255 };
        let (w, h, y) = (560, 600, 270);
        for x in [LEFT, LEFT + 600, LEFT + 1200] { self.g.round(box_at(x, y, w, h), 36, card); self.g.rim(box_at(x, y, w, h), 36, 1.0); }
        let mid = |n: i32| LEFT + n * 600 + w / 2;
        self.g.print(tr("Am Handy"), mid(0), y + 40, 38, true, WHITE, 1);
        if self.phone.is_some() {
            self.draw_qr(mid(0) - 160, y + 114, 320);
            self.g.print(tr("Code mit der Kamera scannen,"), mid(0), y + 468, 24, false, DIM, 1); self.g.print(tr("Name und Passwort eintippen oder einfügen"), mid(0), y + 504, 24, false, DIM, 1);
        } else { self.g.print(tr("Nicht verfügbar"), mid(0), y + 260, 28, false, DIM, 1); }
        self.g.print("Quick Connect", mid(1), y + 40, 38, true, WHITE, 1);
        let code = if self.code.is_empty() { "· · ·  · · ·".to_string() } else if self.code == "–" { tr("Nicht verfügbar").into() } else { let c: Vec<char> = self.code.chars().collect(); c.chunks(3).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join(" ") };
        self.g.print(&code, mid(1), y + 210, if self.code == "–" { 28 } else { 104 }, true, WHITE, 1);
        for (n, l) in [tr("Schon am Handy oder PC angemeldet?"), tr("Dort auf dein Profil tippen, „Quick Connect“"), tr("wählen und diesen Code eingeben.")].iter().enumerate() { self.g.print(l, mid(1), y + 432 + n as i32 * 36, 26, false, DIM, 1); }

        let servers = self.login.stage == Stage::Servers;
        self.g.print(if servers { tr("Server wählen") } else { tr("Mit der Fernbedienung") }, mid(2), y + 40, 38, true, WHITE, 1);
        let mut rows: Vec<(String, String, Option<Item>)> = if servers { self.login.servers.iter().map(|s| (s.0.clone(), s.1.trim_start_matches("http://").to_string(), None)).collect() } else { self.login.users.iter().take(4).map(|u| (u.0.title.clone(), String::new(), Some(u.0.clone()))).collect() };
        if servers { rows.push((tr("Adresse eingeben").into(), String::new(), None)); } else { rows.push((tr("Name und Passwort").into(), String::new(), None)); rows.push((tr("Anderer Server").into(), String::new(), None)); }
        for (n, (a, b, user)) in rows.into_iter().enumerate().take(6) {
            let d = box_at(LEFT + 1224, y + 116 + n as i32 * 78, w - 48, 70);
            let on = n == self.login.at; let l = self.lift((5, 0, n), on);
            self.g.round(d, 22, glass((22.0 + 233.0 * l) as u8));
            let c = if l > 0.5 { BLACK } else { WHITE };
            let mut x = d.x + 26;
            if let Some(u) = user {
                let id = u.id.clone();
                if let Some(t) = u.still.then(|| self.picture(&format!("u{id}"), || format!("/Users/{id}/Images/Primary?maxWidth=120&format=Png"), How::Card(52, 52, 26.0))).flatten() { self.g.tex(t, box_at(d.x + 14, d.y + 9, 52, 52), 1.0); }
                else { self.g.round(box_at(d.x + 14, d.y + 9, 52, 52), 26, CHERRY); let i: String = a.chars().take(1).collect(); self.g.print(&i, d.x + 40, d.y + 18, 26, true, WHITE, 1); }
                x = d.x + 84;
            }
            let t = self.g.cut(&a, 28, true, d.x + d.w - x - 60); self.g.print(&t, x, d.y + if b.is_empty() { 18 } else { 7 }, 28, true, c, 0);
            if !b.is_empty() { self.g.print(&b, x, d.y + 40, 20, false, if l > 0.5 { BLACK } else { DIM }, 0); }
            self.g.icon(Icon::Right, d.x + d.w - 32, d.y + 35, 22, c);
            self.hits.push((d, Hit::Login(n)));
        }
        let n = crate::lang::l(&self.notice); self.g.print(&n, W / 2, 920, 30, true, WHITE, 1);
    }
    fn draw_typing(&mut self, f: Field) {
        let (title, help) = match f { Field::Name => (tr("Benutzername").to_string(), tr("Der Name deines Jellyfin-Kontos")), Field::Password => (tf("Passwort für {}", &[&self.login.name]), tr("Wird nur zum Anmelden benutzt und nicht gespeichert")), Field::Address => (tr("Adresse des Servers").into(), tr("Zum Beispiel 192.168.1.10")) };
        let text = self.login.field().cloned().unwrap_or_default();
        // The last letter of a password stays readable for checking.
        let n = text.chars().count();
        let shown: String = if f == Field::Password { "•".repeat(n.saturating_sub(1).min(28)) + &text.chars().last().map(String::from).unwrap_or_default() } else { text.chars().skip(n.saturating_sub(36)).collect() };
        let note = crate::lang::l(&self.notice); self.draw_board(&title, &help, &note, &shown, if f == Field::Name { tr("Weiter") } else { tr("Fertig") });
    }
    /// The keyboard with a line of text above it.
    pub fn draw_board(&mut self, title: &str, help: &str, note: &str, text: &str, done: &str) {
        let title = self.g.cut(title, 40, true, 1200); self.g.print(&title, W / 2, 170, 40, true, WHITE, 1);
        let n = text.chars().count(); let shown: String = text.chars().skip(n.saturating_sub(36)).collect();
        let x0 = 500;
        self.g.round(box_at(x0, 248, 916, 84), 24, glass(34));
        let w = self.g.print(&shown, x0 + 30, 268, 34, true, WHITE, 0); self.g.rect(x0 + 34 + w, 268, 3, 44, WHITE);
        self.g.print(if note.is_empty() { help } else { note }, W / 2, 352, 25, !note.is_empty(), if note.is_empty() { DIM } else { WHITE }, 1);
        let (page, at) = (self.login.board.page, (self.login.board.row, self.login.board.col));
        let label = |r: usize, c: usize| if r < 4 { pages()[page][r].chars().nth(c).map(String::from).unwrap_or_default() } else { [if page == 1 { "abc" } else { "ABC" }, if page == 2 { "abc" } else { "!?#" }, tr("Leer"), tr("Löschen"), done][c].to_string() };
        for r in 0..5 { for c in 0..if r == 4 { 5 } else { 10 } {
            let base = if r == 4 { box_at(x0 + c as i32 * 184, 420 + 4 * 92, 176, 82) } else { box_at(x0 + c as i32 * 92, 420 + r as i32 * 92, 84, 82) };
            let l = self.lift((6, r, c), at == (r, c)); let d = grow(base, 1.0 + 0.08 * l);
            if l > 0.0 { self.g.shadow(d, 0.5 * l); }
            self.g.round(d, 18, glass(((if r == 4 { 44.0 } else { 26.0 }) * (1.0 - l) + 255.0 * l) as u8));
            let s = if r == 4 { 26 } else { 34 };
            self.g.print(&label(r, c), base.x + base.w / 2, base.y + 41 - s * 3 / 5, s, true, if l > 0.5 { BLACK } else { WHITE }, 1);
            self.hits.push((base, Hit::Board(r, c)));
        } }
        if self.phone.is_some() { self.draw_qr(1520, 480, 240); self.g.print(tr("Lieber am Handy?"), 1640, 736, 26, true, WHITE, 1); self.g.print(tr("Scannen und einfügen"), 1640, 772, 24, false, DIM, 1); }
        self.g.print(tr("Zurück bricht ab"), W / 2, 930, 24, false, DIM, 1);
    }
}
/// The first address where Jellyfin answers.
fn reach(c: &Client, list: &[String]) -> Result<String, String> {
    if list.iter().any(|a| a.starts_with("https:")) { return Err(tr("HTTPS-Adressen gehen noch nicht, bitte die Adresse im Heimnetz nehmen").into()); }
    for a in list { let mut c = c.clone(); c.server = a.clone(); if c.server_name().is_ok() { return Ok(a.clone()); } }
    Err(tr("Unter dieser Adresse antwortet kein Jellyfin").into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn keyboard() {
        assert!(pages().iter().flatten().all(|r| r.chars().count() == 10));
        let mut b = Board { row: 3, col: 9, ..Board::default() };
        assert_eq!(b.press(), Typed::Char('_')); b.step(Key::Right); assert_eq!(b.col, 0); b.step(Key::Down); assert_eq!((b.row, b.col), (4, 0));
        assert_eq!(b.press(), Typed::Nothing); assert_eq!(b.page, 1); b.step(Key::Left); assert_eq!(b.press(), Typed::Done); b.step(Key::Up); assert_eq!((b.row, b.col), (3, 8));
        assert_eq!(b.press(), Typed::Char('-'));
    }
}
