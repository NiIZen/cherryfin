//! What a title is about, in the language of the app. Jellyfin stores one text per title in the language of the library;
//! asked for a title at TMDb it looks another language up, without changing anything. Episodes it cannot look up this
//! way: their texts come from JustWatch, which falls back to English, and for English from TVmaze if JustWatch lacks the series.
use crate::{jellyfin::*, lang, log, ui::since, web, App, Msg};
use serde_json::{json, Value};
use std::{collections::HashMap, path::PathBuf, time::{Duration, Instant}};

/// Small words that give a language away, in the order of `lang::CODES`.
const WORDS: [&[&str]; 6] = [
    &["der", "die", "und", "das", "ein", "eine", "einer", "ist", "mit", "den", "dem", "nicht", "sich", "auf", "von", "für", "als", "nach", "wird", "zu", "im"],
    &["the", "and", "of", "to", "is", "his", "her", "with", "for", "who", "their", "from", "he", "she", "they", "that", "by", "an", "it", "when"],
    &["le", "les", "des", "et", "est", "une", "du", "dans", "pour", "qui", "sur", "avec", "au", "ses", "leur", "aux", "elle", "il", "par", "sont"],
    &["el", "los", "las", "y", "del", "por", "para", "su", "una", "con", "es", "que", "se", "al", "sus", "como", "pero", "más", "un", "en"],
    &["il", "di", "che", "e", "gli", "della", "per", "una", "con", "del", "suo", "sua", "nel", "è", "dei", "alla", "non", "si", "da", "sono"],
    &["het", "een", "van", "en", "zijn", "haar", "met", "voor", "niet", "op", "aan", "hij", "ze", "wordt", "door", "naar", "zich", "om", "maar", "dat"],
];
/// The language of a text, if its small words agree.
fn tongue(t: &str) -> Option<usize> {
    let mut n = [0usize; 6];
    for w in t.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).take(120) { let w = w.to_lowercase(); for (k, l) in WORDS.iter().enumerate() { if l.contains(&w.as_str()) { n[k] += 1; } } }
    let best = (0..6).max_by_key(|k| n[*k])?; let next = (0..6).filter(|k| *k != best).map(|k| n[k]).max().unwrap_or(0);
    (n[best] >= 2 && n[best] > next).then_some(best)
}
/// Text without tags and entities, as TVmaze sends it.
pub fn plain(t: &str) -> String {
    let (mut o, mut tag) = (String::new(), false);
    for c in t.chars() { match c { '<' => tag = true, '>' if tag => tag = false, _ if !tag => o.push(c), _ => {} } }
    for (a, b) in [("&nbsp;", " "), ("&quot;", "\""), ("&#39;", "'"), ("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")] { o = o.replace(a, b); } o.trim().into()
}
/// "S2 E5 · Name" as numbers.
pub fn place(sub: &str) -> Option<(i64, i64)> { let mut p = sub.split_whitespace(); Some((p.next()?.strip_prefix('S')?.parse().ok()?, p.next()?.strip_prefix('E')?.parse().ok()?)) }
/// Under which name a text is kept: a title by its number, an episode by its place in the series.
fn key(i: &Item) -> Option<String> {
    let l = lang::code();
    match i.kind { Kind::Movie | Kind::Series if !i.clip => Some(format!("{l}/{}", i.id)), Kind::Episode if !i.series.is_empty() => place(&i.sub).map(|(s, e)| format!("{l}/{}/{s}/{e}", i.series)), _ => None }
}
/// What a job fetches: the title itself, or all episodes of a series at once.
fn job(i: &Item) -> String { format!("{}/{}", lang::code(), if i.kind == Kind::Episode { &i.series } else { &i.id }) + if i.kind == Kind::Episode { "/all" } else { "" } }

impl Client {
    /// The text of a film or series in another language.
    fn told(&self, i: &Item, lang: &str) -> Result<String, String> {
        let known = |i: &Item| !i.tmdb_id.is_empty() || !i.imdb.is_empty();
        let more; let i = if known(i) { i } else { more = self.details(&i.id)?; &more }; if !known(i) { return Ok(String::new()); }
        let mut ids = json!({}); if !i.tmdb_id.is_empty() { ids["Tmdb"] = json!(i.tmdb_id); } if !i.imdb.is_empty() { ids["Imdb"] = json!(i.imdb); }
        let v = self.post(&format!("/Items/RemoteSearch/{}", if i.kind == Kind::Series { "Series" } else { "Movie" }), &json!({ "SearchInfo": { "Name": i.title, "ProviderIds": ids, "MetadataLanguage": lang }, "SearchProviderName": "TheMovieDb", "IncludeDisabledProviders": true }))?;
        // Only the very title: a search by name could find another one.
        Ok(v.as_array().into_iter().flatten().find(|r| i.tmdb_id.is_empty() || r["ProviderIds"]["Tmdb"] == i.tmdb_id.as_str()).map(|r| s(r, "Overview").trim().to_string()).unwrap_or_default())
    }
}
/// Texts under the names they are kept by, from (season, number, text).
fn named(l: impl Iterator<Item = (Option<i64>, Option<i64>, String)>, lang: &str, series: &str) -> Vec<(String, String)> {
    l.filter_map(|(s, n, t)| { let t = plain(&t); (!t.is_empty()).then_some(())?; Some((format!("{lang}/{series}/{}/{}", s?, n?), t)) }).collect()
}
fn from_tvmaze(imdb: &str, series: &str) -> Result<Vec<(String, String)>, String> {
    if imdb.len() < 4 || !imdb.starts_with("tt") || !imdb[2..].bytes().all(|b| b.is_ascii_digit()) { return Ok(vec![]); }
    let show = web::json(&format!("https://api.tvmaze.com/lookup/shows?imdb={imdb}"))?["id"].as_i64().ok_or("no such series")?;
    Ok(tvmaze(&web::json(&format!("https://api.tvmaze.com/shows/{show}/episodes"))?, series))
}
fn tvmaze(v: &Value, series: &str) -> Vec<(String, String)> { named(v.as_array().into_iter().flatten().map(|e| (e["season"].as_i64(), e["number"].as_i64(), s(e, "summary"))), "en", series) }
fn ask(q: String) -> Result<Value, String> { serde_json::from_slice(&web::call("https://apis.justwatch.com/graphql", None, Some(&json!({ "query": q }).to_string()), 12)?).map_err(|e| e.to_string()) }
/// Where JustWatch keeps a series.
fn at_justwatch(show: &Item, lang: &str) -> Result<Option<Value>, String> {
    let land = lang::land();
    let v = ask(format!("query{{popularTitles(country:{land},first:8,filter:{{objectTypes:[SHOW],searchQuery:{}}}){{edges{{node{{id content(country:{land},language:\"{lang}\"){{externalIds{{tmdbId imdbId}}}}}}}}}}}}", json!(show.title)))?;
    // The very series, not one of a similar name.
    let same = |e: &Value| { let x = &e["node"]["content"]["externalIds"]; (!show.tmdb_id.is_empty() && x["tmdbId"] == show.tmdb_id.as_str()) || (!show.imdb.is_empty() && x["imdbId"] == show.imdb.as_str()) };
    Ok(v["data"]["popularTitles"]["edges"].as_array().into_iter().flatten().find(|e| same(e)).map(|e| e["node"]["id"].clone()))
}
fn from_justwatch(show: &Item, lang: &str, series: &str) -> Result<Vec<(String, String)>, String> {
    let land = lang::land(); let Some(id) = at_justwatch(show, lang)? else { return Ok(vec![]) };
    Ok(justwatch(&ask(format!("query{{node(id:{id}){{... on Show{{seasons{{episodes{{content(country:{land},language:\"{lang}\"){{seasonNumber episodeNumber shortDescription}}}}}}}}}}}}"))?, lang, series))
}
/// Names and plots of all episodes by season and number, in the language of the app.
pub fn names(show: &Item) -> Result<HashMap<(i64, i64), (String, String)>, String> {
    let (land, lang) = (lang::land(), lang::code()); let Some(id) = at_justwatch(show, lang)? else { return Ok(HashMap::new()) };
    let v = ask(format!("query{{node(id:{id}){{... on Show{{seasons{{episodes{{content(country:{land},language:\"{lang}\"){{title seasonNumber episodeNumber shortDescription}}}}}}}}}}}}"))?;
    Ok(v["data"]["node"]["seasons"].as_array().into_iter().flatten().flat_map(|x| x["episodes"].as_array().into_iter().flatten()).map(|e| &e["content"]).filter_map(|c| Some(((c["seasonNumber"].as_i64()?, c["episodeNumber"].as_i64()?), (s(c, "title"), plain(&s(c, "shortDescription")))))).collect())
}
fn justwatch(v: &Value, lang: &str, series: &str) -> Vec<(String, String)> {
    let l = v["data"]["node"]["seasons"].as_array().into_iter().flatten().flat_map(|x| x["episodes"].as_array().into_iter().flatten()).map(|e| &e["content"]);
    named(l.map(|c| (c["seasonNumber"].as_i64(), c["episodeNumber"].as_i64(), s(c, "shortDescription"))), lang, series)
}
/// All episodes of a series at once.
fn episodes(c: &Client, series: &str, lang: &str) -> Result<Vec<(String, String)>, String> {
    let show = c.details(series)?; let l = from_justwatch(&show, lang, series);
    match l { Ok(ref x) if !x.is_empty() => l, _ if lang == "en" => from_tvmaze(&show.imdb, series), _ => l }
}

#[derive(Default)]
pub struct Told { texts: HashMap<String, String>, asked: HashMap<String, (Instant, bool)>, born: HashMap<String, Instant>, at: PathBuf }
impl Told {
    pub fn load(at: PathBuf) -> Self { let texts = std::fs::read(&at).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); Told { texts, at, ..Default::default() } }
    /// Takes over what a job brought; without a text the one of the server stays.
    pub fn take(&mut self, job: String, l: Option<Vec<(String, String)>>) {
        if let Some(a) = self.asked.get_mut(&job) { a.1 = true; } let Some(l) = l else { return };
        if self.texts.len() + l.len() > 6000 { self.texts.clear(); }
        for (k, t) in l { self.born.insert(k.clone(), Instant::now()); self.texts.insert(k, t); }
        if let Ok(b) = serde_json::to_vec(&self.texts) { let new = self.at.with_extension("new"); if std::fs::write(&new, b).and_then(|_| std::fs::rename(&new, &self.at)).is_err() { log!("texts not saved"); } }
    }
    /// The kept text without asking for it.
    pub fn have(&self, i: &Item) -> Option<&str> { if tongue(&i.overview) == Some(lang::now()) { return None; } self.texts.get(&key(i)?).map(String::as_str).filter(|t| !t.is_empty()) }
}
impl App {
    /// The card with the plot further down a page follows.
    pub fn tell_cards(&mut self) {
        for p in &mut self.over { let Some(h) = &p.head else { continue }; let Some(t) = self.told.have(h) else { continue };
            for x in p.rows.iter_mut().flat_map(|r| &mut r.items).filter(|x| x.kind == Kind::About && x.overview == h.overview) { x.overview = t.into(); x.sub.clear(); }
        }
    }
    /// What a title is about in the language of the app, and how far it has faded in. Empty for the moment it is looked up.
    pub fn told(&mut self, i: &Item) -> (String, f32) {
        let own = (i.overview.clone(), 1.0); let Some(k) = key(i) else { return own };
        if tongue(&i.overview) == Some(lang::now()) { return own; }
        if let Some(t) = self.told.texts.get(&k) {
            let a = self.told.born.get(&k).map_or(1.0, |t| since(*t, 0.3)); if a < 1.0 { self.moving = true; }
            return if t.is_empty() { (own.0, a) } else { (t.clone(), a) };
        }
        let job = job(i);
        if let Some((at, done)) = self.told.asked.get(&job) { if *done || at.elapsed() > Duration::from_millis(2500) { return own; } self.moving = true; return (String::new(), 0.0); }
        self.moving = true;
        // Passing by is not looking at it.
        if self.focus_at.elapsed() < Duration::from_millis(180) { return (String::new(), 0.0); }
        self.told.asked.insert(job.clone(), (Instant::now(), false));
        let i = i.clone(); let code = lang::code();
        self.fetch(move |c| { let l = if i.kind == Kind::Episode { episodes(c, &i.series, code) } else { c.told(&i, code).map(|t| vec![(k, t)]) }; Ok(Msg::Told(job, l.map_err(|e| log!("texts: {e}")).ok())) });
        (String::new(), 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn languages() {
        for (n, t) in ["Man schreibt das Jahr 2019. Den Replikanten ist bei Todesstrafe die Rückkehr zur Erde verboten.", "A chemistry teacher is diagnosed with cancer and given a prognosis of two years.", "La Terre est surpeuplée et l’humanité est partie coloniser l’espace. Les nouveaux colons sont assistés.",
            "Un profesor de química con cáncer se asocia con un exalumno para asegurar el futuro de su familia.", "Un insegnante di chimica scopre di avere il cancro e decide di produrre droga per la sua famiglia.", "Een leraar scheikunde krijgt te horen dat hij kanker heeft en gaat met een oud-leerling drugs maken voor zijn gezin."].iter().enumerate() { assert_eq!(tongue(t), Some(n), "{t}"); }
        assert_eq!((tongue(""), tongue("Alien")), (None, None));
    }
    #[test] fn episode_texts() {
        assert_eq!((place("S2 E5 · Name"), place("Name")), (Some((2, 5)), None));
        let l = tvmaze(&json!([{ "season": 1, "number": 2, "summary": "<p>Tom &amp; <b>Eva</b> meet.</p>" }, { "season": 1, "number": null, "summary": "x" }, { "season": 1, "number": 3, "summary": null }]), "s");
        assert_eq!(l, [("en/s/1/2".to_string(), "Tom & Eva meet.".to_string())]);
        let v = json!({ "data": { "node": { "seasons": [{ "episodes": [{ "content": { "seasonNumber": 1, "episodeNumber": 2, "shortDescription": "Salut." } }, { "content": { "seasonNumber": 1, "episodeNumber": 3, "shortDescription": null } }] }, { "episodes": [{ "content": { "seasonNumber": 2, "episodeNumber": 1, "shortDescription": "Fin." } }] }] } } });
        assert_eq!(justwatch(&v, "fr", "s"), [("fr/s/1/2".to_string(), "Salut.".to_string()), ("fr/s/2/1".into(), "Fin.".into())]);
    }
}
