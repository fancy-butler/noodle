// Noodle — sets: the tunes for a jam, in order, to practise.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// Paste the setlist from the e-mail; every line becomes a tune and Noodle looks each one up
// in your files, the klezmer collection and The Session. Saved in sets.json in Noodle's folder.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Source {
    /// a file of yours: MIDI, MuseScore, MusicXML, PDF, ABC
    File(PathBuf),
    /// an ABC tune from a collection (kept here, so it works offline): where from, the text
    Abc(String, String),
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Item {
    pub title: String,
    /// "First Set:" lines: a heading, not a tune
    #[serde(default)]
    pub heading: bool,
    #[serde(default)]
    pub source: Option<Source>,
    #[serde(default)]
    pub learned: bool,
    /// recordings to learn it from (YouTube and the like)
    #[serde(default)]
    pub links: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Set {
    pub name: String,
    pub items: Vec<Item>,
}

fn path() -> PathBuf {
    crate::sounds::user_dir().join("sets.json")
}

pub fn load() -> Vec<Set> {
    std::fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(sets: &[Set]) {
    let p = path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(s) = serde_json::to_string_pretty(sets) {
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(tmp, p);
        }
    }
}

/// A pasted setlist → (set name, items). Lines ending in ':' are headings ("First Set:");
/// a first line like "Setlist for Nov. 18th!" names the set; "Charts:", links and blank
/// lines are skipped.
pub fn parse_setlist(text: &str) -> (String, Vec<Item>) {
    let mut name = String::new();
    let mut items = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim().trim_start_matches(|c: char| c == '-' || c == '•' || c == '*' || c.is_ascii_digit() && false).trim();
        if l.is_empty() {
            continue;
        }
        let low = l.to_lowercase();
        if low.starts_with("http") || low.contains("drive.google") || low.starts_with("charts") || low == "see less" || low == "see more" || low.ends_with("- google drive") {
            continue;
        }
        if i == 0 && (low.starts_with("setlist") || low.starts_with("set list") || low.starts_with("sets for")) {
            name = l.trim_end_matches(['!', ':']).to_string();
            continue;
        }
        // "1. Tune" / "1) Tune" numbering goes; "Gasn Nign 81" keeps its number
        let l = strip_numbering(l);
        if let Some(h) = l.strip_suffix(':') {
            items.push(Item { title: h.trim().to_string(), heading: true, ..Default::default() });
        } else {
            items.push(Item { title: l.to_string(), ..Default::default() });
        }
    }
    (name, items)
}

/// A spreadsheet saved as text (tab- or comma-separated; a cell in quotes may hold tabs,
/// commas, line breaks and "" for a quote) → rows of cells.
pub fn table(text: &str) -> Vec<Vec<String>> {
    let first = text.lines().next().unwrap_or("");
    let sep = if first.matches('\t').count() >= first.matches(',').count() { '\t' } else { ',' };
    let (mut rows, mut row, mut cell) = (Vec::new(), Vec::new(), String::new());
    let mut quoted = false;
    let mut cs = text.chars().peekable();
    while let Some(c) = cs.next() {
        match c {
            '"' if quoted && cs.peek() == Some(&'"') => {
                cell.push('"');
                cs.next();
            }
            '"' if quoted => quoted = false,
            '"' if cell.trim().is_empty() => {
                cell.clear();
                quoted = true;
            }
            c if c == sep && !quoted => row.push(std::mem::take(&mut cell)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

/// One tune off a session's tune list.
#[derive(Clone, Debug, Default)]
pub struct ListTune {
    pub title: String,
    pub key: String,
    pub kind: String,
    /// its "SET: A > B > C" lines, each as the tune names in order
    pub sets: Vec<Vec<String>>,
    pub links: Vec<String>,
    /// the tune in ABC, where the list has the whole of it (not just its first bars)
    pub abc: Option<String>,
}

/// A session's tune list, saved from its spreadsheet as text: the columns are found by their
/// headings (tune, key, type, sets, YouTube/links, ABC), whatever else the sheet keeps.
pub fn parse_tune_list(text: &str) -> Vec<ListTune> {
    let rows = table(text);
    let Some(head) = rows.first() else { return Vec::new() };
    let col = |words: &[&str]| head.iter().position(|h| {
        let h = h.to_lowercase();
        words.iter().any(|w| h.split(|c: char| !c.is_alphanumeric()).any(|x| x == *w))
    });
    let title = col(&["tune", "title", "name"]).unwrap_or(0);
    let (key, kind, sets, links, abc) = (col(&["key"]), col(&["type", "rhythm"]), col(&["sets", "set"]), col(&["youtube", "links", "link", "video"]), col(&["abc"]));
    let cell = |r: &Vec<String>, c: Option<usize>| c.and_then(|c| r.get(c)).map(|s| s.trim().to_string()).unwrap_or_default();
    let mut out = Vec::new();
    for r in rows.iter().skip(1) {
        let t = cell(r, Some(title));
        // ("Joe Cooley's reel > see Cooley's reel": a pointer, and the name before it)
        let t = t.split(" > see ").next().unwrap_or("").split('\n').next().unwrap_or("").trim().to_string();
        if t.is_empty() {
            continue;
        }
        let sets_text = cell(r, sets);
        let set_lines: Vec<Vec<String>> = sets_text
            .lines()
            .filter_map(|l| {
                let l = l.trim();
                let low = l.to_lowercase();
                let body = if low.starts_with("set:") { l[4..].trim() } else { return None };
                let body = body.trim_start_matches("SET:").trim_start_matches("set:").trim();
                let names: Vec<String> = body.split(['>', '/']).map(|x| x.trim().trim_start_matches('>').trim()).filter(|x| !x.is_empty()).map(String::from).collect();
                (names.len() >= 2).then_some(names)
            })
            .collect();
        let links: Vec<String> = cell(r, links).split_whitespace().filter(|w| w.starts_with("http")).map(String::from).collect();
        let a = cell(r, abc);
        // (the whole tune: a K: line and some bars after it; the books' index numbers on T:
        // lines, "T:110; 2J-27", go)
        let abc = (a.contains("K:") && a.lines().skip_while(|l| !l.trim_start().starts_with("K:")).skip(1).map(|l| l.matches('|').count()).sum::<usize>() >= 4).then(|| {
            let mut s = String::new();
            if !a.trim_start().starts_with("X:") {
                s.push_str("X:1\n");
            }
            for l in a.lines() {
                let tl = l.trim();
                if tl.strip_prefix("T:").is_some_and(|v| !v.chars().any(|c| c.is_lowercase())) {
                    continue;
                }
                s.push_str(tl);
                s.push('\n');
            }
            if !s.contains("\nT:") {
                s = s.replacen('\n', &format!("\nT:{t}\n"), 1);
            }
            s
        });
        out.push(ListTune { title: name_case(&t), key: cell(r, key), kind: cell(r, kind), sets: set_lines, links, abc });
    }
    out
}

/// A session's tune list → sets: every tune, by type (as the list has them, best known first),
/// and every "SET:" line the list gives, once each. The list's own ABC goes with its tunes;
/// the rest are looked up like any setlist's.
pub fn sets_from_list(name: &str, tunes: &[ListTune]) -> Vec<Set> {
    let item = |lt: &ListTune| Item {
        title: if lt.key.is_empty() || lt.key == "?" { lt.title.clone() } else { format!("{} ({})", lt.title, lt.key.replace('\n', " ")) },
        source: lt.abc.clone().map(|a| Source::Abc(name.to_string(), a)),
        links: lt.links.clone(),
        ..Default::default()
    };
    // all of them, grouped by type in the order types first appear
    let mut kinds: Vec<String> = Vec::new();
    for lt in tunes {
        let k = kind_heading(&lt.kind);
        if !kinds.contains(&k) {
            kinds.push(k);
        }
    }
    let mut all = Vec::new();
    for k in &kinds {
        all.push(Item { title: k.clone(), heading: true, ..Default::default() });
        all.extend(tunes.iter().filter(|lt| &kind_heading(&lt.kind) == k).map(item));
    }
    // the sets: each tune named found in the list by its name, or left to be looked up
    let mut seen: Vec<String> = Vec::new();
    let mut sets = Vec::new();
    for lt in tunes {
        for names in &lt.sets {
            let key: String = names.iter().map(|n| n.to_lowercase()).collect::<Vec<_>>().join(">");
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            sets.push(Item { title: names.join(" › "), heading: true, ..Default::default() });
            for n in names {
                let bare = bare_name(n);
                let bare = bare.as_str();
                let best = tunes.iter().map(|x| (score(bare, &x.title).max(score(&x.title, bare)), x)).max_by(|a, b| a.0.total_cmp(&b.0));
                match best {
                    Some((s, x)) if s >= 0.75 => sets.push(Item { title: n.clone(), ..item(x) }),
                    _ => sets.push(Item { title: n.clone(), ..Default::default() }),
                }
            }
        }
    }
    let mut out = vec![Set { name: format!("{name}: all tunes"), items: all }];
    if !sets.is_empty() {
        out.push(Set { name: format!("{name}: sets"), items: sets });
    }
    out
}

/// A tune as a set line names it, for finding it: "Wise Maid (D)", "Munster Cloak (G) waltzes",
/// "Behind the Haystack or Blackthorn stick" → "Wise Maid", "Munster Cloak", "Behind the
/// Haystack" (the key in brackets, the type after it and the other choice aren't the name).
pub fn bare_name(n: &str) -> String {
    let n = n.split(" or ").next().unwrap_or(n).split(" OR ").next().unwrap_or(n);
    let mut s = String::new();
    let mut depth = 0;
    for c in n.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            c if depth == 0 => s.push(c),
            _ => {}
        }
    }
    let mut s = s.trim().to_string();
    loop {
        let low = s.to_lowercase();
        let Some(w) = ["slip jigs", "slip jig", "jigs", "jig", "reels", "reel", "waltzes", "waltz", "hornpipes", "hornpipe", "polkas", "polka", "slides", "slide", "barndance", "march", "mazurka", "- dora", "dora"]
            .iter()
            .find(|w| low.ends_with(&format!(" {w}")))
        else {
            break;
        };
        s.truncate(s.len() - w.len() - 1);
        s = s.trim().to_string();
    }
    s
}

/// "BANISH MISFORTUNE" → "Banish Misfortune" (a name in capitals); others as they are.
fn name_case(t: &str) -> String {
    if t.chars().any(|c| c.is_lowercase()) {
        return t.to_string();
    }
    t.split(' ')
        .enumerate()
        .map(|(i, w)| {
            let low = w.to_lowercase();
            // (the little words stay small, but not first)
            if i > 0 && ["in", "the", "on", "of", "to", "a", "an", "and", "at", "for", "over", "up"].contains(&low.as_str()) {
                return low;
            }
            let mut c = w.chars();
            c.next().map(|f| f.to_string() + &c.as_str().to_lowercase()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "Jig", "jig", "Slip Jig" → "Jigs", "Slip jigs"; nothing → "Other tunes".
fn kind_heading(k: &str) -> String {
    let k = k.trim().to_lowercase();
    if k.is_empty() {
        return "Other tunes".into();
    }
    let k = k.split(['(', '/']).next().unwrap_or("").trim().to_string();
    let mut c = k.chars();
    let cap: String = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
    if cap.ends_with('s') {
        cap
    } else if cap.ends_with("ch") || cap.ends_with("sh") || cap.ends_with('z') || cap.ends_with('x') {
        format!("{cap}es")
    } else {
        format!("{cap}s")
    }
}

fn strip_numbering(l: &str) -> &str {
    let digits = l.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 && digits < 3 {
        let rest = &l[digits..];
        if let Some(r) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")).or_else(|| rest.strip_prefix(".\t")) {
            return r.trim();
        }
    }
    l
}

/// A word's skeleton for matching transliterated titles: lowercase letters/digits, ch→kh,
/// tz→ts, w→v, vowels and doubled letters dropped. "Freylekhs" ≈ "Freilachs" ≈ "Frailach".
fn skeleton(w: &str) -> String {
    let w: String = w.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    if w.chars().all(|c| c.is_ascii_digit()) {
        return w;
    }
    let w = w.replace("ch", "kh").replace("tz", "ts").replace('w', "v").replace('y', "i").replace('j', "i");
    let mut out = String::new();
    for (i, c) in w.chars().enumerate() {
        if i > 0 && "aeiou".contains(c) {
            continue;
        }
        if out.ends_with(c) {
            continue;
        }
        out.push(c);
    }
    // plural / adjective endings: Freylekhs = Freylekh, Bulgarish ≈ Bulgar
    for end in ["s", "ish"] {
        if out.len() > 4 && out.ends_with(end) {
            out.truncate(out.len() - end.len());
        }
    }
    out
}

/// Same skeleton but for one letter added, dropped or changed ("Gas" / "Gasn").
fn one_edit(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (s, l) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if l.len() - s.len() > 1 {
        return false;
    }
    let mut i = 0;
    while i < s.len() && s[i] == l[i] {
        i += 1;
    }
    if s.len() == l.len() {
        s[i + 1..] == l[i + 1..]
    } else {
        s[i..] == l[i + 1..]
    }
}

const SKIP: [&str; 9] = ["the", "a", "an", "of", "no", "nr", "mit", "fun", "di"];

fn words(t: &str) -> Vec<String> {
    t.split(|c: char| c.is_whitespace() || c == '_' || c == '-' || c == ',' || c == '.' || c == '(' || c == ')' || c == '\'' || c == '’')
        .filter(|w| !w.is_empty() && !SKIP.contains(&w.to_lowercase().as_str()))
        .map(skeleton)
        .filter(|w| !w.is_empty())
        .collect()
}

/// How well a candidate title matches the wanted one, 0..1: the share of the wanted words
/// found in the candidate (numbers must match exactly), lightly penalising long candidates.
pub fn score(want: &str, cand: &str) -> f32 {
    let w = words(want);
    let c = words(cand);
    if w.is_empty() || c.is_empty() {
        return 0.0;
    }
    let hit = w
        .iter()
        .filter(|x| {
            c.iter().any(|y| {
                if x.chars().all(|ch| ch.is_ascii_digit()) || y.chars().all(|ch| ch.is_ascii_digit()) {
                    x.as_str() == y.as_str()
                } else {
                    x.as_str() == y.as_str() || (x.len() >= 4 && y.len() >= 4 && (x.starts_with(y.as_str()) || y.starts_with(x.as_str()))) || (x.len() >= 2 && y.len() >= 2 && one_edit(x, y))
                }
            })
        })
        .count();
    let base = hit as f32 / w.len() as f32;
    let extra = c.len().saturating_sub(w.len()) as f32;
    base * (1.0 - 0.05 * extra).max(0.6)
}

#[cfg(test)]
mod list_tests {
    use super::*;

    const LIST: &str = "Tune\tKey\tType of Tune\tSets\tYouTube\t\"ABC Notation\nwhere from\"\tWho\n\
BANISH MISFORTUNE\tDmix\tJig\t\"Banish Misfortune jig (43)\n SET: Banish Misfortune > Blarney Pilgrim\"\t\t\"X:1\nT:Banish Misfortune\nT:110; 2J-27\nM:6/8\nK:Dmix\n\"\"D\"\"fed cAG | A2d cAG | F2D D2D| F3 GFG |\"\t1\n\
Blarney Pilgrim\tG\tJig\t\t https://youtu.be/abc \tDEG BAG | dBG\t\n\
The Foggy Dew\tG\tMarch\t\t\t\t\n";

    #[test]
    fn reads_a_session_list() {
        let v = parse_tune_list(LIST);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].title, "Banish Misfortune");
        assert_eq!(name_case("COOK IN THE KITCHEN"), "Cook in the Kitchen");
        assert_eq!(bare_name("Munster Cloak (G) waltzes"), "Munster Cloak");
        assert_eq!(bare_name("Behind the Haystack or Blackthorn stick"), "Behind the Haystack");
        assert_eq!(v[0].sets, vec![vec!["Banish Misfortune".to_string(), "Blarney Pilgrim".to_string()]]);
        let a = v[0].abc.as_deref().unwrap();
        // quotes in the chords undone; the book's index number gone
        assert!(a.contains("\"D\"fed"), "{a}");
        assert!(!a.contains("110"));
        // a first bar or two isn't the tune
        assert!(v[1].abc.is_none());
        assert_eq!(v[1].links, vec!["https://youtu.be/abc"]);
        let sets = sets_from_list("Tranzac", &v);
        assert_eq!(sets.len(), 2);
        let heads: Vec<&str> = sets[0].items.iter().filter(|i| i.heading).map(|i| i.title.as_str()).collect();
        assert_eq!(heads, ["Jigs", "Marches"]);
        // the set's second tune is the list's, links and all
        assert_eq!(sets[1].items[2].links, vec!["https://youtu.be/abc"]);
    }

    /// A real list: TUNE_LIST=… cargo test --release sets::list_tests::real -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real() {
        let Ok(f) = std::env::var("TUNE_LIST") else { return };
        let v = parse_tune_list(&std::fs::read_to_string(f).unwrap());
        let sets = sets_from_list("Tranzac Irish Sessions", &v);
        if std::env::var_os("SAVE_SETS").is_some() {
            save(&sets);
        }
        eprintln!("{} tunes, {} with ABC, {} with links, {} set lines", v.len(), v.iter().filter(|t| t.abc.is_some()).count(), v.iter().filter(|t| !t.links.is_empty()).count(), v.iter().map(|t| t.sets.len()).sum::<usize>());
        for s in &sets {
            let n = s.items.iter().filter(|i| !i.heading).count();
            let found = s.items.iter().filter(|i| !i.heading && i.source.is_some()).count();
            eprintln!("{}: {n} tunes, {found} with the list's ABC, {} headings", s.name, s.items.iter().filter(|i| i.heading).count());
        }
        for i in sets[0].items.iter().filter(|i| i.heading) {
            eprint!("{} · ", i.title);
        }
        eprintln!();
        for i in sets[1].items.iter().take(30) {
            eprintln!("{}{}{}", if i.heading { "## " } else { "   " }, i.title, if !i.heading && i.source.is_none() { "  (to look up)" } else { "" });
        }
        // every ABC reads
        let mut bad = 0;
        for t in &v {
            if let Some(a) = &t.abc {
                let ok = std::panic::catch_unwind(|| crate::abc::to_song(a, 0, 0).is_ok()).unwrap_or(false);
                if !ok {
                    bad += 1;
                    eprintln!("✗ {}", t.title);
                }
            }
        }
        eprintln!("{bad} ABC that don't read");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_setlist() {
        let t = "Setlist for Nov. 18th!\nFirst Set:\nGoldenshteyn Freylekhs No. 17\nAi Raci Ku Ne Draci\n\nSecond Set:\nFetter Max’s Bulgar\nCharts: See less\nDRIVE.GOOGLE.COM\nTKS Resources - Google Drive";
        let (name, items) = parse_setlist(t);
        assert_eq!(name, "Setlist for Nov. 18th");
        let titles: Vec<(&str, bool)> = items.iter().map(|i| (i.title.as_str(), i.heading)).collect();
        assert_eq!(titles, vec![("First Set", true), ("Goldenshteyn Freylekhs No. 17", false), ("Ai Raci Ku Ne Draci", false), ("Second Set", true), ("Fetter Max’s Bulgar", false)]);
    }

    #[test]
    fn transliterations_match() {
        assert!(score("Boiberiker Khasene", "Boyberiker Chasene") > 0.9);
        assert!(score("Zilberne Khasene", "Zilberne Chasene (Silver Wedding)") > 0.6);
        assert!(score("Gasn Nign 81", "Gasn Nign 82") < 0.7, "the number has to match");
        assert!(score("Goldenshteyn Freylekhs No. 17", "Goldenshteyn_Freilachs_17") > 0.9);
        assert!(score("Old Sher", "Sher") < score("Old Sher", "Old Sher"));
        assert!(score("Flatbush", "Fletcher's Waltz") < 0.3);
        assert!(score("Gasn Nign 81", "Gas Nign 81") > 0.9);
        assert!(score("Flatbush", "Flatbush Waltz") > 0.75);
    }
}
