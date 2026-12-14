// Noodle — harmonica layouts, from Brendan Power's tuning charts (brendan-power.com): the
// blow and draw note of every hole, in C, for standard Richter and his own tunings, plus solo-
// tuned chromatics. Bends follow from each hole's two reeds the way his PowerBender diagram
// shows them: a hole bends down from its higher reed, a semitone at a time, to just above
// its lower one (draw bends when the draw reed is higher, blow bends when the blow is).
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

/// A layout: name, where it comes from, the holes (blow, draw) as pitch classes in C, and
/// whether a slide raises every reed a semitone (a chromatic).
pub struct Tuning {
    pub name: &'static str,
    pub about: &'static str,
    pub holes: &'static [(u8, u8)],
    pub slide: bool,
    /// the octave hole 1's blow note sits in on a C harp (4 = middle C)
    pub low_oct: i32,
}

const C: u8 = 0;
const D: u8 = 2;
const E: u8 = 4;
const F: u8 = 5;
const FS: u8 = 6;
const G: u8 = 7;
const A: u8 = 9;
const B: u8 = 11;

pub const TUNINGS: &[Tuning] = &[
    Tuning { name: "Richter (standard)", about: "The standard 10-hole diatonic: the blow chord low, the draw chord over it; the breathing pattern flips at hole 7. (Brendan Power's PowerBender book, Richter diagram.)", holes: &[(C, D), (E, G), (G, B), (C, D), (E, F), (G, A), (C, B), (E, D), (G, F), (C, A)], slide: false, low_oct: 4 },
    Tuning { name: "Paddy Richter", about: "Brendan Power: Richter with hole 3 blow raised two semitones (G to A on a C harp), for melodies — Irish and fiddle tunes.", holes: &[(C, D), (E, G), (A, B), (C, D), (E, F), (G, A), (C, B), (E, D), (G, F), (C, A)], slide: false, low_oct: 4 },
    Tuning { name: "PowerBender", about: "Brendan Power: Richter in holes 1–4, then retuned so every draw note bends, holes 1–10; no overdraws or blow bends needed. (PowerBender book diagram.)", holes: &[(C, D), (E, G), (G, B), (C, D), (D, E), (F, G), (A, B), (C, D), (E, G), (A, C)], slide: false, low_oct: 4 },
    Tuning { name: "PowerDraw", about: "Brendan Power: standard Richter in holes 1–6, topped with PowerBender in holes 7–10, so the draw is higher than the blow all the way up.", holes: &[(C, D), (E, G), (G, B), (C, D), (E, F), (G, A), (A, B), (C, D), (E, G), (A, C)], slide: false, low_oct: 4 },
    Tuning { name: "Power-Blow", about: "Brendan Power: the same as Richter up to hole 7; the top octave is set up for blow bending in 2nd position.", holes: &[(C, D), (E, G), (G, B), (C, D), (E, F), (G, A), (B, A), (D, C), (G, E), (C, A)], slide: false, low_oct: 4 },
    Tuning { name: "Regular Breath", about: "Brendan Power's first tuning (1979): the draw is always higher than the blow, and every draw bends.", holes: &[(C, D), (E, G), (G, B), (C, D), (E, FS), (G, A), (A, B), (C, D), (E, FS), (G, A)], slide: false, low_oct: 4 },
    Tuning { name: "Paddy Solo", about: "Brendan Power: Paddy Richter low down, solo-tuned (C D E F G A B C in each octave) above.", holes: &[(C, D), (E, G), (A, B), (C, D), (E, F), (G, A), (C, B), (C, D), (E, F), (G, A)], slide: false, low_oct: 4 },
    Tuning { name: "Chromatic, 12 hole (solo)", about: "The standard chromatic: solo tuning (the base layout of Brendan Power's Slide Diatonic chart), three octaves from middle C. Pushing the slide in raises every note a semitone.", holes: &[(C, D), (E, F), (G, A), (C, B), (C, D), (E, F), (G, A), (C, B), (C, D), (E, F), (G, A), (C, B)], slide: true, low_oct: 4 },
    Tuning { name: "Chromatic, 16 hole (solo)", about: "The 16-hole chromatic (like the Super 64): the same solo tuning with an extra octave below. Slide in = a semitone up.", holes: &[(C, D), (E, F), (G, A), (C, B), (C, D), (E, F), (G, A), (C, B), (C, D), (E, F), (G, A), (C, B), (C, D), (E, F), (G, A), (C, B)], slide: true, low_oct: 3 },
    Tuning { name: "Power-Chromatic, 12 hole", about: "Brendan Power (1982): a chromatic with a Regular Breath layout — the draw always above the blow. Slide in = a semitone up.", holes: &[(C, D), (E, FS), (G, A), (A, B), (C, D), (E, FS), (G, A), (A, B), (C, D), (E, FS), (G, A), (A, B)], slide: true, low_oct: 4 },
];

/// Diatonic keys and where hole 1 sits: G to B harps are pitched below a C harp, D♭ to F♯ above.
pub fn key_shift(key: u8) -> i32 {
    let k = (key % 12) as i32;
    if k >= 7 {
        k - 12
    } else {
        k
    }
}

/// One reed sound you can get from a hole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub hole: usize,
    pub draw: bool,
    /// semitones bent down (0 = the plain reed)
    pub bend: u8,
    pub slide: bool,
    pub note: u8,
}

impl Spot {
    /// Harmonica tab: 4 = blow 4, -4 = draw 4, -3' = draw 3 bent a semitone, 8' a blow bend,
    /// <4 with the slide in.
    pub fn tab(&self) -> String {
        format!("{}{}{}{}", if self.slide { "<" } else { "" }, if self.draw { "-" } else { "" }, self.hole + 1, "'".repeat(self.bend as usize))
    }
}

/// Every hole's (blow, draw) as MIDI notes, for a harp in `key`.
pub fn pitches(t: &Tuning, key: u8) -> Vec<(u8, u8)> {
    let base = 12 * (t.low_oct + 1) + key_shift(key);
    let mut prev_blow = base - 1;
    let mut out = Vec::new();
    for &(b, d) in t.holes {
        // each blow note is the next one up (or the same: solo tuning repeats its C)
        let mut bn = prev_blow - prev_blow.rem_euclid(12) + ((b as i32 + key_shift(key)).rem_euclid(12));
        while bn < prev_blow {
            bn += 12;
        }
        if out.is_empty() {
            bn = base;
        }
        prev_blow = bn;
        // the draw note is the nearest one to its blow note
        let dpc = (d as i32 + key_shift(key)).rem_euclid(12);
        let mut dn = bn - bn.rem_euclid(12) + dpc;
        while dn - bn > 6 {
            dn -= 12;
        }
        while bn - dn > 6 {
            dn += 12;
        }
        out.push((bn.clamp(0, 127) as u8, dn.clamp(0, 127) as u8));
    }
    out
}

/// All the notes a harp gives: plain reeds, bends, and the slide's notes on a chromatic.
pub fn spots(t: &Tuning, key: u8) -> Vec<Spot> {
    let mut out = Vec::new();
    for (h, (b, d)) in pitches(t, key).into_iter().enumerate() {
        out.push(Spot { hole: h, draw: false, bend: 0, slide: false, note: b });
        out.push(Spot { hole: h, draw: true, bend: 0, slide: false, note: d });
        if t.slide {
            out.push(Spot { hole: h, draw: false, bend: 0, slide: true, note: b + 1 });
            out.push(Spot { hole: h, draw: true, bend: 0, slide: true, note: d + 1 });
            continue;
        }
        // the higher reed bends down to just above the lower one
        let (hi, lo, draw) = if d > b { (d, b, true) } else { (b, d, false) };
        for s in 1..hi.saturating_sub(lo) {
            out.push(Spot { hole: h, draw, bend: s, slide: false, note: hi - s });
        }
    }
    out
}

/// Where a note is on the harp, plain notes first, then bends, then the slide.
pub fn find(t: &Tuning, key: u8, note: u8) -> Vec<Spot> {
    let mut v: Vec<Spot> = spots(t, key).into_iter().filter(|s| s.note == note).collect();
    v.sort_by_key(|s| (s.bend, s.slide, s.hole));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(t: &Tuning) -> Vec<(u8, u8)> {
        pitches(t, 0)
    }

    #[test]
    fn richter_in_c_has_the_standard_octaves() {
        let r = names(&TUNINGS[0]);
        // C4 D4 · E4 G4 · G4 B4 · C5 D5 · E5 F5 · G5 A5 · C6 B5 · E6 D6 · G6 F6 · C7 A6
        assert_eq!(r, vec![(60, 62), (64, 67), (67, 71), (72, 74), (76, 77), (79, 81), (84, 83), (88, 86), (91, 89), (96, 93)]);
    }

    /// The bends match the PowerBender book's diagram: draw bends Db, F-F#, Ab-A-Bb, Db, Eb,
    /// F#, Bb, Db, F-F#, Bb-B, and no blow bends.
    #[test]
    fn powerbender_bends_match_brendans_diagram() {
        let t = &TUNINGS[2];
        let s = spots(t, 0);
        assert!(s.iter().all(|x| x.bend == 0 || x.draw), "no blow bends");
        let per_hole: Vec<Vec<u8>> = (0..10).map(|h| s.iter().filter(|x| x.hole == h && x.bend > 0).map(|x| x.note % 12).collect()).collect();
        let want: [&[u8]; 10] = [&[1], &[6, 5], &[10, 9, 8], &[1], &[3], &[6], &[10], &[1], &[6, 5], &[11, 10]];
        for h in 0..10 {
            assert_eq!(per_hole[h], want[h], "hole {}", h + 1);
        }
    }

    #[test]
    fn richter_blow_bends_are_on_top() {
        let s = spots(&TUNINGS[0], 0);
        let blow: Vec<(usize, u8)> = s.iter().filter(|x| !x.draw && x.bend > 0).map(|x| (x.hole + 1, x.note % 12)).collect();
        assert_eq!(blow, vec![(8, 3), (9, 6), (10, 11), (10, 10)]);
    }

    #[test]
    fn keys_and_tab() {
        // a G harp sits below a C harp, a D harp above
        assert_eq!(pitches(&TUNINGS[0], 7)[0].0, 55);
        assert_eq!(pitches(&TUNINGS[0], 2)[0].0, 62);
        let f = find(&TUNINGS[0], 0, 69); // A4 on a C harp: draw 3, two semitones down
        assert_eq!(f[0].tab(), "-3''");
        let c = find(&TUNINGS[7], 0, 61); // C♯4 on a chromatic: slide in, hole 1
        assert_eq!(c[0].tab(), "<1");
        assert_eq!(pitches(&TUNINGS[8], 0)[0].0, 48);
    }
}
