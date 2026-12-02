// Noodle — string instruments: where a note is on the neck (guitar, bass, ukuleles, mandolin,
// violin family, banjo), and chord shapes.
//
// Where a note sits is arithmetic from the tuning. Chord shapes: the common open shapes are
// written out (STANDARD); anything else is found by searching the neck for a playable shape
// (four-fret reach, the root, the 3rd and any 7th present, every note in the chord). Every
// shape, written or found, is checked in the tests against the tuning.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

pub struct Strung {
    pub name: &'static str,
    /// open strings, MIDI, in the order you'd read a chord box: lowest-sounding side first
    /// (a re-entrant uke's high G is still the first string drawn)
    pub strings: &'static [u8],
    pub frets: u8,
    /// false for violin family: no frets, the dots are where a finger stops the string
    pub fretted: bool,
    /// guitar-style: strings may be left out (×) at the bass side of a chord
    pub mute_bass: bool,
    /// chord shapes make sense (not for a bass guitar or a bowed string)
    pub chords: bool,
    pub note: &'static str,
}

pub const INSTRUMENTS: &[Strung] = &[
    Strung { name: "Guitar (standard E A D G B E)", strings: &[40, 45, 50, 55, 59, 64], frets: 15, fretted: true, mute_bass: true, chords: true, note: "Written an octave above where it sounds, as guitar music is." },
    Strung { name: "Bass guitar (4-string E A D G)", strings: &[28, 33, 38, 43], frets: 15, fretted: true, mute_bass: true, chords: false, note: "Written an octave above where it sounds." },
    Strung { name: "Bass guitar (5-string B E A D G)", strings: &[23, 28, 33, 38, 43], frets: 15, fretted: true, mute_bass: true, chords: false, note: "Written an octave above where it sounds." },
    Strung { name: "Ukulele, soprano / concert (G C E A)", strings: &[67, 60, 64, 69], frets: 15, fretted: true, mute_bass: false, chords: true, note: "Re-entrant: the G string is the high one." },
    Strung { name: "Ukulele, tenor (G C E A)", strings: &[67, 60, 64, 69], frets: 15, fretted: true, mute_bass: false, chords: true, note: "Re-entrant high G, like the soprano and concert." },
    Strung { name: "Ukulele, tenor low G (G C E A)", strings: &[55, 60, 64, 69], frets: 15, fretted: true, mute_bass: false, chords: true, note: "The G string an octave down: same shapes, a deeper bottom." },
    Strung { name: "Ukulele, baritone (D G B E)", strings: &[50, 55, 59, 64], frets: 15, fretted: true, mute_bass: false, chords: true, note: "Tuned like a guitar's top four strings." },
    Strung { name: "Ukulele, bass (E A D G)", strings: &[28, 33, 38, 43], frets: 15, fretted: true, mute_bass: true, chords: false, note: "Tuned and written like a bass guitar." },
    Strung { name: "Mandolin (G D A E)", strings: &[55, 62, 69, 76], frets: 15, fretted: true, mute_bass: false, chords: true, note: "Pairs of strings, tuned in fifths like a violin." },
    Strung { name: "Violin (G D A E)", strings: &[55, 62, 69, 76], frets: 12, fretted: false, mute_bass: false, chords: false, note: "No frets: the dots are where your finger stops the string, counted in semitones from the nut." },
    Strung { name: "Viola (C G D A)", strings: &[48, 55, 62, 69], frets: 12, fretted: false, mute_bass: false, chords: false, note: "No frets. Read in alto clef; shown here at sounding pitch." },
    Strung { name: "Cello (C G D A)", strings: &[36, 43, 50, 57], frets: 12, fretted: false, mute_bass: false, chords: false, note: "No frets; an octave and a fifth below the viola." },
    Strung { name: "Banjo, 5-string open G (g D G B D)", strings: &[67, 50, 55, 59, 62], frets: 15, fretted: true, mute_bass: false, chords: true, note: "The short 5th string (high g) is drawn first, as in banjo chord boxes." },
];

/// Every place a note can be played: (string index, fret).
pub fn positions(inst: &Strung, midi: u8) -> Vec<(usize, u8)> {
    inst.strings.iter().enumerate().filter_map(|(i, &s)| {
        let f = midi as i32 - s as i32;
        (0..=inst.frets as i32).contains(&f).then_some((i, f as u8))
    }).collect()
}

/// A chord shape: a fret per string, None = not played (×).
pub type Shape = Vec<Option<u8>>;

/// Notes a shape sounds.
pub fn shape_notes(inst: &Strung, sh: &Shape) -> Vec<u8> {
    sh.iter().zip(inst.strings).filter_map(|(f, &s)| f.map(|f| s + f)).collect()
}

/// Does a shape play this chord (root pc, tones above the root)? Every note in the chord, and
/// the root and the 3rd (and the 7th, if it has one) all there.
pub fn shape_fits(inst: &Strung, sh: &Shape, root_pc: u8, tones: &[i32]) -> bool {
    let pcs: Vec<i32> = tones.iter().map(|t| (root_pc as i32 + t).rem_euclid(12)).collect();
    let notes = shape_notes(inst, sh);
    if notes.is_empty() || notes.iter().any(|n| !pcs.contains(&((*n % 12) as i32))) {
        return false;
    }
    let has = |iv: i32| notes.iter().any(|n| (*n as i32 - root_pc as i32).rem_euclid(12) == iv.rem_euclid(12));
    // the tones that make the chord what it is: root, the 3rd (or the sus note), the 7th/6th
    let needed: Vec<i32> = tones.iter().copied().filter(|t| *t != 7).collect();
    needed.iter().all(|t| has(*t)) || (needed.len() > 3 && needed.iter().filter(|t| **t != 14).all(|t| has(*t)))
}

// Common open shapes (lowest-sounding string first; -1 = ×). Chord: (root pc, quality, shape).
const X: i8 = -1;
const GUITAR_STANDARD: &[(u8, &str, [i8; 6])] = &[
    (0, "", [X, 3, 2, 0, 1, 0]),
    (9, "", [X, 0, 2, 2, 2, 0]),
    (7, "", [3, 2, 0, 0, 0, 3]),
    (4, "", [0, 2, 2, 1, 0, 0]),
    (2, "", [X, X, 0, 2, 3, 2]),
    (5, "", [1, 3, 3, 2, 1, 1]),
    (9, "m", [X, 0, 2, 2, 1, 0]),
    (4, "m", [0, 2, 2, 0, 0, 0]),
    (2, "m", [X, X, 0, 2, 3, 1]),
    (11, "m", [X, 2, 4, 4, 3, 2]),
    (9, "7", [X, 0, 2, 0, 2, 0]),
    (11, "7", [X, 2, 1, 2, 0, 2]),
    (0, "7", [X, 3, 2, 3, 1, 0]),
    (2, "7", [X, X, 0, 2, 1, 2]),
    (4, "7", [0, 2, 0, 1, 0, 0]),
    (7, "7", [3, 2, 0, 0, 0, 1]),
    (9, "m7", [X, 0, 2, 0, 1, 0]),
    (4, "m7", [0, 2, 0, 0, 0, 0]),
    (2, "m7", [X, X, 0, 2, 1, 1]),
    (0, "maj7", [X, 3, 2, 0, 0, 0]),
    (5, "maj7", [X, X, 3, 2, 1, 0]),
    (9, "maj7", [X, 0, 2, 1, 2, 0]),
    (2, "maj7", [X, X, 0, 2, 2, 2]),
    (4, "maj7", [0, 2, 1, 1, 0, 0]),
    (7, "maj7", [3, 2, 0, 0, 0, 2]),
    (9, "sus4", [X, 0, 2, 2, 3, 0]),
    (2, "sus4", [X, X, 0, 2, 3, 3]),
    (4, "sus4", [0, 2, 2, 2, 0, 0]),
    (9, "sus2", [X, 0, 2, 2, 0, 0]),
    (2, "sus2", [X, X, 0, 2, 3, 0]),
];
const UKE_STANDARD: &[(u8, &str, [i8; 4])] = &[
    (0, "", [0, 0, 0, 3]),
    (5, "", [2, 0, 1, 0]),
    (7, "", [0, 2, 3, 2]),
    (2, "", [2, 2, 2, 0]),
    (9, "", [2, 1, 0, 0]),
    (4, "", [4, 4, 4, 2]),
    (10, "", [3, 2, 1, 1]),
    (9, "m", [2, 0, 0, 0]),
    (4, "m", [0, 4, 3, 2]),
    (2, "m", [2, 2, 1, 0]),
    (7, "m", [0, 2, 3, 1]),
    (0, "m", [0, 3, 3, 3]),
    (11, "m", [4, 2, 2, 2]),
    (7, "7", [0, 2, 1, 2]),
    (0, "7", [0, 0, 0, 1]),
    (9, "7", [0, 1, 0, 0]),
    (4, "7", [1, 2, 0, 2]),
    (9, "m7", [0, 0, 0, 0]),
    (0, "maj7", [0, 0, 0, 2]),
];

pub const QUALITIES: &[(&str, &[i32])] = &[
    ("", &[0, 4, 7]),
    ("m", &[0, 3, 7]),
    ("7", &[0, 4, 7, 10]),
    ("maj7", &[0, 4, 7, 11]),
    ("m7", &[0, 3, 7, 10]),
    ("6", &[0, 4, 7, 9]),
    ("m6", &[0, 3, 7, 9]),
    ("9", &[0, 4, 7, 10, 14]),
    ("maj9", &[0, 4, 7, 11, 14]),
    ("m9", &[0, 3, 7, 10, 14]),
    ("sus2", &[0, 2, 7]),
    ("sus4", &[0, 5, 7]),
    ("°", &[0, 3, 6]),
    ("°7", &[0, 3, 6, 9]),
    ("ø7", &[0, 3, 6, 10]),
    ("+", &[0, 4, 8]),
    ("7♭9", &[0, 4, 7, 10, 13]),
    ("add9", &[0, 4, 7, 14]),
];

// Guitar's movable barre shapes, relative to the barre: the E shape (root on the 6th string)
// and the A shape (root on the 5th). 99 = ×.
const M: i8 = 99;
const E_SHAPES: &[(&str, [i8; 6])] = &[
    ("", [0, 2, 2, 1, 0, 0]),
    ("m", [0, 2, 2, 0, 0, 0]),
    ("7", [0, 2, 0, 1, 0, 0]),
    ("m7", [0, 2, 0, 0, 0, 0]),
    ("maj7", [0, M, 1, 1, 0, M]),
    ("sus4", [0, 2, 2, 2, 0, 0]),
];
const A_SHAPES: &[(&str, [i8; 6])] = &[
    ("", [M, 0, 2, 2, 2, 0]),
    ("m", [M, 0, 2, 2, 1, 0]),
    ("7", [M, 0, 2, 0, 2, 0]),
    ("m7", [M, 0, 2, 0, 1, 0]),
    ("maj7", [M, 0, 2, 1, 2, 0]),
    ("sus4", [M, 0, 2, 2, 3, 0]),
    ("sus2", [M, 0, 2, 2, 0, 0]),
    ("6", [M, 0, 2, 2, 2, 2]),
    ("m6", [M, 0, 2, 2, 1, 2]),
    ("ø7", [M, 0, 1, 0, 1, M]),
    ("9", [M, 0, -1, 0, 0, 0]),
];

fn barre(rel: &[i8; 6], at: u8, frets: u8) -> Option<Shape> {
    rel.iter().map(|&f| if f == M { Some(None) } else { let v = at as i32 + f as i32; (0..=frets as i32).contains(&v).then_some(Some(v as u8)) }).collect()
}

fn standard(inst: &Strung, root_pc: u8, sym: &str) -> Vec<Shape> {
    let to = |v: &[i8]| -> Shape { v.iter().map(|&f| (f >= 0).then_some(f as u8)).collect() };
    if inst.strings == [40, 45, 50, 55, 59, 64] {
        let mut v: Vec<Shape> = GUITAR_STANDARD.iter().filter(|(r, q, _)| *r == root_pc && *q == sym).map(|(_, _, s)| to(s)).collect();
        // then the barre shapes, nearest the nut first
        let mut b: Vec<Shape> = Vec::new();
        for (shapes, open) in [(E_SHAPES, 4u8), (A_SHAPES, 9u8)] {
            if let Some((_, rel)) = shapes.iter().find(|(q, _)| *q == sym) {
                let at = (root_pc + 12 - open) % 12;
                for at in [at, at + 12] {
                    if let Some(sh) = barre(rel, at, inst.frets) {
                        if !v.contains(&sh) && !b.contains(&sh) {
                            b.push(sh);
                        }
                    }
                }
            }
        }
        b.sort_by_key(|s| s.iter().flatten().copied().filter(|f| *f > 0).min().unwrap_or(0));
        v.extend(b);
        v
    } else if inst.strings == [67, 60, 64, 69] || inst.strings == [55, 60, 64, 69] {
        UKE_STANDARD.iter().filter(|(r, q, _)| *r == root_pc && *q == sym).map(|(_, _, s)| to(s)).collect()
    } else {
        Vec::new()
    }
}

/// Up to `max` shapes for a chord: the common open shapes first, then playable ones found on
/// the neck, lowest position first.
pub fn chord_shapes(inst: &Strung, root_pc: u8, sym: &str, tones: &[i32], max: usize) -> Vec<Shape> {
    let mut out: Vec<Shape> = standard(inst, root_pc, sym).into_iter().filter(|s| shape_fits(inst, s, root_pc, tones)).collect();
    let n = inst.strings.len();
    let mut found: Vec<(i32, Shape)> = Vec::new();
    for base in 0..=(inst.frets.saturating_sub(4)) {
        // each string: muted, open, or a fret in base..base+3
        let mut opts: Vec<Vec<Option<u8>>> = Vec::with_capacity(n);
        for i in 0..n {
            // only the bass-side strings of a guitar or bass may be left out
            let mut o: Vec<Option<u8>> = if inst.mute_bass && i + 4 <= n { vec![None, Some(0)] } else { vec![Some(0)] };
            for f in base.max(1)..=(base + 3).min(inst.frets) {
                o.push(Some(f));
            }
            opts.push(o);
        }
        let mut idx = vec![0usize; n];
        loop {
            let sh: Shape = (0..n).map(|i| opts[i][idx[i]]).collect();
            if let Some(score) = judge(inst, &sh, root_pc, tones) {
                found.push((score, sh));
            }
            // next combination
            let mut i = 0;
            while i < n {
                idx[i] += 1;
                if idx[i] < opts[i].len() {
                    break;
                }
                idx[i] = 0;
                i += 1;
            }
            if i == n {
                break;
            }
        }
    }
    found.sort_by_key(|x| x.0);
    for (_, sh) in found {
        if out.len() >= max {
            break;
        }
        // skip near-duplicates (same frets, or the same place on the neck)
        let pos = |s: &Shape| s.iter().flatten().filter(|f| **f > 0).min().copied().unwrap_or(0);
        if out.iter().any(|o| *o == sh || (pos(o) > 0 && pos(o) == pos(&sh))) {
            continue;
        }
        out.push(sh);
    }
    out.truncate(max);
    out
}

/// A shape's cost (lower is better), or None if it isn't playable.
fn judge(inst: &Strung, sh: &Shape, root_pc: u8, tones: &[i32]) -> Option<i32> {
    let n = sh.len();
    let played = sh.iter().filter(|f| f.is_some()).count();
    // muted strings: only at the bass side, and only where that's done (guitar, bass)
    let first = sh.iter().position(|f| f.is_some())?;
    let min_played = if inst.mute_bass { n.min(4) } else { n };
    if sh[first..].iter().any(|f| f.is_none()) || (!inst.mute_bass && first > 0) || played < min_played {
        return None;
    }
    if !shape_fits(inst, sh, root_pc, tones) {
        return None;
    }
    let fretted: Vec<u8> = sh.iter().flatten().copied().filter(|f| *f > 0).collect();
    let (lo, hi) = (fretted.iter().min().copied().unwrap_or(0), fretted.iter().max().copied().unwrap_or(0));
    if hi > 0 && hi - lo > 3 {
        return None;
    }
    // fingers: a barre at the lowest fret counts as one finger
    let at_lo = fretted.iter().filter(|f| **f == lo).count();
    let fingers = fretted.len() - if at_lo > 1 { at_lo - 1 } else { 0 };
    if fingers > 4 {
        return None;
    }
    let notes = shape_notes(inst, sh);
    let bass = notes.first().copied().unwrap_or(0);
    let root_bass = (bass as i32 - root_pc as i32).rem_euclid(12) == 0;
    // re-entrant ukes and fifths-tuned instruments: the root needn't be lowest
    let wants_root_bass = inst.mute_bass || inst.strings.len() >= 5;
    let mut cost = lo as i32 * 3 + (hi - lo) as i32 + fingers as i32;
    cost += (n - played) as i32 * 2;
    // open strings ringing under a shape high on the neck: possible, rarely played
    if lo >= 5 {
        cost += sh.iter().filter(|f| **f == Some(0)).count() as i32 * 6;
    }
    // a 5-string banjo's short drone string is left open
    if inst.strings.len() == 5 && !inst.mute_bass && sh[0].map(|f| f > 0).unwrap_or(false) {
        cost += 20;
    }
    if wants_root_bass && !root_bass {
        cost += 12;
    }
    Some(cost)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_where_the_tuning_puts_them() {
        let g = &INSTRUMENTS[0];
        // middle C (60): A string 15th fret, D string 10th, G string 5th, B string 1st
        let p = positions(g, 60);
        assert!(p.contains(&(1, 15)) && p.contains(&(2, 10)) && p.contains(&(3, 5)) && p.contains(&(4, 1)));
        assert!(!p.iter().any(|x| x.0 == 0 && x.1 > 15));
        // uke: open A string is A4
        assert_eq!(positions(&INSTRUMENTS[3], 69)[..].iter().find(|x| x.1 == 0), Some(&(3, 0)));
    }

    #[test]
    fn every_written_shape_plays_its_chord() {
        let g = &INSTRUMENTS[0];
        for (r, q, s) in GUITAR_STANDARD {
            let tones = QUALITIES.iter().find(|x| x.0 == *q).unwrap().1;
            let sh: Shape = s.iter().map(|&f| (f >= 0).then_some(f as u8)).collect();
            assert!(shape_fits(g, &sh, *r, tones), "guitar {r} {q} {s:?}: {:?}", shape_notes(g, &sh));
        }
        let u = &INSTRUMENTS[3];
        for (r, q, s) in UKE_STANDARD {
            let tones = QUALITIES.iter().find(|x| x.0 == *q).unwrap().1;
            let sh: Shape = s.iter().map(|&f| (f >= 0).then_some(f as u8)).collect();
            assert!(shape_fits(u, &sh, *r, tones), "uke {r} {q} {s:?}");
        }
    }

    #[test]
    fn every_chord_has_shapes_on_every_chord_instrument() {
        for inst in INSTRUMENTS.iter().filter(|i| i.chords) {
            for root in 0..12u8 {
                for (q, tones) in QUALITIES {
                    let shapes = chord_shapes(inst, root, q, tones, 4);
                    // five-note chords can't all fit on four strings, the rest must
                    if tones.len() <= inst.strings.len() {
                        assert!(!shapes.is_empty(), "{} {root} {q}", inst.name);
                    }
                    for s in &shapes {
                        assert!(shape_fits(inst, s, root, tones), "{} {root} {q} {s:?}", inst.name);
                    }
                }
            }
        }
    }

    #[test]
    fn the_open_shapes_come_first() {
        let g = &INSTRUMENTS[0];
        let c = chord_shapes(g, 0, "", &[0, 4, 7], 4);
        assert_eq!(c[0], vec![None, Some(3), Some(2), Some(0), Some(1), Some(0)]);
        // B♭: the A-shape barre at the 1st fret, then the E shape at the 6th
        let b = chord_shapes(g, 10, "", &[0, 4, 7], 4);
        assert_eq!(b[0], vec![None, Some(1), Some(3), Some(3), Some(3), Some(1)]);
        assert_eq!(b[1], vec![Some(6), Some(8), Some(8), Some(7), Some(6), Some(6)]);
        let u = &INSTRUMENTS[3];
        let f = chord_shapes(u, 5, "", &[0, 4, 7], 4);
        assert_eq!(f[0], vec![Some(2), Some(0), Some(1), Some(0)]);
    }
}
#[cfg(test)]
#[test]
#[ignore]
fn print_some_shapes() {
    let show = |s: &Shape| s.iter().map(|f| f.map(|f| f.to_string()).unwrap_or("x".into())).collect::<Vec<_>>().join(" ");
    for (ii, root, q) in [(8usize, 7u8, ""), (8, 0, ""), (8, 2, ""), (8, 9, "m"), (0, 10, ""), (0, 6, "m"), (0, 11, "7"), (3, 4, ""), (3, 11, "m"), (12, 7, ""), (12, 0, ""), (6, 7, "")] {
        let i = &INSTRUMENTS[ii];
        let t = QUALITIES.iter().find(|x| x.0 == q).unwrap().1;
        let v: Vec<String> = chord_shapes(i, root, q, t, 3).iter().map(show).collect();
        println!("{:<40} {:>2}{:<4} {:?}", i.name, ["C","C#","D","Eb","E","F","F#","G","Ab","A","Bb","B"][root as usize], q, v);
    }
}
