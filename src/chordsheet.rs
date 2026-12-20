// Noodle — chord sheets: songs as lyrics with chords over them. Reads ChordPro (the open
// format: [C]inline chords, {title: …} directives) and the plain "chords on the line above the
// words" text that chord sites show; transposes; writes ChordPro back out to save.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

/// A chord as written: root, the rest of its name, and a bass note after a slash.
#[derive(Clone, Debug, PartialEq)]
pub struct Chord {
    /// 0 = C … 11 = B
    pub root: u8,
    /// everything between the root and any slash: "m7", "sus4", "" …
    pub kind: String,
    pub bass: Option<u8>,
}

const SHARP: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const FLAT: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];

fn note_pc(s: &str) -> Option<(u8, usize)> {
    let l = s.chars().next()?;
    let base: u8 = match l {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' | 'H' => 11,
        _ => return None,
    };
    let rest = &s[1..];
    for (sign, shift) in [("#", 1u8), ("♯", 1), ("b", 11), ("♭", 11)] {
        if rest.starts_with(sign) {
            return Some(((base + shift) % 12, 1 + sign.len()));
        }
    }
    Some((base, 1))
}

/// The kinds of chord a name may go on to say (so "Am7" is a chord and "And" isn't).
fn kind_ok(k: &str) -> bool {
    let k = k.trim_end_matches(['*', '\'']);
    if k.is_empty() {
        return true;
    }
    // built from these pieces, in any order a chord sheet writes them
    // (not a bare "o" for diminished: "Go" is a word far more often than a chord)
    const PIECES: [&str; 29] = ["maj", "min", "dim", "aug", "sus", "add", "m", "M", "Δ", "°", "ø", "+", "-", "(", ")", "#", "b", "♯", "♭", "/", "2", "4", "5", "6", "7", "9", "11", "13", "1"];
    let mut rest = k;
    while !rest.is_empty() {
        match PIECES.iter().find(|p| rest.starts_with(**p)) {
            Some(p) => rest = &rest[p.len()..],
            None => return false,
        }
    }
    true
}

impl Chord {
    pub fn parse(s: &str) -> Option<Chord> {
        let s = s.trim();
        let (root, n) = note_pc(s)?;
        let rest = &s[n..];
        let (kind, bass) = match rest.rsplit_once('/') {
            Some((k, b)) if note_pc(b).is_some_and(|(_, n)| n == b.len()) => (k, Some(note_pc(b)?.0)),
            _ => (rest, None),
        };
        // ("Bm" and "Bb" but not "Bird", "Am" but not "Amazing")
        if !kind_ok(kind) || kind.chars().any(|c| c.is_ascii_lowercase() && !"majindugsb".contains(c)) {
            return None;
        }
        Some(Chord { root, kind: kind.to_string(), bass })
    }

    /// The name, spelt with flats or sharps.
    pub fn name(&self, flats: bool) -> String {
        let n = if flats { FLAT } else { SHARP };
        let mut s = format!("{}{}", n[self.root as usize], self.kind);
        if let Some(b) = self.bass {
            s.push('/');
            s.push_str(n[b as usize]);
        }
        s
    }

    pub fn transposed(&self, by: i32) -> Chord {
        let t = |p: u8| ((p as i32 + by).rem_euclid(12)) as u8;
        Chord { root: t(self.root), kind: self.kind.clone(), bass: self.bass.map(t) }
    }

    /// The chord's quality as the chord boxes know it (fretboard::QUALITIES), for its shapes.
    pub fn quality(&self) -> &'static str {
        let k = self.kind.replace(['(', ')'], "");
        match k.as_str() {
            "" | "maj" | "M" | "5" => "",
            "m" | "min" | "-" => "m",
            "7" | "dom7" => "7",
            "maj7" | "M7" | "Δ" | "Δ7" | "ma7" => "maj7",
            "m7" | "min7" | "-7" => "m7",
            "6" | "maj6" => "6",
            "m6" | "min6" => "m6",
            "9" => "9",
            "maj9" | "M9" => "maj9",
            "m9" | "min9" => "m9",
            "sus2" | "2" => "sus2",
            "sus4" | "sus" | "4" | "7sus4" | "7sus" => "sus4",
            "dim" | "°" => "°",
            "dim7" | "°7" => "°7",
            "m7b5" | "m7♭5" | "ø" | "ø7" | "min7b5" => "ø7",
            "aug" | "+" | "+5" | "#5" => "+",
            "7b9" | "7♭9" => "7♭9",
            "add9" | "add2" => "add9",
            k if k.starts_with("m") && !k.starts_with("maj") => "m",
            k if k.contains("maj7") => "maj7",
            k if k.starts_with('7') || k.starts_with("11") || k.starts_with("13") => "7",
            _ => "",
        }
    }
}

/// A line of a song.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// words, with chords at character places in them (chords with no words: an empty text)
    Lyric { chords: Vec<(usize, Chord)>, text: String },
    /// "Verse 1", "Chorus", "Intro"…
    Section(String),
    /// a note to the player ("x2", "let ring")
    Comment(String),
    Blank,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub title: String,
    pub artist: String,
    pub key: Option<Chord>,
    pub capo: i32,
    pub tempo: Option<u32>,
    pub lines: Vec<Line>,
}

/// Every chord in the sheet in the order it's played.
pub fn sequence(s: &Sheet) -> Vec<Chord> {
    s.lines
        .iter()
        .flat_map(|l| match l {
            Line::Lyric { chords, .. } => chords.iter().map(|c| c.1.clone()).collect(),
            _ => Vec::new(),
        })
        .collect()
}

/// The sheet's chords, each once, in the order they first come.
pub fn distinct(s: &Sheet) -> Vec<Chord> {
    let mut v: Vec<Chord> = Vec::new();
    for c in sequence(s) {
        if !v.contains(&c) {
            v.push(c);
        }
    }
    v
}

/// Should this sheet be spelt with flats? (its key does, or its chords mostly do)
pub fn wants_flats(s: &Sheet, by: i32) -> bool {
    // keys whose signatures have flats (major roots; a minor key goes by its relative major)
    let flat_major = |pc: u8| matches!(pc, 5 | 10 | 3 | 8 | 1 | 6);
    let key = s.key.clone().or_else(|| sequence(s).first().cloned());
    match key {
        Some(k) => {
            let k = k.transposed(by);
            let minor = k.quality() == "m" || k.quality() == "m7";
            flat_major(if minor { (k.root + 3) % 12 } else { k.root })
        }
        None => false,
    }
}

fn is_chord_token(t: &str) -> bool {
    let t = t.trim_matches(|c: char| c == '(' || c == ')' || c == '|' || c == ',');
    t.is_empty() || Chord::parse(t).is_some() || matches!(t, "-" | "/" | "|" | "N.C." | "NC" | "N.C" | "%") || t.starts_with('x') && t[1..].chars().all(|c| c.is_ascii_digit()) || t.ends_with('x') && t[..t.len() - 1].chars().all(|c| c.is_ascii_digit())
}

/// A line that's all chords (and bar lines, repeats): the chord line over the words.
fn chord_line(l: &str) -> Option<Vec<(usize, Chord)>> {
    let mut v = Vec::new();
    let mut col = 0;
    let mut any = false;
    for (i, ch) in l.char_indices() {
        let _ = i;
        let _ = ch;
    }
    // walk tokens with their character columns
    let chars: Vec<char> = l.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_whitespace() {
            i += 1;
            col += 1;
            continue;
        }
        let s = i;
        while i < chars.len() && !chars[i].is_whitespace() {
            i += 1;
        }
        let tok: String = chars[s..i].iter().collect();
        if !is_chord_token(&tok) {
            return None;
        }
        let bare = tok.trim_matches(|c: char| c == '(' || c == ')' || c == '|' || c == ',');
        if let Some(c) = Chord::parse(bare) {
            v.push((s + tok.find(bare).map(|b| tok[..b].chars().count()).unwrap_or(0), c));
            any = true;
        }
        col = i;
    }
    let _ = col;
    any.then_some(v)
}

/// A section heading as plain chord sheets write them: "[Verse 2]", "Chorus:", "INTRO".
fn section_line(l: &str) -> Option<String> {
    let t = l.trim();
    let inner = t.strip_prefix('[').and_then(|x| x.strip_suffix(']')).or_else(|| t.strip_suffix(':')).unwrap_or(t);
    let low = inner.to_lowercase();
    const NAMES: [&str; 14] = ["verse", "chorus", "bridge", "intro", "outro", "pre-chorus", "prechorus", "interlude", "solo", "instrumental", "refrain", "coda", "ending", "tag"];
    let word = low.split(|c: char| !c.is_alphabetic() && c != '-').next().unwrap_or("");
    (NAMES.contains(&word) && inner.len() < 30 && (t.starts_with('[') || t.ends_with(':') || inner.split_whitespace().count() <= 3)).then(|| inner.to_string())
}

fn parse_chordpro(text: &str) -> Sheet {
    let mut s = Sheet::default();
    for raw in text.lines() {
        let l = raw.trim_end();
        let t = l.trim();
        if t.starts_with('#') {
            continue; // a ChordPro comment for whoever edits the file
        }
        if t.starts_with('{') && t.ends_with('}') {
            let inner = &t[1..t.len() - 1];
            let (k, v) = inner.split_once(':').map(|(k, v)| (k.trim(), v.trim())).unwrap_or((inner.trim(), ""));
            match k.to_lowercase().as_str() {
                "title" | "t" => s.title = v.to_string(),
                "subtitle" | "st" | "artist" | "composer" => {
                    if s.artist.is_empty() {
                        s.artist = v.to_string();
                    }
                }
                "key" => s.key = Chord::parse(v),
                "capo" => s.capo = v.parse().unwrap_or(0),
                "tempo" => s.tempo = v.parse().ok(),
                "comment" | "c" | "comment_italic" | "ci" | "comment_box" | "cb" | "highlight" => s.lines.push(Line::Comment(v.to_string())),
                "start_of_chorus" | "soc" => s.lines.push(Line::Section(if v.is_empty() { "Chorus".into() } else { v.to_string() })),
                "start_of_verse" | "sov" => s.lines.push(Line::Section(if v.is_empty() { "Verse".into() } else { v.to_string() })),
                "start_of_bridge" | "sob" => s.lines.push(Line::Section(if v.is_empty() { "Bridge".into() } else { v.to_string() })),
                "chorus" => s.lines.push(Line::Comment("Chorus".into())),
                _ => {}
            }
            continue;
        }
        if t.is_empty() {
            s.lines.push(Line::Blank);
            continue;
        }
        if let Some(sec) = section_line(t).filter(|_| !t.contains("][")) {
            if Chord::parse(t.trim_matches(['[', ']'])).is_none() {
                s.lines.push(Line::Section(sec));
                continue;
            }
        }
        // [C]words with [G]chords in them
        let mut chords = Vec::new();
        let mut text = String::new();
        let mut rest = l;
        while let Some(a) = rest.find('[') {
            text.push_str(&rest[..a]);
            let Some(b) = rest[a..].find(']') else {
                text.push_str(&rest[a..]);
                rest = "";
                break;
            };
            let name = &rest[a + 1..a + b];
            match Chord::parse(name) {
                Some(c) => chords.push((text.chars().count(), c)),
                None => text.push_str(&rest[a..a + b + 1]),
            }
            rest = &rest[a + b + 1..];
        }
        text.push_str(rest);
        s.lines.push(Line::Lyric { chords, text: text.trim_end().to_string() });
    }
    s
}

fn parse_plain(text: &str) -> Sheet {
    let mut s = Sheet::default();
    let lines: Vec<&str> = text.lines().map(|l| l.trim_end()).collect();
    let mut i = 0;
    // a title and artist at the top, as "Song – Artist" or two short lines, when there's no chord
    // in them
    while i < lines.len() {
        let l = lines[i];
        let t = l.trim();
        if t.is_empty() {
            s.lines.push(Line::Blank);
            i += 1;
            continue;
        }
        if let Some(rest) = t.strip_prefix("Capo").or_else(|| t.strip_prefix("capo").or_else(|| t.strip_prefix("CAPO"))) {
            let n: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = n.parse() {
                s.capo = n;
                i += 1;
                continue;
            }
        }
        if let Some(rest) = t.strip_prefix("Key:").or_else(|| t.strip_prefix("Key ")) {
            if let Some(k) = Chord::parse(rest.trim()) {
                s.key = Some(k);
                i += 1;
                continue;
            }
        }
        if let Some(sec) = section_line(t) {
            s.lines.push(Line::Section(sec));
            i += 1;
            continue;
        }
        if let Some(chords) = chord_line(l) {
            // the words under it, if the next line is words
            let next = lines.get(i + 1).copied().unwrap_or("");
            if !next.trim().is_empty() && chord_line(next).is_none() && section_line(next.trim()).is_none() {
                s.lines.push(Line::Lyric { chords, text: next.to_string() });
                i += 2;
            } else {
                s.lines.push(Line::Lyric { chords, text: String::new() });
                i += 1;
            }
            continue;
        }
        s.lines.push(Line::Lyric { chords: Vec::new(), text: l.to_string() });
        i += 1;
    }
    // a first line of words with no chord anywhere near, before the first chord: the title
    if s.title.is_empty() {
        let first_words = s.lines.iter().position(|l| matches!(l, Line::Lyric { chords, text } if chords.is_empty() && !text.trim().is_empty()));
        let first_chord = s.lines.iter().position(|l| matches!(l, Line::Lyric { chords, .. } if !chords.is_empty()));
        if let (Some(w), Some(c)) = (first_words, first_chord) {
            if w < c {
                if let Line::Lyric { text, .. } = s.lines.remove(w) {
                    let t = text.trim().to_string();
                    match t.split_once(" - ").or_else(|| t.split_once(" – ")).or_else(|| t.split_once(" by ")) {
                        Some((a, b)) => {
                            s.title = a.trim().to_string();
                            s.artist = b.trim().to_string();
                        }
                        None => s.title = t,
                    }
                }
            }
        }
    }
    s
}

/// Read a chord sheet in either form.
pub fn parse(text: &str) -> Sheet {
    let chordpro = text.lines().any(|l| {
        let t = l.trim();
        (t.starts_with('{') && t.ends_with('}') && t.contains(':')) || {
            // [C] inline in a line of words (not a lone "[Chorus]")
            let mut n = 0;
            let mut rest = t;
            while let Some(a) = rest.find('[') {
                match rest[a..].find(']') {
                    Some(b) => {
                        if Chord::parse(&rest[a + 1..a + b]).is_some() {
                            n += 1;
                        }
                        rest = &rest[a + b + 1..];
                    }
                    None => break,
                }
            }
            n > 0 && t.replace(|c: char| c == '[' || c == ']', "").len() > 6
        }
    });
    let mut s = if chordpro { parse_chordpro(text) } else { parse_plain(text) };
    // (no blank lines at either end)
    while s.lines.first() == Some(&Line::Blank) {
        s.lines.remove(0);
    }
    while s.lines.last() == Some(&Line::Blank) {
        s.lines.pop();
    }
    // with a capo, a sheet's chords are the shapes you finger: kept as the chords that sound
    if s.capo != 0 {
        let by = s.capo;
        for l in s.lines.iter_mut() {
            if let Line::Lyric { chords, .. } = l {
                for c in chords.iter_mut() {
                    c.1 = c.1.transposed(by);
                }
            }
        }
    }
    s
}

/// The sheet as ChordPro, transposed by `by`, for saving (with a capo, the chords written as the
/// shapes you finger, as chord sheets do).
pub fn to_chordpro(s: &Sheet, by: i32) -> String {
    let flats = wants_flats(s, by - s.capo);
    let mut out = String::new();
    if !s.title.is_empty() {
        out.push_str(&format!("{{title: {}}}\n", s.title));
    }
    if !s.artist.is_empty() {
        out.push_str(&format!("{{artist: {}}}\n", s.artist));
    }
    if let Some(k) = &s.key {
        out.push_str(&format!("{{key: {}}}\n", k.transposed(by).name(flats)));
    }
    if s.capo != 0 {
        out.push_str(&format!("{{capo: {}}}\n", s.capo));
    }
    if let Some(t) = s.tempo {
        out.push_str(&format!("{{tempo: {t}}}\n"));
    }
    out.push('\n');
    for l in &s.lines {
        match l {
            Line::Blank => out.push('\n'),
            Line::Section(n) => out.push_str(&format!("{{comment: {n}}}\n")),
            Line::Comment(c) => out.push_str(&format!("{{comment: {c}}}\n")),
            Line::Lyric { chords, text } => {
                let chars: Vec<char> = text.chars().collect();
                let mut at = 0;
                let mut line = String::new();
                for (col, c) in chords {
                    while at < *col && at < chars.len() {
                        line.push(chars[at]);
                        at += 1;
                    }
                    // (past the end of the words: spaces up to it)
                    while at < *col {
                        line.push(' ');
                        at += 1;
                    }
                    line.push_str(&format!("[{}]", c.transposed(by - s.capo).name(flats)));
                }
                line.extend(chars.iter().skip(at));
                out.push_str(line.trim_end());
                out.push('\n');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chords_parse_and_words_dont() {
        for c in ["C", "Am", "F#m7", "Bb", "Bbmaj7", "Dsus4", "G/B", "C#dim", "E7", "Aadd9", "Bm7b5", "D/F#", "Cmaj9", "A5", "E7(#9)"] {
            assert!(Chord::parse(c).is_some(), "{c}");
        }
        for w in ["And", "Bird", "Amazing", "Day", "Every", "Am I", "Go", "Baby", "Ebony", "Feel"] {
            assert!(Chord::parse(w).is_none(), "{w}");
        }
        assert_eq!(Chord::parse("G/B").unwrap().bass, Some(11));
        assert_eq!(Chord::parse("Bbm7").unwrap().name(true), "Bbm7");
        assert_eq!(Chord::parse("C").unwrap().transposed(-1).name(false), "B");
        assert_eq!(Chord::parse("D/F#").unwrap().transposed(2).name(false), "E/G#");
    }

    #[test]
    fn plain_sheets() {
        let s = parse("Wild Mountain Thyme - Trad.\nCapo 2\n\n[Verse 1]\nG          C        G\nOh the summer time is coming\nC          G    Em\nAnd the trees are sweetly blooming\n\nChorus:\nC     G\nWill ye go\n");
        assert_eq!(s.title, "Wild Mountain Thyme");
        assert_eq!(s.artist, "Trad.");
        assert_eq!(s.capo, 2);
        assert_eq!(s.lines[0], Line::Section("Verse 1".into()));
        match &s.lines[1] {
            Line::Lyric { chords, text } => {
                assert_eq!(text, "Oh the summer time is coming");
                // (capo 2: G, C, G shapes sound as A, D, A)
                assert_eq!(chords.iter().map(|c| (c.0, c.1.name(false))).collect::<Vec<_>>(), vec![(0, "A".to_string()), (11, "D".to_string()), (20, "A".to_string())]);
            }
            l => panic!("{l:?}"),
        }
        assert!(s.lines.contains(&Line::Section("Chorus".into())));
        assert_eq!(distinct(&s).iter().map(|c| c.name(false)).collect::<Vec<_>>(), ["A", "D", "F#m"]);
    }

    #[test]
    fn chordpro_round_trip() {
        let src = "{title: Tune}\n{key: G}\n{start_of_chorus}\n[G]Oh the [C]summer [G]time\n[D] [G]\n";
        let s = parse(src);
        assert_eq!(s.title, "Tune");
        assert_eq!(s.key.as_ref().unwrap().name(false), "G");
        match &s.lines[1] {
            Line::Lyric { chords, text } => {
                assert_eq!(text, "Oh the summer time");
                assert_eq!(chords.iter().map(|c| c.0).collect::<Vec<_>>(), [0, 7, 14]);
            }
            l => panic!("{l:?}"),
        }
        // up a tone: G → A, and back in the same places
        let up = parse(&to_chordpro(&s, 2));
        assert_eq!(sequence(&up).iter().map(|c| c.name(false)).collect::<Vec<_>>(), ["A", "D", "A", "E", "A"]);
        // a capo: the sheet's chords are shapes; they sound up that far, and save back as shapes
        let c = parse("Capo 2\nG    D\nSing it\n");
        assert_eq!(sequence(&c).iter().map(|c| c.name(false)).collect::<Vec<_>>(), ["A", "E"]);
        assert_eq!(sequence(&parse(&to_chordpro(&c, 0))).iter().map(|c| c.name(false)).collect::<Vec<_>>(), ["A", "E"]);
        assert!(to_chordpro(&c, 0).contains("[G]Sing [D]it"), "{}", to_chordpro(&c, 0));
        // to F: flats
        assert!(wants_flats(&s, -2));
        assert_eq!(Chord::parse("G").unwrap().transposed(3).name(wants_flats(&s, 3)), "Bb");
    }
}
