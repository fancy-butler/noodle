// Noodle — naming the chord you're holding (C, Am7, F/A, Bdim…), for the readout.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

const NAMES: [&str; 12] = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];

/// (suffix, intervals from the root). Earlier = preferred when two names fit equally.
const KINDS: &[(&str, &[u8])] = &[
    ("", &[0, 4, 7]),
    ("m", &[0, 3, 7]),
    ("7", &[0, 4, 7, 10]),
    ("maj7", &[0, 4, 7, 11]),
    ("m7", &[0, 3, 7, 10]),
    ("dim", &[0, 3, 6]),
    ("m7♭5", &[0, 3, 6, 10]),
    ("dim7", &[0, 3, 6, 9]),
    ("aug", &[0, 4, 8]),
    ("sus4", &[0, 5, 7]),
    ("sus2", &[0, 2, 7]),
    ("6", &[0, 4, 7, 9]),
    ("m6", &[0, 3, 7, 9]),
    ("7sus4", &[0, 5, 7, 10]),
    ("m(maj7)", &[0, 3, 7, 11]),
    ("add9", &[0, 2, 4, 7]),
    ("m(add9)", &[0, 2, 3, 7]),
    ("9", &[0, 2, 4, 7, 10]),
    ("maj9", &[0, 2, 4, 7, 11]),
    ("m9", &[0, 2, 3, 7, 10]),
    ("7♭9", &[0, 1, 4, 7, 10]),
    ("5", &[0, 7]),
];

fn mask(pcs: &[u8]) -> u16 {
    pcs.iter().fold(0, |m, p| m | 1 << (p % 12))
}

/// The chord these notes make, if they make one: e.g. "Am7", "C/E", "G7 (no 5)".
pub fn name(notes: &[u8]) -> Option<String> {
    if notes.len() < 2 {
        return None;
    }
    let held = mask(notes);
    if held.count_ones() < 2 {
        return None;
    }
    let bass = *notes.iter().min()? % 12;
    let mut best: Option<(i32, String)> = None;
    for root in 0..12u8 {
        for (ki, (suf, iv)) in KINDS.iter().enumerate() {
            let full = iv.iter().fold(0u16, |m, i| m | 1 << ((root + i) % 12));
            // the 5th may be left out of anything with more than three notes in it (or a triad
            // played as two notes is too ambiguous: only power chords for two)
            let no5 = full & !(1 << ((root + 7) % 12));
            let (fits, missing5) = if held == full {
                (true, false)
            } else if iv.len() >= 4 && iv.contains(&7) && held == no5 {
                (true, true)
            } else {
                (false, false)
            };
            if !fits {
                continue;
            }
            // prefer: the bass as root, then the simpler name, then a complete chord
            let score = (if root == bass { 100 } else { 0 }) - ki as i32 - if missing5 { 20 } else { 0 };
            let mut s = format!("{}{}", NAMES[root as usize], suf);
            if missing5 {
                s += " (no 5)";
            }
            if root != bass {
                s = format!("{s}/{}", NAMES[bass as usize]);
            }
            if best.as_ref().is_none_or(|b| score > b.0) {
                best = Some((score, s));
            }
        }
    }
    best.map(|b| b.1)
}

#[cfg(test)]
mod tests {
    use super::name;

    #[test]
    fn names_the_usual_chords() {
        assert_eq!(name(&[60, 64, 67]).as_deref(), Some("C"));
        assert_eq!(name(&[57, 60, 64]).as_deref(), Some("Am"));
        assert_eq!(name(&[64, 67, 72]).as_deref(), Some("C/E"));
        assert_eq!(name(&[57, 60, 64, 67]).as_deref(), Some("Am7"));
        assert_eq!(name(&[55, 59, 62, 65]).as_deref(), Some("G7"));
        assert_eq!(name(&[55, 59, 65]).as_deref(), Some("G7 (no 5)"));
        assert_eq!(name(&[59, 62, 65]).as_deref(), Some("Bdim"));
        assert_eq!(name(&[62, 69]).as_deref(), Some("D5"));
        assert_eq!(name(&[60]), None);
        assert_eq!(name(&[60, 61, 62]), None);
    }
}
