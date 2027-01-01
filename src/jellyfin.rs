//! Jellyfin API: Quick Connect sign-in, library rows, direct-play URLs, progress reports.
use crate::lang::{tf, tr};
use crate::log;
use crate::settings::{get, on, sorting, K};
use serde_json::{json, Value};
use std::{io::Read, time::Duration};

#[derive(Clone)]
pub struct Client {
    /// Tests against a real library: refuses every change.
    pub readonly: bool, pub server: String, pub device: String, pub token: String, pub user: String, agent: ureq::Agent }

#[derive(Clone, Debug)]
pub struct Sub { pub index: i64, pub title: String, pub pgs: bool, pub lang: String, pub forced: bool, pub external: bool }
/// Preview pictures for seeking: sheets of `cols` x `rows` tiles, one tile every `every` ms.
#[derive(Clone, Debug, PartialEq)]
pub struct Trick { pub w: i32, pub h: i32, pub cols: i64, pub rows: i64, pub count: i64, pub every: i64 }
impl Trick {
    /// Sheet number and the tile inside it.
    pub fn tile(&self, ms: i64) -> (i64, crate::dl::Rect) {
        let n = (ms.max(0) / self.every).min(self.count - 1); let at = n % (self.cols * self.rows);
        (n / (self.cols * self.rows), crate::dl::Rect { x: (at % self.cols) as i32 * self.w, y: (at / self.cols) as i32 * self.h, w: self.w, h: self.h })
    }
}
#[derive(Clone, Default, Debug)]
pub struct Item {
    pub id: String, pub title: String, pub sub: String, pub overview: String,
    pub poster_of: String, pub backdrop_of: String,
    pub runtime_ms: i64, pub resume_ms: i64,
    /// The TV cannot play this file as it is.
    pub doubled: bool, pub source: String, pub container: String,
    pub width: i32, pub height: i32,
    pub audio: Vec<(i64, String)>, pub default_audio: usize, pub subs: Vec<Sub>,
    pub badges: String, pub bitrate: i64,
    pub kind: Kind, pub series: String, pub played: bool, pub favorite: bool,
    pub other: String, pub letter: char, pub logo_of: String, pub still: bool, pub audio_lang: Vec<String>, pub trick: Option<Trick>, pub genres: String, pub people: Vec<Item>,
    /// For the ratings: IMDb number, whether TMDb knows it, the server's own two ratings.
    pub imdb: String, pub tmdb: bool, pub tmdb_id: String,
    /// The user's own rating from 0 to 10, and how far a wish at Seerr is.
    pub mine: Option<f64>, pub asked: i32,
    /// A short word drawn on the card: when it ends, or where a scene lies.
    pub tag: String,
    /// Number of the film series at TMDb.
    pub set: String,
    /// The TV switches its picture mode for this one.
    pub hdr: bool,
    /// Only here for one scene: the place in the film stays as it is for a while.
    pub visit: bool,
    /// Trailers: how many the library holds, and YouTube numbers the server knows. A trailer itself is a `clip`.
    pub clips: i64, pub tube: Vec<String>, pub clip: bool,
    pub crowd: Option<f64>, pub critics: Option<f64>,
    /// From what age a title is suitable.
    pub age: Option<i32>,
    /// Video format as Jellyfin names it, and lines for the technical display.
    pub codec: String, pub tech: Vec<(&'static str, String)>,
}
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Kind { #[default] Movie, Episode, Series, Collection, Genre, Person, Picture, About,
    /// Not in the library: a title from a list, something coming up, a way into another part of the app.
    Wish, Soon, Door,
    /// A place in a film: `series` is the film, `resume_ms` the place.
    Scene }
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Shape { #[default] Poster, Wide, Face, Tile, About }
/// `direct`: OK plays right away instead of opening the detail page. `grid`: one line of a larger grid.
#[derive(Clone, Default)]
pub struct Row { pub title: String, pub items: Vec<Item>, pub shape: Shape, pub direct: bool, pub grid: bool }
/// What a page shows.
#[derive(Clone, Default, Debug, PartialEq)]
pub enum View { #[default] Home, Movies, Series, Genres, Collections, Favorites, Detail(String), Genre(String), Collection(String), Person(String),
    /// Pictures online databases offer for a title: its id and the kind of picture.
    Pictures(String, &'static str),
    /// The children's start page.
    Kids, Discover, Calendar,
    /// What is over by a time of day (minutes since 1970); film series with missing parts.
    Until(i64), Gaps }
/// Skippable parts of a file in ms.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Parts { pub cuts: Vec<(K, i64, i64)>, pub outro: Option<i64>, pub chapters: Vec<(i64, String)> }

/// One offered picture: `id` is its address, `other` a small version to look at.
fn online(v: &Value) -> Option<Item> {
    let url = v["Url"].as_str()?;
    let small = if url.contains("image.tmdb.org") { url.replace("/original/", if v["Type"] == "Backdrop" { "/w780/" } else { "/w342/" }) } else { v["ThumbnailUrl"].as_str().filter(|t| !t.is_empty()).unwrap_or(url).to_string() };
    let lang = match v["Language"].as_str().unwrap_or("") { "" | "xx" => tr("Ohne Text").to_string(), "de" => tr("Deutsch").into(), "en" => tr("Englisch").into(), "fr" => tr("Französisch").into(), "es" => tr("Spanisch").into(), "it" => tr("Italienisch").into(), "nl" => tr("Niederländisch").into(), l => l.to_uppercase() };
    let size = v["Width"].as_i64().filter(|w| *w > 0).map(|w| format!("  ·  {w}×{}", v["Height"].as_i64().unwrap_or(0))).unwrap_or_default();
    Some(Item { id: url.into(), title: format!("{lang}{size}"), sub: s(v, "ProviderName"), badges: s(v, "Type"), other: small.replacen("https://", "http://", 1), still: true, kind: Kind::Picture, ..Item::default() })
}
/// An MP4 that keeps Dolby Vision in a second picture track. The TV loads those forever, the first track alone is fine.
fn doubled(src: &Value) -> bool {
    s(src, "Container").split(',').any(|c| c == "mp4" || c == "mov") && src["MediaStreams"].as_array().is_some_and(|l| l.iter().filter(|x| x["Type"] == "Video" && !matches!(x["Codec"].as_str(), Some("mjpeg" | "png" | "bmp" | "gif"))).count() > 1)
}
/// Short name of a sound track's format, without the long title discs carry.
pub fn sound(x: &Value) -> Option<String> {
    let all = format!("{} {} {}", s(x, "Profile"), s(x, "DisplayTitle"), s(x, "Title")).to_lowercase();
    if all.contains("atmos") { return Some("Dolby Atmos".into()); }
    if all.contains("dts:x") || all.contains("dts-x") { return Some("DTS:X".into()); }
    let c = s(x, "Codec").to_lowercase();
    let name = match c.as_str() { "" => return None, "truehd" => "Dolby TrueHD".to_string(), "eac3" => "Dolby Digital+".into(), "ac3" => "Dolby Digital".into(), "dts" if all.contains("dts-hd") => "DTS-HD".into(), c if c.starts_with("pcm") => "PCM".into(), c => c.to_uppercase() };
    Some(match x["Channels"].as_i64().unwrap_or(0) { 8 => name + " 7.1", 6 => name + " 5.1", 2 => name + " Stereo", 1 => name + " Mono", _ => name })
}
/// Section of an A-Z list: '#' for anything that does not start with a letter.
fn letter(t: &str) -> char { crate::find::fold(t).chars().next().filter(|c| c.is_ascii_lowercase()).map_or('#', |c| c.to_ascii_uppercase()) }
/// Breaks a long list into the lines of a grid.
pub fn grid(items: Vec<Item>, shape: Shape) -> Vec<Row> {
    let [w, _, gap, _] = crate::page::size(shape);
    items.chunks(((crate::page::WIDE + gap) / (w + gap)) as usize).map(|c| Row { items: c.to_vec(), shape, grid: true, ..Row::default() }).collect()
}
pub fn person(v: &Value) -> Item {
    let role = match v["Type"].as_str() { Some("Director") => tr("Regie").to_string(), Some("Writer") => tr("Drehbuch").into(), Some("Producer") => tr("Produktion").into(), _ => s(v, "Role") };
    Item { id: s(v, "Id"), title: s(v, "Name"), sub: role, still: v["PrimaryImageTag"].is_string(), kind: Kind::Person, ..Item::default() }
}
fn parts(v: &Value) -> Parts {
    let ms = |x: &Value| x.as_i64().map(|t| t / 10_000);
    let all = || v["Items"].as_array().into_iter().flatten().filter_map(|x| Some((x["Type"].as_str()?, ms(&x["StartTicks"])?, ms(&x["EndTicks"]).unwrap_or(0))));
    let kind = |t: &str| Some(match t { "Intro" => K::Intro, "Recap" => K::Recap, "Preview" => K::Preview, "Commercial" => K::Ads, _ => return None });
    Parts { cuts: all().filter_map(|(t, a, b)| Some((kind(t)?, a, b))).filter(|c| c.2 > c.1).collect(), outro: all().find(|x| x.0 == "Outro").map(|x| x.1), chapters: vec![] }
}
/// Chapters with their names; the made-up English ones get German names.
fn chapters(v: &Value) -> Vec<(i64, String)> {
    let l: Vec<_> = v["Chapters"].as_array().into_iter().flatten().enumerate().filter_map(|(n, c)| {
        let name = s(c, "Name"); let name = name.trim();
        let plain = name.is_empty() || name.strip_prefix("Chapter ").is_some_and(|r| r.trim().parse::<u32>().is_ok());
        Some((c["StartPositionTicks"].as_i64()? / 10_000, if plain { tf("Kapitel {}", &[&(n + 1)]) } else { name.to_string() }))
    }).collect();
    if l.len() > 1 { l } else { vec![] }
}

/// Percent-encodes a query value.
/// A picture size and data rate the server can convert to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Level { pub w: i32, pub h: i32, pub mbit: i64 }
const LEVELS: [Level; 5] = [Level { w: 1920, h: 1080, mbit: 20 }, Level { w: 1920, h: 1080, mbit: 10 }, Level { w: 1280, h: 720, mbit: 6 }, Level { w: 1280, h: 720, mbit: 3 }, Level { w: 854, h: 480, mbit: 2 }];
/// The untouched picture in another container, with a sound track every TV plays. Costs the server next to nothing.
pub const REPACK: Level = Level { w: 0, h: 0, mbit: 0 };
impl Level {
    /// The one from the settings; none is the original.
    pub fn usual() -> Option<Level> { (get(K::Quality) as usize).checked_sub(1).map(|n| LEVELS[n]) }
    pub fn name(&self) -> String { format!("{}p  ·  {} Mbit/s", self.h, self.mbit) } }
impl Item {
    /// Levels below the original.
    pub fn levels(&self) -> Vec<Level> {
        LEVELS.into_iter().filter(|l| if self.bitrate > 0 { l.w <= self.width + 80 && l.mbit * 1_000_000 < self.bitrate * 9 / 10 } else { l.w < self.width }).collect()
    }
    /// What to try after the file as it is, or `now`, did not play.
    pub fn rescue(&self, now: Option<Level>) -> Option<Level> {
        if now.is_none() && matches!(self.codec.as_str(), "h264" | "hevc") { return Some(REPACK); }
        if now.is_some_and(|l| l != REPACK) { return None; }
        // Full HD at most: servers without a video chip cannot keep up with 4K.
        Some(self.levels().into_iter().find(|l| l.mbit <= 10).unwrap_or(Level { w: 1920, h: 1080, mbit: 6 }))
    }
    pub fn original(&self) -> String {
        let size = match self.width { 3000.. => "4K", 1800.. => "1080p", 1200.. => "720p", _ => "SD" };
        if self.bitrate > 0 { tf("Original  ·  {}, {} Mbit/s", &[&size, &((self.bitrate + 500_000) / 1_000_000)]) } else { tf("Original  ·  {}", &[&size]) }
    }
    /// What a chosen quality or languages belong to: a whole series, or the film.
    pub fn family(&self) -> &str { if self.series.is_empty() { &self.id } else { &self.series } }
}
pub fn encode(t: &str) -> String { t.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// One row per season, specials last.
pub fn seasons(items: &[Value]) -> Vec<Row> {
    let mut by: std::collections::BTreeMap<i64, Vec<Item>> = Default::default();
    for v in items.iter().filter(|v| v["LocationType"] != "Virtual") {
        let n = v["ParentIndexNumber"].as_i64().unwrap_or(1);
        by.entry(if n <= 0 { i64::MAX } else { n }).or_default().push(parse_item(v));
    }
    by.into_iter().map(|(n, items)| Row { title: if n == i64::MAX { tr("Extras").into() } else { tf("Staffel {}", &[&n]) }, items, shape: Shape::Wide, direct: true, grid: false }).collect()
}
/// "2026-01-31" for a day some days back.
fn days_ago(n: i64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) / 86_400 - n; day(now)
}
pub fn day(days: i64) -> String {
    let z = days + 719_468; let era = z.div_euclid(146_097); let d = z.rem_euclid(146_097);
    let y = (d - d / 1460 + d / 36_524 - d / 146_096) / 365; let n = d - (365 * y + y / 4 - y / 100); let m = (5 * n + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 }; format!("{:04}-{:02}-{:02}", y + era * 400 + (month <= 2) as i64, month, n - (153 * m + 2) / 5 + 1)
}
pub fn s(v: &Value, k: &str) -> String { v[k].as_str().unwrap_or("").to_string() }

pub fn parse_item(v: &Value) -> Item {
    let episode = v["Type"] == "Episode";
    let src = &v["MediaSources"][0];
    let streams = src["MediaStreams"].as_array().cloned().unwrap_or_default();
    let video = streams.iter().find(|x| x["Type"] == "Video").cloned().unwrap_or(Value::Null);
    let audio: Vec<_> = streams.iter().filter(|x| x["Type"] == "Audio" && x["IsExternal"] != true)
        .map(|x| (x["Index"].as_i64().unwrap_or(0), s(x, "DisplayTitle"))).collect();
    // DVD and DVB pictures are left out: Jellyfin cannot hand them over as a file.
    let audio_lang = streams.iter().filter(|x| x["Type"] == "Audio" && x["IsExternal"] != true).map(|x| s(x, "Language")).collect();
    // The largest preview pictures up to 400 pixels.
    let trick = v["Trickplay"][src["Id"].as_str().unwrap_or("")].as_object().and_then(|o| o.values().filter_map(|t| {
        let n = |k: &str| t[k].as_i64().filter(|n| *n > 0);
        Some(Trick { w: n("Width")? as i32, h: n("Height")? as i32, cols: n("TileWidth")?, rows: n("TileHeight")?, count: n("ThumbnailCount")?, every: n("Interval")? })
    }).filter(|t| t.w <= 400).max_by_key(|t| t.w));
    let subs = streams.iter().filter(|x| x["Type"] == "Subtitle").filter_map(|x| {
        let pgs = matches!(s(x, "Codec").to_lowercase().as_str(), "pgssub" | "pgs" | "hdmv_pgs_subtitle");
        (pgs || x["IsTextSubtitleStream"] == true).then(|| Sub { index: x["Index"].as_i64().unwrap_or(0), title: s(x, "DisplayTitle"), pgs, lang: s(x, "Language"), forced: x["IsForced"] == true, external: x["IsExternal"] == true })
    }).collect();
    let wanted = src["DefaultAudioStreamIndex"].as_i64();
    let default_audio = audio.iter().position(|a| Some(a.0) == wanted).unwrap_or(0);
    let mins = v["RunTimeTicks"].as_i64().unwrap_or(0) / 600_000_000;
    let mut badges = vec![];
    if let Some(y) = v["ProductionYear"].as_i64() { badges.push(y.to_string()); }
    if mins > 0 { badges.push(if mins >= 60 { tf("{} Std. {} Min.", &[&(mins / 60), &(mins % 60)]) } else { tf("{} Min.", &[&mins]) }); }
    if video["Width"].as_i64().unwrap_or(0) > 3000 { badges.push("4K".into()); }
    match video["VideoRangeType"].as_str().unwrap_or("") {
        "" | "SDR" | "Unknown" => {}
        r if r.starts_with("DOVI") => badges.push("Dolby Vision".into()),
        r => badges.push(r.to_string()),
    }
    if let Some(r) = v["OfficialRating"].as_str().filter(|r| !r.is_empty()) { badges.push(r.replace("DE-", "FSK ").replace("FSK-", "FSK ")); }
    if let Some(r) = v["CommunityRating"].as_f64() { badges.push(tf("Wertung {}", &[&crate::lang::decimal(&format!("{r:.1}"))])); }
    if let Some(a) = audio.get(default_audio) { badges.push(streams.iter().find(|x| x["Type"] == "Audio" && x["Index"] == a.0).and_then(sound).unwrap_or(a.1.clone())); }
    Item {
        doubled: doubled(src), tag: String::new(), visit: false, set: s(&v["ProviderIds"], "TmdbCollection"), hdr: !matches!(video["VideoRangeType"].as_str().unwrap_or(""), "" | "SDR" | "Unknown"),
        id: s(v, "Id"),
        title: if episode { s(v, "SeriesName") } else { s(v, "Name") },
        sub: if episode { format!("S{} E{} · {}", v["ParentIndexNumber"].as_i64().unwrap_or(0), v["IndexNumber"].as_i64().unwrap_or(0), s(v, "Name")) } else { String::new() },
        overview: s(v, "Overview"),
        poster_of: if episode { s(v, "SeriesId") } else { s(v, "Id") },
        backdrop_of: if v["BackdropImageTags"].as_array().is_some_and(|a| !a.is_empty()) { s(v, "Id") } else { s(v, "ParentBackdropItemId") },
        runtime_ms: v["RunTimeTicks"].as_i64().unwrap_or(0) / 10_000,
        resume_ms: v["UserData"]["PlaybackPositionTicks"].as_i64().unwrap_or(0) / 10_000,
        source: s(src, "Id"), container: s(src, "Container").split(',').next().unwrap_or("").to_string(),
        width: video["Width"].as_i64().unwrap_or(1920) as i32, height: video["Height"].as_i64().unwrap_or(1080) as i32,
        audio, default_audio, subs, badges: badges.join("   ·   "), bitrate: src["Bitrate"].as_i64().unwrap_or(0),
        kind: match v["Type"].as_str() { Some("Episode") => Kind::Episode, Some("Series") => Kind::Series, Some("BoxSet") => Kind::Collection, Some("Genre") => Kind::Genre, Some("Person") => Kind::Person, _ => Kind::Movie },
        series: s(v, "SeriesId"), played: v["UserData"]["Played"] == true, favorite: v["UserData"]["IsFavorite"] == true,
        other: s(v, "OriginalTitle"), letter: letter(v["SortName"].as_str().or(v["Name"].as_str()).unwrap_or("")),
        logo_of: if v["ImageTags"]["Logo"].is_string() { s(v, "Id") } else { s(v, "ParentLogoItemId") }, still: v["ImageTags"]["Primary"].is_string(), audio_lang, trick,
        age: crate::kids::age(v["OfficialRating"].as_str().unwrap_or("")), codec: s(&video, "Codec").to_lowercase(), tech: crate::about::brief(v),
        imdb: s(&v["ProviderIds"], "Imdb"), tmdb: v["ProviderIds"]["Tmdb"].is_string(), tmdb_id: s(&v["ProviderIds"], "Tmdb"), mine: v["UserData"]["Rating"].as_f64(), asked: 0, clip: v["Type"] == "Trailer", clips: v["LocalTrailerCount"].as_i64().unwrap_or(0), tube: v["RemoteTrailers"].as_array().into_iter().flatten().filter_map(|t| crate::trailer::number(t["Url"].as_str()?)).collect(), crowd: v["CommunityRating"].as_f64(), critics: v["CriticRating"].as_f64(),
        genres: v["Genres"].as_array().into_iter().flatten().take(3).filter_map(|g| g.as_str()).collect::<Vec<_>>().join(", "),
        people: v["People"].as_array().into_iter().flatten().take(24).map(person).collect(),
    }
}

impl Client {
    pub fn new(server: &str, device: &str) -> Self {
        let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(6)).timeout(Duration::from_secs(30)).build();
        Client { readonly: false, server: server.trim_end_matches('/').into(), device: device.into(), token: String::new(), user: String::new(), agent }
    }
    pub fn auth(&self) -> String {
        let t = if self.token.is_empty() { String::new() } else { format!(", Token=\"{}\"", self.token) };
        format!("MediaBrowser Client=\"Cherryfin Native\", Device=\"LG TV\", DeviceId=\"{}\", Version=\"{}\"{t}", self.device, env!("CARGO_PKG_VERSION"))
    }
    fn send(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
        let r = self.agent.request(method, &format!("{}{path}", self.server)).set("Authorization", &self.auth()).set("Accept", "application/json");
        let r = match body { Some(b) => r.set("Content-Type", "application/json").send_string(&b.to_string()), None => r.call() };
        match r {
            Ok(r) => { let mut t = String::new(); r.into_reader().take(96 << 20).read_to_string(&mut t).map_err(|e| e.to_string())?; Ok(serde_json::from_str(&t).unwrap_or(Value::Null)) }
            Err(ureq::Error::Status(c, _)) => Err(format!("HTTP {c}")),
            Err(e) => { log!("http: {e}"); Err("Server nicht erreichbar".into()) }
        }
    }
    pub fn get(&self, path: &str) -> Result<Value, String> { self.send("GET", path, None) }
    pub fn post(&self, path: &str, b: &Value) -> Result<Value, String> { self.send("POST", path, Some(b)) }

    /// Fails unless Jellyfin answers here.
    pub fn server_name(&self) -> Result<String, String> {
        let v = self.get("/System/Info/Public")?;
        v["ServerName"].as_str().map(String::from).ok_or("Dort antwortet kein Jellyfin".into())
    }
    /// Profiles the server shows on its sign-in page, and whether each needs a password.
    pub fn profiles(&self) -> Result<Vec<(Item, bool)>, String> {
        Ok(self.get("/Users/Public")?.as_array().into_iter().flatten().map(|u| (Item { id: s(u, "Id"), title: s(u, "Name"), still: u["PrimaryImageTag"].is_string(), kind: Kind::Person, ..Item::default() }, u["HasPassword"] != false)).collect())
    }
    pub fn password_login(&self, name: &str, password: &str) -> Result<(String, String), String> {
        let v = self.post("/Users/AuthenticateByName", &json!({ "Username": name, "Pw": password })).map_err(|e| match e.as_str() { "HTTP 401" | "HTTP 400" | "HTTP 403" => "Name oder Passwort stimmt nicht".to_string(), _ => e })?;
        let (t, u) = (s(&v, "AccessToken"), s(&v["User"], "Id"));
        if t.is_empty() || u.is_empty() { return Err("Der Server hat die Anmeldung nicht bestätigt".into()); }
        Ok((t, u))
    }
    pub fn quick_start(&self) -> Result<(String, String), String> {
        let v = self.send("POST", "/QuickConnect/Initiate", None)?;
        Ok((s(&v, "Code"), s(&v, "Secret")))
    }
    /// `Ok(None)` while the code is still waiting for approval.
    pub fn quick_finish(&self, secret: &str) -> Result<Option<(String, String)>, String> {
        if self.get(&format!("/QuickConnect/Connect?secret={secret}"))?["Authenticated"] != true { return Ok(None); }
        let v = self.post("/Users/AuthenticateWithQuickConnect", &json!({ "Secret": secret }))?;
        Ok(Some((s(&v, "AccessToken"), s(&v["User"], "Id"))))
    }

    pub fn items(&self, path: &str) -> Result<Vec<Item>, String> {
        Ok(self.get(path)?["Items"].as_array().map(|a| a.iter().map(parse_item).collect()).unwrap_or_default())
    }
    /// Loads several lists at once.
    fn together(&self, list: Vec<(&str, Shape, bool, String)>) -> Result<Vec<Row>, String> {
        let got: Vec<_> = std::thread::scope(|t| list.iter().map(|l| t.spawn(|| self.items(&l.3))).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap_or(Err("Fehler".into()))).collect());
        let mut rows = vec![];
        for ((title, shape, direct, _), items) in list.iter().zip(got) { let items = items?; if !items.is_empty() { rows.push(Row { title: title.to_string(), items, shape: *shape, direct: *direct, grid: false }); } }
        Ok(rows)
    }
    /// Everything one page needs: the title it is about (detail pages) and its rows.
    pub fn view(&self, v: &View) -> Result<(Option<Item>, Vec<Row>), String> {
        let u = &self.user;
        let full = "fields=Overview,Genres,MediaSources,MediaStreams,Trickplay&enableImageTypes=Primary,Backdrop,Logo";
        let f = "fields=Overview,Genres,SortName,OriginalTitle&enableTotalRecordCount=false&enableImageTypes=Primary,Backdrop,Logo";
        let all = |types: &str, more: &str| format!("/Items?userId={u}&recursive=true&includeItemTypes={types}&{more}&{f}");
        use Shape::*;
        // Complete lists come without stream details; those follow when a title is opened.
        Ok(match v {
            View::Home => {
                let (n, hide, seen) = (get(K::Count), if on(K::HideSeen) { "&isPlayed=false" } else { "" }, "sortOrder=Descending");
                let (cards, direct) = (if get(K::Shape) == 1 { Wide } else { Poster }, on(K::Direct));
                let since = match get(K::NextDays) { 0 => String::new(), d => format!("&nextUpDateCutoff={}", days_ago(d as i64)) };
                let list = crate::settings::rows().into_iter().map(|k| { let t = crate::settings::title(k); match k {
                    K::RowResume => (t, Wide, direct, format!("/UserItems/Resume?userId={u}&limit={n}&mediaTypes=Video&{full}")),
                    K::RowNext => (t, Wide, direct, format!("/Shows/NextUp?userId={u}&limit={n}&enableResumable=false{since}&{full}")),
                    K::RowMovies => (t, cards, false, all("Movie", &format!("sortBy=DateCreated&{seen}&limit={n}{hide}"))),
                    K::RowSeries => (t, cards, false, all("Series", &format!("sortBy=DateCreated&{seen}&limit={n}{hide}"))),
                    K::RowPicks => (t, cards, false, all("Movie", &format!("sortBy=Random&limit={n}&isPlayed=false"))),
                    K::RowEpisodes => (t, Wide, direct, all("Episode", &format!("sortBy=DateCreated&{seen}&limit={n}&isMissing=false{hide}"))),
                    K::RowFavorites => (t, cards, false, all("Movie,Series", &format!("isFavorite=true&sortBy=SortName&limit={n}"))),
                    K::RowTop => (t, cards, false, all("Movie,Series", &format!("sortBy=CommunityRating&{seen}&limit={n}"))),
                    K::RowFresh => (t, cards, false, all("Movie,Series", &format!("sortBy=PremiereDate&{seen}&limit={n}"))),
                    K::RowAgain => (t, cards, false, all("Movie", &format!("isPlayed=true&sortBy=DatePlayed&{seen}&limit={n}"))),
                    K::RowCollections => (t, cards, false, all("BoxSet", &format!("sortBy=SortName&limit={n}"))),
                    _ => (t, Tile, false, format!("/Genres?userId={u}&recursive=true&includeItemTypes=Movie,Series&sortBy=SortName&limit={n}")),
                } }).collect();
                let mut rows = self.together(list)?;
                for i in rows.iter_mut().filter(|r| r.shape == Tile).flat_map(|r| &mut r.items) { i.kind = Kind::Genre; }
                // One row: started titles first, then the next episodes of other series.
                let at = |rows: &[Row], k: K| rows.iter().position(|r| r.title == crate::settings::title(k));
                if on(K::Merge) { if let (Some(a), Some(b)) = (at(&rows, K::RowResume), at(&rows, K::RowNext)) {
                    let more = rows[b].items.clone(); let first = &mut rows[a].items;
                    for i in more { if !first.iter().any(|x| !x.series.is_empty() && x.series == i.series) { first.push(i); } }
                    rows.remove(b);
                } }
                (None, rows)
            }
            View::Kids => std::thread::scope(|t| {
                let more = [format!("/UserItems/Resume?userId={u}&limit=40&mediaTypes=Video&{full}"), format!("/Shows/NextUp?userId={u}&limit=40&enableResumable=false&{full}")].map(|p| t.spawn(move || self.items(&p).unwrap_or_default()));
                let all = self.items(&all("Movie,Series", "sortBy=SortName"))?;
                Ok::<_, String>((None, crate::kids::rows(all, more.into_iter().flat_map(|m| m.join().unwrap_or_default()).collect())))
            })?,
            // Put together from other sources.
            View::Discover | View::Calendar | View::Until(_) | View::Gaps => (None, vec![]),
            View::Movies => (None, grid(self.items(&all(if on(K::Group) { "Movie,BoxSet" } else { "Movie" }, &sorting(K::SortMovies)))?, Poster)),
            View::Series => (None, grid(self.items(&all("Series", &sorting(K::SortSeries)))?, Poster)),
            View::Collections => (None, grid(self.items(&all("BoxSet", "sortBy=SortName"))?, Poster)),
            View::Genres => {
                let mut l = self.items(&format!("/Genres?userId={u}&recursive=true&includeItemTypes=Movie,Series&sortBy=SortName"))?;
                for i in &mut l { i.kind = Kind::Genre; }
                (None, grid(l, Tile))
            }
            View::Favorites => (None, self.together(vec![
                (tr("Filme"), Poster, false, all("Movie", "isFavorite=true&sortBy=SortName")), (tr("Serien"), Poster, false, all("Series", "isFavorite=true&sortBy=SortName")),
                (tr("Folgen"), Wide, true, all("Episode", "isFavorite=true&sortBy=SeriesSortName")), (tr("Sammlungen"), Poster, false, all("BoxSet", "isFavorite=true&sortBy=SortName")),
            ])?),
            View::Genre(id) => (None, grid(self.items(&all("Movie,Series", &format!("genreIds={id}&sortBy=SortName")))?, Poster)),
            View::Person(id) => (None, grid(self.items(&all("Movie,Series", &format!("personIds={id}&sortBy=ProductionYear&sortOrder=Descending")))?, Poster)),
            View::Collection(id) => (None, grid(self.items(&format!("/Items?userId={u}&parentId={id}&sortBy=ProductionYear,SortName&{f}"))?, Poster)),
            View::Pictures(id, kind) => {
                let v = self.get(&format!("/Items/{id}/RemoteImages?type={kind}&limit=80&includeAllLanguages=true"))?;
                (None, grid(v["Images"].as_array().into_iter().flatten().filter_map(online).collect(), if *kind == "Primary" { Poster } else { Wide }))
            }
            View::Detail(id) => {
                let (head, like, seasons) = std::thread::scope(|t| {
                    let like = t.spawn(|| self.items(&format!("/Items/{id}/Similar?userId={u}&limit=16&{f}")).unwrap_or_default());
                    // Answers with an error for anything but a series.
                    let seasons = t.spawn(|| self.series(id).unwrap_or_default());
                    (self.get(&format!("/Items/{id}?userId={u}")), like.join().unwrap_or_default(), seasons.join().unwrap_or_default())
                });
                let raw = head?; let head = parse_item(&raw); let mut file = raw.clone();
                let mut rows = if head.kind == Kind::Series { seasons } else { vec![] };
                // The episode the play button starts needs its tracks for the choices below it.
                if let Some((r, c)) = crate::page::continue_at(&rows) { if let Ok(v) = self.get(&format!("/Items/{}?userId={u}", rows[r].items[c].id)) { rows[r].items[c] = parse_item(&v); file = v; } }
                let mut people = head.people.clone();
                if !people.is_empty() { people.insert(0, Item { id: "map".into(), title: tr("Filmkarte").into(), sub: tr("Wer spielt wo mit?").into(), kind: Kind::Door, ..Item::default() }); }
                for (title, items, shape) in [(tr("Besetzung und Crew"), people, Face), (tr("Ähnliche Titel"), like, Poster)] { if !items.is_empty() { rows.push(Row { title: title.into(), items, shape, direct: false, grid: false }); } }
                let count = head.kind == Kind::Series; let of = |r: &&Row| r.shape == Shape::Wide;
                let count = if count { (rows.iter().filter(of).filter(|r| r.title != tr("Extras")).count(), rows.iter().filter(of).map(|r| r.items.len()).sum()) } else { (0, 0) };
                rows.push(Row { title: tr("Über").into(), items: crate::about::cards(&raw, &file, count), shape: Shape::About, direct: false, grid: false });
                (Some(head), rows)
            }
        })
    }
    pub fn series(&self, id: &str) -> Result<Vec<Row>, String> {
        let v = self.get(&format!("/Shows/{id}/Episodes?userId={}&fields=Overview&isMissing=false", self.user))?;
        Ok(seasons(v["Items"].as_array().map_or(&[], |a| a)))
    }
    fn flag(&self, what: &str, id: &str, on: bool) -> Result<(), String> {
        if self.readonly { return Err("Testmodus: nichts geändert".into()); } self.send(if on { "POST" } else { "DELETE" }, &format!("/{what}/{id}?userId={}", self.user), None).map(|_| ()) }
    pub fn set_played(&self, id: &str, on: bool) -> Result<(), String> { self.flag("UserPlayedItems", id, on) }
    pub fn set_favorite(&self, id: &str, on: bool) -> Result<(), String> { self.flag("UserFavoriteItems", id, on) }
    /// Rates a title for this account, or takes the rating back.
    pub fn rate(&self, id: &str, to: Option<f64>) -> Result<(), String> {
        if self.readonly { return Err("Testmodus: nichts geändert".into()); }
        match to { Some(v) => self.post(&format!("/UserItems/{id}/UserData?userId={}", self.user), &json!({ "Rating": v })), None => self.send("DELETE", &format!("/UserItems/{id}/Rating?userId={}", self.user), None) }.map(|_| ())
    }
    pub fn details(&self, id: &str) -> Result<Item, String> { Ok(parse_item(&self.get(&format!("/Items/{id}?userId={}", self.user))?)) }
    /// The episode after this one, and where intro and credits lie if the server knows.
    pub fn around(&self, i: &Item) -> (Option<Item>, Parts) {
        let mut p = self.get(&format!("/MediaSegments/{}?includeSegmentTypes=Intro&includeSegmentTypes=Outro&includeSegmentTypes=Recap&includeSegmentTypes=Preview&includeSegmentTypes=Commercial", i.id)).map(|v| parts(&v)).unwrap_or_default();
        p.chapters = self.get(&format!("/Items/{}?userId={}", i.id, self.user)).map(|v| chapters(&v)).unwrap_or_default();
        if i.kind != Kind::Episode { return (None, p); }
        let next = self.items(&format!("/Shows/{}/Episodes?userId={}&startItemId={}&limit=2&isMissing=false&fields=Overview,MediaSources,MediaStreams,Trickplay", i.series, self.user, i.id));
        let next = next.ok().and_then(|l| l.into_iter().skip_while(|x| x.id != i.id).nth(1)).filter(|n| !n.source.is_empty());
        (next, p)
    }
    /// Every title that can be found without asking the server again.
    pub fn index(&self) -> Result<Vec<Item>, String> { self.items(&format!("/Items?userId={}&recursive=true&includeItemTypes=Movie,Series,BoxSet&sortBy=SortName&enableTotalRecordCount=false&fields=Overview,Genres,OriginalTitle,ProviderIds&enableImageTypes=Primary,Backdrop,Logo", self.user)) }
    /// What the index cannot know: people and episodes.
    pub fn search(&self, text: &str) -> Result<Vec<Item>, String> {
        let t = encode(text.trim());
        let (people, more) = std::thread::scope(|x| {
            let people = x.spawn(|| self.items(&format!("/Persons?userId={}&searchTerm={t}&limit=10&enableImageTypes=Primary", self.user)).unwrap_or_default());
            let more = self.items(&format!("/Items?userId={}&recursive=true&includeItemTypes=Movie,Series,Episode&searchTerm={t}&limit=60&fields=Overview,Genres", self.user));
            (people.join().unwrap_or_default(), more)
        });
        let mut l = more?;
        for mut p in people { p.kind = Kind::Person; l.push(p); }
        l.sort_by_key(|i| match i.kind { Kind::Episode => 2, Kind::Person => 1, _ => 0 });
        Ok(l)
    }

    /// Whether this account may change the library.
    /// Whether the account may change the library, and its name.
    pub fn me(&self) -> (bool, String, bool) { self.get("/Users/Me").map_or((false, String::new(), false), |v| (v["Policy"]["IsAdministrator"] == true, s(&v, "Name"), v["PrimaryImageTag"].is_string())) }
    /// Lets the server fetch and keep a picture for a title.
    pub fn use_picture(&self, id: &str, kind: &str, url: &str) -> Result<(), String> {
        if self.readonly { return Err("Testmodus: nichts geändert".into()); }
        self.send("POST", &format!("/Items/{id}/RemoteImages/Download?type={kind}&imageUrl={}", encode(url)), None).map(|_| ()).map_err(|e| if e == "HTTP 403" { "Dafür fehlen dir die Rechte auf dem Server".into() } else { e })
    }
    pub fn image(&self, path: &str) -> Result<Vec<u8>, String> {
        if path.starts_with("https://") { return crate::web::call(path, None, None, 15); }
        // Pictures from elsewhere are fetched without our sign-in.
        let r = if path.starts_with("http://") { self.agent.get(path) } else { self.agent.get(&format!("{}{path}", self.server)).set("Authorization", &self.auth()) };
        let r = r.call().map_err(|e| e.to_string())?;
        let mut b = vec![];
        r.into_reader().take(12 << 20).read_to_end(&mut b).map_err(|e| e.to_string())?;
        Ok(b)
    }
    /// Reads parts of the original file.
    fn file(&self, i: &Item) -> Box<crate::mkv::Read> {
        let (url, auth) = (format!("{}/Videos/{}/stream.mkv?static=true&mediaSourceId={}", self.server, i.id, i.source), self.auth());
        let agent = self.agent.clone();
        Box::new(move |at, len| {
            let r = agent.get(&url).set("Authorization", &auth).set("Range", &format!("bytes={at}-{}", at + len as u64 - 1)).call().map_err(|e| match e { ureq::Error::Status(c, _) => format!("HTTP {c}"), _ => "Server nicht erreichbar".to_string() })?;
            if r.status() != 206 { return Err("Server liefert keine Teilstücke".into()); }
            let mut b = Vec::with_capacity(len); r.into_reader().take(len as u64).read_to_end(&mut b).map_err(|e| e.to_string())?; Ok(b)
        })
    }
    fn from_file(&self, i: &Item, sub: &Sub) -> Result<crate::subs::Subs, String> {
        let read = self.file(i);
        let t = std::sync::Arc::new(crate::mkv::Track::open(&*read, sub.index as usize)?);
        let worker = t.clone(); std::thread::spawn(move || worker.serve(read));
        Ok(crate::subs::Subs::Live(t))
    }
    /// All lines of a text track with their times. `wait` is called between requests and says when to give up.
    /// Only small files are left to the server, it would read the others from end to end.
    pub fn lines(&self, i: &Item, sub: &Sub, wait: &(dyn Fn() -> bool + Sync)) -> Result<Vec<(i64, String)>, String> {
        if !sub.external && (i.container == "mkv" || i.container == "matroska") {
            let read = self.file(i);
            match crate::mkv::Track::open(&*read, sub.index as usize) { Ok(t) => return t.lines(&*read, wait), Err(e) if e.starts_with("HTTP") || e.starts_with("Server") => return Err(e), Err(_) => {} }
        }
        if !sub.external && i.bitrate / 8 * (i.runtime_ms / 1000) > 6 << 30 { return Err("zu groß".into()); }
        let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(6)).timeout_read(Duration::from_secs(600)).build();
        let r = agent.get(&format!("{}/Videos/{}/{}/Subtitles/{}/0/Stream.js", self.server, i.id, i.source, sub.index)).set("Authorization", &self.auth()).call().map_err(|e| match e { ureq::Error::Status(404 | 500, _) => "kein Text".to_string(), ureq::Error::Status(c, _) => format!("HTTP {c}"), _ => "Server nicht erreichbar".into() })?;
        let mut b = vec![]; r.into_reader().take(20 << 20).read_to_end(&mut b).map_err(|e| e.to_string())?;
        let v: Value = serde_json::from_slice(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b)).map_err(|_| "kein Text".to_string())?;
        Ok(crate::subs::parse_text(&v)?.into_iter().map(|l| (l.from, l.text.join(" "))).collect())
    }
    /// Wakes the disk the file lies on, and reads what the player will ask for first: its head and where it goes on.
    pub fn touch(&self, i: &Item) {
        let read = self.file(i); let _ = read(0, 512 << 10);
        let at = i.bitrate / 8 * (i.resume_ms / 1000); if at > 8 << 20 { let _ = read(at as u64 - (4 << 20), 12 << 20); }
    }
    /// Loads a subtitle track. The first request for a film can take minutes: the server reads the whole file once.
    pub fn subtitles(&self, i: &Item, sub: &Sub) -> Result<crate::subs::Subs, String> {
        use crate::subs::*;
        if !sub.external && (i.container == "mkv" || i.container == "matroska") { match self.from_file(i, sub) { Ok(s) => return Ok(s), Err(e) => log!("mkv: {e}; asking the server instead") } }
        let base = format!("{}/Videos/{}/{}/Subtitles/{}/0/Stream", self.server, i.id, i.source, sub.index);
        let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(6)).timeout_read(Duration::from_secs(1800)).build();
        let r = agent.get(&format!("{base}.{}", if sub.pgs { "pgssub" } else { "js" })).set("Authorization", &self.auth()).call().map_err(|e| match e {
            ureq::Error::Status(c, _) => format!("HTTP {c}"), e => { log!("subtitles: {e}"); "Server nicht erreichbar".into() } })?;
        let mut b = vec![];
        r.into_reader().take(150 << 20).read_to_end(&mut b).map_err(|e| e.to_string())?;
        log!("subtitles: {} bytes", b.len());
        if sub.pgs { let p = Pgs::parse(b)?; log!("subtitles: {} display sets", p.len()); return Ok(Subs::Pgs(p)); }
        let v: Value = serde_json::from_slice(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b)).map_err(|e| e.to_string())?;
        Ok(Subs::Text(parse_text(&v)?))
    }
    /// Subtitles the server's own sources offer for a title: id and name, best fit first.
    pub fn offered_subs(&self, id: &str, lang: &str) -> Result<Vec<(String, String)>, String> {
        let v = self.get(&format!("/Items/{id}/RemoteSearch/Subtitles/{lang}")).map_err(|e| if e == "HTTP 403" { "Dafür fehlen dir die Rechte auf dem Server".into() } else { e })?;
        Ok(offered(&v))
    }
    /// Lets the server fetch one and waits until it belongs to the title.
    pub fn take_sub(&self, i: &Item, sub: &str) -> Result<Item, String> {
        if self.readonly { return Err("Testmodus: nichts geändert".into()); }
        self.send("POST", &format!("/Items/{}/RemoteSearch/Subtitles/{}", i.id, encode(sub)), None).map_err(|e| match e.as_str() { "HTTP 403" => "Dafür fehlen dir die Rechte auf dem Server".to_string(), "HTTP 429" | "HTTP 500" => "Die Quelle gibt den Untertitel gerade nicht her".into(), _ => e })?;
        for _ in 0..12 {
            std::thread::sleep(Duration::from_millis(1200));
            let n = self.details(&i.id)?; if n.subs.iter().any(|a| !i.subs.iter().any(|b| b.index == a.index && b.title == a.title)) { return Ok(n); }
        }
        Err("Geladen, aber der Server zeigt den Untertitel noch nicht".into())
    }
    /// Converted by the server, as HLS. LG's player takes MP4 segments; with MPEG-TS ones it never gets going.
    pub fn converted_url(&self, i: &Item, l: Level, audio: usize, session: &str) -> String {
        // Copied, the picture keeps its size and all of its data rate.
        let picture = if l == REPACK { "&videoCodec=h264,hevc&allowVideoStreamCopy=true&videoBitrate=400000000".to_string() } else { format!("&videoCodec=h264&h264-profile=high&h264-level=42&allowVideoStreamCopy=false&videoBitrate={}&maxWidth={}&maxHeight={}", l.mbit * 1_000_000, l.w, l.h) };
        let track = i.audio.get(audio).map(|a| format!("&audioStreamIndex={}", a.0)).unwrap_or_default();
        format!("{}/Videos/{}/master.m3u8?mediaSourceId={}&deviceId={}&playSessionId={session}{picture}&audioCodec=ac3,eac3,aac&audioBitrate=640000&transcodingMaxAudioChannels=6{track}&segmentContainer=mp4&minSegments=1&ApiKey={}",
            self.server, i.id, i.source, self.device, self.token)
    }
    pub fn stop_converting(&self, session: &str) { if let Err(e) = self.send("DELETE", &format!("/Videos/ActiveEncodings?deviceId={}&playSessionId={session}", self.device), None) { log!("conversion not stopped: {e}"); } }
    /// The untouched file. LG's player cannot send headers, so the token has to be in the URL.
    pub fn stream_url(&self, i: &Item) -> String {
        format!("{}/Videos/{}/stream{}?static=true&mediaSourceId={}&deviceId={}&ApiKey={}", self.server, i.id,
            if i.container.is_empty() { String::new() } else { format!(".{}", i.container) }, i.source, self.device, self.token)
    }
}

/// Names of offered subtitles: exact fits first, then the most loaded.
fn offered(v: &Value) -> Vec<(String, String)> {
    let mut l: Vec<_> = v.as_array().into_iter().flatten().filter(|x| x["Id"].is_string()).map(|x| {
        let fits = x["IsHashMatch"] == true; let n = x["DownloadCount"].as_i64().unwrap_or(0);
        let mut t = String::new();
        if fits { t += tr("Passt genau  ·  "); }
        if x["Forced"] == true { t += tr("Erzwungen  ·  "); }
        if x["AiTranslated"] == true || x["MachineTranslated"] == true { t += tr("Maschinell übersetzt  ·  "); }
        t += s(x, "Name").trim(); (fits, n, s(x, "Id"), t)
    }).collect();
    l.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1))); l.into_iter().take(40).map(|x| (x.2, x.3)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn when_a_file_does_not_play() {
        let i = |codec: &str, width, bitrate| Item { codec: codec.into(), width, bitrate, ..Item::default() };
        let film = i("hevc", 3840, 71_000_000);
        assert_eq!((film.rescue(None), film.rescue(Some(REPACK)).map(|l| (l.h, l.mbit)), film.rescue(Some(LEVELS[1]))), (Some(REPACK), Some((1080, 10)), None));
        assert_eq!((i("vc1", 1920, 30_000_000).rescue(None).map(|l| l.mbit), i("mpeg4", 640, 900_000).rescue(None).map(|l| l.mbit)), (Some(10), Some(6)));
        let c = Client::new("http://x", "d"); let u = c.converted_url(&film, REPACK, 0, "p"); assert!(u.contains("allowVideoStreamCopy=true") && !u.contains("maxWidth"));
    }
    #[test] fn chapters_and_offers() {
        let v = json!({"Chapters":[{"StartPositionTicks":0,"Name":"Chapter 1"},{"StartPositionTicks":600000000,"Name":"Der Anfang"},{"StartPositionTicks":1200000000,"Name":""}]});
        assert_eq!(chapters(&v), [(0, "Kapitel 1".to_string()), (60_000, "Der Anfang".into()), (120_000, "Kapitel 3".into())]); assert!(chapters(&json!({"Chapters":[{"StartPositionTicks":0}]})).is_empty());
        let l = offered(&json!([{"Id":"a","Name":"A","DownloadCount":5},{"Id":"b","Name":"B","DownloadCount":90},{"Id":"c","Name":"C","IsHashMatch":true}]));
        assert_eq!(l.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["c", "b", "a"]); assert_eq!(l[0].1, "Passt genau  ·  C");
    }
    #[test] fn reads_a_movie() {
        let i = parse_item(&json!({"Id":"a","Type":"Movie","Name":"Film","ProductionYear":2024,"RunTimeTicks":72000000000i64,"BackdropImageTags":["x"],
            "UserData":{"PlaybackPositionTicks":600000000},
            "MediaSources":[{"Id":"m","Container":"mkv","DefaultAudioStreamIndex":2,"MediaStreams":[
              {"Type":"Video","Index":0,"Width":3840,"Height":1600,"VideoRangeType":"DOVIWithHDR10"},
              {"Type":"Audio","Index":1,"DisplayTitle":"Englisch"},{"Type":"Audio","Index":2,"DisplayTitle":"Deutsch"},
              {"Type":"Subtitle","Index":3,"Codec":"PGSSUB","DisplayTitle":"D"},{"Type":"Subtitle","Index":4,"Codec":"subrip","IsTextSubtitleStream":true},{"Type":"Subtitle","Index":5,"Codec":"DVDSUB"}]}]}));
        assert_eq!(i.subs.iter().map(|s| (s.index, s.pgs)).collect::<Vec<_>>(), [(3, true), (4, false)]);
        assert_eq!((i.runtime_ms, i.resume_ms, i.default_audio, i.height), (7_200_000, 60_000, 1, 1600));
        assert_eq!((i.audio_lang.len(), i.trick), (2, None));
        assert_eq!(i.badges, "2024   ·   2 Std. 0 Min.   ·   4K   ·   Dolby Vision   ·   Deutsch");
    }
    #[test] fn qualities() {
        let i = |width, bitrate| Item { width, bitrate, ..Item::default() };
        let n = |i: Item| i.levels().iter().map(|l| l.mbit).collect::<Vec<_>>();
        assert_eq!((n(i(3840, 71_000_000)), n(i(1920, 8_000_000)), n(i(720, 1_500_000)), n(i(1920, 0))), (vec![20, 10, 6, 3, 2], vec![6, 3, 2], vec![], vec![6, 3, 2]));
        assert_eq!((i(3840, 71_370_136).original(), i(1920, 0).original()), ("Original  ·  4K, 71 Mbit/s".into(), "Original  ·  1080p".into()));
    }
    #[test] fn sound_names() {
        for (c, p, t, n, want) in [("eac3", "Dolby Digital Plus + Dolby Atmos", "", 6, "Dolby Atmos"), ("dts", "DTS-HD MA + DTS:X", "", 8, "DTS:X"), ("dts", "DTS-HD MA", "Deutsch DTS-HD (Blu-ray)", 6, "DTS-HD 5.1"), ("ac3", "", "", 2, "Dolby Digital Stereo")] {
            assert_eq!(sound(&json!({"Codec":c,"Profile":p,"DisplayTitle":t,"Channels":n})).unwrap(), want);
        }
        assert_eq!(sound(&json!({"DisplayTitle":"Deutsch"})), None);
    }
    #[test] fn offered_pictures() {
        let i = online(&json!({"Url":"https://image.tmdb.org/t/p/original/a.jpg","Type":"Primary","Language":"de","Width":2000,"Height":3000,"ProviderName":"TheMovieDb"})).unwrap();
        assert_eq!((i.other.as_str(), i.title.as_str(), i.id.as_str()), ("http://image.tmdb.org/t/p/w342/a.jpg", "Deutsch  ·  2000×3000", "https://image.tmdb.org/t/p/original/a.jpg")); assert!(online(&json!({})).is_none());
    }
    #[test] fn preview_tiles() {
        let i = parse_item(&json!({"Id":"a","Type":"Movie","MediaSources":[{"Id":"m"}],"Trickplay":{"m":{"320":{"Width":320,"Height":180,"TileWidth":10,"TileHeight":10,"ThumbnailCount":250,"Interval":10000}}}}));
        let t = i.trick.unwrap(); let (n, r) = t.tile(1_130_000);
        assert_eq!((n, r.x, r.y), (1, 960, 180)); assert_eq!(t.tile(i64::MAX).0, 2); assert_eq!(t.tile(-5).0, 0);
    }
    #[test] fn dates() { assert_eq!((day(0).as_str(), day(20_814).as_str(), day(19_782).as_str()), ("1970-01-01", "2026-12-27", "2024-02-29")); }
    #[test] fn intro_and_credits() {
        let v = json!({"Items":[{"Type":"Outro","StartTicks":900000000i64,"EndTicks":950000000i64},{"Type":"Intro","StartTicks":10000000,"EndTicks":310000000}]});
        assert_eq!(parts(&v), Parts { cuts: vec![(K::Intro, 1000, 31000)], outro: Some(90000), chapters: vec![] }); assert_eq!(parts(&Value::Null), Parts::default());
        assert_eq!(grid(vec![Item::default(); 15], Shape::Poster).iter().map(|r| r.items.len()).collect::<Vec<_>>(), [7, 7, 1]);
    }
    #[test] fn groups_seasons() {
        let e = |id: &str, s: i64| json!({"Id":id,"Type":"Episode","ParentIndexNumber":s,"SeriesId":"x","UserData":{"Played":true}});
        let mut l = vec![e("s", 0), e("a", 1), e("b", 2), e("c", 1)]; l.push(json!({"Id":"v","LocationType":"Virtual","ParentIndexNumber":3}));
        let r = seasons(&l);
        assert_eq!(r.iter().map(|r| (r.title.as_str(), r.items.len())).collect::<Vec<_>>(), [("Staffel 1", 2), ("Staffel 2", 1), ("Extras", 1)]);
        assert!(r[0].items[0].played && r[0].items[0].kind == Kind::Episode);
        assert_eq!(encode("ä b&c"), "%C3%A4%20b%26c");
    }
    #[test] fn two_pictures() {
        let f = |c: &str, l: &[&str]| doubled(&json!({ "Container": c, "MediaStreams": l.iter().map(|c| json!({ "Type": "Video", "Codec": c })).collect::<Vec<_>>() }));
        assert!(f("mov,mp4,m4a", &["hevc", "hevc"]) && f("mp4", &["hevc", "hevc"]) && !f("mp4", &["hevc", "mjpeg"]) && !f("mkv", &["hevc", "hevc"]) && !doubled(&json!({})));
    }
    #[test] fn reads_an_episode_without_sources() {
        let i = parse_item(&json!({"Id":"e","Type":"Episode","Name":"Pilot","SeriesName":"Serie","SeriesId":"s","ParentIndexNumber":1,"IndexNumber":2,"ParentBackdropItemId":"s"}));
        assert_eq!((i.title.as_str(), i.sub.as_str(), i.poster_of.as_str(), i.backdrop_of.as_str()), ("Serie", "S1 E2 · Pilot", "s", "s"));
        assert!(i.audio.is_empty());
    }
}
