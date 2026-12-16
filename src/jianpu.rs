// Noodle — jianpu (简谱, numbered notation): reading a tune's notes as numbers,
// and typed or pasted jianpu turned into a tune.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// 1 2 3 4 5 6 7 are the scale degrees of the major scale on the key named by
// "1=D"; a dot above raises a note an octave, a dot below lowers it; 0 is a rest.
// A plain number lasts a beat (a quarter note); each underline halves it, each
// "-" after it adds a beat, and a "·" after it adds half again.
//
// Typed jianpu follows the jianpu-ly conventions (the common plain-text form):
//   1=D  2/4  title=…      key, time, title (on their own or among the notes)
//   1 2 3 4 5 6 7 0         degrees, 0 = rest
//   1' 1''  1, 1,,          octave up / down (8 and 9 also mean 1' and 2')
//   #4 b7                   sharp / flat
//   q5 s5 d5                quaver (one underline), semiquaver (two), demisemiquaver (three)
//   5.  q5.                 dotted
//   5 -   5 - - -           held for two / four beats
//   |  ||  |: :|            bar lines and repeats
//   ~ or ( )                ties and slurs (a tie joins two of the same note)

/// The degree spelling of each semitone above "1" (the usual jianpu choices).
const DEGREE: [(u8, i8); 12] = [(1, 0), (1, 1), (2, 0), (3, -1), (3, 0), (4, 0), (4, 1), (5, 0), (5, 1), (6, 0), (7, -1), (7, 0)];

/// Semitones above "1" for each degree 1..7.
const SEMIS: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

/// Where "1" sits for a key: the major scale's tonic that holds the mode (D dorian → 1=C).
pub fn do_pc(tonic: u8, scale: &str) -> u8 {
    let s = scale.to_lowercase();
    let off = if s.contains("aeolian") || s.contains("minor") {
        9
    } else if s.contains("dorian") {
        2
    } else if s.contains("phrygian") {
        4
    } else if s.contains("lydian") {
        5
    } else if s.contains("mixolydian") {
        7
    } else if s.contains("locrian") {
        11
    } else {
        0
    };
    ((tonic as i32 - off).rem_euclid(12)) as u8
}

/// A note as jianpu: (digit 1–7, accidental −1/0/+1, octave dots: + above, − below),
/// with `base` the MIDI note of the undotted "1".
pub fn degree(key: u8, base: i32) -> (u8, i8, i32) {
    let d = key as i32 - base;
    let (dg, acc) = DEGREE[d.rem_euclid(12) as usize];
    (dg, acc, d.div_euclid(12))
}

/// The undotted "1" for a tune: the octave of `do_pc` that leaves the fewest dots.
pub fn base_for(keys: &[u8], do_pc: u8) -> i32 {
    if keys.is_empty() {
        return 60 + do_pc as i32;
    }
    (2..7)
        .map(|o| 12 * o + do_pc as i32)
        .min_by_key(|b| keys.iter().filter(|k| !(*b..*b + 12).contains(&(**k as i32))).count() * 100 + keys.iter().filter(|k| (**k as i32) < *b).count())
        .unwrap_or(60 + do_pc as i32)
}

#[allow(dead_code)]
pub const PC_NAMES: [&str; 12] = ["C", "D♭", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];

/// "1=D" and friends → pitch class.
fn key_pc(s: &str) -> Option<u8> {
    let s = s.trim();
    let mut ch = s.chars();
    let l = ch.next()?.to_ascii_uppercase();
    let mut pc = match l {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    for c in ch {
        match c {
            '#' | '♯' => pc += 1,
            'b' | '♭' => pc -= 1,
            _ => break,
        }
    }
    // "#F" and "bB" (accidental written first, as on many charts)
    Some((pc as i32).rem_euclid(12) as u8)
}

fn key_pc_any(s: &str) -> Option<u8> {
    let s = s.trim();
    if let Some(r) = s.strip_prefix('#').or_else(|| s.strip_prefix('♯')) {
        return key_pc(r).map(|p| (p + 1) % 12);
    }
    if let Some(r) = s.strip_prefix('b').or_else(|| s.strip_prefix('♭')) {
        if r.chars().next().map(|c| "ABCDEFGabcdefg".contains(c)).unwrap_or(false) {
            return key_pc(r).map(|p| (p + 11) % 12);
        }
    }
    key_pc(s)
}

/// Does this text look like typed jianpu (and not ABC)?
pub fn looks_like(text: &str) -> bool {
    if text.lines().any(|l| l.trim_start().starts_with("K:")) {
        return false;
    }
    let toks: Vec<&str> = text.split_whitespace().collect();
    let notes = toks.iter().filter(|t| t.chars().any(|c| ('0'..='9').contains(&c)) && t.chars().all(|c| "0123456789#b',.qsdh-~()[]|:".contains(c))).count();
    notes >= 4 && notes * 2 >= toks.len()
}

/// Typed jianpu → an ABC tune Noodle can play.
pub fn to_abc(text: &str) -> Result<String, String> {
    let mut title = String::new();
    let mut do_pc_: u8 = 0;
    let mut meter = String::from("4/4");
    let mut body = String::new();
    let mut notes = 0;
    // pending note: (midi or None for a rest, length in sixteenths)
    let mut last: Option<(Option<i32>, u32)> = None;
    let mut tie_next = false;
    let mut bar_acc: [Option<i8>; 7] = [None; 7];
    let mut base_oct = 0i32;
    let flush = |body: &mut String, last: &mut Option<(Option<i32>, u32)>, tie: bool, bar_acc: &mut [Option<i8>; 7]| {
        let Some((m, len)) = last.take() else { return };
        // L:1/16, so the length is just the count of sixteenths
        let lsuf = if len == 1 { String::new() } else { len.to_string() };
        match m {
            None => body.push_str(&format!("z{lsuf} ")),
            Some(m) => {
                // spell with sharps (letter, accidental) and carry accidentals through the bar
                const SP: [(usize, i8); 12] = [(0, 0), (0, 1), (1, 0), (2, -1), (2, 0), (3, 0), (3, 1), (4, 0), (4, 1), (5, 0), (6, -1), (6, 0)];
                let (li, acc) = SP[m.rem_euclid(12) as usize];
                let cur = bar_acc[li].unwrap_or(0);
                let mut s = String::new();
                if acc != cur {
                    s.push_str(match acc {
                        1 => "^",
                        -1 => "_",
                        _ => "=",
                    });
                }
                bar_acc[li] = Some(acc);
                let letter = b"CDEFGAB"[li] as char;
                let oct = m.div_euclid(12) - 1; // MIDI 60 = C4
                if oct >= 5 {
                    s.push(letter.to_ascii_lowercase());
                    for _ in 5..oct {
                        s.push('\'');
                    }
                } else {
                    s.push(letter);
                    for _ in oct..4 {
                        s.push(',');
                    }
                }
                s.push_str(&lsuf);
                if tie {
                    s.push('-');
                }
                body.push_str(&s);
                body.push(' ');
            }
        }
    };
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('%') {
            continue;
        }
        if let Some(t) = line.strip_prefix("title=").or_else(|| line.strip_prefix("T:")) {
            title = t.trim().to_string();
            continue;
        }
        // lyrics and other jianpu-ly lines we don't play
        if line.starts_with("L:") || line.starts_with("H:") {
            continue;
        }
        for tok in line.split_whitespace() {
            // key: 1=D (or 6=B: B is "6", so 1 is D)
            if let Some((l, r)) = tok.split_once('=') {
                if let (Ok(deg), Some(pc)) = (l.parse::<usize>(), key_pc_any(r)) {
                    if (1..=7).contains(&deg) {
                        do_pc_ = ((pc as i32 - SEMIS[deg - 1]).rem_euclid(12)) as u8;
                    }
                }
                continue;
            }
            if tok.contains('/') && tok.chars().all(|c| c.is_ascii_digit() || c == '/') {
                flush(&mut body, &mut last, std::mem::take(&mut tie_next), &mut bar_acc);
                if notes == 0 && last.is_none() {
                    meter = tok.to_string();
                } else {
                    body.push_str(&format!("[M:{tok}] "));
                }
                continue;
            }
            match tok {
                "<" => {
                    base_oct -= 1;
                    continue;
                }
                ">" => {
                    base_oct += 1;
                    continue;
                }
                "-" => {
                    if let Some(l) = last.as_mut() {
                        l.1 += 4;
                    }
                    continue;
                }
                "~" => {
                    tie_next = true;
                    continue;
                }
                "|" | "||" | "|]" | "|:" | ":|" | ":|:" | "::" => {
                    flush(&mut body, &mut last, std::mem::take(&mut tie_next), &mut bar_acc);
                    body.push_str(match tok {
                        "||" | "|]" => "|] ",
                        "|:" => "|: ",
                        ":|" => ":| ",
                        ":|:" | "::" => ":|: ",
                        _ => "| ",
                    });
                    bar_acc = [None; 7];
                    continue;
                }
                _ => {}
            }
            // a note: [q s d]* [#b]* digit ['',]* [.]* [~]
            let t = tok.trim_matches(|c| c == '(' || c == ')');
            let mut halves = 0u32;
            let mut acc = 0i32;
            let mut digit: Option<u32> = None;
            let mut oct = 0i32;
            let mut dots = 0u32;
            let mut tie = false;
            let mut ok = true;
            for c in t.chars() {
                match c {
                    'q' => halves += 1,
                    's' => halves += 2,
                    'd' => halves += 3,
                    '#' | '♯' => acc += 1,
                    'b' | '♭' => acc -= 1,
                    '0'..='9' if digit.is_none() => digit = c.to_digit(10),
                    '\'' => oct += 1,
                    ',' => oct -= 1,
                    '.' => dots += 1,
                    '~' => tie = true,
                    _ => ok = false,
                }
            }
            let Some(mut dg) = digit.filter(|_| ok) else { continue };
            // 8 and 9: shortcuts for 1' and 2'
            if dg >= 8 {
                dg -= 7;
                oct += 1;
            }
            flush(&mut body, &mut last, std::mem::take(&mut tie_next), &mut bar_acc);
            // sixteenths: a beat is 4; each underline halves it; dots add half, then a quarter…
            let mut len = 4u32 >> halves.min(2);
            if halves >= 3 {
                len = 1; // demisemiquavers round up to sixteenths
            }
            let mut add = len / 2;
            for _ in 0..dots {
                len += add;
                add /= 2;
            }
            let m = if dg == 0 { None } else { Some(60 + do_pc_ as i32 + SEMIS[dg as usize - 1] + acc + 12 * (oct + base_oct)) };
            last = Some((m, len.max(1)));
            tie_next = tie;
            notes += 1;
        }
        body.push('\n');
    }
    flush(&mut body, &mut last, tie_next, &mut bar_acc);
    if notes == 0 {
        return Err("No jianpu notes found — numbers 1 to 7 (0 for a rest), with 1=D for the key.".into());
    }
    let key = ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"][do_pc_ as usize];
    let mut out = String::from("X:1\n");
    out.push_str(&format!("T:{}\n", if title.is_empty() { "Jianpu tune" } else { &title }));
    // every accidental is written on the note, so the key is named with no signature ("exp")
    out.push_str(&format!("M:{meter}\nL:1/16\nK:{key} exp\n"));
    out.push_str(body.trim());
    out.push('\n');
    Ok(out)
}

/// A tune as typed jianpu (the form `to_abc` reads), from its ABC: "1=D 2/4" and the
/// melody, a bar to a `|`, four bars to a line.
pub fn from_abc(abc: &str) -> Option<String> {
    let (song, info) = crate::abc::to_song(abc, 0, 74).ok()?;
    let dp = do_pc(info.tonic, info.scale);
    let mel: Vec<&crate::song::SongNote> = song.notes.iter().filter(|n| n.ch == 0).collect();
    if mel.is_empty() {
        return None;
    }
    let qs = 60.0 / song.qpm.max(1.0) as f64;
    let keys: Vec<u8> = mel.iter().map(|n| n.key).collect();
    let base = base_for(&keys, dp);
    let mut out = format!("1={}", ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"][dp as usize]);
    if !info.meter.trim().is_empty() && info.meter.trim() != "none" {
        out.push_str(&format!(" {}", info.meter.trim()));
    }
    out.push('\n');
    // a length in sixteenths as jianpu pieces: (prefix, dashes, dot); longer ones tie
    fn pieces(mut six: u32) -> Vec<(&'static str, u32, bool)> {
        let mut v = Vec::new();
        while six > 0 {
            let p = match six {
                s if s >= 16 => (s / 4 * 4).min(16),
                12.. => 12,
                8.. => 8,
                6.. => 6,
                4.. => 4,
                3 => 3,
                2 => 2,
                _ => 1,
            };
            v.push(match p {
                1 => ("s", 0, false),
                2 => ("q", 0, false),
                3 => ("q", 0, true),
                4 => ("", 0, false),
                6 => ("", 0, true),
                p => ("", p / 4 - 1, false),
            });
            six -= p;
        }
        v
    }
    let note_txt = |key: Option<u8>, pre: &str, dot: bool| -> String {
        let mut s = pre.to_string();
        match key {
            None => s.push('0'),
            Some(k) => {
                let (dg, acc, oct) = degree(k, base);
                s.push_str(match acc {
                    1 => "#",
                    -1 => "b",
                    _ => "",
                });
                s.push_str(&dg.to_string());
                for _ in 0..oct.max(0) {
                    s.push('\'');
                }
                for _ in 0..(-oct).max(0) {
                    s.push(',');
                }
            }
        }
        if dot {
            s.push('.');
        }
        s
    };
    let mut bars_done = 0usize;
    let mut bars_on_line = 0;
    let mut line = String::new();
    let mut t = 0.0;
    let bar_at = |t: f64| song.bars.partition_point(|b| *b <= t + 1e-3);
    // events: notes, and rests where there's a real gap (and before a late first note)
    let mut evs: Vec<(f64, f64, Option<u8>)> = Vec::new();
    for (i, n) in mel.iter().enumerate() {
        if n.start > t + 0.4 * qs {
            evs.push((t, n.start, None));
        }
        let next = mel.get(i + 1).map(|m| m.start);
        // Noodle plays a tune's notes at 90% of their length; the written length is the rest
        let full = n.start + (n.end - n.start) / 0.9;
        let end = match next {
            Some(s) if (s - full) / qs < 0.3 => s,
            _ => full,
        };
        evs.push((n.start, end, Some(n.key)));
        t = end;
    }
    // a note across a bar line is written as two, tied over it
    let mut segs: Vec<(f64, f64, Option<u8>, bool)> = Vec::new();
    for (s, e, k) in evs {
        let mut a = s;
        for b in song.bars.iter().copied().filter(|b| *b > s + 0.05 * qs && *b < e - 0.05 * qs) {
            segs.push((a, b, k, k.is_some()));
            a = b;
        }
        segs.push((a, e, k, false));
    }
    for (s, e, k, tied) in segs {
        let b = bar_at(s);
        while bars_done < b {
            if !line.is_empty() {
                line.push_str("| ");
                bars_on_line += 1;
            }
            bars_done += 1;
            if bars_on_line == 4 {
                out.push_str(line.trim_end());
                out.push('\n');
                line.clear();
                bars_on_line = 0;
            }
        }
        let six = (((e - s) / qs) * 4.0).round().max(1.0) as u32;
        let ps = pieces(six);
        for (j, (pre, dashes, dot)) in ps.iter().enumerate() {
            line.push_str(&note_txt(k, pre, *dot));
            line.push(' ');
            for _ in 0..*dashes {
                line.push_str("- ");
            }
            if (j + 1 < ps.len() && k.is_some()) || (j + 1 == ps.len() && tied) {
                line.push_str("~ ");
            }
        }
    }
    if !line.trim().is_empty() {
        out.push_str(line.trim_end());
        out.push_str(" ||\n");
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(abc: &str) -> Vec<(u8, f64)> {
        let (song, _) = crate::abc::to_song(abc, 0, 74).unwrap();
        let q = 60.0 / song.qpm as f64;
        // lengths start to start (Noodle leaves a breath between notes), the last one to its end
        let ns: Vec<_> = song.notes.iter().filter(|n| n.ch == 0).collect();
        (0..ns.len()).map(|i| (ns[i].key, (((if i + 1 < ns.len() { ns[i + 1].start } else { ns[i].end }) - ns[i].start) / q * 4.0).round() / 4.0)).collect()
    }

    #[test]
    fn degrees_and_octaves() {
        // 1=D: D4 is "1"
        assert_eq!(degree(62, 62), (1, 0, 0));
        assert_eq!(degree(61, 62), (7, 0, -1));
        assert_eq!(degree(76, 62), (2, 0, 1));
        assert_eq!(degree(68, 62), (4, 1, 0));
        assert_eq!(do_pc(2, "Dorian"), 0);
        assert_eq!(do_pc(9, "Natural minor (Aeolian)"), 0);
        assert_eq!(do_pc(7, "Major (Ionian)"), 7);
        // a G tune sitting between D4 and E5: "1" is G4 … not G3
        assert_eq!(base_for(&[62, 67, 71, 74, 76], 7), 67);
    }

    #[test]
    fn typed_jianpu_plays() {
        // Mo Li Hua's opening, 1=F 2/4
        let src = "title=Mo Li Hua\n1=F 2/4\n3 q3 q5 | q6 q1' q1' q6 | 5 q5 q6 | 5 - |";
        assert!(looks_like(src));
        let abc = to_abc(src).unwrap();
        assert!(abc.contains("T:Mo Li Hua"), "{abc}");
        assert!(abc.contains("M:2/4"), "{abc}");
        let k = keys(&abc);
        // F major: 3 = A4, 5 = C5, 6 = D5, 1' = F5
        assert_eq!(k[0], (69, 1.0));
        assert_eq!(k[1], (69, 0.5));
        assert_eq!(k[2], (72, 0.5));
        assert_eq!(k[4], (77, 0.5));
        assert_eq!(k[k.len() - 1].0, 72);
        assert!(abc.contains("c8 |"), "{abc}");
    }

    #[test]
    fn accidentals_dots_rests_and_ties() {
        let abc = to_abc("1=C 4/4\n#4 4 5. q6 | 0 1, b7, ~ 7, |").unwrap();
        let k = keys(&abc);
        assert_eq!(k[0], (66, 1.0));
        assert_eq!(k[1], (65, 1.0));
        assert_eq!(k[2], (67, 1.5));
        // the rest after 6 counts toward its gap
        assert_eq!(k[3], (69, 1.5));
        assert_eq!(k[4], (48, 1.0));
        // b7, tied to b7,? no: "b7, ~ 7," ties to a natural 7 — two notes
        assert_eq!(k[5].0, 58);
        // 6=B means 1=D
        let abc = to_abc("6=B 3/4\n6 1' 3'").unwrap();
        assert_eq!(keys(&abc)[0].0, 71);
        assert!(!looks_like("X:1\nK:D\nABC"));
    }

    #[test]
    fn round_trip() {
        let src = "1=F 2/4\n3 q3 q5 | q6 q1' q1' q6 | 5 q5 q6 | 5 - |";
        let abc = to_abc(src).unwrap();
        let back = from_abc(&abc).unwrap();
        assert!(back.starts_with("1=F 2/4\n"), "{back}");
        assert!(back.contains("3 q3 q5 | q6 q1' q1' q6 | 5 q5 q6 | 5 - ||"), "{back}");
        // and an ABC tune in D dorian reads 1=C
        let j = from_abc("X:1\nM:4/4\nL:1/8\nK:Ddor\nD2 E2 F2 G2|A4 z4|").unwrap();
        assert!(j.starts_with("1=C 4/4\n2 3 4 5 | 6 - ||"), "{j}");
        // over the bar line: tied, and a late start gets its rest
        let j = from_abc("X:1\nM:2/4\nL:1/4\nK:C\nz/2 C/2 D- | D3/4 E/4 F |").unwrap();
        assert!(j.contains("q0 q1 2 ~ | q2. s3 4 ||"), "{j}");
        // and reads back as the same tune
        let again = to_abc(&j).unwrap();
        let (a, _) = crate::abc::to_song(&again, 0, 74).unwrap();
        assert_eq!(a.notes.iter().filter(|n| n.ch == 0).map(|n| n.key).collect::<Vec<_>>(), vec![60, 62, 64, 65]);
    }
}
