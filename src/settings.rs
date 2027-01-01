//! Every setting of the app: name, choices and default in one table, the values readable from anywhere.
use crate::{dl::Color, lang::{self, tr}};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

pub struct Def { pub key: &'static str, pub title: &'static str, pub hint: &'static str, pub start: i32, pub options: &'static [(i32, &'static str)] }
macro_rules! settings {
    ($($k:ident $title:literal $hint:literal $start:literal $opts:expr;)*) => {
        #[derive(Clone, Copy, PartialEq, Debug)] pub enum K { $($k),* }
        pub const DEFS: &[Def] = &[$(Def { key: stringify!($k), title: $title, hint: $hint, start: $start, options: $opts }),*];
        pub const KEYS: &[K] = &[$(K::$k),*];
    };
}
type O = &'static [(i32, &'static str)];
const ONOFF: O = &[(1, "An"), (0, "Aus")];
const PLACE: O = &[(0, "Aus"), (1, "Platz 1"), (2, "Platz 2"), (3, "Platz 3"), (4, "Platz 4"), (5, "Platz 5"), (6, "Platz 6"), (7, "Platz 7"), (8, "Platz 8"), (9, "Platz 9"), (10, "Platz 10"), (11, "Platz 11"), (12, "Platz 12")];
const SORT: O = &[(0, "Name"), (1, "Zuletzt hinzugefügt"), (2, "Bewertung"), (3, "Erscheinungsjahr"), (4, "Laufzeit"), (5, "Zuletzt gesehen")];
const SKIP: O = &[(0, "Knopf anzeigen"), (1, "Automatisch überspringen"), (2, "Nichts tun")];
const LANG: O = &[(0, "Deutsch"), (1, "Englisch"), (2, "Französisch"), (3, "Spanisch"), (4, "Italienisch"), (5, "Türkisch"), (6, "Polnisch"), (7, "Russisch"), (8, "Niederländisch"), (9, "Japanisch"), (10, "Koreanisch")];
const SOUND: O = &[(-2, "Zuletzt gewählte"), (-1, "Standardspur der Datei"), (0, "Deutsch"), (1, "Englisch"), (2, "Französisch"), (3, "Spanisch"), (4, "Italienisch"), (5, "Türkisch"), (6, "Polnisch"), (7, "Russisch"), (8, "Niederländisch"), (9, "Japanisch"), (10, "Koreanisch")];
const CODES: [&[&str]; 11] = [&["ger", "deu", "de"], &["eng", "en"], &["fre", "fra", "fr"], &["spa", "es"], &["ita", "it"], &["tur", "tr"], &["pol", "pl"], &["rus", "ru"], &["dut", "nld", "nl"], &["jpn", "ja"], &["kor", "ko"]];
const JUMP: O = &[(5, "5 Sekunden"), (10, "10 Sekunden"), (15, "15 Sekunden"), (30, "30 Sekunden"), (60, "1 Minute"), (90, "1½ Minuten")];

const TONGUE: O = &[(0, "Automatisch"), (1, "Deutsch"), (2, "English"), (3, "Français"), (4, "Español"), (5, "Italiano"), (6, "Nederlands")];

settings! {
    Language "Sprache" "Automatisch folgt der Sprache des Fernsehers" 0 TONGUE;
    Glass "Design" "Leiste, Knöpfe und Fenster wie aus Glas, das den Hintergrund durchscheinen lässt" 0 &[(0, "Klassisch"), (1, "Liquid Glass")];
    Accent "Akzentfarbe" "Für Auswahl, Fokus und Fortschritt" 0 &[(0, "Weiß"), (1, "Kirschrot"), (2, "Blau"), (3, "Violett"), (4, "Pink"), (5, "Orange"), (6, "Gelb"), (7, "Grün"), (8, "Türkis")];
    Back "Hintergrundfarbe" "Tiefschwarz schaltet OLED-Pixel ganz ab" 0 &[(0, "Schwarz"), (1, "Tiefschwarz"), (2, "Graphit"), (3, "Mitternachtsblau"), (4, "Dunkles Weinrot")];
    Art "Hintergrundbild" "" 0 &[(0, "Scharf, beim Blättern weich"), (1, "Immer weich"), (2, "Aus")];
    Shade "Abdunklung des Hintergrunds" "" 150 &[(105, "Gering"), (150, "Normal"), (195, "Stark")];
    Season "Stimmung" "Bewegt sich über Startseite und Listen" 0 &[(0, "Aus"), (1, "Schnee"), (2, "Blütenblätter"), (3, "Glühwürmchen")];
    Clock "Uhr oben rechts" "" 0 ONOFF;
    Cards "Größe der Karten" "" 1 &[(0, "Klein"), (1, "Normal"), (2, "Groß")];
    Corners "Ecken" "" 16 &[(4, "Eckig"), (16, "Rund"), (28, "Sehr rund")];
    Zoom "Vergrößerung im Fokus" "" 10 &[(0, "Keine"), (5, "Dezent"), (10, "Normal"), (15, "Groß")];
    Frame "Rahmen im Fokus" "" 1 ONOFF;
    Shadow "Schatten" "" 1 ONOFF;
    Labels "Titel unter Postern" "" 0 &[(0, "Nur im Fokus"), (1, "Immer"), (2, "Nie")];
    Progress "Fortschrittsbalken" "" 1 ONOFF;
    Seen "Häkchen bei Gesehenem" "" 1 ONOFF;
    Spoiler "Spoilerschutz" "Verbirgt Bild und Handlung ungesehener Folgen" 0 ONOFF;
    Motion "Animationen" "" 0 &[(0, "Lebendig"), (1, "Ruhig"), (2, "Aus")];
    Scroll "Tempo beim Blättern" "" 15 &[(11, "Gemütlich"), (15, "Normal"), (21, "Schnell")];

    Hero "Kopfbereich" "" 0 &[(0, "Groß mit Titel und Bild"), (1, "Nur Reihen")];
    HeroText "Beschreibung im Kopfbereich" "" 1 ONOFF;
    RowResume "Weiterschauen" "" 1 PLACE;
    RowNext "Nächste Folgen" "" 2 PLACE;
    RowMovies "Neue Filme" "" 3 PLACE;
    RowSeries "Neue Serien" "" 4 PLACE;
    RowPicks "Für dich ausgesucht" "Zufällige ungesehene Filme" 5 PLACE;
    RowEpisodes "Neue Folgen" "" 0 PLACE;
    RowFavorites "Meine Favoriten" "" 0 PLACE;
    RowTop "Bestens bewertet" "" 0 PLACE;
    RowFresh "Gerade erschienen" "Nach Erscheinungsdatum" 0 PLACE;
    RowAgain "Nochmal ansehen" "Bereits gesehene Filme" 0 PLACE;
    RowCollections "Sammlungen" "" 0 PLACE;
    RowGenres "Genres" "" 0 PLACE;
    Merge "Weiterschauen und Nächste Folgen" "" 0 &[(0, "Zwei Reihen"), (1, "Zusammen in einer Reihe")];
    NextDays "Nächste Folgen von Serien aus" "" 0 &[(0, "Jedem Zeitraum"), (30, "Den letzten 30 Tagen"), (90, "Den letzten 3 Monaten"), (365, "Dem letzten Jahr")];
    Direct "OK bei Weiterschauen" "" 1 &[(1, "Spielt sofort ab"), (0, "Öffnet die Detailseite")];
    HideSeen "Gesehenes in „Neue …“ ausblenden" "" 0 ONOFF;
    Count "Titel je Reihe" "" 30 &[(10, "10"), (20, "20"), (30, "30"), (50, "50")];
    Shape "Karten bei Filmen und Serien" "" 0 &[(0, "Poster"), (1, "Querformat")];

    TabMovies "Filme" "" 1 ONOFF;
    TabSeries "Serien" "" 1 ONOFF;
    TabGenres "Genres" "Sonst zu finden unter „Entdecken“" 0 ONOFF;
    TabCollections "Sammlungen" "Sonst zu finden unter „Entdecken“" 0 ONOFF;
    TabFavorites "Favoriten" "Sonst zu finden unter „Entdecken“" 0 ONOFF;
    TabDiscover "Entdecken" "" 1 ONOFF;
    First "Beim Öffnen zeigen" "" 0 &[(0, "Start"), (1, "Filme"), (2, "Serien"), (5, "Favoriten"), (6, "Suche"), (9, "Entdecken")];
    Leave "Zurück auf der Startseite" "" 0 &[(0, "Beendet die App"), (1, "Fragt vorher nach")];

    SortMovies "Filme sortieren nach" "Die Buchstabenleiste gibt es nur beim Namen" 0 SORT;
    SortSeries "Serien sortieren nach" "" 0 SORT;
    Reverse "Reihenfolge umkehren" "" 0 ONOFF;
    Unseen "Nur Ungesehenes in Listen" "" 0 ONOFF;
    Group "Filmreihen zusammenfassen" "Zeigt Sammlungen statt einzelner Filme" 0 ONOFF;
    Ratings "Bewertungen aus dem Netz" "Fragt freie Dienste mit der IMDb-Nummer des Titels" 1 ONOFF;
    Live "Neues sofort anzeigen" "Hält eine Verbindung zum Server offen" 1 ONOFF;
    News "Hinweis bei neuen Titeln" "" 1 ONOFF;

    Quality "Qualität" "Kleinere Stufen rechnet der Server um" 0 &[(0, "Original"), (1, "1080p, 20 Mbit/s"), (2, "1080p, 10 Mbit/s"), (3, "720p, 6 Mbit/s"), (4, "720p, 3 Mbit/s"), (5, "480p, 2 Mbit/s")];
    Rescue "Automatisch umrechnen" "Wenn der Fernseher eine Datei nicht abspielen kann" 1 ONOFF;
    Instant "Sofortstart" "Lädt einen Titel schon, während seine Seite offen ist" 2 &[(2, "An"), (1, "An, auch bei HDR ganz laden"), (0, "Aus")];
    Autoplay "Nächste Folge automatisch" "" 1 ONOFF;
    Offer "Hinweis auf die nächste Folge" "" 0 &[(0, "Beim Abspann"), (15, "15 Sekunden vor Schluss"), (30, "30 Sekunden vor Schluss"), (60, "1 Minute vor Schluss"), (-1, "Nie"), (-2, "Abspann gleich überspringen")];
    Still "„Schaust du noch?“" "Hält an, wenn so viele Folgen von selbst liefen" 0 &[(0, "Aus"), (2, "Nach 2 Folgen"), (3, "Nach 3 Folgen"), (4, "Nach 4 Folgen"), (6, "Nach 6 Folgen")];
    Sleep "Schlummer-Timer" "Gilt nur, bis die App beendet wird" 0 &[(0, "Aus"), (15, "15 Minuten"), (30, "30 Minuten"), (45, "45 Minuten"), (60, "1 Stunde"), (90, "1½ Stunden"), (120, "2 Stunden"), (-1, "Am Ende von Film oder Folge")];
    Incognito "Ohne Spuren schauen" "Fortschritt und Gesehen bleiben unverändert" 0 ONOFF;
    JumpBack "Links springt zurück um" "" 10 JUMP;
    JumpOn "Rechts springt vor um" "" 30 JUMP;
    JumpFar "Spultasten springen um" "" 60 &[(60, "1 Minute"), (120, "2 Minuten"), (300, "5 Minuten"), (600, "10 Minuten")];
    Resume "Beim Fortsetzen zurückgehen um" "" 0 &[(0, "Nichts"), (5, "5 Sekunden"), (10, "10 Sekunden"), (20, "20 Sekunden"), (30, "30 Sekunden")];
    Unpause "Nach einer Pause zurückgehen um" "" 0 &[(0, "Nichts"), (2, "2 Sekunden"), (5, "5 Sekunden"), (10, "10 Sekunden")];
    CamPause "Film bei Kamera-Alarm anhalten" "Das Kamerabild kommt über Home Assistant" 1 ONOFF;
    CamSize "Größe des Kamerabilds" "" 640 &[(480, "Klein"), (640, "Normal"), (880, "Groß")];
    Push "Mitteilung ans Handy, wenn etwas zu tippen ist" "Bei Suche, Anmeldung und Diensten. Kommt über Home Assistant" 1 ONOFF;
    Remote "Steuern aus anderen Jellyfin-Apps" "Dort über „Wiedergeben auf“ auswählen" 1 ONOFF;
    Intro "Intro" "" 0 SKIP;
    Recap "Rückblick" "" 0 SKIP;
    Preview "Vorschau auf die nächste Folge" "" 0 SKIP;
    Ads "Werbung" "" 0 SKIP;
    Osd "Anzeige ausblenden nach" "" 4 &[(2, "2 Sekunden"), (4, "4 Sekunden"), (6, "6 Sekunden"), (10, "10 Sekunden")];
    Time "Zeit rechts unten" "" 0 &[(0, "Restzeit"), (1, "Uhrzeit am Ende"), (2, "Gesamtlänge")];
    Thumbs "Vorschaubilder beim Spulen" "Wenn der Server sie erzeugt hat" 1 ONOFF;
    Facts "Wissen in der Pause" "Drehorte und Hintergründe aus der Wikipedia, ohne Handlung" 1 ONOFF;
    PauseText "Handlung bei Pause zeigen" "" 0 ONOFF;
    Dim "Anzeige im Film abdunkeln" "Angenehmer bei HDR" 0 &[(0, "Nein"), (25, "Etwas"), (50, "Stark")];

    Sound "Tonspur" "" -2 SOUND;
    NoAd "Audiodeskription meiden" "" 0 ONOFF;
    Subs "Untertitel" "" 0 &[(0, "Wie zuletzt gewählt"), (1, "Aus"), (2, "Nur erzwungene"), (3, "Immer")];
    Quotes "Szenen über Zitate finden" "Liest Textuntertitel ein, solange kein Film läuft" 1 ONOFF;
    SubLang "Sprache der Untertitel" "Für „Nur erzwungene“ und „Immer“" 0 LANG;
    SubSize "Größe" "" 48 &[(36, "Klein"), (48, "Normal"), (60, "Groß"), (76, "Sehr groß")];
    SubColor "Farbe" "" 0 &[(0, "Weiß"), (1, "Hellgrau"), (2, "Grau"), (3, "Gelb"), (4, "Hellblau"), (5, "Hellgrün")];
    SubBold "Schrift" "" 1 &[(1, "Kräftig"), (0, "Normal")];
    SubEdge "Rand" "" 3 &[(0, "Ohne"), (2, "Dünn"), (3, "Normal"), (5, "Dick")];
    SubBox "Hintergrund" "" 0 &[(0, "Ohne"), (110, "Leicht abgedunkelt"), (190, "Dunkler Kasten")];
    SubPlace "Abstand vom unteren Rand" "" 90 &[(40, "Klein"), (90, "Normal"), (150, "Groß"), (230, "Sehr groß")];
    SubAlpha "Helligkeit" "Dunkler blendet weniger bei HDR, auch bei Bild-Untertiteln" 100 &[(100, "Voll"), (80, "80 %"), (65, "65 %"), (50, "50 %")];
    SubDelay "Zeitversatz" "" 0 &[(-2000, "2 Sekunden früher"), (-1000, "1 Sekunde früher"), (-500, "½ Sekunde früher"), (0, "Keiner"), (500, "½ Sekunde später"), (1000, "1 Sekunde später"), (2000, "2 Sekunden später")];

    ListWatchMovies "Beliebte Filme bei JustWatch" "Was in deinem Land gerade gefragt ist" 1 ONOFF;
    ListWatchSeries "Beliebte Serien bei JustWatch" "" 1 ONOFF;
    ListTopMovies "IMDb Top 250: Filme" "" 1 ONOFF;
    ListTopSeries "IMDb Top 250: Serien" "" 1 ONOFF;
    ListMeter "IMDb MovieMeter" "Die meistgesuchten Filme der Woche" 0 ONOFF;
    ListTmdbMovies "Beliebte Filme bei TMDb" "" 1 ONOFF;
    ListTmdbSeries "Beliebte Serien bei TMDb" "" 0 ONOFF;
    Seasons "Neue Staffeln auf der Serienseite" "Angekündigte und erschienene, die noch nicht in deiner Bibliothek sind" 1 ONOFF;
    Ready "Mitteilung, wenn Angefragtes da ist" "Am Fernseher, und am Handy über Home Assistant" 1 ONOFF;
    Ask "Beim Öffnen fragen, wer schaut" "Ab zwei Profilen" 0 ONOFF;
    Missing "Fehlende Titel zeigen" "Stehen hinter denen, die du schon hast" 1 ONOFF;
    Ahead "Kalender zeigt die nächsten" "" 21 &[(7, "7 Tage"), (14, "2 Wochen"), (21, "3 Wochen"), (42, "6 Wochen")];

    KidsAge "Zeigen bis zur Freigabe" "Nach der Altersfreigabe, die am Server steht" 6 &[(0, "FSK 0"), (6, "FSK 6"), (12, "FSK 12")];
    KidsOpen "Titel ohne Freigabe zeigen" "Sieh dir vorher an, welche das sind" 0 ONOFF;
    KidsStop "Schluss für heute nach" "Angefangenes darf zu Ende geschaut werden" 0 &[(0, "Ohne Grenze"), (1, "1 Film oder Folge"), (2, "2 Filmen oder Folgen"), (3, "3 Filmen oder Folgen"), (4, "4 Filmen oder Folgen"), (6, "6 Filmen oder Folgen")];
}

/// Children's mode is on. Not a setting: only the PIN turns it off.
static KIDS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn kids() -> bool { KIDS.load(Relaxed) }
pub fn set_kids(on: bool) { KIDS.store(on, Relaxed) }
const UNSET: i32 = i32::MIN;
static VALUES: [AtomicI32; 128] = [const { AtomicI32::new(UNSET) }; 128];
/// The value without a choice. Subtitles start in the language of the app.
fn start(n: usize) -> i32 { if KEYS[n] == K::SubLang { [0, 1, 2, 3, 4, 8][lang::now()] } else { DEFS[n].start } }
pub fn def(k: K) -> &'static Def { &DEFS[k as usize] }
pub fn get(k: K) -> i32 { match VALUES[k as usize].load(Relaxed) { UNSET => start(k as usize), v => v } }
pub fn on(k: K) -> bool { get(k) != 0 }
/// Index of the value in use among the choices.
pub fn index(k: K) -> usize { let v = get(k); def(k).options.iter().position(|o| o.0 == v).unwrap_or(0) }
pub fn name(k: K) -> &'static str { choice(k, index(k)) }
/// What a choice is called. Languages of the app stand there in their own words.
pub fn choice(k: K, n: usize) -> &'static str { let s = def(k).options[n].1; if k == K::Language && n > 0 { s } else { tr(s) } }
pub fn title(k: K) -> &'static str { tr(def(k).title) }
pub const ROWS: [K; 12] = [K::RowResume, K::RowNext, K::RowMovies, K::RowSeries, K::RowPicks, K::RowEpisodes, K::RowFavorites, K::RowTop, K::RowFresh, K::RowAgain, K::RowCollections, K::RowGenres];
/// Rows of the start page in their order.
pub fn rows() -> Vec<K> { let mut l: Vec<K> = ROWS.into_iter().filter(|k| on(*k)).collect(); l.sort_by_key(|k| get(*k)); l }
pub fn set(k: K, v: i32) {
    if !def(k).options.iter().any(|o| o.0 == v) { return; }
    if !ROWS.contains(&k) { VALUES[k as usize].store(v, Relaxed); return; }
    // The other rows make way.
    let mut l = rows(); l.retain(|x| *x != k);
    if v > 0 { l.insert((v as usize - 1).min(l.len()), k); }
    for r in ROWS { VALUES[r as usize].store(l.iter().position(|x| *x == r).map_or(0, |n| n as i32 + 1), Relaxed); }
}
pub fn reset() { for v in &VALUES { v.store(UNSET, Relaxed); } }
/// Takes over stored values; anything unknown is ignored.
pub fn load(v: &Value) {
    for (n, d) in DEFS.iter().enumerate() { if let Some(x) = v[d.key].as_i64().map(|x| x as i32).filter(|x| d.options.iter().any(|o| o.0 == *x) && d.key != "Sleep") { VALUES[n].store(x, Relaxed); } }
}
/// Only what differs from the default, so that better defaults reach everyone.
pub fn save() -> Value { json!(DEFS.iter().enumerate().filter(|(n, d)| get(KEYS[*n]) != start(*n) && d.key != "Sleep").map(|(n, d)| (d.key.to_string(), json!(get(KEYS[n])))).collect::<serde_json::Map<_, _>>()) }

pub fn accent_of(n: usize) -> Color { let (r, g, b) = [(255, 255, 255), (226, 40, 84), (10, 132, 255), (160, 90, 220), (255, 70, 130), (255, 149, 0), (255, 214, 10), (48, 209, 88), (64, 200, 224)][n]; Color { r, g, b, a: 255 } }
/// Focus colour and what is written on it.
pub fn accent() -> Color { accent_of(get(K::Accent) as usize) }
pub fn ink() -> Color { let v = if matches!(get(K::Accent), 1..=4) { 255 } else { 0 }; Color { r: v, g: v, b: v, a: 255 } }
pub fn bg_of(n: usize) -> Color { let (r, g, b) = [(10, 10, 12), (0, 0, 0), (24, 24, 27), (12, 17, 32), (28, 10, 16)][n]; Color { r, g, b, a: 255 } }
pub fn bg() -> Color { bg_of(get(K::Back) as usize) }
pub fn sub_color_of(n: usize) -> Color { let (r, g, b) = [(245, 245, 247), (205, 205, 210), (150, 150, 155), (255, 224, 90), (150, 210, 255), (170, 240, 170)][n]; Color { r, g, b, a: 255 } }
pub fn speaks(code: &str, lang: i32) -> bool { usize::try_from(lang).ok().and_then(|n| CODES.get(n)).is_some_and(|l| l.contains(&code.to_lowercase().as_str())) }
/// Three letters for a language, as subtitle sources want them.
pub fn code(lang: i32) -> &'static str { CODES[(lang.max(0) as usize).min(CODES.len() - 1)][0] }
/// "sortBy=…&sortOrder=…" for a list, with the filters that apply to all lists.
pub fn sorting(k: K) -> String {
    let (by, down) = [("SortName", false), ("DateCreated", true), ("CommunityRating", true), ("ProductionYear,SortName", true), ("Runtime", true), ("DatePlayed", true)][get(k) as usize];
    format!("sortBy={by}&sortOrder={}{}{}", if down != on(K::Reverse) { "Descending" } else { "Ascending" }, if on(K::Unseen) { "&isPlayed=false" } else { "" }, if k == K::SortMovies && on(K::Group) { "&collapseBoxSetItems=true" } else { "" })
}

/// What a line of the settings page does.
#[derive(Clone, PartialEq, Debug)]
pub enum Line { Head(&'static str), Set(K), Do(Job), Info(&'static str, String), /// Connects another service: title and how it stands.
    Link(Job, &'static str, String) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Job { Refresh, Pictures, Reset, SignOut, Kids, Pin, Phone, PhoneOff, Service(usize), Who, Tell }
impl Job {
    pub fn text(self) -> (&'static str, &'static str) { let (a, b) = self.words(); (tr(a), tr(b)) }
    fn words(self) -> (&'static str, &'static str) { match self {
        Job::Refresh => ("Bibliothek neu laden", "Holt alle Listen frisch vom Server"), Job::Pictures => ("Bilder neu laden", "Leert den Zwischenspeicher der App"),
        Job::Phone => ("Handy verbinden", "Als Fernbedienung und zum Aussuchen"), Job::PhoneOff => ("Handy trennen", "Der bisherige Code gilt dann nicht mehr"),
        Job::Who => ("Profil wechseln", "Jeder behält seinen eigenen Stand, ohne sich neu anzumelden"), Job::Tell => ("Auch bei ausgeschaltetem Fernseher melden", "Richtet in Seerr eine Mitteilung an Home Assistant ein"),
        Job::Service(_) => ("", ""), Job::Kids => ("Kindermodus starten", "Bleibt an, bis jemand oben rechts die PIN eingibt"), Job::Pin => ("PIN festlegen oder ändern", "Vier Ziffern"),
        Job::Reset => ("Alle Einstellungen zurücksetzen", "Anmeldung und gemerkte Sprachen bleiben"), Job::SignOut => ("Abmelden", "Die App vergisst deinen Zugang zum Server") } }
    pub fn risky(self) -> bool { matches!(self, Job::Reset | Job::SignOut) }
}
/// Name of the line that tells how far the reading of subtitles is.
pub const SAID: &str = "Stand";
pub const PARTS: [&str; 11] = ["Aussehen", "Startseite", "Leiste", "Bibliothek", "Wiedergabe", "Überspringen", "Ton", "Untertitel", "Entdecken", "Kinder", "Server und App"];
/// Lines of one part. `about` are facts for the last one.
pub fn lines(part: usize, about: &[(&'static str, String)]) -> Vec<Line> {
    use Line::*; use K::*;
    let of = |l: &[K]| l.iter().map(|k| Set(*k)).collect::<Vec<_>>();
    let mut out = vec![];
    let mut add = |h: &'static str, l: Vec<Line>| { if !h.is_empty() { out.push(Head(tr(h))); } out.extend(l); };
    match part {
        0 => { add("Sprache", of(&[Language])); add("Farben und Hintergrund", of(&[Glass, Accent, Back, Art, Shade, Season, Clock])); add("Karten", of(&[Cards, Corners, Zoom, Frame, Shadow, Labels, Progress, Seen, Spoiler])); add("Bewegung", of(&[Motion, Scroll])); }
        1 => { add("Kopfbereich", of(&[Hero, HeroText])); add("Reihen und ihre Plätze", of(&ROWS)); add("Verhalten", of(&[Merge, NextDays, Direct, HideSeen, Count, K::Shape])); }
        2 => { add("Bereiche in der Leiste oben", of(&[TabMovies, TabSeries, TabGenres, TabCollections, TabFavorites, TabDiscover])); add("Öffnen und Verlassen", of(&[First, Leave])); }
        3 => { add("Listen", of(&[SortMovies, SortSeries, Reverse, Unseen, Group])); add("Auf der Seite eines Titels", of(&[Ratings])); add("Aktuell bleiben", of(&[Live, News])); }
        4 => { add("Abspielen", of(&[Quality, Rescue, Instant, Autoplay, Offer, Still, Sleep, Incognito])); add("Springen", of(&[JumpBack, JumpOn, JumpFar, Resume, Unpause])); add("Anzeige im Film", of(&[Osd, Time, Thumbs, Facts, PauseText, Dim])); add("Kamera im Film", of(&[CamPause, CamSize])); }
        5 => add("Wenn der Server die Stellen kennt", of(&[Intro, Recap, Preview, Ads])),
        6 => add("Tonspur", of(&[Sound, NoAd])),
        7 => { add("Auswahl", of(&[Subs, SubLang])); add("Aussehen von Text-Untertiteln", of(&[SubSize, SubColor, SubBold, SubEdge, SubBox, SubPlace])); add("Alle Untertitel", of(&[SubAlpha, SubDelay])); add("Szenensuche", vec![Set(Quotes), Info(tr(SAID), about.iter().find(|a| a.0 == SAID).map_or(String::new(), |a| a.1.clone()))]); }
        8 => {
            add("Dienste in deinem Netz", about.iter().filter_map(|(a, b)| crate::discover::NAMES.iter().position(|n| n == a).filter(|n| *n != crate::discover::HOME).map(|n| Link(Job::Service(n), a, b.clone()))).collect());
            add("Wenn etwas Angefragtes da ist", vec![Set(Ready), Do(Job::Tell)]); add("Reihen", of(&crate::discover::LISTS)); add("Verhalten", of(&[Seasons, Missing, Ahead]));
        }
        9 => { add("Kindermodus", vec![Do(Job::Kids), Do(Job::Pin)]); add("Was Kinder sehen", of(&[KidsAge, KidsOpen, KidsStop])); }
        _ => { add("Profile", vec![Do(Job::Who), Set(Ask)]); add("Verbindung", about.iter().filter(|a| !crate::discover::NAMES.contains(&a.0) && a.0 != SAID).map(|(a, b)| Info(a, b.clone())).collect()); add("Handy und andere Geräte", vec![Do(Job::Phone), Do(Job::PhoneOff), Set(Remote), Set(Push), Link(Job::Service(crate::discover::HOME), "Home Assistant", about.iter().find(|a| a.0 == "Home Assistant").map_or(String::new(), |a| a.1.clone()))]); add("Aufräumen", vec![Do(Job::Refresh), Do(Job::Pictures), Do(Job::Reset), Do(Job::SignOut)]);
            add("Fernbedienung", [("OK lange halten", "Menü zu einem Titel"), ("Hoch im Film", "Zeitleiste und Optionen ein und aus"), ("Zurück im Film", "Einmal: beenden, zweimal: klein weiterschauen"), ("Blaue Taste", "Film klein oder groß"), ("Gelbe Taste im Film", "Szene merken"), ("Links von „Start“", "Suche, noch einmal links Einstellungen"), ("Zeiger am Bildrand", "Reihen und Seiten laufen weiter")].map(|(a, b)| Info(tr(a), tr(b).into())).to_vec()); }
    }
    out
}
pub const HEAD: i32 = 74;
pub const PITCH: i32 = 88;
/// Top of every line.
pub fn tops(l: &[Line]) -> Vec<i32> { let mut y = 0; l.iter().map(|x| { let t = y; y += if matches!(x, Line::Head(_)) { HEAD } else { PITCH }; t }).collect() }

/// Focus on the settings page. No drawing here.
#[derive(Default)]
pub struct Panel { pub part: usize, pub line: usize, pub right: bool, pub pick: Option<usize>, pub sure: Option<Job> }
#[derive(PartialEq, Debug)]
pub enum Did { Nothing, Moved, Leave, Changed(K), Do(Job) }
impl Panel {
    fn usable(l: &Line) -> bool { matches!(l, Line::Set(_) | Line::Do(_) | Line::Link(..)) }
    pub fn first(l: &[Line]) -> usize { l.iter().position(Self::usable).unwrap_or(0) }
    pub fn step(&mut self, k: crate::Key, l: &[Line]) -> Did {
        use crate::Key;
        let here = l.get(self.line).cloned();
        if let (Some(at), Some(Line::Set(s))) = (self.pick, &here) {
            let n = def(*s).options.len();
            match k {
                Key::Up => self.pick = Some((at + n - 1) % n), Key::Down => self.pick = Some((at + 1) % n),
                Key::Ok => { self.pick = None; let v = def(*s).options[at].0; if v != get(*s) { set(*s, v); return Did::Changed(*s); } }
                Key::Back | Key::Left => self.pick = None, _ => return Did::Nothing,
            }
            return Did::Moved;
        }
        if k != Key::Ok { self.sure = None; }
        if !self.right {
            match k {
                Key::Up if self.part > 0 => self.part -= 1, Key::Up => return Did::Leave,
                Key::Down if self.part + 1 < PARTS.len() => self.part += 1,
                Key::Right | Key::Ok => { self.right = true; self.line = Self::first(l); return Did::Moved; }
                _ => return Did::Nothing,
            }
            self.line = 0; return Did::Moved;
        }
        match (k, here) {
            (Key::Up, _) => match (0..self.line).rev().find(|n| Self::usable(&l[*n])) { Some(n) => self.line = n, None => return Did::Leave },
            (Key::Down, _) => match (self.line + 1..l.len()).find(|n| Self::usable(&l[*n])) { Some(n) => self.line = n, None => return Did::Nothing },
            (Key::Left | Key::Back, _) => self.right = false,
            (Key::Ok, Some(Line::Set(s))) => { if def(s).options == ONOFF { set(s, 1 - get(s)); return Did::Changed(s); } self.pick = Some(index(s)); }
            (Key::Ok, Some(Line::Link(j, ..))) => return Did::Do(j),
            (Key::Ok, Some(Line::Do(j))) => { if j.risky() && self.sure != Some(j) { self.sure = Some(j); } else { self.sure = None; return Did::Do(j); } }
            _ => return Did::Nothing,
        }
        Did::Moved
    }
}

#[cfg(test)]
mod tests {
    use super::*; use crate::Key;
    #[test] fn table() {
        assert!(DEFS.len() <= VALUES.len() && DEFS.len() == KEYS.len());
        for d in DEFS { assert!(d.options.iter().any(|o| o.0 == d.start), "{}", d.key); }
        // Every setting can be reached exactly once.
        let all: Vec<K> = (0..PARTS.len()).flat_map(|p| lines(p, &[])).filter_map(|l| if let Line::Set(k) = l { Some(k) } else { None }).collect();
        for k in KEYS { assert_eq!(all.iter().filter(|x| *x == k).count(), 1, "{k:?}"); }
        assert!(speaks("GER", 0) && speaks("en", 1) && !speaks("en", 0) && !speaks("en", -1));
    }
    // Rows are touched by no other test.
    #[test] fn rows_make_way() {
        assert_eq!(rows(), ROWS[..5]);
        set(K::RowTop, 2); assert_eq!(rows()[..3], [K::RowResume, K::RowTop, K::RowNext]); assert_eq!(get(K::RowPicks), 6);
        set(K::RowResume, 0); assert_eq!((rows()[0], get(K::RowTop)), (K::RowTop, 1));
        set(K::RowTop, 12); assert_eq!((*rows().last().unwrap(), get(K::RowTop)), (K::RowTop, 5));
        assert_eq!(save()["RowResume"], 0); load(&json!({ "RowGenres": 99, "x": 1 })); assert_eq!(get(K::RowGenres), 0);
        for (k, n) in ROWS.into_iter().zip([1, 2, 3, 4, 5]) { set(k, n); } set(K::RowTop, 0); assert_eq!(rows(), ROWS[..5]);
    }
    #[test] fn moving_and_changing() {
        let mut p = Panel::default(); let l = lines(6, &[]);
        assert_eq!(p.step(Key::Up, &l), Did::Leave); for _ in 0..6 { p.step(Key::Down, &l); } assert_eq!(p.part, 6);
        p.step(Key::Ok, &l); assert!(p.right && p.line == 1);
        assert_eq!(p.step(Key::Down, &l), Did::Moved); assert_eq!(p.step(Key::Ok, &l), Did::Changed(K::NoAd)); assert!(on(K::NoAd)); p.step(Key::Ok, &l); assert!(!on(K::NoAd));
        p.step(Key::Up, &l); p.step(Key::Ok, &l); assert_eq!(p.pick, Some(0)); p.step(Key::Up, &l); assert_eq!(p.pick, Some(12)); p.step(Key::Back, &l); assert!(p.pick.is_none() && p.right);
        assert_eq!(p.step(Key::Up, &l), Did::Leave); p.step(Key::Back, &l); assert!(!p.right);
        let l = lines(10, &[("Server", "x".into())]); let mut p = Panel { part: 10, ..Default::default() }; p.step(Key::Ok, &l);
        assert_eq!(p.step(Key::Ok, &l), Did::Do(Job::Who)); p.step(Key::Down, &l); p.step(Key::Down, &l);
        assert_eq!(p.step(Key::Ok, &l), Did::Do(Job::Phone)); for _ in 0..5 { p.step(Key::Down, &l); } assert_eq!(p.step(Key::Ok, &l), Did::Do(Job::Refresh)); p.step(Key::Down, &l); p.step(Key::Down, &l); assert_eq!(p.step(Key::Ok, &l), Did::Moved); assert_eq!(p.step(Key::Ok, &l), Did::Do(Job::Reset));
    }
}
