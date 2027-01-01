//! Cherryfin Native: a small native Jellyfin client for LG webOS TVs.
mod lang; mod frost; mod aim; mod strip; mod fine; mod told; mod warm; mod second; mod quotes; mod scenes; mod know; mod until; mod gaps; mod fresh; mod who; mod ready; mod map; mod cam; mod remote; mod review; mod push; mod together; mod trailer; mod dl; mod find; mod gfx; mod jellyfin; mod kids; mod log; mod login; mod luna; mod motion; mod about; mod discover; mod services; mod surprise; mod web; mod settings; mod mini; mod mkv; mod page; mod phone; mod player; mod ratings; mod subs; mod sync; mod ui;

use lang::{tf, tr}; use dl::*; use gfx::*; use jellyfin::*; use page::*; use player::{Note, Player};
use settings::{get, on, K};
use serde_json::{json, Value};
use std::{collections::{HashMap, VecDeque}, path::{Path, PathBuf}, sync::{mpsc::{channel, Receiver, Sender}, Arc, Mutex}, thread, time::{Duration, Instant}};

const APP: &str = "org.cherryfin.nativetv";
/// The last tab is the search screen; the others are pages in this order.
const TABS: [&str; 9] = ["Start", "Filme", "Serien", "Genres", "Sammlungen", "Favoriten", "Entdecken", "Suche", "Einstellungen"];
const SEARCH: usize = 7;
const SETUP: usize = 8;
/// The order on screen: the search stands apart as a round button before the first tab.
const ORDER: [usize; 9] = [SEARCH, 0, 1, 2, 3, 4, 5, 6, SETUP];
const VIEWS: [View; 7] = [View::Home, View::Movies, View::Series, View::Genres, View::Collections, View::Favorites, View::Discover];
/// Tags of bus replies that do not belong to a film; those have a generation above the lowest four bits.
const LIFE: usize = 8;
const LOCALE: usize = 11;
const LONG: Duration = Duration::from_millis(550);

enum Msg { Code(String), SignedIn(String, String), SignedOut, Failed(String), Picture(String, Option<Pixels>), Subs(usize, usize, Result<subs::Subs, String>),
    Loaded(View, Option<Item>, Vec<Row>), Details(Item), Around(usize, Option<Item>, Parts), Hits(usize, Vec<Item>), Lack(Vec<Item>), Changed, Index(Vec<Item>),
    Open(String), News(sync::News), Admin(bool, String, bool), Stars(String, Vec<ratings::Rating>), Service(usize, Result<discover::Service, String>), Asked(String, Result<(), String>), Rated, Say(String), Cam(usize, Pixels), Fresh(String, Option<Vec<Row>>), People(Vec<(Item, bool)>), There(Result<(ready::Waiting, Vec<(String, bool)>, bool), String>), Back, Tube(String), Trailer(Result<trailer::Found, String>), Remote(Value), Groups(Vec<together::Listed>), Together(String, i64, Box<Item>), Clock(i64), Begin(Box<Item>), Review(Result<Vec<review::Play>, String>), Offers(String, Result<Vec<(String, String)>, String>), Fetched(String, Result<Item, String>), Replaced(String), Servers(Vec<(String, String)>), Server(String, Vec<(Item, bool)>), UseServer(Result<String, String>), Login(Result<(String, String, String), String>), Phone(phone::Cmd),
    Second(usize, usize, Result<subs::Subs, String>), Quotes(String, Vec<Item>), Facts(String, Vec<know::Fact>), Cast(Result<Arc<map::Cast>, String>), Told(String, Option<Vec<(String, String)>>) }
/// How a picture is prepared: untouched, cut to a card's shape with round corners, blurred, or one tile of a sheet.
enum How { Whole, Card(i32, i32, f32), Fit(i32, i32), Blur, Tile(Rect) }
struct Pic { tex: Option<Tex>, used: u64, born: Instant, failed: bool }
/// Things the pointer can hit.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Tab(usize), Card(usize, usize), Button(usize), Edge(usize, i32), Key(usize), Found(usize), Act(usize), Row(usize), Letter(usize), Lock, Me, Face(usize), Pad(usize), Pick(usize), Part(usize), Line(usize), Opt(usize), Login(usize), Board(usize, usize), Cam, Shut, Turn(bool), Node(usize), Mini(usize), Ctl(Ctl) }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ctl { Bar, /** Back to where it was before a jump. */ Return, Keep, Back, Toggle, On, Pick(What), Next, Intro }
/// What can be chosen for a film, before or while it plays.
#[derive(Clone, Copy, PartialEq, Debug)]
enum What { Audio, Subs, Quality, Chapters, Tech, Group,
    /// Subtitles on offer from the internet; opens from the subtitles.
    Fetch,
    /// The subtitle above the subtitle; opens from there as well.
    Second,
    /// Kept scenes of the running film.
    Scenes,
    /// The own rating; stands alone.
    Rate }
const WHATS: [(What, &str); 7] = [(What::Audio, "Ton"), (What::Subs, "Untertitel"), (What::Quality, "Qualität"), (What::Chapters, "Kapitel"), (What::Tech, "Technik"), (What::Group, "Gemeinsam"), (What::Scenes, "Szenen")];
const FETCH: &str = "Im Internet suchen …";
const TWO: &str = "Zweiter Untertitel …";
/// The list a menu belongs to.
fn tab_of(w: What) -> What { if matches!(w, What::Fetch | What::Second) { What::Subs } else { w } }
#[derive(Clone, Copy, PartialEq)]
struct Menu { what: What, at: usize }
/// Where the keys are while the bar of a film is open: on the time line, or on a button. The first button pauses, the lists follow.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Bar { Line, Set, Keep }
enum Drawn { Pictures(Vec<(Tex, Rect)>), Text(Vec<String>) }
impl Default for Drawn { fn default() -> Self { Drawn::Text(vec![]) } }
#[derive(Clone, Copy, PartialEq, Debug)]
#[allow(dead_code)]
enum Key { Up, Down, Left, Right, Ok, Back, Play, Pause, Toggle, Stop, Forward, Rewind }

fn key(scancode: i32, sym: i32) -> Option<Key> {
    Some(match (scancode, sym) {
        (82, _) => Key::Up, (81, _) => Key::Down, (80, _) => Key::Left, (79, _) => Key::Right,
        (40, _) | (88, _) => Key::Ok, (41, _) | (482, _) => Key::Back,
        (261, _) | (44, _) => Key::Toggle, (260, _) => Key::Stop,
        _ => return None,
    })
}
fn clock(ms: i64) -> String { let s = ms.max(0) / 1000; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }

/// Remembered languages: which sound track and subtitle to start with.
fn choose(i: &Item, prefs: &Value) -> (usize, Option<usize>) {
    let mut audio = match get(K::Sound) {
        -1 => i.default_audio,
        -2 => prefs["audio"].as_str().filter(|l| i.audio_lang.get(i.default_audio).map(String::as_str) != Some(*l)).and_then(|l| i.audio_lang.iter().position(|a| a == l)).unwrap_or(i.default_audio),
        n => i.audio_lang.iter().position(|l| settings::speaks(l, n)).unwrap_or(i.default_audio),
    };
    let spoken = |n: usize| i.audio.get(n).is_some_and(|a| { let t = a.1.to_lowercase(); ["audiodeskription", "audio description", "descriptive", "hörfilm"].iter().any(|w| t.contains(w)) });
    if on(K::NoAd) && spoken(audio) { audio = (0..i.audio.len()).find(|n| !spoken(*n) && i.audio_lang.get(*n) == i.audio_lang.get(audio)).unwrap_or(audio); }
    let forced = prefs["forced"] == true; let lang = get(K::SubLang);
    let sub = match get(K::Subs) {
        0 => prefs["sub"].as_str().filter(|l| *l != "off").and_then(|l| i.subs.iter().position(|s| s.lang == l && s.forced == forced).or(i.subs.iter().position(|s| s.lang == l && !forced))),
        1 => None,
        2 => i.subs.iter().position(|s| s.forced && settings::speaks(&s.lang, lang)),
        _ => i.subs.iter().position(|s| !s.forced && settings::speaks(&s.lang, lang)).or(i.subs.iter().position(|s| settings::speaks(&s.lang, lang))),
    };
    (audio, sub)
}
/// When to offer the next episode: at the credits if they are plausible, else 30 seconds before the end.
fn credits_at(dur: i64, outro: Option<i64>) -> i64 { outro.filter(|o| *o > dur / 2 && *o < dur).unwrap_or(dur - 30_000).max(0) }

fn read_json(p: &Path) -> Value { std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null) }
fn save_session(p: &Path, v: &Value) {
    use std::os::unix::fs::PermissionsExt;
    let ok = std::fs::write(p, v.to_string());
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600));
    if let Err(e) = ok { log!("session not saved: {e}"); }
}
fn new_device() -> String {
    let mut b = [0u8; 12];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") { let _ = std::io::Read::read_exact(&mut f, &mut b); }
    "cfn-".to_string() + &b.iter().map(|x| format!("{x:02x}")).collect::<String>()
}

/// Last request first, so what is on screen now loads before what was scrolled past.
type Jobs = Arc<(Mutex<Vec<(String, String, How)>>, std::sync::Condvar)>;
fn picture_workers(sdl: &'static Sdl, c: Arc<Mutex<Client>>, tx: Sender<Msg>) -> Jobs {
    let jobs: Jobs = Default::default();
    let img = Arc::new(Img::load());
    // The sheet preview pictures were cut from last.
    let sheet: Arc<Mutex<Option<(String, Pixels)>>> = Default::default();
    for _ in 0..4 {
        let (jobs, c, tx, img, sheet) = (jobs.clone(), c.clone(), tx.clone(), img.clone(), sheet.clone());
        thread::spawn(move || loop {
            let (id, path, how) = { let mut q = jobs.0.lock().unwrap(); loop { if let Some(j) = q.pop() { break j; } q = jobs.1.wait(q).unwrap(); } };
            let client = c.lock().unwrap().clone();
            let get = |radius: f32| client.image(&path).ok().and_then(|b| img.as_ref().as_ref().ok().and_then(|i| decode(sdl, i, &b, radius)));
            let pic = match how {
                How::Whole => get(0.0), How::Fit(w, h) => get(0.0).and_then(|p| fit_card(&p, w, h, 16.0)), How::Card(w, h, r) => get(0.0).and_then(|p| shape(p, w, h, r)), How::Blur => get(0.0).map(|p| blur(&p)),
                How::Tile(r) => { let mut s = sheet.lock().unwrap(); if s.as_ref().is_none_or(|s| s.0 != path) { *s = get(0.0).map(|p| (path.clone(), p)); } s.as_ref().and_then(|s| crop(&s.1, r, 16.0)) }
            };
            if tx.send(Msg::Picture(id, pic)).is_err() { return; }
        });
    }
    jobs
}

struct App {
    g: Gfx, luna: luna::Luna, client: Client, shared: Arc<Mutex<Client>>, session: PathBuf, prefs_at: PathBuf, prefs: Value,
    tx: Sender<Msg>, rx: Receiver<Msg>, reports: Sender<(String, Value)>,
    code: String, notice: String, signed_in: bool,
    tabs: Vec<Page>, tab: usize, tab_at: usize, on_tabs: bool, over: Vec<Page>, search: Search, search_at: Option<Instant>, index: find::Index, indexed: Option<Instant>, login: login::Login, phone: Option<phone::Phone>, qr: Option<Tex>, key: String,
    last_played: Option<String>, focus_at: Instant, page_at: Instant, /** The last page turned by the bar: when, and to which side. */ side: (Instant, f32), turn: Option<ui::Turn>, aim: aim::Aim, wanted: Option<String>,
    context: Option<(Item, Vec<Act>, usize)>, context_at: Instant, press: Option<Instant>, pressed: Option<Hit>,
    hits: Vec<(Rect, Hit)>, hover: Option<Hit>, mouse: (i32, i32), pointer: bool,
    pics: HashMap<String, Pic>, ready: VecDeque<(String, Pixels)>, jobs: Jobs, tick: u64, dt: f32, moving: bool, lifts: HashMap<(usize, usize, usize), motion::Spring>, pill: (motion::Spring, motion::Spring),
    back: (String, String), back_at: Instant, thumb: String,
    player: Option<Player>, generation: usize, osd: Instant, reported: Instant, play_session: String, stamp: u64,
    next: Option<Item>, parts: Parts, rescued: HashMap<String, Level>, spare: Option<Level>, hint: Option<(String, Instant)>, osd_tick: u64, tech: bool, offers: Option<Vec<(String, String)>>, offer_hidden: bool, cut_hidden: i64, alone: i32, sleep: Option<Instant>, panel: settings::Panel, view: ui::PanelView, me: String, hz: i32, minute: i64, leaving: Option<Instant>,
    menu: Option<Menu>, look: motion::Look, sheet: about::Sheet, hero: (String, Instant), subs: Option<subs::Subs>, sub_note: Option<(String, Instant)>, sub_key: Option<usize>, sub_drawn: Drawn, quiet: bool, picks: HashMap<String, (usize, Option<usize>)>, quality: HashMap<String, Option<Level>>, stars: HashMap<String, Option<Vec<ratings::Rating>>>,
    /// The open bar of a film, whether a paused picture stands without it, the film in the corner and where one just ended.
    bar: Option<Bar>, calm: bool, mini: Option<mini::Mini>,
    /// The pointer rests at the edge: since when, and the last push.
    edge: Option<(Instant, Instant, bool)>, /// Something else lies under the pointer once the page rests.
    rest: bool, /// When Back ended a film: a second press that comes too late must not leave the page as well.
    left: Option<Instant>,
    news: Option<Instant>, note_at: Option<Instant>, added: usize, admin: bool,
    /// The number pad, wrong tries, and whether something follows a new PIN.
    services: discover::Services, services_at: PathBuf, form: Option<services::Form>, surprise: Option<surprise::Surprise>,
    pin: Option<kids::Pin>, pin_wrong: u32, pin_wait: Option<Instant>, pin_then: bool,
    cam: Option<cam::Cam>, cam_turn: usize, pairing: Option<Instant>, review: Option<review::Review>,
    /// Watching together: the group, those on offer, what to bring along, how far the server's clock is ahead.
    group: Option<together::Group>, groups: Option<Vec<together::Listed>>, group_want: Option<(String, i64)>, offset: i64, clock_at: Option<Instant>, linked: bool,
    push: push::Push, quit: bool, dirty: bool,
    /// A film loaded before anybody asked for it, and when the running one was asked for.
    warm: warm::Warm, asked_at: Instant, second: second::Second,
    /// What is said in the films, and the scenes last found for the phone.
    /// Everybody signed in on this TV, the choice between them, and whether the focus is on the own picture in the bar.
    profiles: Vec<who::Profile>, who: Option<who::Who>, face: bool, /** What was asked for and is not there yet. */ ready_for: ready::Ready, wishes_at: PathBuf, testing: bool,
    /// The own window, and the trailer the second app was asked to show.
    window: P, /** Where this TV's own programs reach the app. */ port: u16, tube: Option<String>, fresh: fresh::Found,
    strip: strip::Strip, fine: fine::Fine, told: told::Told, reader: Arc<quotes::Reader>, lines_at: PathBuf, found: (String, Vec<Item>),
    know: know::Know, map: Option<map::Map>, cast: Option<Arc<map::Cast>>,
}

impl App {
    fn picture(&mut self, id: &str, path: impl FnOnce() -> String, how: How) -> Option<Tex> {
        let t = self.tick;
        // A failed picture gets another chance after a while.
        if let Some(e) = self.pics.get_mut(id).filter(|e| !e.failed || e.born.elapsed() < Duration::from_secs(30)) { e.used = t; return e.tex; }
        self.pics.insert(id.into(), Pic { tex: None, used: t, born: Instant::now(), failed: false });
        self.jobs.0.lock().unwrap().push((id.into(), path(), how));
        self.jobs.1.notify_one();
        None
    }
    /// Frees pictures not seen for longest: cards beyond 140, full-size backdrops beyond 4.
    fn trim(&mut self) {
        for (big, most, keep) in [(false, 140, 100), (true, 4, 3)] {
            let mut ages: Vec<u64> = self.pics.iter().filter(|p| p.0.starts_with('b') == big && p.1.tex.is_some()).map(|p| p.1.used).collect();
            if ages.len() <= most { continue; }
            ages.sort_unstable();
            let limit = ages[ages.len() - keep].min(self.tick.saturating_sub(1));
            let g = &self.g;
            self.pics.retain(|id, p| { let keep = id.starts_with('b') != big || p.tex.is_none() || p.used > limit; if !keep { if let Some(t) = p.tex { g.free(t); } } keep });
        }
    }
    /// Runs a request in the background; failures end up as a notice.
    fn fetch(&self, f: impl FnOnce(&Client) -> Result<Msg, String> + Send + 'static) {
        let (c, tx, turn) = (self.client.clone(), self.tx.clone(), who::TURN.load(std::sync::atomic::Ordering::SeqCst));
        thread::spawn(move || { let m = f(&c); if who::TURN.load(std::sync::atomic::Ordering::SeqCst) != turn { return; } let _ = tx.send(m.unwrap_or_else(|e| if e == "HTTP 401" { Msg::SignedOut } else { log!("fetch: {e}"); Msg::Failed(e) })); });
    }
    fn page_mut(&mut self) -> Option<&mut Page> { let t = self.tab; match self.over.last_mut() { Some(p) => Some(p), None => self.tabs.get_mut(t) } }
    fn searching(&self) -> bool { self.over.is_empty() && self.tab == SEARCH }
    fn setup(&self) -> bool { self.over.is_empty() && self.tab == SETUP }
    fn tab_shown(n: usize) -> bool { match n { 1 => on(K::TabMovies), 2 => on(K::TabSeries), 3 => on(K::TabGenres), 4 => on(K::TabCollections), 5 => on(K::TabFavorites), 6 => on(K::TabDiscover), _ => true } }
    /// The next tab shown on that side, round the ends.
    fn tab_beside(n: usize, dir: usize) -> usize { let at = ORDER.iter().position(|t| *t == n).unwrap_or(1); (1..=ORDER.len()).map(|k| ORDER[(at + k * dir) % ORDER.len()]).find(|t| Self::tab_shown(*t)).unwrap_or(0) }
    fn load(&self, v: View) {
        if matches!(v, View::Discover | View::Calendar) {
            // What needs no list from the internet stands there at once.
            let (have, sv, tx) = (self.index.items.clone(), self.services.clone(), self.tx.clone());
            return self.fetch(move |c| {
                if v == View::Discover { let _ = tx.send(Msg::Loaded(v.clone(), None, discover::doors())); }
                let t = Instant::now(); let have = if have.is_empty() { c.index()? } else { have };
                let r = if v == View::Discover { discover::page(&have, &sv) } else { discover::calendar(&have, &sv)? };
                log!("{v:?}: {:?} in {:?}", r.iter().map(|r| r.items.len()).collect::<Vec<_>>(), t.elapsed()); Ok(Msg::Loaded(v, None, r))
            });
        }
        match v {
            View::Gaps => { let f = self.gaps_load(false); return self.fetch(move |c| f(&c)); }
            // Without collections on the server the film series take their place.
            View::Collections => { let f = self.gaps_load(true); return self.fetch(move |c| { let (h, r) = c.view(&v)?; log!("Collections: {:?}", r.iter().map(|r| r.items.len()).collect::<Vec<_>>()); if r.iter().any(|r| !r.items.is_empty()) { Ok(Msg::Loaded(v, h, r)) } else { f(&c) } }); }
            View::Until(at) => {
                let have = self.index.items.clone(); let mut going: Vec<Item> = vec![];
                for i in self.tabs[0].rows.iter().flat_map(|r| &r.items) { if (i.kind == Kind::Episode || i.kind == Kind::Movie && i.resume_ms > 0) && !going.iter().any(|x| x.id == i.id) { going.push(i.clone()); } }
                return self.fetch(move |c| { let have = if have.is_empty() { c.index()? } else { have }; Ok(Msg::Loaded(v, None, until::rows(&have, &going, until::now(), at, &until::name))) });
            }
            _ => {}
        }
        let kept = if v == View::Favorites { scenes::row(&self.prefs) } else { None };
        self.fetch(move |c| {
            let (t, said) = (Instant::now(), lang::now()); let (h, r) = c.view(&v)?;
            // On the very first start the TV names its language only while the start page is on its way.
            let (h, mut r) = if lang::now() != said { c.view(&v)? } else { (h, r) };
            if let Some(k) = kept { r.insert(0, k); } log!("{v:?}: {:?} in {:?}", r.iter().map(|r| r.items.len()).take(12).collect::<Vec<_>>(), t.elapsed()); Ok(Msg::Loaded(v, h, r))
        });
    }
    /// Loads the open tab when it is new or old.
    fn show_tab(&mut self) {
        self.fetch_tab(self.tab);
    }
    /// Already while the mark is on its way there, so that the page is ready when it opens.
    fn fetch_tab(&mut self, n: usize) {
        let Some(p) = self.tabs.get_mut(n) else { return };
        if p.asked.is_none_or(|t| t.elapsed() > Duration::from_secs(600)) { p.asked = Some(Instant::now()); let v = p.view.clone(); self.load(v); }
    }
    fn reload(&mut self) {
        let mut v: Vec<View> = self.over.iter().filter(|p| p.detail()).map(|p| p.view.clone()).collect();
        for (n, p) in self.tabs.iter_mut().enumerate() { if n == 0 || n == self.tab { p.asked = Some(Instant::now()); v.push(p.view.clone()); } else { p.asked = None; } }
        for v in v { self.load(v); }
    }
    fn push(&mut self, v: View, title: &str) {
        let mut p = Page::new(v.clone(), title); p.admin = self.admin;
        if let View::Pictures(..) = v { p.head = self.page_mut().and_then(|p| p.head.clone().or(p.focused().cloned())); }
        self.keep(false); self.over.push(p); self.on_tabs = false; self.focus_at = Instant::now(); self.page_at = Instant::now(); self.load(v);
    }
    /// `direct` plays films and episodes right away.
    fn open(&mut self, i: Item, direct: bool) {
        self.notice.clear();
        match i.kind {
            Kind::Genre => self.push(View::Genre(i.id), &lang::genre(&i.title)), Kind::Collection => self.push(View::Collection(i.id), &i.title), Kind::Person => self.push(View::Person(i.id), &i.title),
            Kind::Episode => self.start(i, false), Kind::Scene => self.play_scene(&i),
            Kind::Door => match i.id.as_str() {
                "surprise" => { self.fill_index(); self.surprise = Some(Default::default()); }
                "genres" => self.push(View::Genres, tr("Genres")), "collections" => self.push(View::Collections, tr("Sammlungen")), "favorites" => self.push(View::Favorites, tr("Favoriten")),
                "until" => self.until_open(None), "gaps" => { self.push(View::Gaps, tr("Filmreihen ergänzen")); if !self.lines_at.with_file_name(gaps::file()).exists() { self.say(tr("Filmreihen werden verglichen. Beim ersten Mal dauert das etwas")); } }
                "map" => { let head = self.over.last().filter(|p| p.detail()).and_then(|p| p.head.clone()); self.map_open(head); }
                t if t.starts_with("until:") => self.until_open(t[6..].parse().ok()),
                "calendar" => self.push(View::Calendar, tr("Kalender")), "together" => self.group_open(), "review" => self.review_open(),
                _ if self.services.0[discover::SEERR].is_none() => self.say(tr("Dafür Seerr verbinden: Einstellungen, Entdecken")),
                _ => { let from = self.tab; self.go_tab(SEARCH); self.on_tabs = false; self.search.clear(); self.search.wish = Some(from); self.show_hits(); self.lack_load(); }
            },
            Kind::Wish => { let mut a = if i.asked == 0 { vec![Act::Wish] } else { vec![] }; if i.has_trailer() { a.push(Act::Trailer); } a.push(Act::Info); self.context = Some((i, a, 0)); self.context_at = Instant::now(); }
            Kind::Soon if fresh::known(&i) => if fresh::can_ask(&i, &self.services) { self.context = Some((i, vec![Act::Wish, Act::Info], 0)); self.context_at = Instant::now(); } else { self.act(Act::Info, i); },
            Kind::Soon if !i.poster_of.is_empty() => { let t = i.title.clone(); self.push(View::Detail(i.poster_of), &t); }
            Kind::Soon if i.has_trailer() => { self.context = Some((i, vec![Act::Trailer, Act::Info], 0)); self.context_at = Instant::now(); }
            Kind::Soon => self.act(Act::Info, i),
            Kind::About => {
                let here = self.page_mut().map_or(Hit::Card(0, 0), |p| Hit::Card(p.row, p.cols.get(p.row).copied().unwrap_or(0)));
                let from = self.hits.iter().rev().find(|h| h.1 == here).map_or(Rect { x: W / 2 - 280, y: H / 2 - 250, w: 560, h: 500 }, |h| h.0);
                self.sheet = about::Sheet { item: Some(i), on: true, from, ..Default::default() };
            }
            Kind::Picture => { self.context = Some((i, vec![Act::Use], 0)); self.context_at = Instant::now(); }
            Kind::Movie if direct => self.start(i, false),
            _ => self.push(View::Detail(i.id), &i.title),
        }
    }
    fn start(&mut self, mut i: Item, over: bool) {
        if self.kids_done(&i.id) { return self.say(tr("Für heute ist Schluss. Morgen geht es weiter!")); }
        if over { i.resume_ms = 0; }
        if self.group.is_some() { self.say(tr("Startet gleich bei allen …")); return self.group_queue(&i.id, i.resume_ms); }
        if i.source.is_empty() { self.notice = tr("Lade …").into(); self.fetch(move |c| c.details(&i.id).map(|mut d| { if over { d.resume_ms = 0; } Msg::Details(d) })); }
        else { self.play(i, None, None); }
    }
    fn act(&mut self, a: Act, i: Item) {
        if i.kind == Kind::Scene { return self.scene_act(a, i); }
        match a {
            Act::Drop => {}
            Act::Play => self.start(i, false), Act::Restart => self.start(i, true),
            Act::Details => { let id = if i.kind == Kind::Episode { i.series } else { i.id }; self.push(View::Detail(id), &i.title); }
            Act::Pictures => { let t = i.title.clone(); self.push(View::Pictures(i.id, KINDS[0].0), &t); }
            // Asked for with the picture's address in `id`; the page knows the title.
            Act::Use => {
                let Some(View::Pictures(id, kind)) = self.page_mut().map(|p| p.view.clone()) else { return };
                self.notice = tr("Bild wird übernommen …").into();
                self.fetch(move |c| c.use_picture(&id, kind, &i.id).map(|_| Msg::Replaced(id)));
            }
            Act::Options => if let Some(w) = self.lists().first().copied() { self.open_menu(w); },
            Act::Trailer => self.trailer(i),
            Act::Rate => self.open_menu(What::Rate),
            Act::Info => {
                let mut i = i; if i.overview.is_empty() { i.overview = tr("Zu diesem Titel gibt es hier keine Beschreibung.").into(); }
                i.sub = if i.kind == Kind::Wish { [i.badges.as_str(), i.sub.as_str(), discover::state_name(i.asked)].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("  ·  ") } else { i.sub };
                self.sheet = about::Sheet { item: Some(i), on: true, from: Rect { x: W / 2 - 280, y: H / 2 - 250, w: 560, h: 500 }, ..Default::default() };
            }
            Act::Wish => {
                if self.services.0[discover::SEERR].is_none() { return self.say(tr("Dafür Seerr verbinden: Einstellungen, Entdecken")); }
                if self.client.readonly { return self.say("Testmodus: nichts geändert"); }
                self.say(tr("Wird angefragt …")); let (sv, tx) = (self.services.clone(), self.tx.clone());
                thread::spawn(move || { let r = discover::request(&sv, &i); let _ = tx.send(Msg::Asked(i.id, r)); });
            }
            Act::Seen | Act::Favorite => {
                let on = !if a == Act::Seen { i.played } else { i.favorite };
                let set = |x: &mut Item| if a == Act::Seen { x.played = on; if x.kind != Kind::Series { x.resume_ms = 0; } } else { x.favorite = on; };
                for x in self.items_mut() { if x.id == i.id || (a == Act::Seen && i.kind == Kind::Series && x.kind == Kind::Episode && x.series == i.id) { set(x); } }
                for x in &mut self.search.hits { if x.id == i.id { set(x); } }
                self.fetch(move |c| if a == Act::Seen { c.set_played(&i.id, on) } else { c.set_favorite(&i.id, on) }.map(|_| Msg::Changed));
            }
        }
    }
    fn press_button(&mut self, n: usize) {
        let Some(p) = self.page_mut() else { return };
        let Some(a) = p.all_buttons().get(n).copied() else { return };
        if let View::Pictures(id, _) = &p.view { let v = View::Pictures(id.clone(), KINDS[n].0); let mut q = Page::new(v.clone(), &p.title); q.head = p.head.take(); *p = q; self.load(v); return; }
        let i = if matches!(a, Act::Play | Act::Restart) { p.playable() } else { p.head.as_ref() }.cloned();
        if let Some(i) = i { self.act(a, i); }
    }

    fn on_msg(&mut self, m: Msg) {
        self.dirty = true;
        match m {
            Msg::Code(c) => { self.code = c; self.notice.clear(); }
            Msg::SignedIn(t, u) => self.signed_in(t, u),
            Msg::Login(r) => if !self.signed_in { self.login.busy = false; match r { Ok((server, t, u)) => { self.set_server(server); self.signed_in(t, u); } Err(e) => { log!("sign-in: {e}"); self.notice = e; } } }
            Msg::Servers(l) => if !self.signed_in {
                log!("{} servers found", l.len());
                self.login.servers = l;
                if self.client.server.is_empty() { match self.login.servers.first().cloned() { Some(s) => { self.set_server(s.1); self.sign_in(); if self.login.servers.len() > 1 { self.login.stage = login::Stage::Servers; } } None => { self.login.stage = login::Stage::Servers; self.notice = tr("Kein Server gefunden. Bitte die Adresse eingeben.").into(); } } }
            },
            Msg::Server(name, users) => { self.login.server = name; self.login.users = users; self.login.at = 0; self.notice.clear(); }
            Msg::UseServer(r) => { self.login.busy = false; match r { Ok(a) => { self.notice.clear(); self.login.server.clear(); self.set_server(a); self.sign_in(); } Err(e) => self.notice = e } }
            Msg::Phone(c) => match c {
                phone::Cmd::Login { server, user, password } => if !self.signed_in { self.password_login(server, user, password); },
                phone::Cmd::Service { url, key } => self.form_try(url, key),
                phone::Cmd::Text(t) => if self.searching() && !self.full() { self.search.text = t; self.search.hit = None; self.on_tabs = false; self.typed(); },
                phone::Cmd::Open(id) => if self.linked_phone() { self.on_msg(Msg::Open(id)); } else if self.searching() && !self.full() { if let Some(i) = self.search.hits.iter().find(|i| i.id == id).cloned() { self.remember(&i); self.open(i, false); } },
                c => self.on_phone(c),
            },
            Msg::Say(t) => self.tell(&t), Msg::Cam(n, p) => self.cam_picture(n, p), Msg::Trailer(r) => self.trailer_found(r), Msg::Remote(v) => self.on_remote(&v), Msg::Begin(i) => self.begin_film(*i),
            Msg::Groups(l) => { log!("{} groups", l.len()); if let Some(m) = self.menu.as_mut().filter(|m| m.what == What::Group) { m.at = m.at.min(l.len()); } self.groups = Some(l); self.dirty = true; } Msg::Together(e, at, i) => self.group_film(e, at, *i), Msg::Clock(o) => { log!("server clock {o} ms ahead"); self.offset = o; }
            Msg::Second(g, n, r) => self.second_came(g, n, r), Msg::Quotes(t, l) => self.found = (t, l), Msg::Facts(id, l) => self.know_came(id, l), Msg::Cast(r) => self.map_came(r),
            Msg::Review(r) => if let Some(x) = &mut self.review { x.fill(r, &self.index.items); },
            Msg::Index(l) => { log!("index: {} titles", l.len()); self.index = find::Index::new(l); self.show_hits(); self.phone_library(); }
            Msg::SignedOut => if self.signed_in {
                self.who_out(); self.leave_account(); self.sign_in(); if !self.profiles.is_empty() { self.who_open(); }
            },
            Msg::People(l) => self.who_people(l), Msg::There(r) => self.ready_came(r),
            Msg::Fresh(id, l) => self.fresh_came(id, l), Msg::Back => self.front(), Msg::Tube(n) => self.tube_app(&n),
            Msg::Loaded(v, head, mut rows) => {
                if let (View::Detail(_), Some(h)) = (&v, &head) { self.fresh(h, &mut rows); }
                if let (View::Detail(_), Some(h)) = (&v, &head) { self.fetch_stars(&h.clone()); }
                // The page on screen fills only now: it fades in instead of popping up.
                if self.page_mut().is_some_and(|p| p.view == v && !p.loaded) && self.signed_in { self.keep(self.over.is_empty()); }
                let played = self.last_played.clone();
                for p in self.tabs.iter_mut().chain(&mut self.over).filter(|p| p.view == v) { p.refresh(head.clone(), rows.clone(), played.as_deref()); }
                if self.note_at.is_none() { self.notice.clear(); } self.focus_at = Instant::now();
                if matches!(v, View::Home | View::Kids) { self.phone_library(); }
            }
            // Chosen in the launcher while the app was already running.
            Msg::Open(id) => { log!("launcher asks for a title"); self.front(); if !self.kids_may(&id) { return self.say(tr("Im Kindermodus nicht freigegeben")); } if self.signed_in { if self.player.is_some() { self.stop(); } self.context = None; self.sheet.on = false; self.menu = None; self.surprise = None; self.review = None; self.map = None; self.pairing = None; self.over.clear(); self.push(View::Detail(id), ""); } else { self.wanted = Some(id); } }
            Msg::Changed => self.reload(), Msg::Rated => log!("rated"),
            Msg::Service(n, r) => self.form_done(n, r),
            Msg::Asked(id, r) => match r {
                Ok(()) => { log!("asked for a title"); let all = id.rsplit_once('-').filter(|_| id.starts_with("fresh-")).map(|x| format!("{}-", x.0)); for i in self.items_mut() { if i.id == id || all.as_ref().is_some_and(|a| i.id.starts_with(a)) { i.asked = 3; } } for i in self.search.hits.iter_mut().chain(&mut self.search.lack) { if i.id == id { i.asked = 3; } } self.say(tr("Angefragt. Seerr kümmert sich darum")); }
                Err(e) => { log!("Seerr: {e}"); self.say(&e); }
            },
            Msg::Offers(id, l) => if self.subject().is_some_and(|i| i.id == id) && self.menu.is_some_and(|m| m.what == What::Fetch) {
                match l { Ok(l) => { log!("{} subtitles on offer", l.len()); self.offers = Some(l); if let Some(m) = &mut self.menu { m.at = 0; } } Err(e) => { self.menu = None; self.tell(&e); } }
            },
            Msg::Fetched(id, r) => match r {
                Err(e) => self.tell(&e),
                Ok(new) => {
                    let mut old = self.player.as_ref().filter(|p| p.item.id == id).map(|p| p.item.subs.clone());
                    if old.is_none() { old = self.items_mut().find(|i| i.id == id && !i.source.is_empty()).map(|i| i.subs.clone()); }
                    let old = old.unwrap_or_default();
                    let n = new.subs.iter().position(|a| !old.iter().any(|b| b.index == a.index && b.title == a.title));
                    for i in self.items_mut() { if i.id == id { i.subs = new.subs.clone(); } }
                    let audio = self.tracks(&new).0; self.picks.insert(id.clone(), (audio, n));
                    if let Some(p) = self.player.as_mut().filter(|p| p.item.id == id) { p.item.subs = new.subs; let a = p.audio; self.picks.insert(id, (a, n)); self.pick_sub(n); }
                    self.tell(tr("Untertitel geladen und eingeschaltet"));
                }
            },
            Msg::Told(job, l) => self.told.take(job, l),
            Msg::Stars(id, l) => { self.stars.insert(id, Some(l)); }
            Msg::Admin(a, name, pic) => { if !name.is_empty() { self.me = name.clone(); self.who_in(name, pic); } log!("may change the library: {a}"); self.admin = a; for p in self.tabs.iter_mut().chain(&mut self.over) { p.admin = a; } }
            // Several changes in a row count as one.
            Msg::News(n) => if on(K::Live) { self.added += n.added; for id in n.changed { self.forget(&id); } self.news = Some(Instant::now()); }
            Msg::Replaced(id) => { log!("picture exchanged"); self.forget(&id); self.back = Default::default(); if matches!(self.over.last().map(|p| &p.view), Some(View::Pictures(..))) { self.over.pop(); } self.reload(); self.notice = tr("Bild übernommen").into(); self.note_at = Some(Instant::now()); }
            Msg::Details(i) => if !self.full() && !self.notice.is_empty() {
                self.notice.clear();
                if i.source.is_empty() { self.notice = "Keine Videodatei gefunden".into(); } else { self.play(i, None, None); }
            },
            Msg::Around(g, n, p) => if g == self.generation && self.player.is_some() { log!("next episode: {}, {p:?}, previews: {:?}", n.is_some(), self.player.as_ref().and_then(|p| p.item.trick.clone())); self.next = n; self.parts = p; },
            Msg::Lack(l) => { log!("missing parts: {}", l.len()); let new = l.len() != self.search.lack.len(); self.search.lack = l; if new && self.search.wish.is_some() && self.search.text.trim().is_empty() { self.show_hits(); } }
            Msg::Hits(serial, h) if self.search.wish.is_some() => { log!("wishes: {} hits", h.len()); if serial == self.search.serial {
                let (have, l): (Vec<_>, Vec<_>) = h.into_iter().partition(|i| i.asked == discover::HERE || discover::owned(&self.index.items, i).is_some());
                self.search.results(serial, l); self.search.have = have.into_iter().map(|i| i.title).collect(); self.notice.clear();
            } }
            Msg::Hits(serial, h) => { log!("search: {} hits", h.len()); if serial == self.search.serial {
                let old = self.search.hit.and_then(|n| self.search.hits.get(n)).map(|i| i.id.clone());
                // Titles first, then people, then episodes.
                let mut l = self.search.hits.clone(); l.retain(|i| !matches!(i.kind, Kind::Episode | Kind::Person)); for i in h { if !l.iter().any(|x| x.id == i.id) && (i.kind != Kind::Wish || discover::owned(&self.index.items, &i).is_none()) { l.push(i); } } l.sort_by_key(|i| match i.kind { Kind::Scene => 1, Kind::Wish => 2, _ => 0 });
                let own: Vec<_> = l.iter().filter(|i| !matches!(i.kind, Kind::Wish | Kind::Scene)).cloned().collect();
                if !own.is_empty() {
                    // Names of people and episodes keep their keys lit as well.
                    let more = find::Index::new(own).useful(&self.search.text, keys());
                    for (a, b) in self.search.useful.iter_mut().zip(more) { *a |= b; }
                }
                self.search.results(serial, l); self.search.hit = old.and_then(|id| self.search.hits.iter().position(|i| i.id == id)); self.notice.clear();
            } }
            Msg::Failed(e) => self.notice = e,
            Msg::Subs(generation, n, r) => {
                if generation != self.generation || self.player.as_ref().is_none_or(|p| p.sub != Some(n)) { return; }
                match r {
                    Ok(s) => { self.subs = Some(s); self.sub_note = None; }
                    Err(e) => { log!("subtitles: {e}"); self.sub_note = Some((tf("Untertitel nicht verfügbar: {}", &[&e]), Instant::now())); if let Some(p) = &mut self.player { p.sub = None; } }
                }
            }
            Msg::Picture(id, p) => match p { Some(p) => self.ready.push_back((id, p)), None => if let Some(e) = self.pics.get_mut(&id) { e.failed = true; } },
        }
    }
    /// Drops pictures of a title so they load anew.
    fn forget(&mut self, id: &str) {
        let g = &self.g;
        self.pics.retain(|k, p| { let keep = !k.contains(id); if !keep { if let Some(t) = p.tex { g.free(t); } } keep });
        self.ready.retain(|r| !r.0.contains(id));
    }
    /// Takes over changes on the server once they pause, but never during a film.
    fn tick_news(&mut self) {
        if self.note_at.is_some_and(|t| t.elapsed() > Duration::from_secs(4)) { self.note_at = None; self.notice.clear(); self.dirty = true; }
        if self.full() || !self.signed_in || self.news.is_none_or(|t| t.elapsed() < Duration::from_millis(1200)) { return; }
        self.news = None; self.reload();
        self.indexed = None; self.fill_index();
        if let n @ 1.. = std::mem::take(&mut self.added) { if !on(K::News) || settings::kids() { return; } self.notice = if n == 1 { tr("Neuer Titel in der Bibliothek").into() } else { tf("{} neue Titel in der Bibliothek", &[&n]) }; self.note_at = Some(Instant::now()); }
    }
    fn fill_index(&mut self) {
        if self.indexed.is_some_and(|t| t.elapsed() < Duration::from_secs(600)) { return; }
        self.indexed = Some(Instant::now()); self.fetch(|c| c.index().map(Msg::Index));
    }
    /// Shows what the library itself answers, at once; the server adds people and episodes a little later.
    fn show_hits(&mut self) {
        let text = self.search.text.clone();
        if self.search.wish.is_some() {
            // The library has no say here; what was found last stays until the answer comes.
            self.search.useful = vec![]; self.search.have.clear(); let l = if text.trim().is_empty() { self.search.lack.iter().filter(|i| i.asked == 0).cloned().collect() } else { std::mem::take(&mut self.search.hits) };
            let serial = self.search.serial; self.search.results(serial, l); self.search.searched = false; return;
        }
        self.search.useful = self.index.useful(&text, keys());
        let l = if text.trim().is_empty() {
            let recent: Vec<String> = self.prefs["recent"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
            let mut l: Vec<Item> = recent.iter().filter_map(|id| self.index.items.iter().find(|i| &i.id == id).cloned()).collect();
            for i in self.tabs[0].rows.iter().filter(|r| [K::RowMovies, K::RowSeries, K::RowEpisodes].map(settings::title).contains(&r.title.as_str())).flat_map(|r| &r.items) { if l.len() < 15 && !l.iter().any(|x| x.id == i.id) { l.push(i.clone()); } }
            l
        } else { self.index.find(&text) };
        let serial = self.search.serial; self.search.results(serial, l); self.search.searched = false;
    }
    fn typed(&mut self) { self.search.serial += 1; self.show_hits(); self.search_at = Some(Instant::now()); self.dirty = true; }
    /// Titles opened from the search come first next time.
    fn remember(&mut self, i: &Item) {
        if !matches!(i.kind, Kind::Movie | Kind::Series | Kind::Collection) { return; }
        let mut l = vec![json!(i.id)]; l.extend(self.prefs["recent"].as_array().into_iter().flatten().filter(|v| **v != l[0]).take(9).cloned().collect::<Vec<_>>());
        self.prefs["recent"] = json!(l); self.save_prefs();
    }
    fn save_prefs(&self) {
        // Trying things out against the real server leaves no traces here either.
        if self.quiet && self.client.readonly { return; }
        if let Err(e) = std::fs::write(&self.prefs_at, self.prefs.to_string()) { log!("preferences not saved: {e}"); } }
    /// Tells the phone page what the TV shows.
    fn tell_phone(&mut self) {
        let linked = self.linked_phone() && self.signed_in;
        let mode = match self.field() { "" => "off", f => f };
        if self.phone.is_none() && (mode != "off" || linked) && !self.key.is_empty() { self.phone = phone::Phone::start(std::mem::take(&mut self.key), self.tx.clone()); if self.quiet { log!("phone page {:?}", self.phone.as_ref().map(|p| &p.url)); } }
        let Some(p) = &self.phone else { return };
        let mut v = match mode {
            "login" => json!({ "mode": mode, "server": self.client.server, "note": lang::l(&self.notice) }),
            "service" => { let f = self.form.as_ref(); json!({ "mode": mode, "name": f.map_or("", |f| discover::NAMES[f.n]), "label": f.map_or("", |f| discover::key_name(f.n)), "help": f.map_or(String::new(), |f| discover::key_place(f.n)), "server": f.map_or("", |f| &f.url), "note": f.map_or("", |f| &f.note), "busy": f.is_some_and(|f| f.busy) }) }
            "search" => json!({ "mode": mode, "text": self.search.text, "hits": self.search.hits.iter().take(12).map(|i| json!({ "id": i.id, "title": i.title, "sub": match i.kind { Kind::Series => tr("Serie").to_string(), Kind::Person => tr("Person").into(), Kind::Collection => tr("Sammlung").into(), Kind::Episode => i.sub.clone(), Kind::Scene => format!("{}  ·  {}", i.sub, i.tag), _ => i.badges.split("   ·").next().unwrap_or("").to_string() } })).collect::<Vec<_>>() }),
            _ => json!({ "mode": mode }),
        };
        if linked { v["linked"] = json!(true); v["lib"] = json!(p.version()); v["now"] = self.phone_now(); v["quotes"] = json!({ "q": self.found.0, "l": self.found.1.iter().map(|i| json!({ "id": i.id, "t": i.title, "s": i.sub, "at": i.tag, "p": i.poster_of })).collect::<Vec<_>>() }); }
        p.set(v);
    }
    /// First content after signing in, or the title another app asked for.
    fn begin(&mut self) { self.fill_index(); self.quotes_start(); self.linked = on(K::Live) || on(K::Remote); if self.linked { sync::start(self.client.clone(), self.tx.clone()); } if on(K::Remote) { self.announce(); } self.fetch(|c| { let (a, n, p) = c.me(); Ok(Msg::Admin(a, n, p)) }); self.show_tab(); if let Some(id) = self.wanted.take().filter(|_| !settings::kids()) { self.over.clear(); self.push(View::Detail(id), ""); } }

    // ---- playback
    /// `url` replaces the usual address; `sub` overrides the remembered subtitle.
    fn play(&mut self, mut item: Item, url: Option<String>, sub: Option<Option<usize>>) {
        // Chosen while another film runs in the corner; the same one only grows again.
        if let Some(p) = self.player.as_ref().filter(|_| self.mini.is_some()) {
            if url.is_none() && p.item.id == item.id && p.item.source == item.source && !item.visit && item.resume_ms > 0 { return self.grow(); }
            self.finish(); self.mini = None;
        }
        self.bar = None; self.calm = false;
        self.asked_at = Instant::now(); self.stamp += 1; self.next = None; self.parts = Parts::default(); self.fine.clear(); self.offer_hidden = false; self.cut_hidden = -1; self.context = None; self.press = None;
        let (audio, liked) = self.tracks(&item); item.default_audio = audio;
        if item.resume_ms > 0 { item.resume_ms = (item.resume_ms - get(K::Resume) as i64 * 1000).max(0); }
        let level = if url.is_none() { self.wanted_level(&item).or(self.rescued.get(&item.id).copied()).or(self.spare).or((item.doubled && on(K::Rescue) && self.signed_in).then_some(REPACK)) } else { None };
        self.last_played = Some(item.id.clone());
        self.play_session = format!("{}-{}", self.client.device, self.stamp);
        let warm = self.warm_take(&item, url.is_none() && level.is_none());
        if warm.is_none() { self.generation += 1; }
        let url = url.unwrap_or_else(|| match level { Some(l) => self.client.converted_url(&item, l, audio, &self.play_session), None => self.client.stream_url(&item) });
        self.menu = None;
        let new = match warm { Some(mut p) => { log!("loaded ahead, ready: {}", p.ready); p.wake(&self.luna, item); Ok(p) } None => Player::start(self.g.sdl, &self.luna, APP, &url, item, level, self.generation) };
        match new {
            Ok(mut p) => { p.session = self.play_session.clone(); log!("subtitle tracks (pgs?): {:?}", p.item.subs.iter().map(|s| (s.index, s.pgs)).collect::<Vec<_>>()); self.player = Some(p); self.osd = Instant::now(); self.notice.clear(); let s = sub.unwrap_or(liked); if s.is_some() { self.pick_sub(s); } }
            Err(e) => { log!("player: {e}"); self.notice = e; }
        }
        self.dirty = true;
    }
    /// Sound track and subtitle for a title: chosen for it, else by remembered language.
    fn tracks(&self, i: &Item) -> (usize, Option<usize>) {
        self.picks.get(&i.id).copied().filter(|p| p.0 < i.audio.len().max(1) && p.1.is_none_or(|s| s < i.subs.len())).unwrap_or_else(|| choose(i, &self.prefs))
    }
    fn wanted_level(&self, i: &Item) -> Option<Level> { self.quality.get(i.family()).copied().unwrap_or_else(|| Level::usual()).filter(|l| i.levels().contains(l)) }
    /// Goes on at the same place with another quality or, if converted, another sound track.
    fn restart(&mut self) {
        let Some(p) = &self.player else { return };
        let (item, at, sub, paused) = (p.item.clone(), p.shown_pos(), p.sub, p.paused);
        let (next, parts, hidden) = (self.next.take(), self.parts.clone(), (self.offer_hidden, self.cut_hidden));
        self.finish();
        self.play(item, None, Some(sub));
        self.next = next; self.parts = parts; (self.offer_hidden, self.cut_hidden) = hidden;
        if let Some(p) = &mut self.player { p.begin_at(at); log!("restarted at {at}, was paused: {paused}"); }
        self.group_reload(at);
    }
    /// The file did not play: lets the server help, in two steps. False when nothing is left to try.
    fn rescue(&mut self, why: &str) -> bool {
        let Some(p) = &self.player else { return false };
        let Some(l) = p.item.rescue(p.level).filter(|_| on(K::Rescue) && !p.item.source.is_empty() && self.signed_in) else { return false };
        log!("{why}; trying {l:?}");
        let id = p.item.id.clone(); let resume = p.shown_pos();
        self.rescued.insert(id, l); self.spare = None; self.restart();
        if let Some(p) = &mut self.player { p.begin_at(resume); }
        self.tell(if l == REPACK { tr("Der Fernseher kann die Datei so nicht abspielen. Der Server verpackt sie neu …") } else { tr("Der Server rechnet den Film um …") });
        true
    }
    /// The lists that have something to show.
    fn lists(&self) -> Vec<What> { if settings::kids() { return vec![]; } if self.subject().is_none() { return vec![What::Group]; } WHATS.iter().map(|w| w.0).filter(|w| match w { What::Audio => self.subject().is_some_and(|i| !i.audio.is_empty()), What::Chapters => self.full() && !self.parts.chapters.is_empty(), What::Tech => self.full(), What::Scenes => self.can_keep() && !self.scenes_here().is_empty(), What::Group => self.film().is_none_or(|p| !p.item.source.is_empty() && !p.item.clip), _ => true }).collect() }
    /// The title the menu is about: the running film or the one the open page plays.
    fn subject(&self) -> Option<&Item> { match self.film() { Some(p) => Some(&p.item), None => self.over.last().and_then(|p| p.playable()) } }
    /// Entry in use and all entries of a menu.
    fn choices(&self, w: What) -> Option<(usize, Vec<String>)> {
        if w == What::Rate { let h = self.over.last()?.head.as_ref()?; return Some((ratings::stars(h.mine), (0..=5).map(ratings::named).collect())); }
        if w == What::Group { return Some(self.group_names()); }
        self.subject().map(|i| self.choices_of(i, w)) }
    fn choices_of(&self, i: &Item, w: What) -> (usize, Vec<String>) {
        let (audio, sub) = self.film().map_or_else(|| self.tracks(i), |p| (p.audio, p.sub));
        match w {
            What::Audio => (audio, i.audio.iter().map(|a| a.1.clone()).collect()),
            What::Subs => (sub.map_or(0, |s| s + 1), std::iter::once(tr("Aus").to_string()).chain(i.subs.iter().map(|s| s.title.clone())).chain((i.subs.len() > 1).then(|| tr(TWO).to_string())).chain((!i.source.is_empty()).then(|| tr(FETCH).to_string())).collect()),
            What::Second => (self.second.at.or_else(|| self.second_of(i, sub)).map_or(0, |s| s + 1), std::iter::once(tr("Kein zweiter").to_string()).chain(i.subs.iter().map(|s| s.title.clone())).collect()),
            What::Scenes => (usize::MAX, self.scenes_here().into_iter().map(|s| format!("{}   {}", s.tag, s.sub)).collect()),
            What::Fetch => (usize::MAX, match &self.offers { None => vec![tr("Suche läuft …").into()], Some(l) if l.is_empty() => vec![tr("Nichts gefunden").into()], Some(l) => l.iter().map(|x| x.1.clone()).collect() }),
            What::Chapters => { let at = self.player.as_ref().map_or(0, |p| p.shown_pos()); let c = &self.parts.chapters; (c.iter().rposition(|c| c.0 <= at + 500).unwrap_or(0), c.iter().map(|c| format!("{}   {}", clock(c.0), c.1)).collect()) }
            What::Rate => (0, vec![]), What::Group => self.group_names(),
            What::Tech => (self.tech as usize, vec![tr("Nur hier zeigen").into(), tr("Im Bild eingeblendet lassen").into()]),
            What::Quality => { let l = i.levels(); let now = self.film().map_or_else(|| self.wanted_level(i), |p| p.level);
                (now.and_then(|x| l.iter().position(|y| *y == x)).map_or(0, |n| n + 1), std::iter::once(i.original()).chain(l.iter().map(Level::name)).collect()) }
        }
    }
    /// Whether the hint about the next episode is on screen. Hiding it does not stop the automatic change at the end.
    fn offering(&self) -> bool {
        let (Some(p), Some(n), false) = (&self.player, &self.next, self.offer_hidden) else { return false };
        if self.kids_done(&n.id) { return false; }
        p.started && p.dur > 0 && match get(K::Offer) { -1 => false, n @ 1.. => p.shown_pos() >= p.dur - n as i64 * 1000, _ => p.shown_pos() >= credits_at(p.dur, self.parts.outro) }
    }
    /// The skippable part on screen, unless it was waved away.
    fn cut(&self) -> Option<(K, i64, i64)> {
        let p = self.player.as_ref().filter(|p| p.started)?;
        self.parts.cuts.iter().find(|(k, a, b)| get(*k) != 2 && *a != self.cut_hidden && (*a..*b - 2000).contains(&p.shown_pos())).copied()
    }
    fn in_intro(&self) -> bool { self.cut().is_some() }
    fn skip_intro(&mut self) { if let (Some((k, a, b)), Some(p)) = (self.cut(), &mut self.player) { log!("{k:?} skipped to {b}"); p.go(b); self.cut_hidden = a; self.osd = Instant::now() - Duration::from_secs(99); } }
    /// Fetches the ratings of a title once.
    fn fetch_stars(&mut self, i: &Item) {
        if self.stars.contains_key(&i.id) || !matches!(i.kind, Kind::Movie | Kind::Series) { return; }
        let mut i = i.clone(); if !on(K::Ratings) { i.imdb.clear(); }
        self.stars.insert(i.id.clone(), None);
        let tx = self.tx.clone();
        thread::spawn(move || { let t = Instant::now(); let n = ratings::of(&i, |l| { log!("{} ratings after {:?}", l.len(), t.elapsed()); let _ = tx.send(Msg::Stars(i.id.clone(), l)); }); log!("{n} ratings in {:?}", t.elapsed()); });
    }
    /// A short word, over a film as well as on a page.
    fn tell(&mut self, t: &str) { log!("hint: {t}"); if self.full() { self.hint = Some((t.into(), Instant::now())); self.dirty = true; } else { self.say(t); } }
    fn say(&mut self, t: &str) { self.notice = t.into(); self.note_at = Some(Instant::now() + Duration::from_secs(5)); self.dirty = true; }
    /// Goes on by itself, unless nobody seems to watch any more.
    fn go_on(&mut self) {
        if self.group.is_some() { return self.group_end(); }
        let most = get(K::Still);
        if self.next.is_none() || !on(K::Autoplay) { return self.leave(); }
        if self.next.as_ref().is_some_and(|n| self.kids_done(&n.id)) { self.stop(); return self.say(tr("Für heute ist Schluss. Morgen geht es weiter!")); }
        if most > 0 && self.alone + 1 >= most { self.alone = 0; self.stop(); return self.say(tr("Schaust du noch? Mit OK geht es bei der nächsten Folge weiter")); }
        self.alone += 1; self.play_next();
    }
    /// Pauses or goes on; in a group for everybody.
    fn pause(&mut self, stop: bool) {
        if self.player.is_none() { return; }
        if self.group.is_some() { self.group_pause(stop); } else if let Some(p) = &mut self.player { p.set_paused(&self.luna, stop); self.report("/Progress"); }
        self.osd = Instant::now(); self.calm = false; self.dirty = true;
    }
    /// What happens during a film without a key: skipping parts, the sleep timer, the clock.
    fn tick_film(&mut self) {
        if on(K::Clock) || self.player.is_some() { let m = ui::local(0).1; if m != self.minute { self.minute = m; self.dirty = true; } }
        if self.sleep.is_some_and(|t| t <= Instant::now()) { self.sleep = None; settings::set(K::Sleep, 0); if self.player.is_some() { log!("sleep timer"); self.stop(); self.say(tr("Schlummer-Timer: Wiedergabe beendet")); } }
        self.reader.hold.store(self.player.is_some() || self.warm.film.is_some(), std::sync::atomic::Ordering::Relaxed); if self.know_tick() { self.dirty = true; }
        self.mini_tick();
        if self.player.is_none() { return; }
        // Nobody uses the bar any more.
        if self.bar.is_some() && self.menu.is_none() && self.player.as_ref().is_some_and(|p| !p.paused) && self.osd.elapsed() > Duration::from_secs(get(K::Osd).max(10) as u64) { self.bar = None; self.dirty = true; }
        if self.cut().is_some_and(|c| get(c.0) == 1) { self.skip_intro(); self.dirty = true; }
        if self.hint.as_ref().is_some_and(|h| h.1.elapsed() > Duration::from_secs(6)) { self.hint = None; self.dirty = true; }
        if self.player.as_ref().is_some_and(|p| p.stuck()) { log!("no picture"); if !self.rescue("stuck") { self.stop(); return self.say("Der Film startet nicht"); } }
        if self.tech && self.osd_tick != self.reported.elapsed().as_secs() { self.osd_tick = self.reported.elapsed().as_secs(); self.dirty = true; }
        if get(K::Offer) == -2 && self.offering() { self.go_on(); }
    }
    // ---- settings
    fn facts(&self) -> Vec<(&'static str, String)> { let mut l = self.server_facts(); l.push((settings::SAID, self.quotes_fact())); l.extend(discover::NAMES.iter().zip(&self.services.0).map(|(n, s)| (*n, s.as_ref().map_or(tr("Nicht verbunden").to_string(), |s| tf("Verbunden mit {}", &[&s.url.trim_start_matches("http://")]))))); l }
    fn server_facts(&self) -> Vec<(&'static str, String)> { vec![(tr("Server"), self.client.server.clone()), (tr("Angemeldet als"), if self.me.is_empty() { "–".into() } else { self.me.clone() }), (tr("Version"), env!("CARGO_PKG_VERSION").into()), (tr("Bildschirm"), tf("{} Hz, Oberfläche mit 60 Bildern pro Sekunde", &[&self.hz]))] }
    fn setup_key(&mut self, k: Key) {
        let l = settings::lines(self.panel.part, &self.facts());
        match self.panel.step(k, &l) {
            settings::Did::Leave => { self.on_tabs = true; self.tab_at = self.tab; }
            settings::Did::Changed(k) => self.changed(k), settings::Did::Do(j) => self.job(j), _ => {}
        }
    }
    /// Lists come back in the new form.
    fn renew(&mut self) { if settings::kids() { self.tabs = vec![kids::page()]; return; } self.tabs = VIEWS.iter().map(|v| { let mut p = Page::new(v.clone(), ""); p.admin = self.admin; p }).collect(); }
    fn drop_pictures(&mut self) { let g = &self.g; for (_, p) in self.pics.drain() { if let Some(t) = p.tex { g.free(t); } } self.ready.clear(); self.back = Default::default(); }
    fn changed(&mut self, k: K) {
        log!("setting {k:?}: {}", get(k));
        self.prefs["set"] = settings::save(); self.save_prefs();
        match k {
            K::Language => if lang::choose(get(k)) { self.spoken(); },
            K::Corners => self.drop_pictures(),
            K::Quality => self.quality.clear(), K::Sound | K::NoAd | K::Subs | K::SubLang => self.picks.clear(),
            K::Sleep => self.sleep = (get(k) > 0).then(|| Instant::now() + Duration::from_secs(get(k) as u64 * 60)),
            K::Ratings => self.stars.clear(), K::Quotes => self.quotes_start(),
            K::Live | K::Remote => { sync::stop(); self.linked = on(K::Live) || on(K::Remote); if self.linked { sync::start(self.client.clone(), self.tx.clone()); } if k == K::Remote { self.announce(); } }
            K::Cards => { self.drop_pictures(); self.renew(); }
            K::Missing | K::Ahead | K::Hero | K::Merge | K::NextDays | K::Direct | K::HideSeen | K::Count | K::Shape | K::SortMovies | K::SortSeries | K::Reverse | K::Unseen | K::Group => self.renew(),
            k if settings::ROWS.contains(&k) || discover::LISTS.contains(&k) => self.renew(),
            _ => {}
        }
    }
    /// After a change of language everything with words in it is fetched again.
    fn spoken(&mut self) { log!("language {}", lang::code()); self.renew(); self.picks.clear(); self.stars.clear(); self.notice.clear(); self.review = None; self.map = None; self.cast = None; self.dirty = true; }
    fn job(&mut self, j: settings::Job) {
        use settings::Job;
        match j {
            Job::Who => self.who_open(), Job::Tell => self.ready_arrange(), Job::Service(n) => self.form_open(n), Job::Phone => self.phone_link(), Job::PhoneOff => self.phone_unlink(),
            Job::Kids => { self.pin_then = !self.prefs["pin"].is_object(); self.kids_start(); }
            Job::Pin => { let old = self.prefs["pin"].is_object(); self.pin_then = old; self.pin = Some(kids::Pin::new(if old { kids::Why::Leave } else { kids::Why::New }, if old { tr("Zuerst die bisherige") } else { "" })); }
            Job::Refresh => { self.renew(); self.indexed = None; self.fill_index(); self.say(tr("Wird neu geladen")); }
            Job::Pictures => { self.drop_pictures(); self.say(tr("Bilder werden neu geladen")); }
            Job::Reset => { settings::reset(); lang::choose(0); self.sleep = None; self.prefs["set"] = json!({}); self.save_prefs(); self.quality.clear(); self.picks.clear(); self.drop_pictures(); self.renew(); sync::stop(); sync::start(self.client.clone(), self.tx.clone()); self.say(tr("Alles steht wieder auf Standard")); }
            Job::SignOut => {
                if self.client.readonly { return self.say("Testmodus: nichts geändert"); }
                let c = self.client.clone(); thread::spawn(move || { let _ = c.post("/Sessions/Logout", &json!({})); });
                self.on_msg(Msg::SignedOut); self.keep_session();
            }
        }
    }
    fn play_next(&mut self) {
        if self.group.is_some() { if let Some(n) = self.next.take() { self.group_queue(&n.id, 0); } return; }
        let (Some(mut n), Some(p)) = (self.next.take(), &self.player) else { return };
        // Same language as before.
        let audio = p.item.audio.get(p.audio).map(|a| a.1.clone());
        let sub = p.sub.map(|s| p.item.subs[s].title.clone());
        if let Some(a) = n.audio.iter().position(|a| Some(&a.1) == audio.as_ref()) { n.default_audio = a; }
        let sub = sub.and_then(|t| n.subs.iter().position(|s| s.title == t));
        self.finish();
        log!("going on with the next episode");
        self.play(n, None, Some(sub));
    }
    fn pick_sub(&mut self, n: Option<usize>) {
        self.clear_subs();
        let Some(p) = &mut self.player else { return };
        p.sub = n;
        let Some(n) = n else { return };
        let (c, tx, item, g) = (self.client.clone(), self.tx.clone(), p.item.clone(), self.generation);
        self.sub_note = Some((tr("Untertitel werden geladen …").into(), Instant::now())); let two = self.second_of(&item, Some(n));
        thread::spawn(move || {
            let t = Instant::now();
            let r = c.subtitles(&item, &item.subs[n]);
            log!("subtitles: track {} pgs {} after {:?}", item.subs[n].index, item.subs[n].pgs, t.elapsed());
            let _ = tx.send(Msg::Subs(g, n, r));
        });
        if two.is_some() { self.load_second(two); }
    }
    fn clear_subs(&mut self) {
        let old = std::mem::take(&mut self.sub_drawn); self.free_drawn(old); self.clear_second();
        self.subs = None; self.sub_key = None; self.sub_note = None;
    }
    /// Prepares the subtitle for the current moment; true when the screen has to change.
    fn tick_subs(&mut self) -> bool {
        if self.sub_note.as_ref().is_some_and(|n| self.subs.is_none() && self.player.as_ref().is_some_and(|p| p.sub.is_none()) && n.1.elapsed() > Duration::from_secs(5)) { self.sub_note = None; return true; }
        let (Some(p), Some(s)) = (&self.player, &self.subs) else { return false };
        let key = s.key(p.exact_pos() - get(K::SubDelay) as i64);
        if key == self.sub_key { return false; }
        let next = self.drawn(s, key); self.sub_key = key; let old = std::mem::replace(&mut self.sub_drawn, next); self.free_drawn(old);
        true
    }
    fn report(&mut self, what: &str) {
        if self.quiet || on(K::Incognito) { return; }
        let Some(p) = &self.player else { return };
        if p.item.source.is_empty() || p.item.clip { return; }
        // Somebody only looks at one scene: that must not become the place to go on.
        if p.item.visit && self.asked_at.elapsed() < Duration::from_secs(600) { return; }
        self.reported = Instant::now();
        let _ = self.reports.send((format!("/Sessions/Playing{what}"), json!({ "ItemId": p.item.id, "MediaSourceId": p.item.source, "PlaySessionId": self.play_session,
            "PositionTicks": p.pos * 10_000, "IsPaused": p.paused, "CanSeek": true, "PlayMethod": if p.level.is_some() { "Transcode" } else { "DirectPlay" },
            "AudioStreamIndex": p.item.audio.get(p.audio).map(|a| a.0) })));
    }
    /// Every item on all pages.
    fn items_mut(&mut self) -> impl Iterator<Item = &mut Item> {
        self.tabs.iter_mut().chain(&mut self.over).flat_map(|p| p.head.iter_mut().chain(p.rows.iter_mut().flat_map(|r| &mut r.items)))
    }
    fn finish(&mut self) {
        self.report("/Stopped");
        self.menu = None; self.fine.clear(); self.clear_subs();
        if let Some(mut p) = self.player.take() {
            p.stop(self.g.sdl, &self.luna);
            if p.level.is_some() { let (c, s) = (self.client.clone(), p.session.clone()); thread::spawn(move || c.stop_converting(&s)); }
            if !p.item.visit { for i in self.items_mut() { if i.id == p.item.id { i.resume_ms = p.pos; } } }
        }
        self.dirty = true;
    }
    fn stop(&mut self) {
        self.mini = None; self.bar = None;
        if self.player.is_some() { self.group_leave(); }
        self.finish();
        if !self.signed_in { return; }
        // The server needs a moment to store the position.
        self.fetch(|_| { thread::sleep(Duration::from_millis(900)); Ok(Msg::Changed) });
    }
    /// Back on screen. A started app that is already running only hears that it was chosen; its window it has to bring up itself.
    fn front(&mut self) { unsafe { (self.g.sdl.SDL_ShowWindow)(self.window); (self.g.sdl.SDL_RestoreWindow)(self.window); (self.g.sdl.SDL_RaiseWindow)(self.window); } self.dirty = true; log!("window to the front"); }
    /// Parameters of a start, also while the app is already running.
    fn asked(&mut self, v: &Value) {
        if let Some(a) = cam::parse(&v["camera"]) { self.cam_open(a); }
        if let Some(id) = v["itemId"].as_str().and_then(|i| phone::title_id(&format!("/open/{i}"))) { self.on_msg(Msg::Open(id)); }
    }
    fn on_luna(&mut self, tag: usize, v: Value) {
        self.dirty = true;
        match tag {
            LIFE => {
                // Parameters may hold keys to a camera: only their names are noted.
                log!("system: {} {:?}", v["event"].as_str().unwrap_or("-"), v["parameters"].as_object().map(|o| o.keys().collect::<Vec<_>>()));
                match v["event"].as_str() { Some("close") => self.quit = true, Some("relaunch") => { self.front(); self.asked(&v["parameters"]); } _ => {} } return;
            }
            LOCALE => {
                let Some(at) = v["settings"]["localeInfo"]["locales"]["UI"].as_str() else { log!("language of the TV: {v}"); return };
                if self.prefs["tv"] == at { return; } log!("the TV speaks {at}"); self.prefs["tv"] = at.into(); self.save_prefs(); lang::set_tv(at); if lang::choose(get(K::Language)) { self.spoken(); } return;
            }
            trailer::LAUNCHED => return self.trailer_news(&v),
            remote::VOLUME => return self.muted(&v), 13..=15 => return,
            _ => {}
        }
        if self.warm_news(tag, &v) { return; }
        let Some(p) = &mut self.player else { if player::is_load(tag) { player::release(&self.luna, &v); } return };
        for n in p.on_reply(&self.luna, tag, &v) { match n {
            Note::Started => {
                log!("picture after {:?}", self.asked_at.elapsed());
                self.osd = Instant::now(); self.report(""); if let Some(id) = self.player.as_ref().map(|p| p.item.id.clone()) { self.kids_count(&id); }
                if let Some(i) = self.player.as_ref().map(|p| p.item.clone()).filter(|i| !i.source.is_empty() && !i.clip) { let g = self.generation; self.fetch(move |c| { let (n, p) = c.around(&i); Ok(Msg::Around(g, n, p)) }); self.know_fetch(); }
            }
            Note::Ended if self.parting() => {}
            Note::Ended => { if let Some(p) = &mut self.player { p.pos = p.dur; } if get(K::Sleep) == -1 { settings::set(K::Sleep, 0); self.stop(); self.say(tr("Schlummer-Timer: Wiedergabe beendet")); } else { self.go_on(); } return; }
            Note::Failed(e) => { log!("player failed: {e}"); if self.rescue(&e) { return; } self.stop(); self.notice = e; return; }
        } }
    }

    // ---- input
    fn pick_row(&mut self, n: usize) {
        let Some(Menu { what, .. }) = self.menu.take() else { return };
        if what == What::Group { return self.group_pick(n); }
        self.look.pop = motion::Spring::at(-0.12);
        if what == What::Rate {
            let Some((id, had)) = self.over.last().and_then(|p| p.head.as_ref()).map(|h| (h.id.clone(), ratings::stars(h.mine))) else { return };
            // A click on the star that is set takes the rating away; the keys have "none" to the left of the first star.
            let to = ratings::stored(if self.pointer && n == had { 0 } else { n });
            if self.client.readonly { return self.say("Testmodus: nichts geändert"); }
            for i in self.items_mut() { if i.id == id { i.mine = to; } }
            return self.fetch(move |c| c.rate(&id, to).map(|_| Msg::Rated));
        }
        let Some(i) = self.subject().cloned() else { return };
        let (mut audio, mut sub) = self.film().map_or_else(|| self.tracks(&i), |p| (p.audio, p.sub));
        match what {
            What::Audio => { audio = n; if let Some(l) = i.audio_lang.get(n).filter(|l| !l.is_empty()) { self.prefs["audio"] = json!(l); } }
            What::Subs if n == i.subs.len() + 1 && i.subs.len() > 1 => return self.open_menu(What::Second),
            What::Second => return self.pick_second(&i, sub, n),
            What::Scenes => { if let (Some(s), Some(p)) = (self.scenes_here().get(n), &mut self.player) { p.go(s.resume_ms); self.osd = Instant::now(); } return; }
            What::Subs if n > i.subs.len() => return self.search_subs(&i),
            What::Fetch => {
                let Some((id, _)) = self.offers.as_ref().and_then(|l| l.get(n)).cloned() else { return };
                self.tell(tr("Der Server lädt den Untertitel …"));
                let (c, tx) = (self.client.clone(), self.tx.clone()); thread::spawn(move || { let r = c.take_sub(&i, &id); let _ = tx.send(Msg::Fetched(i.id, r)); });
                return;
            }
            What::Chapters => { if let (Some(c), Some(p)) = (self.parts.chapters.get(n), &mut self.player) { p.go(c.0); self.osd = Instant::now(); } return; }
            What::Tech => { self.tech = n == 1; return; } What::Rate | What::Group => return,
            What::Subs => {
                sub = n.checked_sub(1);
                match sub { None => self.prefs["sub"] = json!("off"), Some(s) => if !i.subs[s].lang.is_empty() { self.prefs["sub"] = json!(i.subs[s].lang); self.prefs["forced"] = json!(i.subs[s].forced); } }
            }
            What::Quality => {
                let l = n.checked_sub(1).and_then(|n| i.levels().get(n).copied());
                self.quality.insert(i.family().into(), l); self.rescued.remove(&i.id);
                if self.film().is_some_and(|p| p.level != l) { log!("quality: {l:?}"); self.restart(); }
                return;
            }
        }
        self.picks.insert(i.id, (audio, sub)); self.save_prefs();
        match (self.player.as_mut().filter(|_| self.mini.is_none()), what) {
            (Some(p), What::Audio) => if p.level.is_none() { p.set_audio(&self.luna, n); } else if p.audio != n { self.restart(); },
            (Some(_), _) => self.pick_sub(sub),
            _ => {}
        }
    }
    /// Asks the server's subtitle sources in the language from the settings.
    fn search_subs(&mut self, i: &Item) {
        self.offers = None; self.open_menu(What::Fetch);
        let (c, tx, id, lang) = (self.client.clone(), self.tx.clone(), i.id.clone(), settings::code(get(K::SubLang)));
        thread::spawn(move || { let t = Instant::now(); let r = c.offered_subs(&id, lang); log!("subtitle search ({lang}) took {:?}", t.elapsed()); let _ = tx.send(Msg::Offers(id, r)); });
    }
    fn open_menu(&mut self, what: What) { if settings::kids() { return; } if what == What::Group && self.menu.is_none_or(|m| m.what != what) { self.group_look(); } if let Some((on, l)) = self.choices(what) { if !l.is_empty() {
        // The button answers the press that opens the menu, not a change of heading.
        if self.menu.is_none() { self.look.pop = motion::Spring::at(-0.2); }
        self.menu = Some(Menu { what, at: if on < l.len() { on } else { 0 } }); if what == What::Fetch { self.menu = Some(Menu { what, at: 0 }); }
    } } }
    fn open_context(&mut self) {
        let i = if self.searching() { self.search.hit.and_then(|h| self.search.hits.get(h)).cloned() } else { self.page_mut().and_then(|p| p.current().cloned()) };
        if settings::kids() { return; }
        let Some(i) = i.filter(|i| !self.on_tabs && matches!(i.kind, Kind::Movie | Kind::Series | Kind::Episode | Kind::Scene)) else { return };
        let mut a = vec![]; if i.kind == Kind::Scene { a = vec![Act::Play, Act::Details]; if scenes::all(&self.prefs).iter().any(|s| s.id == i.id) { a.push(Act::Drop); } self.context = Some((i, a, 0)); self.context_at = Instant::now(); self.press = None; self.pressed = None; return; }
        if i.kind != Kind::Series { a.push(Act::Play); if i.resume_ms > 0 { a.push(Act::Restart); } }
        a.extend([Act::Details, Act::Seen, Act::Favorite]);
        if self.admin && i.kind != Kind::Episode { a.push(Act::Pictures); }
        self.context = Some((i, a, 0)); self.context_at = Instant::now(); self.press = None; self.pressed = None;
    }
    /// A page lies open with nothing in front of it.
    fn bare(&self) -> bool { !self.full() && self.who.is_none() && self.pin.is_none() && self.form.is_none() && self.surprise.is_none() && self.review.is_none() && self.map.is_none() && self.pairing.is_none() && self.signed_in && self.context.is_none() && !self.sheet.on }
    /// OK: on a card it acts on release, so that holding it can open the menu.
    fn on_ok(&mut self, down: bool) {
        self.dirty = true;
        let card = self.bare() && !self.on_tabs && !self.mini_focus()
            && if self.searching() { self.search.hit.is_some() } else { self.page_mut().is_some_and(|p| p.current().is_some()) };
        if down { if card { self.press = Some(Instant::now()); } else { self.press = None; self.on_key(Key::Ok); } }
        else if self.press.take().is_some() { self.on_key(Key::Ok); }
    }
    fn on_key(&mut self, k: Key) {
        self.dirty = true; self.alone = 0;
        // Between large and small only Back means something else than going on.
        if self.mini.as_ref().is_some_and(|m| m.stage != mini::Stage::Small) { self.mini_key(k); return; }
        if k == Key::Back && self.left.take().is_some_and(|t| t.elapsed() < Duration::from_millis(700)) { return; }
        if let Some(held) = self.cam.as_ref().filter(|c| !c.going).map(|c| c.held) {
            if k == Key::Back { return self.cam_close(true); }
            if k == Key::Ok && held && self.menu.is_none() && self.player.as_ref().is_some_and(|p| p.paused) { if let Some(c) = &mut self.cam { c.held = false; } return self.pause(false); }
        }
        // Any key lets go of the seek bar; Back does nothing else then.
        if self.fine.drop() && k == Key::Back { return; }
        if self.pairing.take().is_some() { return; }
        if self.pin.is_some() { return self.pin_key(k); }
        if self.who.is_some() && !self.full() { return self.who_key(k); }
        if self.review.is_some() && !self.full() { return self.review_key(k); }
        if self.map.is_some() && !self.full() { return self.map_key(k); }
        if self.form.is_some() { return self.form_key(k); }
        if self.surprise.is_some() && !self.full() { return self.surprise_key(k); }
        if k != Key::Ok && self.context.is_none() { self.press = None; }
        if let Some((i, acts, at)) = &mut self.context {
            let n = acts.len();
            match k {
                Key::Up => *at = (*at + n - 1) % n, Key::Down => *at = (*at + 1) % n,
                Key::Ok => { let (a, i) = (acts[*at], i.clone()); self.context = None; self.act(a, i); }
                Key::Back | Key::Left | Key::Right => self.context = None, _ => {}
            }
            return;
        }
        if self.sheet.on {
            let s = &mut self.sheet;
            match k { Key::Up => s.to = (s.to - 160.0).max(0.0), Key::Down => s.to = (s.to + 160.0).min(s.max), Key::Back | Key::Ok | Key::Left | Key::Right => s.on = false, _ => {} }
            return;
        }
        if let Some(m) = self.menu {
            let len = self.choices(m.what).map_or(0, |c| c.1.len());
            if len == 0 { self.menu = None; return; }
            let all = self.lists(); let n = all.iter().position(|w| *w == tab_of(m.what)).unwrap_or(0);
            let go = |at| Some(Menu { at, ..m });
            self.osd = Instant::now();
            match k {
                Key::Left if m.what == What::Rate => self.menu = go((m.at + len - 1) % len), Key::Right if m.what == What::Rate => self.menu = go((m.at + 1) % len),
                Key::Up | Key::Down if m.what == What::Rate => {}
                // The list may run upwards from the headings.
                Key::Up | Key::Down => self.menu = go((m.at + if (k == Key::Down) != self.look.feet { 1 } else { len - 1 }) % len),
                Key::Ok => self.pick_row(m.at),
                Key::Back | Key::Left | Key::Right if matches!(m.what, What::Fetch | What::Second) => self.open_menu(What::Subs),
                // The lists lie side by side.
                Key::Left => self.open_menu(all[(n + all.len() - 1) % all.len()]), Key::Right => self.open_menu(all[(n + 1) % all.len()]),
                Key::Back => self.menu = None,
                Key::Stop if self.full() => self.leave(),
                _ => {}
            }
            return;
        }
        if self.mini_key(k) { return; }
        let k = if self.full() { self.calm = false; match self.bar_key(k) { Some(k) => k, None => return } } else { k };
        if !self.full() {}
        else if self.offering() { match k { Key::Ok => return self.play_next(), Key::Down => { log!("offer hidden"); self.offer_hidden = true; return; } _ => {} } }
        else if self.in_intro() { match k { Key::Ok => return self.skip_intro(), Key::Down => { self.cut_hidden = self.cut().map_or(-1, |c| c.1); return; } _ => {} } }
        // In a group everybody pauses together; leaving the film leaves the group.
        if let Some(p) = self.film().filter(|_| self.group.is_some()) { let p = p.paused || p.hold; match k { Key::Ok | Key::Toggle => return self.pause(!p), Key::Play => return self.pause(false), Key::Pause => return self.pause(true), _ => {} } }
        if let Some(p) = self.player.as_mut().filter(|_| self.mini.is_none()) {
            let l = &self.luna;
            let was = p.paused;
            match k {
                Key::Stop => return self.leave(), Key::Back => return self.step_back(),
                Key::Ok | Key::Toggle => p.toggle(l), Key::Play => p.set_paused(l, false), Key::Pause => p.set_paused(l, true),
                Key::Left => { p.jump(get(K::JumpBack) as i64 * -1000); self.look.tap(0); } Key::Right => { p.jump(get(K::JumpOn) as i64 * 1000); self.look.tap(2); }
                Key::Rewind => p.jump(get(K::JumpFar) as i64 * -1000), Key::Forward => p.jump(get(K::JumpFar) as i64 * 1000),
                Key::Up | Key::Down => {}
            }
            if let Some(p) = self.player.as_mut().filter(|p| was && !p.paused && on(K::Unpause)) { p.jump(get(K::Unpause) as i64 * -1000); }
            let changed = self.player.as_ref().is_some_and(|p| was != p.paused);
            self.osd = Instant::now();
            if changed { self.report("/Progress"); }
            return;
        }
        if !self.signed_in { return self.login_key(k); }
        if self.setup() && !self.on_tabs && (k != Key::Back || self.panel.right || self.panel.pick.is_some()) { return self.setup_key(k); }
        if k == Key::Back {
            let asked = self.leaving.is_some_and(|t| t.elapsed() < Duration::from_secs(4));
            self.notice.clear(); self.focus_at = Instant::now();
            if !self.over.is_empty() { self.keep(false); self.over.pop(); self.page_at = Instant::now(); }
            else if let Some(from) = self.search.wish.filter(|_| self.searching()) { self.go_tab(from); self.on_tabs = false; }
            else if self.on_tabs && self.tab == 0 { if asked || !on(K::Leave) { self.quit = true; } else { self.leaving = Some(Instant::now()); self.notice = tr("Noch einmal Zurück beendet die App").into(); self.note_at = Some(Instant::now()); } }
            else if self.on_tabs { self.go_tab(0); }
            else { if let Some(p) = self.page_mut() { p.top(); } self.on_tabs = true; self.tab_at = self.tab; }
            return;
        }
        if self.on_tabs && self.over.is_empty() {
            if settings::kids() { match k { Key::Down | Key::Left => self.on_tabs = false, Key::Ok => self.pin = Some(kids::Pin::new(kids::Why::Leave, tr("Hier geht es für Erwachsene hinaus"))), _ => {} } return; }
            if self.face { match k { Key::Ok => self.who_open(), Key::Left => { self.face = false; self.tab_at = SETUP; self.focus_at = Instant::now(); } Key::Right => { self.face = false; self.tab_at = SEARCH; self.focus_at = Instant::now(); } Key::Down => { self.face = false; self.on_tabs = false; self.focus_at = Instant::now(); } _ => {} } return; }
            if (k, self.tab_at) == (Key::Right, SETUP) || (k, self.tab_at) == (Key::Left, SEARCH) { self.face = true; self.tab_at = self.tab; return; }
            match k {
                Key::Left | Key::Right => { self.tab_at = Self::tab_beside(self.tab_at, if k == Key::Left { ORDER.len() - 1 } else { 1 }); self.focus_at = Instant::now(); self.fetch_tab(self.tab_at); }
                Key::Down | Key::Ok => { if self.tab != self.tab_at { self.go_tab(self.tab_at); } self.on_tabs = false; self.focus_at = Instant::now(); }
                _ => {}
            }
            return;
        }
        let ok = matches!(k, Key::Ok | Key::Play | Key::Toggle);
        if self.searching() {
            match self.search.step(k) {
                Did::Typed => self.typed(),
                Did::Open => if let Some(i) = self.search.hit.and_then(|h| self.search.hits.get(h)).cloned() { self.remember(&i); self.open(i, k != Key::Ok); },
                Did::Moved => self.focus_at = Instant::now(), Did::Nothing => if k == Key::Down { self.mini_reach(); }
                Did::Leave => { self.on_tabs = true; self.tab_at = self.tab; }
            }
            return;
        }
        let root = self.over.is_empty();
        // Held down, the keys run through a long list faster and faster.
        let more = if matches!(k, Key::Up | Key::Down) { self.strip.hurry(k == Key::Down, 220) - 1 } else { 0 };
        let Some(page) = self.page_mut() else { return };
        if ok {
            // On the letters OK goes back into the list.
            if page.rail.is_some() && k == Key::Ok { page.rail = None; self.focus_at = Instant::now(); return; }
            if page.on_buttons { let n = if k == Key::Ok { page.button } else { 0 }; return self.press_button(n); }
            let direct = page.rows.get(page.row).is_some_and(|r| r.direct) || k != Key::Ok;
            let series = page.view == View::Home && !direct;
            match page.current().cloned() { Some(i) if series && i.kind == Kind::Episode => self.act(Act::Details, i), Some(i) => self.open(i, direct), None => { let v = page.view.clone(); self.notice.clear(); self.load(v); } }
            return;
        }
        let did = page.step(k); if page.letters.len() > 1 && page.rail.is_none() && !page.on_buttons && did == Step::Moved { for _ in 0..more { if page.step(k) != Step::Moved { break; } } }
        match did { Step::Moved => { self.notice.clear(); self.focus_at = Instant::now(); } Step::Leave if root => { self.on_tabs = true; self.tab_at = self.tab; } Step::Nothing if k == Key::Down => self.mini_reach(), _ => {} }
    }
    /// The bar of a film: Up shows and hides it with the settings in focus, Down leads to the time line. Returns the key if the film itself shall act on it.
    fn bar_key(&mut self, k: Key) -> Option<Key> {
        let first = self.lists().first().copied(); let top = if first.is_some() { Bar::Set } else { Bar::Line };
        match (self.bar, k) {
            (None, Key::Up) => self.bar = Some(top),
            (None, Key::Down) if self.offering() || self.in_intro() => return Some(k),
            (None | Some(Bar::Set | Bar::Keep), Key::Down) => self.bar = Some(Bar::Line),
            (Some(Bar::Line), Key::Up) if top == Bar::Set => self.bar = Some(top),
            (Some(_), Key::Up) | (Some(Bar::Line), Key::Down) => { self.bar = None; self.calm = true; self.osd = Instant::now() - Duration::from_secs(99); return None; }
            (Some(Bar::Line), Key::Ok) => return Some(Key::Toggle),
            (Some(Bar::Set), Key::Ok) => if let Some(w) = first { self.open_menu(w); },
            (Some(Bar::Keep), Key::Ok) => self.toggle_scene(),
            // Sideways goes from one button to the other; with a single one it winds.
            (Some(Bar::Set | Bar::Keep), Key::Left | Key::Right) if self.can_keep() => self.bar = Some(if k == Key::Left { Bar::Keep } else { Bar::Set }),
            (Some(Bar::Set | Bar::Keep), Key::Left | Key::Right) => { self.bar = Some(Bar::Line); return Some(k); }
            _ => return Some(k),
        }
        self.osd = Instant::now(); None
    }
    fn go_tab(&mut self, n: usize) {
        if self.search.wish.take().is_some() { self.search.clear(); self.search.hits.clear(); self.search.have.clear(); }
        if n != self.tab {
            self.keep(true); let at = |t| ORDER.iter().position(|x| *x == t); let now = Instant::now();
            self.side = (now, if at(n) > at(self.tab) { 1.0 } else { -1.0 }); self.tab = n; self.page_at = now; self.focus_at = now; self.notice.clear();
        }
        self.tab_at = n; self.show_tab();
        if self.searching() { self.fill_index(); if self.search.text.is_empty() { self.show_hits(); } }
    }

    // ---- Magic Remote
    fn hit(&self) -> Option<Hit> { let (x, y) = self.mouse; self.hits.iter().rev().find(|(r, _)| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h).map(|h| h.1) }
    fn on_motion(&mut self, x: i32, y: i32) {
        self.mouse = (x, y); self.pointer = true; self.dirty = true;
        if self.full() { self.osd = Instant::now(); self.calm = false; }
        if self.fine_motion() { return; }
        self.hover = self.hit();
        if !matches!(self.hover, Some(Hit::Me)) { self.face = false; }
        // Off the bar again without opening anything: the mark goes back to the open tab.
        if !matches!(self.hover, Some(Hit::Tab(_))) { self.aim.off(); if self.on_tabs { self.tab_at = self.tab; } }
        if self.strip_motion() { return; }
        let Some(h) = self.hover else { return };
        match h {
            Hit::Act(n) => if let Some(c) = &mut self.context { c.2 = n; },
            Hit::Row(n) => if let Some(m) = &mut self.menu { m.at = n; },
            Hit::Tab(n) => {
                self.on_tabs = true; let top = self.tab_top(); if !top { self.aim.rolled((x, y)); }
                // The mark stays on the open tab until the pointer really means another one.
                if top && self.aim.over(n, (x, y), Instant::now()) { self.tab_at = n; self.fetch_tab(n); } else { self.tab_at = self.tab; }
            }
            Hit::Card(r, c) => { self.on_tabs = false; if self.page_mut().is_some_and(|p| p.hover(r, c)) { self.focus_at = Instant::now(); } }
            Hit::Button(n) => { self.on_tabs = false; if let Some(p) = self.page_mut() { p.on_buttons = true; p.button = n; } }
            Hit::Letter(_) => {}
            Hit::Pick(n) => if let Some(x) = &mut self.surprise { x.at = n; },
            Hit::Node(n) => if let Some(m) = &mut self.map { m.at = n; },
            Hit::Me => { self.on_tabs = true; self.face = true; } Hit::Face(n) => self.who_hover(n), Hit::Lock => self.on_tabs = true, Hit::Pad(n) => if let Some(p) = &mut self.pin { p.at = n; },
            Hit::Part(n) => { self.on_tabs = false; self.panel.right = false; if self.panel.part != n { self.panel.part = n; self.panel.line = 0; } }
            Hit::Line(n) => { self.on_tabs = false; self.panel.right = true; if self.panel.line != n { self.panel.line = n; self.panel.sure = None; } }
            Hit::Opt(n) => if self.panel.pick.is_some() { self.panel.pick = Some(n); },
            Hit::Login(n) => self.login.at = n, Hit::Board(r, c) => { self.login.board.row = r; self.login.board.col = c; }
            Hit::Key(n) => { self.on_tabs = false; self.search.hit = None; self.search.key = n; }
            Hit::Found(n) => { self.on_tabs = false; if self.search.hit != Some(n) { self.search.hit = Some(n); self.focus_at = Instant::now(); } }
            // The headings of an open menu turn to their list at once.
            Hit::Ctl(Ctl::Pick(w)) if self.menu.is_some_and(|m| m.what != What::Rate && tab_of(m.what) != w) => self.open_menu(w),
            Hit::Edge(..) | Hit::Mini(_) | Hit::Ctl(_) | Hit::Cam | Hit::Shut | Hit::Turn(_) => {}
        }
    }
    fn on_click(&mut self, down: bool) {
        self.dirty = true;
        if down {
            // What lies under the pointer may have rolled on since it last moved.
            let (x, y) = self.mouse; self.on_motion(x, y);
            self.pressed = self.hit(); if matches!(self.pressed, Some(Hit::Letter(_))) { return self.strip_press(); }
            if self.pressed == Some(Hit::Ctl(Ctl::Bar)) { return self.fine_press(); }
            self.press = matches!(self.pressed, Some(Hit::Card(..) | Hit::Found(_))).then(Instant::now);
            // Beside an open menu: close it.
            if self.pressed.is_none() { if self.pin.is_some() { self.pin = None; } else if self.context.is_some() { self.context = None; } else if self.sheet.on { self.sheet.on = false; } else if self.menu.is_some() { self.menu = None; } else if self.panel.pick.is_some() { self.panel.pick = None; } else if self.full() { self.osd = Instant::now(); } }
            return;
        }
        self.press = None; if std::mem::take(&mut self.strip.drag) { let (x, y) = self.mouse; self.pressed = None; return self.on_motion(x, y); }
        if self.fine_release() { let (x, y) = self.mouse; self.pressed = None; return self.on_motion(x, y); }
        let Some(h) = self.pressed.take().filter(|h| self.hit() == Some(*h)) else { return };
        match h {
            Hit::Tab(n) => self.go_tab(n),
            Hit::Edge(r, dir) => { if let Some(p) = self.page_mut() { p.turn(r, dir); } }
            Hit::Row(n) => { self.osd = Instant::now(); self.pick_row(n); }
            Hit::Cam => self.cam_close(true), Hit::Shut => self.pairing = None, Hit::Turn(on) => self.review_key(if on { Key::Right } else { Key::Left }),
            Hit::Part(_) => {} Hit::Mini(n) => self.mini_do(n),
            Hit::Letter(_) => {}
            Hit::Ctl(c) => { self.osd = Instant::now();
                // These act on the film, wherever the remote's mark was.
                if self.bar.is_some() && matches!(c, Ctl::Back | Ctl::On | Ctl::Toggle) { self.bar = Some(Bar::Line); }
                if c == Ctl::Toggle { self.look.tap(1); }
                match c {
                Ctl::Pick(w) => self.open_menu(w), Ctl::Keep => { self.toggle_scene(); self.osd = Instant::now(); } Ctl::Next => self.play_next(), Ctl::Intro => self.skip_intro(),
                Ctl::Back => self.on_key(Key::Left), Ctl::On => self.on_key(Key::Right),
                Ctl::Toggle => { let k = if self.player.as_ref().is_some_and(|p| p.paused) { Key::Play } else { Key::Pause }; self.on_key(k); }
                Ctl::Return => self.fine_back(),
                Ctl::Bar => if let Some(dur) = self.player.as_ref().map(|p| p.dur).filter(|d| *d > 0) { self.fine_go((self.mouse.0 - LEFT).clamp(0, WIDE) as i64 * dur / WIDE as i64); },
            } }
            Hit::Me | Hit::Face(_) | Hit::Lock | Hit::Node(_) | Hit::Pad(_) | Hit::Pick(_) | Hit::Card(..) | Hit::Button(_) | Hit::Key(_) | Hit::Found(_) | Hit::Act(_) | Hit::Line(_) | Hit::Opt(_) | Hit::Login(_) | Hit::Board(..) => self.on_key(Key::Ok),
        }
    }
    /// Letters from a real keyboard; typing anywhere leads to the search.
    fn on_letter(&mut self, sym: i32, shift: bool) -> bool {
        if self.pin.is_some() { if let Some(c) = char::from_u32(sym as u32).filter(char::is_ascii_digit) { self.pin_digit(c); } return true; }
        if self.who.is_some() || self.surprise.is_some() || self.review.is_some() || self.map.is_some() || self.pairing.is_some() { return true; }
        if self.form.is_some() { let c = char::from_u32(sym as u32).filter(|_| matches!(sym, 0x20..=0x7e)); self.dirty = true; if sym == 8 { self.form_type(login::Typed::Delete); } else if let Some(c) = c { self.form_type(login::Typed::Char(if shift { c.to_ascii_uppercase() } else { c })); } return true; }
        if settings::kids() && self.signed_in { return true; }
        if self.full() || self.context.is_some() || self.sheet.on { return false; }
        let c = char::from_u32(sym as u32).filter(|c| matches!(sym, 0x20..=0x7e | 0xa1..=0xff) && !c.is_control());
        if !self.signed_in {
            if self.login.field().is_none() { return false; }
            match (sym, c) { (8, _) => self.login_type(login::Typed::Delete), (_, Some(c)) => self.login_type(login::Typed::Char(if shift { c.to_uppercase().next().unwrap_or(c) } else { c })), _ => return false }
            self.dirty = true; return true;
        }
        if !self.searching() { if c.is_none_or(|c| !c.is_alphanumeric()) { return false; } self.over.clear(); self.panel.pick = None; self.go_tab(SEARCH); }
        match (sym, c) { (8, _) => { self.search.text.pop(); } (_, Some(c)) if self.search.text.chars().count() < 40 => self.search.text.extend(c.to_lowercase()), _ => return false }
        self.on_tabs = false; self.search.hit = None; self.typed(); true
    }
    fn on_wheel(&mut self, dy: i32) {
        self.dirty = true;
        let k = if dy > 0 { Key::Up } else { Key::Down };
        if self.who.is_some() || self.pin.is_some() || self.form.is_some() || self.surprise.is_some() || self.review.is_some() || self.map.is_some() || self.pairing.is_some() { return; }
        if self.context.is_some() || self.sheet.on || self.menu.is_some() { return self.on_key(k); }
        if self.full() || !self.signed_in { return; }
        if self.on_tabs { if dy < 0 { self.on_tabs = false; } else { return; } }
        if self.searching() { if self.search.hit.is_some() || !self.search.hits.is_empty() { if self.search.hit.is_none() { self.search.hit = Some(0); } if self.search.step(k) == Did::Leave { self.on_tabs = true; self.tab_at = self.tab; } } return; }
        if self.setup() { return self.on_key(k); }
        if self.strip_wheel(-dy.signum()) { return; }
        if self.page_mut().is_some_and(|p| p.wheel(-dy.signum())) { self.focus_at = Instant::now(); self.rest = true; self.aim.rolled(self.mouse); }
    }
    fn tick_input(&mut self) {
        if self.press.is_some_and(|t| t.elapsed() > LONG) { self.press = None; self.pressed = None; self.open_context(); self.dirty = true; }
        // Tabs open once the focus or the pointer rests on them; no click needed.
        if !self.on_tabs || !self.over.is_empty() { self.face = false; return; }
        if self.pointer { if self.bare() && self.menu.is_none() { if let Some(n) = self.aim.due(Instant::now()).filter(|n| *n != self.tab) { self.go_tab(n); self.dirty = true; } } }
        else if self.tab != self.tab_at && self.focus_at.elapsed() > Duration::from_millis(200) { self.go_tab(self.tab_at); self.dirty = true; }
    }
    /// The bar is in its place, not rolled away in part.
    fn tab_top(&self) -> bool { self.tabs.get(self.tab).is_none_or(|p| p.y < 1.0) }
    /// Quickly under way at the edge: no card stands out meanwhile, it would only hop along.
    fn rolls(&self) -> bool { self.edge.is_some_and(|e| e.2) }
    /// Pages and rows roll on while the pointer rests near the end of the screen: gently at first, faster the closer it is.
    fn tick_edge(&mut self) {
        let (x, y) = self.mouse; let hit = self.hit().filter(|_| self.pointer && self.bare() && self.menu.is_none());
        let free = self.pointer && self.bare() && self.menu.is_none() && !matches!(hit, Some(Hit::Mini(_) | Hit::Letter(_) | Hit::Button(_) | Hit::Cam)) && !(matches!(hit, Some(Hit::Tab(_))) && self.tab_top()) && !self.setup();
        let across = match hit { Some(Hit::Edge(r, d)) => Some((Some(r), d, near_end(if d < 0 { x } else { W - 1 - x }, 200))), _ if free && !self.searching() => { let d = if x < W / 2 { -1 } else { 1 }; self.page_mut().and_then(|p| p.row_at(y)).map(|r| (Some(r), d, near_end(x.min(W - 1 - x), 200))) } _ => None };
        let along = free.then(|| if y > H / 2 { (None, 1, near_end(H - 1 - y, 130)) } else { (None, -1, near_end(y, 100)) });
        // The nearer end wins; a row that is at its end leaves the way to the page.
        let mut sides: Vec<_> = across.into_iter().chain(along).filter(|s| s.2 > 0.0).collect(); sides.sort_by(|a, b| b.2.total_cmp(&a.2));
        let Some(deep) = sides.first().map(|s| s.2) else { if self.edge.take().is_some() { self.dirty = true; } return };
        let now = Instant::now(); let (since, last, fast) = *self.edge.get_or_insert((now, now, false));
        // Whoever only aims at a card there has a moment for it.
        if since.elapsed() < Duration::from_millis(if deep < 0.45 && !fast { 450 } else { 200 }) { self.edge = Some((since, now, false)); return; }
        if self.searching() {
            // Results move line by line.
            if last.elapsed() < Duration::from_millis(440 - (280.0 * deep) as u64) { return; } self.edge = Some((since, now, false));
            let dir = sides[0].1;
            if x > 660 && (dir > 0 || self.search.hit.is_some_and(|h| h >= HIT_COLS)) && !self.search.hits.is_empty() { self.search.step(if dir > 0 { Key::Down } else { Key::Up }); self.dirty = true; }
            return;
        }
        let secs = last.elapsed().as_secs_f32().min(0.05); if secs < 0.004 { return; }
        let soft = motion::ramp(since.elapsed().as_secs_f32(), 0.1, 0.7); let mut speed = 0.0;
        for (row, dir, deep) in sides { let v = edge_speed(deep, row.is_some()) * soft; if self.page_mut().is_some_and(|p| p.roll(row, dir as f32 * v * secs)) { speed = v; break; } }
        let quick = speed > 700.0; if quick != fast { self.dirty = true; } self.edge = Some((since, now, quick));
        if speed > 0.0 {
            // Slowly the card under the pointer stays the chosen one.
            if !quick { if let Some(Hit::Card(r, c)) = hit { if let Some(p) = self.page_mut() { p.hover(r, c); } } }
            self.focus_at = now; self.rest = true; self.dirty = true; self.aim.rolled((x, y));
        }
    }
    /// Searches once typing pauses.
    fn tick_search(&mut self) {
        if self.search_at.is_none_or(|t| t.elapsed() < Duration::from_millis(350)) { return; }
        self.search_at = None;
        let (n, text) = (self.search.serial, self.search.text.clone());
        if text.trim().is_empty() { return; }
        let (sv, dir) = (self.services.clone(), self.lines_at.clone());
        if self.search.wish.is_some() { return self.fetch(move |_| Ok(Msg::Hits(n, discover::find(&sv, &text, true)))); }
        self.fetch(move |c| thread::scope(|t| { let more = t.spawn(|| discover::find(&sv, &text, false)); let mut h = c.search(&text)?; h.extend(more.join().unwrap_or_default()); if on(K::Quotes) && quotes::is_quote(&text) { h.extend(quotes::find(&dir, &text)); } Ok(Msg::Hits(n, h)) }));
    }
    fn osd_visible(&self) -> bool { self.film().is_some_and(|p| p.paused && !self.calm || self.bar.is_some() || p.busy() || p.scrubbing() || self.menu.is_some() || self.fine.held().is_some() || self.osd.elapsed() < Duration::from_secs(get(K::Osd) as u64)) }

    /// Moves scrolling toward its target; true while anything still moves.
    fn animate(&mut self) -> bool {
        if self.full() { return false; }
        let dt = self.dt;
        if self.searching() { self.search.animate(dt) } else { self.page_mut().is_some_and(|p| p.animate(dt)) }
    }
}

/// How close to the end of the screen, 0 at the start of the zone and 1 at the very end.
fn near_end(left: i32, zone: i32) -> f32 { ((zone - left) as f32 / (zone - 6) as f32).clamp(0.0, 1.0) }
/// Pixels per second there: rows are longer and may go faster than pages.
fn edge_speed(deep: f32, row: bool) -> f32 { let most = if row { 4200.0 } else { 3000.0 }; 90.0 + (most - 90.0) * deep * deep }

fn run() -> Result<(), String> {
    let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_default();
    let data = dir.join("data"); // the only folder the app may write to
    log::init(&data.join("log.txt"));
    std::panic::set_hook(Box::new(|i| log!("panic: {i}")));
    let args: Value = std::env::args().nth(1).and_then(|a| serde_json::from_str(&a).ok()).unwrap_or(Value::Null);
    // webOS wraps the launch parameters.
    let args = args.get("parameters").or(args.get("params")).cloned().unwrap_or(args);
    let cfg = read_json(&dir.join("config.json"));
    // Development aid: {"testServer": "..."} runs against a mock and never touches the saved sign-in.
    let test = args["testServer"].as_str();
    let wanted = args["itemId"].as_str().and_then(|i| phone::title_id(&format!("/open/{i}")));
    let session = data.join(if test.is_some() { "test-session.json" } else { "session.json" });
    let old = if test.is_some() { Value::Null } else { read_json(&session) };
    let server = test.or(old["server"].as_str()).or(cfg["server"].as_str()).unwrap_or("");
    let mut client = Client::new(server, old["device"].as_str().unwrap_or(&new_device()));
    client.readonly = args["quiet"] == true && test.is_none();
    client.token = old["token"].as_str().unwrap_or("").into(); client.user = old["user"].as_str().unwrap_or("").into();
    let signed_in = !client.token.is_empty(); let profiles = who::read(&old); let wishes_at = data.join(if test.is_some() { "test-wishes.json" } else { "wishes.json" });

    let sdl: &'static Sdl = Box::leak(Box::new(Sdl::load()?));
    let err = || unsafe { string((sdl.SDL_GetError)()) };
    let (window, renderer) = unsafe {
        for (k, v) in [("SDL_WEBOS_ACCESS_POLICY_KEYS_BACK", "true"), ("SDL_RENDER_SCALE_QUALITY", "1"), ("SDL_WEBOS_CURSOR_SLEEP_TIME", "3000"), ("SDL_WEBOS_REGISTER_APP", "false")] { (sdl.SDL_SetHint)(cstr(k).as_ptr(), cstr(v).as_ptr()); }
        if (sdl.SDL_Init)(0x20) != 0 { return Err(err()); }
        for (k, v) in [(0, 8), (1, 8), (2, 8), (3, 8)] { (sdl.SDL_GL_SetAttribute)(k, v); }
        let w = (sdl.SDL_CreateWindow)(cstr("Cherryfin Native").as_ptr(), 0, 0, W, H, 0x1 | 0x2);
        if w.is_null() { return Err(err()); }
        let r = (sdl.SDL_CreateRenderer)(w, -1, 0x2 | 0x4);
        if r.is_null() { return Err(err()); }
        (w, r)
    };
    let g = Gfx::new(sdl, Ttf::load()?, renderer);
    let luna = luna::Luna::connect(&[APP, "com.webos.media.client.cherryfin", ""])?;
    luna::ask("luna://com.webos.applicationManager/registerApp", &json!({ "id": APP }), LIFE, true);
    let (tx, rx) = channel();
    let shared = Arc::new(Mutex::new(client.clone()));
    let (reports, inbox) = channel::<(String, Value)>();
    let sh = shared.clone();
    let reporter = thread::spawn(move || for (path, body) in inbox { let c = sh.lock().unwrap().clone(); if let Err(e) = c.post(&path, &body) { log!("report {path}: {e}"); } });
    let jobs = picture_workers(sdl, shared.clone(), tx.clone());
    let now = Instant::now();
    let prefs_at = data.join(if test.is_some() { "test-prefs.json" } else { "prefs.json" });
    let services_name = if test.is_some() { "test-services.json" } else { "services.json" };
    let prefs = Some(read_json(&prefs_at)).filter(|v| v.is_object()).unwrap_or(json!({}));
    // Development aid: {"set": {…}} with testServer or quiet tries settings without storing them.
    if test.is_none() { settings::load(&prefs["set"]); }
    if test.is_some() || args["quiet"] == true { settings::load(if args["set"].is_object() { &args["set"] } else if test.is_some() { &prefs["set"] } else { &Value::Null }); }
    // What the TV said last time holds until it answers again.
    let env = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| v.len() > 1 && !v.starts_with("C.") && v != "POSIX").unwrap_or_default();
    lang::set_tv(args["locale"].as_str().or(prefs["tv"].as_str()).unwrap_or(&env)); lang::choose(get(K::Language)); log!("language {} (setting {}, environment {env:?})", lang::code(), get(K::Language));
    if args["locale"].is_null() { luna::ask("luna://com.webos.settingsservice/getSystemSettings", &json!({ "keys": ["localeInfo"] }), LOCALE, false); }
    let mut app = App { g, luna, client, shared, session, prefs_at, prefs, tx, rx, reports, code: String::new(), notice: String::new(), signed_in,
        tabs: VIEWS.iter().map(|v| Page::new(v.clone(), "")).collect(), tab: 0, tab_at: 0, on_tabs: false, over: vec![], search: Search::default(), search_at: None, index: Default::default(), indexed: None, login: Default::default(), phone: None, qr: None, key: new_device()[4..14].to_string(),
        last_played: None, focus_at: now, page_at: now, side: (now, 0.0), turn: None, aim: Default::default(), wanted, context: None, context_at: now, press: None, pressed: None, hits: vec![], hover: None, mouse: (0, 0), pointer: false,
        pics: HashMap::new(), ready: VecDeque::new(), jobs, tick: 0, dt: 0.0, moving: false, lifts: HashMap::new(), pill: Default::default(), sheet: Default::default(), hero: (String::new(), now), back: Default::default(), back_at: now, thumb: String::new(),
        player: None, generation: 0, osd: now, reported: now, play_session: String::new(),
        stamp: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0), next: None, parts: Parts::default(), stars: HashMap::new(), rescued: HashMap::new(), spare: match args["rescue"].as_i64() { Some(1) => Some(REPACK), Some(2) => Some(Level { w: 1920, h: 1080, mbit: 6 }), _ => None }, hint: None, osd_tick: 0, tech: false, offers: None, offer_hidden: false, cut_hidden: -1, alone: 0, sleep: None, panel: Default::default(), view: Default::default(), me: String::new(), hz: 0, minute: 0, leaving: None,
        profiles, who: None, face: false, ready_for: ready::Ready::new(&read_json(&wishes_at)), wishes_at, testing: test.is_some(), window, port: 0, tube: None, fresh: Default::default(), bar: None, calm: false, mini: None, edge: None, strip: Default::default(), fine: Default::default(), rest: false, left: None, news: None, note_at: None, added: 0, admin: false, services: discover::Services::load(&data.join(services_name)), told: told::Told::load(data.join(if test.is_some() { "test-texts.json" } else { "texts.json" })), services_at: data.join(services_name), form: None, surprise: None, pin: None, pin_wrong: 0, pin_wait: None, pin_then: false, cam: None, cam_turn: 0, pairing: None, review: None, group: None, groups: None, group_want: None, offset: 0, clock_at: None, linked: false, push: Default::default(), warm: Default::default(), asked_at: now, second: Default::default(), reader: Default::default(), lines_at: data.join(if test.is_some() { "test-lines" } else { "lines" }), found: Default::default(), know: Default::default(), map: None, cast: None, quit: false, dirty: true, menu: None, look: motion::Look::new(Rect { x: W - LEFT - 76, y: H - 240, w: 76, h: 76 }), subs: None, sub_note: None, sub_key: None, sub_drawn: Drawn::Text(vec![]), picks: HashMap::new(), quality: HashMap::new(), quiet: args["quiet"] == true };
    let mut hz = 0; unsafe { (sdl.SDL_webOSGetRefreshRate)(&mut hz); }
    settings::set_kids(app.prefs["kids"] == true && app.prefs["pin"].is_object()); app.renew();
    app.hz = hz; app.tab = Some(match get(K::First) { 6 => SEARCH, 9 => 6, n => n as usize }).filter(|n| App::tab_shown(*n) && !settings::kids()).unwrap_or(0); app.tab_at = app.tab;
    log!("start, signed in: {signed_in}, panel {hz} Hz");
    if signed_in { app.begin(); if on(K::Ask) && app.profiles.len() > 1 && app.wanted.is_none() && args["camera"].is_null() { app.who_show(); } } else { app.sign_in(); if !app.profiles.is_empty() { app.who_open(); } }
    if app.linked_phone() { app.key = app.prefs["phone"].as_str().unwrap_or("").into(); }
    if let Some(a) = cam::parse(&args["camera"]) { app.cam_open(a); }
    app.port = phone::local(app.tx.clone());
    // Development aid: {"testUrl": "...", "width":…, "height":…} plays a file without Jellyfin.
    if let Some(u) = args["testUrl"].as_str() {
        app.play(Item { id: "test".into(), title: "Testdatei".into(), width: args["width"].as_i64().unwrap_or(1920) as i32, height: args["height"].as_i64().unwrap_or(1080) as i32, ..Item::default() }, Some(u.into()), None);
    }

    // Development aid with testServer: {"mouse": [[ms, x, y, wheel], …]} moves the pointer at these times after the start;
    // as wheel 100 presses and 101 releases the button. "slow" stretches the springs, to look at them in screenshots.
    let slow = args["slow"].as_f64().filter(|_| test.is_some()).unwrap_or(1.0).max(1.0) as f32; motion::SLOW.store((slow * 10.0) as u32, std::sync::atomic::Ordering::Relaxed);
    let mut mouse: VecDeque<[i64; 4]> = args["mouse"].as_array().into_iter().flatten().filter(|_| test.is_some()).map(|m| [0, 1, 2, 3].map(|n| m[n].as_i64().unwrap_or(0))).collect(); let begun = Instant::now();
    let mut ev = [0u64; 16];
    let mut last = Instant::now();
    let mut was = (false, false, false, false);
    // Behind another app nothing is drawn; the display would not slow the loop down there either.
    let mut away = false;
    // Development aid: {"stats": true} logs how evenly frames appear while something moves.
    let (stats, mut frames, mut shown): (bool, Vec<u32>, Option<Instant>) = (args["stats"] == true, vec![], None);
    while !app.quit {
        let p = ev.as_mut_ptr() as *mut u8;
        let mut got = unsafe { (sdl.SDL_WaitEventTimeout)(p, if app.dirty || app.moving { 0 } else { 15 }) } != 0;
        while got {
            let i = |o: usize| unsafe { (p.add(o) as *const i32).read_unaligned() };
            match i(0) as u32 {
                0x100 => app.quit = true,
                0x105 | 0x106 => {  away = false; app.dirty = true; }
                0x103 | 0x104 => { away = true; log!("app goes to background"); app.warm_drop(); if app.player.is_some() { app.stop(); } }
                0x200 => { app.dirty = true; let e = unsafe { *p.add(12) }; if matches!(e, 1 | 3 | 8 | 9 | 12) { away = false; } if matches!(e, 2 | 7) { away = true; log!("window hidden ({e})"); app.warm_drop(); if app.player.is_some() { app.stop(); } } }
                // LG's SDL has one more field before the key data than upstream SDL.
                t @ (0x300 | 0x301) => { away = false; match key(i(20), i(24)).filter(|_| i(20) != 44 || !(app.searching() || !app.signed_in)) {
                    Some(Key::Ok) => if unsafe { *p.add(13) } == 0 { app.pointer = false; app.on_ok(t == 0x300); },
                    // Held down, these two would only flicker.
                    Some(Key::Up | Key::Back) if t == 0x300 && unsafe { *p.add(13) } != 0 && app.player.is_some() && (app.menu.is_none() && app.full() || app.mini.as_ref().is_some_and(|m| m.stage != mini::Stage::Small)) => {}
                    Some(k) => if t == 0x300 { app.pointer = false; app.on_key(k); },
                    // The TV shows and hides its pointer.
                    // The yellow button keeps the scene.
                    None if t == 0x300 && i(20) == 488 && app.player.is_some() => { app.keep_scene(); app.dirty = true; }
                    None if t == 0x300 && i(20) == 489 && app.player.is_some() => app.mini_turn(),
                    None if matches!(i(20), 484 | 485) => { app.pointer = i(20) == 484; if !app.pointer { app.hover = None; app.aim.off(); if app.on_tabs { app.tab_at = app.tab; } } app.dirty = true; }
                    // Shift and the like report through the modifier field.
                    None if t == 0x300 && app.on_letter(i(24), i(28) & 3 != 0) => {}
                    None => if t == 0x300 { log!("key: scancode {} sym {:#x}", i(20), i(24)); },
                } },
                0x400 => app.on_motion(i(20), i(24)),
                t @ (0x401 | 0x402) => if unsafe { *p.add(16) } == 1 { app.on_click(t == 0x401); },
                0x403 => if i(20) != 0 { app.on_wheel(i(20)); },
                t => if stats { log!("event {t:#x} {:?}", (1..8).map(|n| i(n * 4)).collect::<Vec<_>>()); },
            }
            got = unsafe { (sdl.SDL_PollEvent)(p) } != 0;
        }
        while let Some([_, x, y, w]) = mouse.pop_front_if(|m| m[0] <= begun.elapsed().as_millis() as i64) { app.on_motion(x as i32, y as i32); match w { 0 => {} 100 | 101 => app.on_click(w == 100), _ => app.on_wheel(w as i32) } }
        while let Ok(m) = app.rx.try_recv() { app.on_msg(m); app.tell_cards(); }
        for (t, v) in app.luna.poll() { app.on_luna(t, v); }
        app.group_tick(); app.cam_tick(); app.push_tick(); app.ready_tick();
        if let Some(p) = &mut app.player { p.tick(&app.luna); }
        if app.player.as_ref().is_some_and(|p| p.started) && app.reported.elapsed() > Duration::from_secs(10) { app.report("/Progress"); }
        app.dt = motion::steady(last.elapsed().as_secs_f32().min(0.05)) / slow; last = Instant::now();
        app.tick_search(); app.tick_input(); app.tick_edge(); app.tick_news(); app.tick_film(); if !away { app.warm_tick(); } if app.dirty { app.tell_phone(); }
        let rolls = app.animate(); let moving = rolls | app.moving;
        if app.rest && !rolls { app.rest = false; if app.pointer && app.bare() && app.edge.is_none() { let (x, y) = app.mouse; app.on_motion(x, y); } }
        let words = app.full() && app.tick_subs() | app.tick_second();
        if away { thread::sleep(Duration::from_millis(50)); shown = None; continue; }
        let now = (app.osd_visible(), app.offering(), app.in_intro(), app.hint.is_some() || app.cam.is_some());
        // While a film runs without overlay there is nothing to redraw.
        let need = moving || words || now != was || if app.full() { app.dirty && (now.0 || now.3 || app.tech || app.sub_note.is_some()) } else { app.dirty };
        if need {
            app.dirty = false; was = now; app.draw();
            if stats {
                if let Some(t) = shown.filter(|_| moving) { frames.push(t.elapsed().as_micros() as u32); }
                shown = Some(Instant::now());
                if frames.len() == 120 { frames.sort_unstable(); log!("frames: median {} us, p95 {}, max {}, late {}", frames[60], frames[114], frames[119], frames.iter().filter(|f| **f > 25_000).count()); frames.clear(); }
            }
        } else { shown = None; }
    }
    app.warm_drop(); if app.player.is_some() { app.stop(); }
    thread::sleep(Duration::from_millis(150));
    for (_, _) in app.luna.poll() {}
    app.push_end(); drop(app); let _ = reporter.is_finished();
    log!("bye");
    unsafe { (sdl.SDL_Quit)(); }
    Ok(())
}

fn main() { if let Err(e) = run() { log!("fatal: {e}"); eprintln!("{e}"); std::process::exit(1); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn faster_towards_the_edge() {
        assert_eq!((near_end(200, 200), near_end(300, 200), near_end(6, 200), near_end(0, 200)), (0.0, 0.0, 1.0, 1.0));
        let v: Vec<f32> = (0..=10).map(|n| edge_speed(n as f32 / 10.0, true)).collect(); assert!(v.windows(2).all(|w| w[0] < w[1]) && v[3] < 500.0 && v[10] == 4200.0);
    }
    #[test] fn time_text() { assert_eq!((clock(65_000), clock(3_725_000), clock(-5)), ("1:05".into(), "1:02:05".into(), "0:00".into())); }
    #[test] fn credits() { assert_eq!((credits_at(100_000, None), credits_at(100_000, Some(80_000)), credits_at(100_000, Some(5_000)), credits_at(9_000, None)), (70_000, 80_000, 70_000, 0)); }
    #[test] fn bar() { let t = App::tab_beside; let left = ORDER.len() - 1; assert_eq!((t(0, left), t(0, 1), t(2, 1), t(6, 1), t(SETUP, 1), t(SEARCH, left)), (SEARCH, 1, 6, SETUP, SEARCH, SETUP)); }
    #[test] fn languages() {
        let sub = |l: &str, forced| Sub { index: 0, title: String::new(), pgs: false, lang: l.into(), forced, external: false };
        let i = Item { audio_lang: vec!["eng".into(), "ger".into(), "ger".into()], subs: vec![sub("eng", false), sub("ger", true), sub("ger", false)], ..Item::default() };
        assert_eq!(choose(&i, &json!({})), (0, None));
        assert_eq!(choose(&i, &json!({ "audio": "ger", "sub": "ger" })), (1, Some(2)));
        assert_eq!(choose(&i, &json!({ "audio": "fre", "sub": "ger", "forced": true })), (0, Some(1)));
        assert_eq!(choose(&Item { default_audio: 2, ..i }, &json!({ "audio": "ger", "sub": "off" })), (2, None));
    }
    #[test] fn remote_keys() { assert_eq!((key(40, 0), key(482, 0), key(999, 0)), (Some(Key::Ok), Some(Key::Back), None)); }
}
