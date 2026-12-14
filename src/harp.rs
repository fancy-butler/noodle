// Noodle — harmonica layouts, from Brendan Power's tuning charts (brendan-power.com): the
// blow and draw note of every hole, in C, for standard Richter and his own tunings, plus solo-
// tuned chromatics. Bends follow from each hole's two reeds the way his PowerBender diagram
// shows them: a hole bends down from its higher reed, a semitone at a time, to just above
// its lower one (draw bends when the draw reed is higher, blow bends when the blow is).
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

/// A layout: name, where it comes from, the holes (blow, draw) as pitch classes in the key
/// it's written in, whether a slide raises every reed a semitone (a chromatic) or swaps in a
/// second layout, and the octave hole 1 sits in.
pub struct Tuning {
    pub name: &'static str,
    pub about: &'static str,
    pub holes: &'static [(u8, u8)],
    pub slide: bool,
    /// a slide that swaps in another layout (slide in), instead of a semitone up
    pub slide_holes: Option<&'static [(u8, u8)]>,
    /// the key the layout is written in (0 = C), and whether it's named as a minor key
    pub key: u8,
    pub minor: bool,
    /// the octave of the harp's key note at hole 1's end, on a harp in the written key
    /// (4 = middle C)
    pub low_oct: i32,
}

const C: u8 = 0;
const CS: u8 = 1;
const D: u8 = 2;
const EB: u8 = 3;
const E: u8 = 4;
const F: u8 = 5;
const FS: u8 = 6;
const G: u8 = 7;
const GS: u8 = 8;
const A: u8 = 9;
const B: u8 = 11;

const fn t(name: &'static str, about: &'static str, holes: &'static [(u8, u8)]) -> Tuning {
    Tuning { name, about, holes, slide: false, slide_holes: None, key: 0, minor: false, low_oct: 4 }
}

pub const TUNINGS: &[Tuning] = &[
    t("Richter (standard)", "The standard 10-hole diatonic: the blow chord low, the draw chord over it; the breathing pattern flips at hole 7. (Brendan Power's Richter diagram, with its bends.)", &[(C, D), (E, G), (G, B), (C, D), (E, F), (G, A), (C, B), (E, D), (G, F), (C, A)]),
    Tuning { minor: true, ..t("Harmonic minor", "Harmonic minor tuning (like Lee Oskar's): Richter with the 3rd and 6th of the key flattened — E♭ and A♭ on a C minor harp. Named by its minor key. (Your Cm chart, with its bends.)", &[(C, D), (EB, G), (G, B), (C, D), (EB, F), (G, GS), (C, B), (EB, D), (G, F), (C, GS)]) },
    t("Paddy Richter", "Brendan Power: Richter with hole 3 blow raised two semitones (G to A on a C harp), for melodies — Irish and fiddle tunes.", &[(C, D), (E, G), (A, B), (C, D), (E, F), (G, A), (C, B), (E, D), (G, F), (C, A)]),
    t("PowerBender", "Brendan Power: Richter in holes 1–4, then retuned so every draw note bends, holes 1–10; no overdraws or blow bends needed. (PowerBender book diagram.)", &[(C, D), (E, G), (G, B), (C, D), (D, E), (F, G), (A, B), (C, D), (E, G), (A, C)]),
    t("PowerDraw", "Brendan Power: standard Richter in holes 1–6, topped with PowerBender in holes 7–10, so the draw is higher than the blow all the way up.", &[(C, D), (E, G), (G, B), (C, D), (E, F), (G, A), (A, B), (C, D), (E, G), (A, C)]),
    t("Power-Blow", "Brendan Power: the same as Richter up to hole 7; the top octave is set up for blow bending in 2nd position.", &[(C, D), (E, G), (G, B), (C, D), (E, F), (G, A), (B, A), (D, C), (G, E), (C, A)]),
    t("Regular Breath", "Brendan Power's first tuning (1979): the draw is always higher than the blow, and every draw bends.", &[(C, D), (E, G), (G, B), (C, D), (E, FS), (G, A), (A, B), (C, D), (E, FS), (G, A)]),
    t("Paddy Solo", "Brendan Power: Paddy Richter low down, solo-tuned (C D E F G A B C in each octave) above.", &[(C, D), (E, G), (A, B), (C, D), (E, F), (G, A), (C, B), (C, D), (E, F), (G, A)]),
    Tuning { key: G, ..t("Melody Maker", "Lee Oskar's Melody Maker, named for the key it plays in (2nd position): a C-based harp with A on 3 blow and F♯ on 5 and 9 draw — G major. (Your Key-of-G chart.)", &[(C, D), (E, G), (A, B), (C, D), (E, FS), (G, A), (C, B), (E, D), (G, FS), (C, A)]) },
    Tuning { low_oct: 4, ..t("Lucky 13 Power-Chromatic", "Brendan Power's 13-hole Lucky 13 in Power-Chromatic tuning: the draw a tone above the blow in every hole, every draw bends a semitone, and the same pattern every octave — easy scales in many keys. (Your key-of-C chart.)", &[(C, D), (D, E), (F, G), (A, B), (C, D), (D, E), (F, G), (A, B), (C, D), (D, E), (F, G), (A, B), (C, D)]) },
    Tuning { low_oct: 3, ..t("Lucky 13 Diminished", "Brendan Power's 13-hole diminished tuning: each draw a tone above its blow, each hole a semitone above the last draw, so the blows climb in minor thirds (A C E♭ F♯) and it plays the same in every key. The comb says C; hole 1 is A.", &[(A, B), (C, D), (EB, F), (FS, GS), (A, B), (C, D), (EB, F), (FS, GS), (A, B), (C, D), (EB, F), (FS, GS), (A, B)]) },
    Tuning { slide: true, slide_holes: Some(&[(G, A), (B, D), (E, FS), (G, A), (B, C), (D, E), (G, FS), (B, A), (D, C), (G, E)]), key: D, ..t("Irish Session Harp, 10 hole", "Brendan Power: Paddy Richter in D with the slide out, Paddy Richter in G with it in — two keys on one harp. (His tuning diagram.)", &[(D, E), (FS, A), (B, CS), (D, E), (FS, G), (A, B), (D, CS), (FS, E), (A, G), (D, B)]) },
    Tuning { slide: true, slide_holes: Some(&[(G, A), (B, C), (D, E), (G, FS), (G, A), (B, C), (D, E), (G, FS), (G, A), (B, C), (D, E), (G, FS)]), key: D, ..t("Irish Session Harp, 12 hole", "Brendan Power: solo-tuned D major with the slide out, G major with it in, three octaves. (His scale layout.)", &[(D, E), (FS, G), (A, B), (D, CS), (D, E), (FS, G), (A, B), (D, CS), (D, E), (FS, G), (A, B), (D, CS)]) },
    Tuning { slide: true, ..t("Chromatic, 12 hole (solo)", "The standard chromatic: solo tuning (the base layout of Brendan Power's Slide Diatonic chart), three octaves from middle C. Pushing the slide in raises every note a semitone.", &[(C, D), (E, F), (G, A), (C, B), (C, D), (E, F), (G, A), (C, B), (C, D), (E, F), (G, A), (C, B)]) },
    Tuning { slide: true, low_oct: 3, ..t("Chromatic, 16 hole (solo)", "The 16-hole chromatic (like the Super 64): the same solo tuning with an extra octave below. Slide in = a semitone up.", &[(C, D), (E, F), (G, A), (C, B), (C, D), (E, F), (G, A), (C, B), (C, D), (E, F), (G, A), (C, B), (C, D), (E, F), (G, A), (C, B)]) },
    Tuning { slide: true, ..t("Power-Chromatic, 12 hole", "Brendan Power (1982): a chromatic with a Regular Breath layout — the draw always above the blow. Slide in = a semitone up.", &[(C, D), (E, FS), (G, A), (A, B), (C, D), (E, FS), (G, A), (A, B), (C, D), (E, FS), (G, A), (A, B)]) },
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

/// The keys a harp plays in, by position: 1st (its own key, major), 2nd (a fifth up,
/// Mixolydian — blues, rock, pop), 3rd (a tone up, Dorian — minor blues), 4th (its relative
/// minor). (pitch class, minor?)
pub fn positions(harp: u8) -> [(u8, bool); 4] {
    let k = harp % 12;
    [(k, false), ((k + 7) % 12, false), ((k + 2) % 12, true), ((k + 9) % 12, true)]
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
    place(t.holes, t, key)
}

/// The slide-in notes of a chromatic, each next to its slide-out reed.
pub fn slide_pitches(t: &Tuning, key: u8) -> Vec<(u8, u8)> {
    let out = pitches(t, key);
    match t.slide_holes {
        None => out.iter().map(|&(b, d)| (b + 1, d + 1)).collect(),
        Some(sh) => {
            let shift = key as i32 - t.key as i32;
            let near = |pc: u8, to: u8| {
                let pc = (pc as i32 + shift).rem_euclid(12);
                let mut n = to as i32 - (to as i32).rem_euclid(12) + pc;
                while n - to as i32 > 6 {
                    n -= 12;
                }
                while to as i32 - n > 6 {
                    n += 12;
                }
                n.clamp(0, 127) as u8
            };
            sh.iter().zip(out.iter()).map(|(&(b, d), &(ob, od))| (near(b, ob), near(d, od))).collect()
        }
    }
}

fn place(holes: &[(u8, u8)], t: &Tuning, key: u8) -> Vec<(u8, u8)> {
    // pitch classes relative to the layout's key, then moved to this harp's key
    let rel = |pc: u8| (pc as i32 - t.key as i32).rem_euclid(12);
    let tonic = 12 * (t.low_oct + 1) + key_shift(key);
    let mut prev_blow: i32 = 0;
    let mut out = Vec::new();
    for (i, &(b, d)) in holes.iter().enumerate() {
        let bpc = (rel(b) + key as i32).rem_euclid(12);
        let mut bn = if i == 0 {
            // hole 1: the first note of its name at or above the harp's key note
            tonic + rel(b)
        } else {
            // each blow note is the next one up (or the same: solo tuning repeats its C)
            let mut n = prev_blow - prev_blow.rem_euclid(12) + bpc;
            while n < prev_blow {
                n += 12;
            }
            n
        };
        bn = bn.clamp(0, 127);
        prev_blow = bn;
        // the draw note is the nearest one to its blow note
        let dpc = (rel(d) + key as i32).rem_euclid(12);
        let mut dn = bn - bn.rem_euclid(12) + dpc;
        while dn - bn > 6 {
            dn -= 12;
        }
        while bn - dn > 6 {
            dn += 12;
        }
        out.push((bn as u8, dn.clamp(0, 127) as u8));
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
            let (sb, sd) = slide_pitches(t, key)[h];
            out.push(Spot { hole: h, draw: false, bend: 0, slide: true, note: sb });
            out.push(Spot { hole: h, draw: true, bend: 0, slide: true, note: sd });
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

    fn by(name: &str) -> &'static Tuning {
        TUNINGS.iter().find(|t| t.name.starts_with(name)).unwrap()
    }

    fn bends(t: &Tuning, key: u8) -> Vec<(usize, bool, u8)> {
        let mut v: Vec<(usize, bool, u8)> = spots(t, key).iter().filter(|x| x.bend > 0).map(|x| (x.hole + 1, x.draw, x.note % 12)).collect();
        v.sort();
        v
    }

    #[test]
    fn richter_in_c_has_the_standard_octaves() {
        let r = pitches(by("Richter"), 0);
        assert_eq!(r, vec![(60, 62), (64, 67), (67, 71), (72, 74), (76, 77), (79, 81), (84, 83), (88, 86), (91, 89), (96, 93)]);
    }

    /// Brendan Power's Richter diagram: blow bends 8 E♭, 9 G♭, 10 B B♭; draw bends 1 D♭,
    /// 2 G♭ F, 3 B♭ A A♭, 4 D♭, 6 A♭.
    #[test]
    fn richter_bends_match_the_diagram() {
        let mut want = vec![(8, false, 3), (9, false, 6), (10, false, 11), (10, false, 10), (1, true, 1), (2, true, 6), (2, true, 5), (3, true, 10), (3, true, 9), (3, true, 8), (4, true, 1), (6, true, 8)];
        want.sort();
        assert_eq!(bends(by("Richter"), 0), want);
    }

    /// The Cm harmonic minor chart: blow bends 9 G♭, 10 B B♭ A; draw bends 1 D♭, 2 G♭ F E,
    /// 3 B♭ A A♭, 4 D♭, 5 E.
    #[test]
    fn harmonic_minor_bends_match_the_chart() {
        let mut want = vec![(9, false, 6), (10, false, 11), (10, false, 10), (10, false, 9), (1, true, 1), (2, true, 6), (2, true, 5), (2, true, 4), (3, true, 10), (3, true, 9), (3, true, 8), (4, true, 1), (5, true, 4)];
        want.sort();
        assert_eq!(bends(by("Harmonic minor"), 0), want);
    }

    /// The PowerBender book: draw bends Db, F-F#, Ab-A-Bb, Db, Eb, F#, Bb, Db, F-F#, Bb-B; no blow bends.
    #[test]
    fn powerbender_bends_match_brendans_diagram() {
        let b = bends(by("PowerBender"), 0);
        assert!(b.iter().all(|x| x.1), "no blow bends");
        let want: [&[u8]; 10] = [&[1], &[5, 6], &[8, 9, 10], &[1], &[3], &[6], &[10], &[1], &[5, 6], &[10, 11]];
        for h in 0..10 {
            let got: Vec<u8> = b.iter().filter(|x| x.0 == h + 1).map(|x| x.2).collect();
            assert_eq!(got, want[h], "hole {}", h + 1);
        }
    }

    #[test]
    fn melody_maker_in_g_starts_on_middle_c() {
        let m = pitches(by("Melody Maker"), 7);
        assert_eq!(m[0], (60, 62));
        assert_eq!(m[2], (69, 71)); // 3 blow A
        assert_eq!(m[4].1 % 12, 6); // 5 draw F#
    }

    #[test]
    fn irish_session_harp_slides_from_d_to_g() {
        let t = by("Irish Session Harp, 10");
        let out = pitches(t, 2);
        let ins = slide_pitches(t, 2);
        assert_eq!(out[0], (62, 64)); // D4 E4
        assert_eq!(ins[0], (67, 69)); // G4 A4
        assert_eq!(ins[9].0 % 12, 7);
    }

    #[test]
    fn lucky13_diminished_climbs_in_minor_thirds() {
        let p = pitches(by("Lucky 13 Diminished"), 0);
        assert_eq!(p.len(), 13);
        for w in p.windows(2) {
            assert_eq!(w[1].0 - w[0].0, 3);
            assert_eq!(w[0].1 - w[0].0, 2);
        }
        assert_eq!(p[0].0 % 12, 9);
    }

    #[test]
    fn keys_tab_and_positions() {
        let r = by("Richter");
        assert_eq!(pitches(r, 7)[0].0, 55);
        assert_eq!(pitches(r, 2)[0].0, 62);
        assert_eq!(find(r, 0, 69)[0].tab(), "-3''");
        assert_eq!(find(by("Chromatic, 12"), 0, 61)[0].tab(), "<1");
        assert_eq!(pitches(by("Chromatic, 16"), 0)[0].0, 48);
        // the chart: an A♭ harp plays A♭, E♭, B♭m, Fm
        assert_eq!(positions(8), [(8, false), (3, false), (10, true), (5, true)]);
    }
}
