//! Instant title search over the whole library: word starts, initials, small typing mistakes, umlauts either way.
use crate::jellyfin::Item;

/// Lower case without accents and punctuation; "ue" and "ü" both become "u".
pub fn fold(t: &str) -> String {
    let mut o = String::with_capacity(t.len());
    for c in t.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à'..='å' | 'ā' | 'ă' | 'ą' => 'a', 'ç' | 'ć' | 'č' => 'c', 'ď' | 'đ' => 'd', 'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e', 'ğ' => 'g', 'ì'..='ï' | 'ī' | 'ı' => 'i', 'ł' => 'l', 'ñ' | 'ń' | 'ň' => 'n',
            'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o', 'ř' => 'r', 'ś' | 'ş' | 'š' | 'ș' => 's', 'ţ' | 'ť' | 'ț' => 't', 'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u', 'ý' | 'ÿ' => 'y', 'ź' | 'ż' | 'ž' => 'z',
            'ß' => { o.push_str("ss"); continue; } 'æ' => 'a', 'œ' => 'o', '\'' | '’' | '.' => continue,
            c if c.is_alphanumeric() => c, _ => ' ',
        };
        if c == ' ' && (o.is_empty() || o.ends_with(' ')) { continue; }
        o.push(c);
    }
    o.replace("ae", "a").replace("oe", "o").replace("ue", "u")
}
/// Whether `a` is a beginning of `b`, give or take `max` mistakes.
fn near(a: &[char], b: &[char], max: usize) -> bool {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut last = row[0]; row[0] = i + 1;
        for (j, y) in b.iter().enumerate() { let up = row[j + 1]; row[j + 1] = (last + (x != y) as usize).min(up + 1).min(row[j] + 1); last = up; }
    }
    row.iter().min().is_some_and(|m| *m <= max)
}
/// Lower is better; `None` is no match. Both sides folded.
fn rank(q: &str, t: &str, mistakes: bool) -> Option<u8> {
    if q.trim().is_empty() { return None; }
    if t.starts_with(q) { return Some(0); }
    if t.match_indices(q).any(|(n, _)| t[..n].ends_with(' ')) { return Some(1); }
    let words: Vec<&str> = t.split(' ').collect();
    if q.split_whitespace().all(|w| words.iter().any(|x| x.starts_with(w))) && !q.ends_with(' ') { return Some(2); }
    if !mistakes { return None; }
    let plain: String = q.split(' ').collect();
    if plain.len() >= 2 && words.iter().filter_map(|w| w.chars().next()).collect::<String>().starts_with(&plain) { return Some(3); }
    if plain.len() >= 3 && t.split(' ').collect::<String>().contains(&plain) { return Some(4); }
    let c: Vec<char> = q.trim().chars().collect();
    if c.len() < 4 { return None; }
    let max = if c.len() >= 8 { 2 } else { 1 };
    let starts = std::iter::once(0).chain(t.match_indices(' ').map(|x| x.0 + 1));
    starts.into_iter().any(|n| near(&c, &t[n..].chars().take(c.len() + max).collect::<Vec<_>>(), max)).then_some(5)
}

#[derive(Default)]
pub struct Index { pub items: Vec<Item>, names: Vec<[String; 2]> }
impl Index {
    pub fn new(items: Vec<Item>) -> Self { Index { names: items.iter().map(|i| [fold(&i.title), fold(&i.other)]).collect(), items } }
    fn best(&self, n: usize, q: &str, mistakes: bool) -> Option<u8> { self.names[n].iter().filter(|t| !t.is_empty()).filter_map(|t| rank(q, t, mistakes)).min() }
    pub fn find(&self, text: &str) -> Vec<Item> {
        let q = fold(text);
        let mut l: Vec<_> = (0..self.items.len()).filter_map(|n| Some((self.best(n, &q, true)?, n))).collect();
        // Guesses only when nothing fits properly.
        if l.iter().any(|x| x.0 < 5) { l.retain(|x| x.0 < 5); }
        l.sort(); l.truncate(60);
        l.into_iter().map(|x| self.items[x.1].clone()).collect()
    }
    /// For every key whether typing it still leads to a title. All of them can be typed all the same: people, episodes and lines
    /// from films are only known to the server.
    pub fn useful(&self, text: &str, keys: &str) -> Vec<bool> {
        if self.items.is_empty() { return vec![true; keys.chars().count()]; }
        keys.chars().map(|c| match c {
            '<' => !text.is_empty(), ' ' if text.is_empty() => false,
            c => { let q = fold(&format!("{text}{c}")); let q = if c == ' ' { fold(text) + " " } else { q }; (0..self.items.len()).any(|n| self.best(n, &q, false).is_some()) }
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn index() -> Index { Index::new(["Der Herr der Ringe: Die Gefährten", "Conjuring 2", "Ziemlich beste Freunde", "Zurück in die Zukunft", "München", "Ringe der Macht", "Spider-Man: No Way Home", "S.W.A.T."].iter().map(|t| Item { title: t.to_string(), other: if t.starts_with("Zur") { "Back to the Future".into() } else { String::new() }, ..Item::default() }).collect()) }
    fn first(t: &str) -> String { index().find(t).first().map_or(String::new(), |i| i.title.clone()) }
    #[test] fn finds_titles() {
        for (q, t) in [("ring", "Ringe der Macht"), ("herr ringe", "Der Herr der Ringe: Die Gefährten"), ("ddr", ""), ("dhdr", "Der Herr der Ringe: Die Gefährten"), ("conjurng", "Conjuring 2"), ("muenchen", "München"), ("munch", "München"),
            ("zuruck", "Zurück in die Zukunft"), ("back to", "Zurück in die Zukunft"), ("spiderman", "Spider-Man: No Way Home"), ("swat", "S.W.A.T."), ("freunde", "Ziemlich beste Freunde"), ("frounde", "Ziemlich beste Freunde"), ("", ""), ("xyz", "")] { assert_eq!(first(q), t, "{q}"); }
        assert_eq!(index().find("ringe").len(), 2);
    }
    #[test] fn dims_dead_keys() {
        assert_eq!(index().useful("con", "jax<"), [true, false, false, true]);
        assert_eq!(index().useful("", "cq <"), [true, false, false, false]);
        assert_eq!(index().useful("der", " h"), [true, false]);
        assert_eq!(index().useful("der h", "xe "), [false, true, false]);
        // It goes on after several words, too.
        assert_eq!(index().useful("herr der ", "arx"), [false, true, false]); assert_eq!(index().useful("herr der ri", "nxe"), [true, false, false]); assert_eq!(index().useful("herr der ringe", " xs"), [true, false, false]);
    }
}
