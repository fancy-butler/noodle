// Noodle — Humdrum **kern melodies (one voice) turned into ABC, so the Essen
// Folksong Collection's Chinese songs open like any other tune.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// Covers what the monophonic Essen files use: durations (with dots, triplet and
// other tuplet values like 12 and 24), pitches with octave by letter repetition,
// accidentals (#, -, n), rests, ties ([ _ ]), bar lines, meter changes (*M),
// key signatures (*k[...]) and key tags (*G:, *a:). Grace notes are skipped.

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// ABC length suffix for `num/den` quarter notes (L:1/4).
fn len_suffix(num: u64, den: u64) -> String {
    let g = gcd(num, den).max(1);
    let (n, d) = (num / g, den / g);
    match (n, d) {
        (1, 1) => String::new(),
        (n, 1) => n.to_string(),
        (1, d) => format!("/{d}"),
        (n, d) => format!("{n}/{d}"),
    }
}

/// The key a `*k[...]` signature implies, for a major or minor tag; signature as
/// per-letter accidentals (C D E F G A B).
fn key_sig(list: &str) -> [i8; 7] {
    let mut sig = [0i8; 7];
    let b = list.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i].to_ascii_lowercase();
        if let Some(l) = "cdefgab".find(c as char) {
            let mut acc = 0i8;
            let mut j = i + 1;
            while j < b.len() && (b[j] == b'#' || b[j] == b'-') {
                acc += if b[j] == b'#' { 1 } else { -1 };
                j += 1;
            }
            sig[l] = acc;
            i = j;
        } else {
            i += 1;
        }
    }
    sig
}

fn abc_meter(m: &str) -> String {
    match m {
        "X" | "Z" | "?" => "none".into(),
        _ => m.to_string(),
    }
}

/// The Essen files are a mix of UTF-8 and Latin-1.
pub fn decode(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap_or_else(|_| b.iter().map(|&c| c as char).collect())
}

/// One **kern melody as an ABC tune. None if there are no notes in it.
pub fn to_abc(krn: &str) -> Option<String> {
    let mut title = String::new();
    let mut region = String::new();
    let mut genre = String::new();
    let mut meter: Option<String> = None;
    let mut key_tag: Option<String> = None;
    let mut sig = [0i8; 7];
    let mut body = String::new();
    let mut bar_acc = sig;
    let mut notes = 0;
    let mut started = false;
    let mut since_bar = 0;
    for raw in krn.lines() {
        let line = raw.trim_end();
        if let Some(v) = line.strip_prefix("!!!OTL:") {
            title = v.trim().to_string();
            continue;
        }
        if let Some(v) = line.strip_prefix("!!!ARE:") {
            region = v.trim().to_string();
            continue;
        }
        if let Some(v) = line.strip_prefix("!!!AGN:") {
            genre = v.trim().to_string();
            continue;
        }
        if line.starts_with('!') || line.is_empty() {
            continue;
        }
        // one voice: the first spine only
        let tok = line.split('\t').next().unwrap_or("").trim();
        if let Some(m) = tok.strip_prefix("*M") {
            if m.chars().next().map(|c| c.is_ascii_digit() || c == 'X' || c == 'Z').unwrap_or(false) {
                if started {
                    body.push_str(&format!("[M:{}] ", abc_meter(m)));
                } else {
                    meter = Some(abc_meter(m));
                }
            }
            continue;
        }
        if let Some(k) = tok.strip_prefix("*k[") {
            sig = key_sig(k.trim_end_matches(']'));
            bar_acc = sig;
            continue;
        }
        if tok.starts_with('*') {
            // a key tag: *G: (major) *a: (minor) *B-:
            let t = &tok[1..];
            if t.ends_with(':') && t.len() >= 2 && "abcdefgABCDEFG".contains(&t[..1]) {
                key_tag = Some(t[..t.len() - 1].to_string());
            }
            continue;
        }
        if let Some(rest) = tok.strip_prefix('=') {
            if started {
                body.push_str(if rest.starts_with('=') { "|]" } else { "|" });
                body.push(' ');
                since_bar = 0;
            }
            bar_acc = sig;
            continue;
        }
        if tok == "." {
            continue;
        }
        // a note or rest
        if tok.contains('q') || tok.contains('Q') {
            continue; // grace note
        }
        let digits: String = tok.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
        let Ok(recip) = digits.parse::<u64>() else { continue };
        let dots = tok.chars().filter(|c| *c == '.').count() as u32;
        // quarters = 4/recip × (2 − ½^dots)  →  4·(2^(d+1) − 1) / (recip·2^d); recip 0 = breve
        let (num, den) = if recip == 0 { (8 * ((1u64 << (dots + 1)) - 1), 1u64 << dots) } else { (4 * ((1u64 << (dots + 1)) - 1), recip * (1u64 << dots)) };
        let len = len_suffix(num, den);
        let rest = tok.contains('r');
        let tie = tok.contains('[') || tok.contains('_');
        let letters: String = tok.chars().filter(|c| "abcdefgABCDEFG".contains(*c)).collect();
        started = true;
        if rest || letters.is_empty() {
            body.push_str(&format!("z{len} "));
        } else {
            let first = letters.chars().next().unwrap();
            let li = "cdefgab".find(first.to_ascii_lowercase()).unwrap();
            // octave: c = C4, cc = C5, C = C3, CC = C2 → ABC C (C4), c (C5), C, (C3)
            let n = letters.len() as i32;
            let oct = if first.is_ascii_lowercase() { 4 + (n - 1) } else { 3 - (n - 1) };
            let sharps = tok.chars().filter(|c| *c == '#').count() as i8;
            let flats = tok.chars().filter(|c| *c == '-').count() as i8;
            let acc = sharps - flats;
            let mut s = String::new();
            if acc != bar_acc[li] {
                s.push_str(match acc {
                    2 => "^^",
                    1 => "^",
                    0 => "=",
                    -1 => "_",
                    _ => "__",
                });
                bar_acc[li] = acc;
            }
            let up = first.to_ascii_uppercase();
            match oct {
                o if o >= 5 => {
                    s.push(up.to_ascii_lowercase());
                    for _ in 5..o {
                        s.push('\'');
                    }
                }
                o => {
                    s.push(up);
                    for _ in o..4 {
                        s.push(',');
                    }
                }
            }
            s.push_str(&len);
            if tie {
                s.push('-');
            }
            body.push_str(&s);
            body.push(' ');
            notes += 1;
        }
        since_bar += 1;
        if since_bar > 0 && body.len() - body.rfind('\n').map(|i| i + 1).unwrap_or(0) > 70 {
            body.push('\n');
        }
    }
    if notes == 0 {
        return None;
    }
    // K: from the key tag where there is one (upper case major, lower case minor), else from
    // the signature as a major key
    let fifths: i32 = {
        let order_sharp = [3usize, 0, 4, 1, 5, 2, 6];
        let s = order_sharp.iter().take_while(|l| sig[**l] > 0).count() as i32;
        let f = [6usize, 2, 5, 1, 4, 0, 3].iter().take_while(|l| sig[**l] < 0).count() as i32;
        if s > 0 { s } else { -f }
    };
    const MAJ: [&str; 15] = ["Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#"];
    const MIN: [&str; 15] = ["Abm", "Ebm", "Bbm", "Fm", "Cm", "Gm", "Dm", "Am", "Em", "Bm", "F#m", "C#m", "G#m", "D#m", "A#m"];
    let fi = (fifths + 7).clamp(0, 14) as usize;
    let key = match &key_tag {
        Some(t) if t.chars().next().map(|c| c.is_ascii_lowercase()).unwrap_or(false) => MIN[fi].to_string(),
        _ => MAJ[fi].to_string(),
    };
    let mut out = String::from("X:1\n");
    out.push_str(&format!("T:{}\n", if title.is_empty() { "Untitled" } else { &title }));
    // the province is what the songs are browsed by: "Asia, China, Shanxi Hequ",
    // "Asia, China,·Yunnan" and "Jilin, Yanbian" all occur
    let clean: String = region.chars().map(|c| if (c.is_alphanumeric() && c != 'ÿ') || c == ',' || c == '(' || c == ')' || c == '-' { c } else { ' ' }).collect();
    let words: Vec<String> = clean
        .split(',')
        .flat_map(|p| {
            let p = p.split_whitespace().collect::<Vec<_>>();
            // the first word of a part is its own place ("Shanxi Hequ" → Shanxi, Hequ)
            match p.split_first() {
                Some((a, rest)) if !rest.is_empty() => vec![a.to_string(), rest.join(" ")],
                Some((a, _)) => vec![a.to_string()],
                None => vec![],
            }
        })
        .filter(|w| w != "Asia" && w != "China")
        .collect();
    if let Some(prov) = words.first() {
        out.push_str(&format!("R:{prov}\n"));
    }
    if words.len() > 1 {
        out.push_str(&format!("O:{}\n", words[1..].join(", ")));
    }
    if !genre.is_empty() {
        out.push_str(&format!("N:{genre}\n"));
    }
    out.push_str("S:Essen Folksong Collection (Helmut Schaffrath), Humdrum edition by CCARH\n");
    out.push_str(&format!("M:{}\n", meter.unwrap_or_else(|| "none".into())));
    out.push_str("L:1/4\n");
    out.push_str(&format!("K:{key}\n"));
    out.push_str(body.trim_end());
    out.push('\n');
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HAN: &str = "!!!OTL: Renmin gongshe shizai hao\n!!!ARE: Asia, China, Shanxi, Zizhou\n**kern\n*ICvox\n*M2/4\n*k[]\n*C:\n{4dd\n8a\n8cc\n=1\n4dd\n4dd\n=2\n8.a\n16cc\n8dd\n8gg\n=3\n[8f#\n8f#]\n4r\n==\n!!!AGN: Wuge\n*-\n";

    #[test]
    fn reads_an_essen_song() {
        let a = to_abc(HAN).unwrap();
        assert!(a.contains("T:Renmin gongshe shizai hao"), "{a}");
        assert!(a.contains("R:Shanxi"), "{a}");
        assert!(a.contains("O:Zizhou"), "{a}");
        assert!(a.contains("M:2/4"), "{a}");
        assert!(a.contains("K:C"), "{a}");
        assert!(a.contains("d A/2 c/2 | d d | A3/4 c/4 d/2 g/2 | ^F/2- F/2 z |]"), "{a}");
        // it plays: the right notes and lengths
        let (song, _) = crate::abc::to_song(&a, 0, 74).unwrap();
        let keys: Vec<u8> = song.notes.iter().filter(|n| n.ch == 0).map(|n| n.key).collect();
        assert_eq!(&keys[..4], &[74, 69, 72, 74]);
    }

    #[test]
    fn tuplets_and_keys() {
        let a = to_abc("**kern\n*M3/4\n*k[b-e-]\n*g:\n12b-\n12a\n12g\n2g\n=\n4e\n4en\n=\n*M2/4\n4F#\n*-\n").unwrap();
        assert!(a.contains("K:Gm"), "{a}");
        assert!(a.contains("B/3 A/3 G/3 G2 | =E E | [M:2/4] ^F,"), "{a}");
    }
}

#[cfg(test)]
mod corpus {
    /// KERN_DIR=…/essen-folksong-collection/asia/china cargo test --release kern::corpus -- --ignored --nocapture
    #[test]
    #[ignore]
    fn every_song_converts_and_plays() {
        let Ok(d) = std::env::var("KERN_DIR") else { return };
        let (mut ok, mut bad) = (0, 0);
        for e in walk(std::path::Path::new(&d)) {
            let t = super::decode(&std::fs::read(&e).unwrap());
            match super::to_abc(&t).map(|a| (crate::abc::to_song(&a, 0, 74), a)) {
                Some((Ok((s, _)), _)) if !s.notes.is_empty() => ok += 1,
                Some((r, a)) => {
                    bad += 1;
                    if bad < 5 {
                        eprintln!("{}: {:?}\n{a}", e.display(), r.err());
                    }
                }
                None => {
                    bad += 1;
                    eprintln!("{}: no notes", e.display());
                }
            }
        }
        eprintln!("{ok} ok, {bad} bad");
        // one file in the collection (han0953) is empty
        assert!(bad <= 1);
    }

    fn walk(d: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut v = Vec::new();
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                v.extend(walk(&p));
            } else if p.extension().map(|x| x == "krn").unwrap_or(false) {
                v.push(p);
            }
        }
        v
    }
}

#[cfg(test)]
mod places {
    #[test]
    fn provinces_from_the_place_lines() {
        let p = |are: &str| {
            let a = super::to_abc(&format!("!!!ARE: {are}\n**kern\n*M2/4\n4c\n*-\n")).unwrap();
            let r = a.lines().find_map(|l| l.strip_prefix("R:")).unwrap_or("").to_string();
            let o = a.lines().find_map(|l| l.strip_prefix("O:")).unwrap_or("").to_string();
            (r, o)
        };
        assert_eq!(p("Asia, China, Shanxi Hequ"), ("Shanxi".into(), "Hequ".into()));
        assert_eq!(p("Asia, China,\u{a0}Yunnan"), ("Yunnan".into(), "".into()));
        assert_eq!(p("Jilin, Yanbian"), ("Jilin".into(), "Yanbian".into()));
        assert_eq!(p("Neimeng"), ("Neimeng".into(), "".into()));
        assert_eq!(p("Asia, China,\u{ff}Hebei Guyuan"), ("Hebei".into(), "Guyuan".into()));
    }
}
