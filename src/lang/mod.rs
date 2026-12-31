//! Languages of the app. The German text in the source is the key; the tables beside this file hold the others.
//! `tr` for fixed texts, `tf` for texts with values, `l` for texts that are only known at run time, such as errors.
use std::{collections::HashMap, fmt::Display, sync::{atomic::{AtomicUsize, Ordering::Relaxed}, OnceLock}};

const TABLES: [&str; 3] = [include_str!("settings.txt"), include_str!("app.txt"), include_str!("phone.txt")];
pub const CODES: [&str; 6] = ["de", "en", "fr", "es", "it", "nl"];
const LANDS: [&str; 6] = ["DE", "US", "FR", "ES", "IT", "NL"];
static NOW: AtomicUsize = AtomicUsize::new(0);
/// What the TV is set to, like "de-DE".
static TV: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn table() -> &'static HashMap<&'static str, [&'static str; 6]> {
    static T: OnceLock<HashMap<&'static str, [&'static str; 6]>> = OnceLock::new();
    T.get_or_init(|| TABLES.iter().flat_map(|t| t.lines()).filter(|l| !l.starts_with('#')).filter_map(|l| { let c: [&str; 6] = l.split('|').collect::<Vec<_>>().try_into().ok()?; Some((c[0], c)) }).collect())
}
/// Number of the language in use, in the order of `CODES`.
pub fn now() -> usize { NOW.load(Relaxed) }
pub fn code() -> &'static str { CODES[now()] }
/// The country whose films are asked for: that of the TV, else the first one of the language.
pub fn land() -> String { TV.lock().unwrap().split(['-', '_']).nth(1).filter(|x| x.len() == 2 && x.bytes().all(|b| b.is_ascii_alphabetic())).map_or(LANDS[now()].into(), str::to_uppercase) }
/// Which language fits a locale; English for everything unknown.
pub fn of(locale: &str) -> usize { let two = locale.split(['-', '_', '.']).next().unwrap_or("").to_lowercase(); CODES.iter().position(|c| *c == two).unwrap_or(1) }
pub fn set_tv(locale: &str) { *TV.lock().unwrap() = locale.into(); }
/// Takes the setting over: 0 follows the TV. True when the language changed.
pub fn choose(setting: i32) -> bool { let n = if setting > 0 { (setting as usize - 1).min(5) } else { of(&TV.lock().unwrap()) }; NOW.swap(n, Relaxed) != n }

/// A number with the decimal mark of the language.
pub fn decimal(s: &str) -> String { if now() == 1 { s.into() } else { s.replace('.', ",") } }
/// What stands between thousands.
fn group_of(n: usize) -> char { ['.', ',', '\u{a0}', '.', '.', '.'][n] }
pub fn group() -> char { group_of(now()) }
/// Said words between the marks of the language.
pub fn quoted(s: &str) -> String { let (a, b) = [("„", "“"), ("“", "”"), ("« ", " »"), ("«", "»"), ("«", "»"), ("“", "”")][now()]; format!("{a}{s}{b}") }
/// The letters of the on-screen keyboard: six in a row, four of them belong to the language.
pub fn keys() -> &'static str { ["abcdefghijklmnopqrstuvwxyzäöüß0123456789 <", "abcdefghijklmnopqrstuvwxyz&-':0123456789 <", "abcdefghijklmnopqrstuvwxyzéèàç0123456789 <", "abcdefghijklmnopqrstuvwxyzñáéó0123456789 <", "abcdefghijklmnopqrstuvwxyzàèéù0123456789 <", "abcdefghijklmnopqrstuvwxyzéëï-0123456789 <"][now()] }
/// What a film series is called without words like "Collection" around its name.
pub fn bare(name: &str) -> String {
    let mut n = name.to_string();
    for w in ["-Filmreihe", "(Filmreihe)", "Filmreihe", "filmreihe", "film series", "(Collection)", "Collection", "(Saga)", "série de films", "serie de películas", "saga cinematográfica", "(Colección)", "Colección", "Coleção", "serie di film", "serie cinematografica", "(Collezione)", "Collezione", "filmreeks", "filmserie", "(Collectie)", "Collectie", "Eon-", "()"] { n = n.replace(w, ""); }
    let n = n.trim().trim_matches(['-', '–', ':']).trim(); if n.is_empty() { name.trim().into() } else { n.into() }
}

pub fn tr(s: &'static str) -> &'static str { match now() { 0 => s, n => table().get(s).map_or(s, |c| c[n]) } }
/// For texts that arrive as a value; what is not in the tables stays as it is.
pub fn l(s: &str) -> String { match now() { 0 => s.into(), n => table().get(s).map_or(s, |c| c[n]).into() } }
/// A genre in the language of the app, from whichever language the library has it in.
pub fn genre(s: &str) -> String { genre_in(s, now()) }
fn genre_in(s: &str, n: usize) -> String { include_str!("genres.txt").lines().filter(|l| !l.starts_with('#') && l.contains(s)).map(|l| l.split('|').collect::<Vec<_>>()).find(|c| c.contains(&s)).and_then(|c| c.get(n).map(|x| x.to_string())).unwrap_or_else(|| s.into()) }
/// The same for a list with commas.
pub fn genres(s: &str) -> String { s.split(", ").map(genre).collect::<Vec<_>>().join(", ") }
/// Fills `{}` in order, or `{0}`, `{1}` where a language wants another order.
pub fn tf(s: &'static str, a: &[&dyn Display]) -> String { fill(tr(s), a) }
fn fill(s: &str, a: &[&dyn Display]) -> String {
    let (mut out, mut rest, mut next) = (String::with_capacity(s.len() + 24), s, 0);
    while let Some(p) = rest.find('{') {
        out += &rest[..p]; let Some(e) = rest[p..].find('}') else { break }; let n = rest[p + 1..p + e].parse().unwrap_or_else(|_| { next += 1; next - 1 });
        if let Some(x) = a.get(n) { out += &x.to_string(); } rest = &rest[p + e + 1..];
    }
    out + rest
}
/// A page with ⟦texts⟧ in the language in use.
pub fn page(html: &str) -> String {
    let mut out = String::with_capacity(html.len()); let mut rest = html;
    while let Some(p) = rest.find('⟦') { out += &rest[..p]; rest = &rest[p + '⟦'.len_utf8()..]; let Some(e) = rest.find('⟧') else { break }; out += &l(&rest[..e]); rest = &rest[e + '⟧'.len_utf8()..]; }
    (out + rest).replacen("lang=\"de\"", &format!("lang=\"{}\"", code()), 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    // Nothing here switches the language: the other tests run beside it and expect German.
    #[test] fn tables() {
        for (file, s) in TABLES.iter().enumerate() { for (n, l) in s.lines().enumerate().filter(|l| !l.1.starts_with('#')) {
            let c: Vec<&str> = l.split('|').collect(); assert_eq!(c.len(), 6, "{file}:{}", n + 1); let holes = |t: &str| t.matches('{').count();
            for x in &c[1..] { assert!(!x.is_empty() && holes(x) == holes(c[0]) && !x.contains(['"', '\'', '\\', '<']), "{file}:{} {x}", n + 1); }
        } }
        assert_eq!(table().len(), TABLES.iter().flat_map(|t| t.lines()).filter(|l| !l.starts_with('#')).count(), "a text stands twice");
    }
    #[test] fn genre_names() {
        assert!(include_str!("genres.txt").lines().filter(|l| !l.starts_with('#')).all(|l| l.split('|').count() == 6));
        assert_eq!([("Krimi", 1), ("Drama", 2), ("Komödie", 5), ("Crime", 0), ("Anime", 1)].map(|(g, n)| genre_in(g, n)), ["Crime", "Drame", "Komedie", "Krimi", "Anime"]);
    }
    #[test] fn filling() {
        assert_eq!(fill("{} von {}", &[&1, &2]), "1 von 2"); assert_eq!(fill("{1} {0}, {2}", &[&5, &"June", &2003]), "June 5, 2003"); assert_eq!(fill("a", &[]), "a");
        assert_eq!(tf("{}. {} {}", &[&5, &"Juni", &2003]), "5. Juni 2003"); assert_eq!((of("de-DE"), of("en_GB.UTF-8"), of("pt-BR"), of(""), of("nl")), (0, 1, 1, 1, 5));
        assert_eq!(page("a⟦Zurück⟧b⟦x⟧"), "aZurückbx");
        assert_eq!(["Matrix Filmreihe", "The Matrix Collection", "Alien - Collezione", "Collection"].map(bare), ["Matrix", "The Matrix", "Alien", "Collection"]);
    }
}
