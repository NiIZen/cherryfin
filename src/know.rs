//! Knowledge for a pause: how and where a film was made, from the Wikipedia in the language of the app. Parts that tell the story are left out.
use crate::{lang::{self, tr}, dl::*, gfx::{DIM, WHITE}, jellyfin::*, log, motion::ramp, settings::{on, K}, ui::{box_at, fade}, web, App, Msg, LEFT};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Fact { pub about: String, pub text: String }
/// Facts of the running title and since when it stands still.
#[derive(Default)]
pub struct Know { pub id: String, pub facts: Vec<Fact>, pub since: Option<Instant>, begun: usize, shown: usize }
const EACH: u64 = 14;

/// Headings worth reading, and those that would give something away.
const GOOD: [&[&str]; 6] = [
    &["produktion", "hintergr", "dreh", "entsteh", "trivia", "wissenswert", "kamera", "effekt", "kostüm", "musik", "besetzung", "casting", "stunt", "ausstattung", "veröffentlichung", "anekdote"],
    &["production", "filming", "development", "background", "trivia", "photography", "cinematography", "effects", "costume", "music", "score", "soundtrack", "casting", "stunt", "design", "animation", "writing", "release", "locations", "conception"],
    &["production", "tournage", "genèse", "développement", "contexte", "anecdote", "autour du film", "autour de la série", "photographie", "effets", "costume", "musique", "bande originale", "casting", "cascade", "décor", "lieux", "animation", "sortie", "distribution des rôles"],
    &["producción", "rodaje", "filmación", "desarrollo", "trasfondo", "curiosidades", "anécdotas", "fotografía", "efectos", "vestuario", "música", "banda sonora", "casting", "reparto", "localizaciones", "diseño", "animación", "estreno", "lanzamiento"],
    &["produzione", "riprese", "sviluppo", "curiosità", "fotografia", "effetti", "costumi", "musica", "colonna sonora", "casting", "scenografia", "location", "animazione", "distribuzione", "ideazione", "realizzazione"],
    &["productie", "opname", "achtergrond", "ontwikkeling", "totstandkoming", "trivia", "wetenswaardig", "camera", "effecten", "kostuum", "muziek", "casting", "rolverdeling", "stunt", "locatie", "animatie", "uitgave", "première"],
];
const BAD: [&[&str]; 6] = [
    &["handlung", "inhalt", "ende", "analyse", "interpret", "themen", "motiv", "figur", "episoden", "kritik", "rezeption", "fortsetzung", "literatur", "weblink", "einzelnachweis"],
    &["plot", "synopsis", "premise", "summary", "story", "ending", "analysis", "interpret", "theme", "character", "episode", "reception", "critic", "sequel", "legacy", "reference", "see also", "external", "further reading", "notes", "bibliography"],
    &["synopsis", "résumé", "intrigue", "histoire", "dénouement", "fin du film", "analyse", "interprét", "thème", "personnage", "épisode", "accueil", "critique", "suite", "références", "notes", "liens externes", "bibliographie", "voir aussi"],
    &["argumento", "sinopsis", "trama", "final", "análisis", "interpret", "temas", "personaje", "episodio", "recepción", "crítica", "secuela", "referencias", "notas", "enlaces", "bibliografía", "véase"],
    &["trama", "sinossi", "finale", "analisi", "interpret", "temi", "personagg", "episodi", "accoglienza", "critica", "sequel", "note", "bibliografia", "collegamenti", "voci correlate"],
    &["verhaal", "plot", "synopsis", "inhoud", "einde", "analyse", "interpret", "thema", "personage", "aflevering", "ontvangst", "kritiek", "vervolg", "referentie", "bronnen", "noten", "externe link", "zie ook"],
];
const SPOILER: [&[&str]; 6] = [
    &["am ende", "am schluss", "abschluss der", "ende des films", "filmende", "schlussszene", "schlusssequenz", "finale", "stirbt", "sterben", "gestorben ist", "getötet", "tötet", "ermordet", "mörder", "überlebt", "tod des", "tod der", "tod von", "auflösung", "wendung", "verrät", "opfert", "im letzten drittel"],
    &["at the end", "in the end", "ending", "final scene", "final sequence", "final battle", "last scene", "climax", "finale", "dies", "dying", "death of", "killed", "kills", "murder", "survive", "twist", "reveal", "betray", "sacrifice", "resurrect"],
    &["à la fin", "fin du film", "scène finale", "dernière scène", "séquence finale", "dénouement", "meurt", "mourir", "mort de", "mort du", "tué", "tuer", "assassin", "meurtr", "survit", "survivre", "retournement", "révèle", "révélation", "trahi", "sacrifi"],
    &["al final", "final de la película", "escena final", "última escena", "secuencia final", "desenlace", "muere", "morir", "muerte de", "muerte del", "asesin", "mata a", "matar", "sobreviv", "giro", "revela", "traicion", "sacrific"],
    &["alla fine", "fine del film", "finale", "scena finale", "ultima scena", "muore", "morire", "morte di", "morte del", "uccid", "uccis", "assassin", "omicid", "sopravviv", "colpo di scena", "rivela", "tradi", "sacrific"],
    &["aan het einde", "op het einde", "einde van de film", "slotscène", "laatste scène", "finale", "ontknoping", "sterft", "sterven", "dood van", "gedood", "doodt", "vermoord", "moord", "overleeft", "wending", "onthul", "verraad", "offert"],
];

/// Sentences; a full stop after a number or an abbreviation does not end one.
fn sentences(t: &str) -> Vec<String> {
    let c: Vec<char> = t.chars().collect(); let (mut out, mut from) = (vec![], 0);
    for n in 0..c.len() {
        if !matches!(c[n], '.' | '!' | '?') || (n + 1 < c.len() && c[n + 1] != ' ') { continue; }
        let word: String = c[from..n].iter().rev().take_while(|x| x.is_alphanumeric()).collect::<Vec<_>>().into_iter().rev().collect();
        let next = c.get(n + 2).copied(); let go = c[n] == '.' && (word.chars().all(|x| x.is_ascii_digit()) && word.len() < 4 || word.chars().count() < 3 || matches!(word.as_str(), "bzw" | "usw" | "etc" | "Mio" | "Mrd" | "evtl" | "sog" | "Prof" | "Abs" | "ital" | "engl" | "orig" | "Mrs" | "approx" | "vol" | "env" | "núm" | "sig" | "nr" | "bijv" | "resp") || next.is_some_and(|x| x.is_lowercase()));
        if go && n + 1 < c.len() { continue; }
        out.push(c[from..=n].iter().collect::<String>().trim().to_string()); from = n + 1;
    }
    let rest: String = c[from.min(c.len())..].iter().collect(); if !rest.trim().is_empty() { out.push(rest.trim().into()); } out
}
/// Cuts an article into short facts.
pub fn facts(article: &str, lang: usize) -> Vec<Fact> {
    // Level by level: a bad heading spoils what stands below it.
    let mut path: Vec<(usize, String, bool, bool)> = vec![]; let mut out: Vec<Fact> = vec![];
    for l in article.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if l.starts_with("==") && l.ends_with("==") {
            let depth = l.chars().take_while(|c| *c == '=').count(); let name = l.trim_matches('=').trim().to_string(); let low = name.to_lowercase();
            path.retain(|p| p.0 < depth); path.push((depth, name, GOOD[lang].iter().any(|w| low.contains(w)), BAD[lang].iter().any(|w| low.contains(w)))); continue;
        }
        if !path.iter().any(|p| p.2) || path.iter().any(|p| p.3) { continue; }
        // Lists of names, tables and formulas make no sentence.
        if l.chars().count() < 60 || !l.ends_with(['.', '!', '?', '“', '”', '"', '»', ')']) || l.contains("{\\") { continue; }
        let about = path.last().map(|p| p.1.clone()).unwrap_or_default(); let mut now = String::new();
        let mut put = |t: &mut String| { let x = std::mem::take(t); if x.chars().count() >= 60 { out.push(Fact { about: about.clone(), text: x }); } };
        for s in sentences(l) {
            let low = s.to_lowercase(); if s.chars().count() > 330 || SPOILER[lang].iter().any(|w| low.contains(w)) { put(&mut now); continue; }
            if now.chars().count() + s.chars().count() > 300 { put(&mut now); } if !now.is_empty() { now.push(' '); } now += &s;
        }
        put(&mut now);
    }
    out.truncate(60); out
}
/// The article about a title, found by its IMDb number.
fn article(imdb: &str) -> Result<String, String> {
    let a = "format=json&formatversion=2"; let c = lang::code(); let site = format!("{c}wiki");
    let v = web::json(&format!("https://www.wikidata.org/w/api.php?action=query&list=search&srsearch=haswbstatement:P345={imdb}&srlimit=1&{a}"))?;
    let q = v["query"]["search"][0]["title"].as_str().filter(|q| q.starts_with('Q')).ok_or("kein Eintrag")?.to_string();
    let v = web::json(&format!("https://www.wikidata.org/w/api.php?action=wbgetentities&ids={q}&props=sitelinks&sitefilter={c}wiki&{a}"))?;
    let t = v["entities"][&q]["sitelinks"][&site]["title"].as_str().ok_or("kein Artikel in dieser Sprache")?.to_string();
    let v = web::json(&format!("https://{c}.wikipedia.org/w/api.php?action=query&prop=extracts&explaintext=1&redirects=1&titles={}&{a}", encode(&t)))?;
    v["query"]["pages"][0]["extract"].as_str().map(String::from).ok_or("leerer Artikel".into())
}
impl App {
    /// Looks up the running title once it plays.
    pub fn know_fetch(&mut self) {
        let Some(p) = self.player.as_ref().filter(|p| !p.item.source.is_empty() && !p.item.clip) else { return }; if !on(K::Facts) || crate::settings::kids() || self.know.id == p.item.id { return; }
        let id = p.item.id.clone(); self.know = Know { id: id.clone(), ..Know::default() };
        // Rows on the start page come without numbers; the index has them.
        let about = if p.item.kind == Kind::Episode { &p.item.series } else { &p.item.id }; let known = self.index.items.iter().find(|i| &i.id == about).map(|i| i.imdb.clone()).filter(|t| !t.is_empty());
        let imdb = known.unwrap_or_else(|| if p.item.kind == Kind::Episode { String::new() } else { p.item.imdb.clone() });
        if !imdb.starts_with("tt") || !imdb.bytes().all(|b| b.is_ascii_alphanumeric()) { return; }
        let tx = self.tx.clone();
        std::thread::spawn(move || { let t = Instant::now(); let mut r = article(&imdb); if r.as_ref().is_err_and(|e| e == "HTTP 429") { std::thread::sleep(Duration::from_secs(8)); r = article(&imdb); }
            match r { Ok(a) => { let l = facts(&a, lang::now()); log!("{} facts in {:?}", l.len(), t.elapsed()); let _ = tx.send(Msg::Facts(id, l)); } Err(e) => log!("facts: {e}") } });
    }
    pub fn know_came(&mut self, id: String, l: Vec<Fact>) { if self.know.id == id { self.know.begun = self.stamp as usize % l.len().max(1); self.know.facts = l; } }
    /// Notices a pause and turns the page; true when something has to be drawn.
    pub fn know_tick(&mut self) -> bool {
        let still = self.player.as_ref().is_some_and(|p| p.paused && p.started && !p.scrubbing());
        if !still { if self.know.since.take().is_some() { self.know.begun += self.know.shown + 1; self.know.shown = 0; } return false; }
        let t = *self.know.since.get_or_insert_with(Instant::now); if self.know.facts.is_empty() { return false; }
        // The first appears after a moment; a short pause stays quiet.
        let n = t.elapsed().saturating_sub(Duration::from_millis(1200)); let shown = (n.as_secs() / EACH) as usize; let turn = shown != self.know.shown; self.know.shown = shown;
        turn || (t.elapsed() > Duration::from_millis(1200) && n.as_millis() as u64 % (EACH * 1000) < 600)
    }
    /// The fact on screen; false when there is none, so something else may stand there.
    pub fn draw_fact(&mut self, bottom: i32, a: f32) -> bool {
        let (Some(t), n) = (self.know.since, self.know.facts.len()) else { return false }; if n == 0 { return false; }
        let run = t.elapsed().as_secs_f32() - 1.2; if run <= 0.0 { return true; }
        let f = self.know.facts[(self.know.begun + self.know.shown) % n].clone(); let e = ramp(run % EACH as f32, 0.0, 0.5) * a; if run % (EACH as f32) < 0.5 { self.moving = true; }
        let w = 1080; let h = self.g.block(&f.text, 0, 0, 28, w - 72, None).min(260); let tall = h + 104;
        let d = box_at(LEFT, bottom - tall, w, tall); self.g.pane(d, 28, Color { r: 24, g: 24, b: 28, a: 225 }, e);
        let head = self.g.cut(&f.about, 23, true, 640); let x = self.g.print(tr("Gut zu wissen"), d.x + 36, d.y + 26, 23, true, fade(crate::settings::accent(), e), 0); self.g.print(&format!("  ·  {head}"), d.x + 36 + x, d.y + 26, 23, true, fade(DIM, e), 0);
        self.g.print("Wikipedia, CC BY-SA", d.x + w - 36, d.y + 28, 19, false, fade(DIM, 0.8 * e), 2);
        self.g.paragraph(&f.text, d.x + 36, d.y + 68, 28, w - 72, 268, fade(WHITE, 0.95 * e)); true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TEXT: &str = "Matrix ist ein Film aus dem Jahr 1999, der hier in der Einleitung beschrieben wird und nicht zählt.\n\n== Handlung ==\nNeo ist ein Programmierer, der am Tag arbeitet und in der Nacht Dinge tut, die niemand wissen darf.\n=== Produktion der Maschinen ===\nDie Maschinen bauen sich eine Welt, in der alle Menschen schlafen und nichts davon ahnen sollen.\n== Produktion ==\n=== Dreharbeiten ===\nDie Dreharbeiten begannen am 5. Mai 1998 in Sydney und dauerten insgesamt 118 Tage. Am Ende des Films stirbt jemand, was hier niemand lesen will. Viele Szenen entstanden z. B. auf Dächern in der Innenstadt, die später abgerissen wurden.\nKurz.\n== Kritik ==\nDie Kritik lobte den Film für seine Bilder, seine Musik und die Idee, die hinter allem steht.";
    #[test] fn without_the_story() {
        let l = facts(TEXT, 0); assert_eq!(l.iter().map(|f| f.text.as_str()).collect::<Vec<_>>(), ["Die Dreharbeiten begannen am 5. Mai 1998 in Sydney und dauerten insgesamt 118 Tage.", "Viele Szenen entstanden z. B. auf Dächern in der Innenstadt, die später abgerissen wurden."]); assert_eq!(l[0].about, "Dreharbeiten");
    }
    #[test] fn in_english() {
        let l = facts("== Plot ==\nA man works at a desk by day and does things at night that nobody is allowed to know about.\n== Production ==\n=== Filming ===\nPrincipal photography began in March 1998 and lasted 118 days in and around Sydney. The hero is killed on a roof that was built on a stage for that one scene alone.", 1);
        assert_eq!(l.iter().map(|f| (f.about.as_str(), f.text.as_str())).collect::<Vec<_>>(), [("Filming", "Principal photography began in March 1998 and lasted 118 days in and around Sydney.")]);
    }
    #[test] fn sentence_ends() { assert_eq!(sentences("Er kam am 3. Mai. Dann ging er! Das war 1999. Schluss"), ["Er kam am 3. Mai.", "Dann ging er!", "Das war 1999.", "Schluss"]); }
}
