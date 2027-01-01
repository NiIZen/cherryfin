//! Everything the server knows about a title, as cards below its detail page and in full when opened.
use crate::lang::{tf, tr};
use crate::{dl::Rect, jellyfin::{s, sound, Item, Kind}, motion::Spring};
use serde_json::Value;

/// The card opened in full; it stays around while folding up.
#[derive(Default)]
pub struct Sheet { pub item: Option<Item>, pub on: bool, pub from: Rect, pub open: Spring, pub y: Spring, pub to: f32, pub max: f32 }

pub const MONTHS: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
/// "2003-06-05T…" as "5. Juni 2003".
pub fn date(t: &str) -> String {
    let n: Vec<usize> = t.split('T').next().unwrap_or("").split('-').filter_map(|x| x.parse().ok()).collect();
    match n[..] { [y, m @ 1..=12, d] if y > 1 => tf("{}. {} {}", &[&d, &tr(MONTHS[m - 1]), &y]), _ => String::new() }
}
fn country(t: &str) -> &str { match t {
    "United States of America" | "United States" | "US" => "USA", "Germany" => tr("Deutschland"), "United Kingdom" => tr("Großbritannien"), "France" => tr("Frankreich"), "Italy" => tr("Italien"), "Spain" => tr("Spanien"), "Austria" => tr("Österreich"),
    "Switzerland" => tr("Schweiz"), "Canada" => tr("Kanada"), "Australia" => tr("Australien"), "New Zealand" => tr("Neuseeland"), "South Korea" => tr("Südkorea"), "China" => tr("China"), "Hong Kong" => tr("Hongkong"), "India" => tr("Indien"), "Ireland" => tr("Irland"),
    "Belgium" => tr("Belgien"), "Netherlands" => tr("Niederlande"), "Denmark" => tr("Dänemark"), "Sweden" => tr("Schweden"), "Norway" => tr("Norwegen"), "Finland" => tr("Finnland"), "Poland" => tr("Polen"), "Czech Republic" => tr("Tschechien"), "Hungary" => tr("Ungarn"),
    "Mexico" => tr("Mexiko"), "Brazil" => tr("Brasilien"), "South Africa" => tr("Südafrika"), "Russia" => tr("Russland"), "Turkey" => tr("Türkei"), "Iceland" => tr("Island"), "Romania" => tr("Rumänien"), "Bulgaria" => tr("Bulgarien"), t => t } }
fn decimal(x: f64, n: usize) -> String { crate::lang::decimal(&format!("{x:.n$}")) }
fn bytes(n: i64) -> String { let g = n as f64 / 1e9; if g >= 1.0 { decimal(g, 1) + " GB" } else { format!("{} MB", n / 1_000_000) } }
fn length(ticks: i64) -> String { let m = ticks / 600_000_000; match m { 0 => String::new(), 1..=59 => tf("{} Min.", &[&m]), _ => tf("{} Std. {} Min.", &[&(m / 60), &(m % 60)]) } }
fn list(v: &Value, key: &str) -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|x| if key.is_empty() { x.as_str() } else { x[key].as_str() }).map(String::from).collect() }

/// The file in a few lines, for the display over a film.
pub fn brief(v: &Value) -> Vec<(&'static str, String)> {
    let src = &v["MediaSources"][0];
    let Some(x) = src["MediaStreams"].as_array().into_iter().flatten().find(|x| x["Type"] == "Video") else { return vec![] };
    let n = |k: &str| x[k].as_i64().unwrap_or(0);
    let line = |l: Vec<String>| l.into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("  ·  ");
    vec![
        (tr("Video"), line(vec![codec(x), if n("Width") > 0 { format!("{} × {}", n("Width"), n("Height")) } else { String::new() }, rate(x)])), (tr("Bild"), range(x)),
        (tr("Datei"), line(vec![s(src, "Container").split(',').next().unwrap_or("").to_uppercase(), src["Bitrate"].as_i64().filter(|n| *n > 0).map(|b| decimal(b as f64 / 1e6, 1) + " Mbit/s").unwrap_or_default(), src["Size"].as_i64().filter(|n| *n > 0).map(bytes).unwrap_or_default()])),
    ].into_iter().filter(|x| !x.1.is_empty()).collect()
}
fn codec(x: &Value) -> String {
    let c = match s(x, "Codec").to_lowercase().as_str() { "hevc" => "HEVC (H.265)".to_string(), "h264" => "AVC (H.264)".into(), c => c.to_uppercase() };
    match x["BitDepth"].as_i64() { Some(b @ 1..) if !c.is_empty() => format!("{c}, {b} Bit"), _ => c }
}
fn range(x: &Value) -> String { match s(x, "VideoRangeType").as_str() { "" | "Unknown" => String::new(), "SDR" => "Standard (SDR)".into(), r if r.starts_with("DOVI") => "Dolby Vision".into(), "HDR10Plus" => "HDR10+".into(), r => r.to_string() } }
fn rate(x: &Value) -> String { x["RealFrameRate"].as_f64().or(x["AverageFrameRate"].as_f64()).map(|f| if (f - f.round()).abs() < 0.005 { tf("{} Bilder/s", &[&format!("{:.0}", f)]) } else { decimal(f, 3) + tr(" Bilder/s") }).unwrap_or_default() }

/// `v` is the title, `file` what plays (the next episode of a series), `count` seasons and episodes.
pub fn cards(v: &Value, file: &Value, count: (usize, usize)) -> Vec<Item> {
    let crew = |t: &str| { let mut l: Vec<String> = vec![]; for p in v["People"].as_array().into_iter().flatten().filter(|p| p["Type"] == t) { let n = s(p, "Name"); if !l.contains(&n) { l.push(n); } } l.join(", ") };
    let series = v["Type"] == "Series";
    let other = Some(s(v, "OriginalTitle")).filter(|o| *o != s(v, "Name")).unwrap_or_default();
    let plural = |n: usize, one: &str, more: &str| if n == 0 { String::new() } else { format!("{n} {}", if n == 1 { one } else { more }) };
    let year = v["ProductionYear"].as_i64().map(|y| y.to_string()).unwrap_or_default();
    let first = Some(date(&s(v, "PremiereDate"))).filter(|d| !d.is_empty()).unwrap_or(year);
    let mut info = vec![
        (tr("Originaltitel"), other), (if series { tr("Erstausstrahlung") } else { tr("Erschienen") }, first),
        (tr("Status"), match v["Status"].as_str() { Some("Continuing") => tr("Wird fortgesetzt").into(), Some("Ended") => tr("Abgeschlossen").into(), _ => String::new() }),
        (tr("Umfang"), [plural(count.0, tr("Staffel"), tr("Staffeln")), plural(count.1, tr("Folge"), tr("Folgen"))].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ")),
        (if series { tr("Folgenlänge") } else { tr("Laufzeit") }, length(v["RunTimeTicks"].as_i64().unwrap_or(0))),
        (tr("Freigabe"), s(v, "OfficialRating").replace("DE-", "FSK ").replace("FSK-", "FSK ")),
        (tr("Wertung"), v["CommunityRating"].as_f64().map(|r| decimal(r, 1) + tr(" von 10")).unwrap_or_default()), (tr("Kritiken"), v["CriticRating"].as_f64().map(|r| tf("{} % positiv", &[&format!("{:.0}", r)])).unwrap_or_default()),
        (tr("Genre"), crate::lang::genres(&list(&v["Genres"], "").join(", "))), (tr("Regie"), crew("Director")), (tr("Drehbuch"), crew("Writer")), (tr("Produktion"), crew("Producer")), (tr("Musik"), crew("Composer")),
        (tr("Studio"), list(&v["Studios"], "Name").join(", ")), (tr("Land"), list(&v["ProductionLocations"], "").iter().map(|c| country(c)).collect::<Vec<_>>().join(", ")), (tr("Schlagwörter"), list(&v["Tags"], "").join(", ")),
    ];
    let src = &file["MediaSources"][0];
    let of = |t: &str| src["MediaStreams"].as_array().into_iter().flatten().filter(|x| x["Type"] == t).cloned().collect::<Vec<_>>();
    let mut media = vec![];
    if let Some(x) = of("Video").first() {
        if series { media.push((tr("Folge"), format!("S{} E{} · {}", file["ParentIndexNumber"].as_i64().unwrap_or(0), file["IndexNumber"].as_i64().unwrap_or(0), s(file, "Name")))); }
        let n = |k: &str| x[k].as_i64().unwrap_or(0);
        if n("Width") > 0 { media.push((tr("Auflösung"), format!("{} × {}{}", n("Width"), n("Height"), match n("Width") { 3000.. => " (4K)", 1800.. => " (Full HD)", 1200.. => " (HD)", _ => "" }))); }
        media.push((tr("Bild"), range(x))); media.push((tr("Videoformat"), codec(x))); media.push((tr("Bildrate"), rate(x)));
    }
    let name = |x: &Value| Some(s(x, "DisplayTitle")).filter(|t| !t.is_empty()).or(sound(x)).unwrap_or_default();
    media.push((tr("Ton"), of("Audio").iter().map(name).collect::<Vec<_>>().join("\n")));
    media.push((tr("Untertitel"), of("Subtitle").iter().map(name).collect::<Vec<_>>().join("\n")));
    let (path, ids) = (s(file, "Path"), &v["ProviderIds"]);
    let cut = path.rfind(['/', '\\']);
    let data = &v["UserData"];
    let mut disk = vec![
        (tr("Datei"), cut.map_or(path.clone(), |n| path[n + 1..].to_string())), (tr("Ordner"), cut.map_or(String::new(), |n| path[..n].to_string())),
        (tr("Größe"), src["Size"].as_i64().filter(|n| *n > 0).map(bytes).unwrap_or_default()), (tr("Container"), s(src, "Container").split(',').next().unwrap_or("").to_uppercase()),
        (tr("Datenrate"), src["Bitrate"].as_i64().filter(|n| *n > 0).map(|b| decimal(b as f64 / 1e6, 1) + " Mbit/s").unwrap_or_default()),
        (tr("Hinzugefügt"), date(&s(v, "DateCreated"))), (tr("Zuletzt gesehen"), date(&s(data, "LastPlayedDate"))),
        (tr("Abgespielt"), match data["PlayCount"].as_i64().unwrap_or(0) { 0 => String::new(), 1 => tr("Einmal").into(), n => tf("{}-mal", &[&n]) }),
        ("IMDb", s(ids, "Imdb")), ("TMDb", s(ids, "Tmdb")), ("TVDb", s(ids, "Tvdb")),
    ];
    let mut out = vec![];
    let mut add = |title: &str, sub: String, text: String| if !text.is_empty() { out.push(Item { id: format!("about {title}"), title: title.into(), sub, overview: text, kind: Kind::About, ..Item::default() }); };
    add(tr("Handlung"), list(&v["Taglines"], "").into_iter().next().unwrap_or_default(), s(v, "Overview"));
    for (title, facts) in [(tr("Informationen"), &mut info), (tr("Bild und Ton"), &mut media), (tr("Datei"), &mut disk)] {
        facts.retain(|f| !f.1.trim().is_empty());
        // One fact per line: name, tab, value; line breaks within a value as \x0b.
        add(title, String::new(), facts.iter().map(|(k, x)| format!("{k}\t{}", x.replace('\n', "\x0b"))).collect::<Vec<_>>().join("\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*; use serde_json::json;
    #[test] fn facts() {
        let v = json!({ "Type": "Movie", "Name": "Film", "OriginalTitle": "Movie", "Overview": "Text", "PremiereDate": "2003-06-05T00:00:00Z", "RunTimeTicks": 64_200_000_000i64, "CommunityRating": 6.5, "ProductionLocations": ["Germany"],
            "People": [{ "Type": "Director", "Name": "A" }, { "Type": "Director", "Name": "A" }], "Path": "/f/Film/film.mkv", "MediaSources": [{ "Size": 52_340_000_000i64, "Container": "mkv", "MediaStreams": [
                { "Type": "Video", "Width": 3840, "Height": 2160, "Codec": "hevc", "BitDepth": 10, "RealFrameRate": 23.976 }, { "Type": "Audio", "DisplayTitle": "Deutsch" }, { "Type": "Audio", "DisplayTitle": "Englisch" }] }] });
        let c = cards(&v, &v, (0, 0));
        assert_eq!(c.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Handlung", "Informationen", "Bild und Ton", "Datei"]);
        for t in ["Originaltitel\tMovie", "Erschienen\t5. Juni 2003", "Laufzeit\t1 Std. 47 Min.", "Wertung\t6,5 von 10", "Regie\tA", "Land\tDeutschland"] { assert!(c[1].overview.lines().any(|l| l == t), "{t}"); }
        for t in ["Auflösung\t3840 × 2160 (4K)", "Videoformat\tHEVC (H.265), 10 Bit", "Bildrate\t23,976 Bilder/s", "Ton\tDeutsch\x0bEnglisch"] { assert!(c[2].overview.contains(t), "{t}"); }
        assert!(c[3].overview.starts_with("Datei\tfilm.mkv\nOrdner\t/f/Film\nGröße\t52,3 GB"));
        assert!(cards(&json!({}), &json!({}), (0, 0)).is_empty() && date("0001-01-01T00:00:00Z").is_empty() && date("x").is_empty());
    }
}
