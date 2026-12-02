// Noodle — piano scale fingerings: the standard ones for every major and minor scale (as
// taught everywhere: C major right hand 1 2 3 1 2 3 4 5), and for scales that have no
// standard, one worked out by the same rules — the thumb never on a black key, the thumb
// passing under after 3 or 4 (or 3 or 4 crossing over the thumb in the left hand).
// One octave going up, root to root; coming down, the same fingers in reverse.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

const MAJOR: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const NAT_MINOR: [u8; 7] = [0, 2, 3, 5, 7, 8, 10];
const HARM_MINOR: [u8; 7] = [0, 2, 3, 5, 7, 8, 11];

/// (root pitch class, right hand, left hand), one octave up.
const MAJORS: [(u8, [u8; 8], [u8; 8]); 12] = [
    (0, [1, 2, 3, 1, 2, 3, 4, 5], [5, 4, 3, 2, 1, 3, 2, 1]),
    (1, [2, 3, 1, 2, 3, 4, 1, 2], [3, 2, 1, 4, 3, 2, 1, 3]),
    (2, [1, 2, 3, 1, 2, 3, 4, 5], [5, 4, 3, 2, 1, 3, 2, 1]),
    (3, [3, 1, 2, 3, 4, 1, 2, 3], [3, 2, 1, 4, 3, 2, 1, 3]),
    (4, [1, 2, 3, 1, 2, 3, 4, 5], [5, 4, 3, 2, 1, 3, 2, 1]),
    (5, [1, 2, 3, 4, 1, 2, 3, 4], [5, 4, 3, 2, 1, 3, 2, 1]),
    (6, [2, 3, 4, 1, 2, 3, 1, 2], [4, 3, 2, 1, 3, 2, 1, 4]),
    (7, [1, 2, 3, 1, 2, 3, 4, 5], [5, 4, 3, 2, 1, 3, 2, 1]),
    (8, [3, 4, 1, 2, 3, 1, 2, 3], [3, 2, 1, 4, 3, 2, 1, 3]),
    (9, [1, 2, 3, 1, 2, 3, 4, 5], [5, 4, 3, 2, 1, 3, 2, 1]),
    (10, [4, 1, 2, 3, 1, 2, 3, 4], [3, 2, 1, 4, 3, 2, 1, 3]),
    (11, [1, 2, 3, 1, 2, 3, 4, 5], [4, 3, 2, 1, 4, 3, 2, 1]),
];

/// Minor scales (harmonic; natural minor is fingered the same).
const MINORS: [(u8, [u8; 8], [u8; 8]); 12] = [
    (0, [1, 2, 3, 1, 2, 3, 4, 5], [5, 4, 3, 2, 1, 3, 2, 1]),
    (1, [3, 4, 1, 2, 3, 1, 2, 3], [3, 2, 1, 4, 3, 2, 1, 3]),
    (2, [1, 2, 3, 1, 2, 3, 4, 5], [5, 4, 3, 2, 1, 3, 2, 1]),
    (3, [3, 1, 2, 3, 4, 1, 2, 3], [2, 1, 4, 3, 2, 1, 3, 2]),
    (4, [1, 2, 3, 1, 2, 3, 4, 5], [5, 4, 3, 2, 1, 3, 2, 1]),
    (5, [1, 2, 3, 4, 1, 2, 3, 4], [5, 4, 3, 2, 1, 3, 2, 1]),
    (6, [3, 4, 1, 2, 3, 1, 2, 3], [4, 3, 2, 1, 3, 2, 1, 4]),
    (7, [1, 2, 3, 1, 2, 3, 4, 5], [5, 4, 3, 2, 1, 3, 2, 1]),
    (8, [3, 4, 1, 2, 3, 1, 2, 3], [3, 2, 1, 3, 2, 1, 4, 3]),
    (9, [1, 2, 3, 1, 2, 3, 4, 5], [5, 4, 3, 2, 1, 3, 2, 1]),
    (10, [2, 1, 2, 3, 1, 2, 3, 4], [2, 1, 3, 2, 1, 4, 3, 2]),
    (11, [1, 2, 3, 1, 2, 3, 4, 5], [4, 3, 2, 1, 4, 3, 2, 1]),
];

pub fn is_black(midi: u8) -> bool {
    matches!(midi % 12, 1 | 3 | 6 | 8 | 10)
}

pub struct Fingering {
    pub right: Vec<u8>,
    pub left: Vec<u8>,
    /// the standard one, or worked out by the rules
    pub standard: bool,
}

/// Fingering for a scale (root pitch class, steps above the root), one octave up.
pub fn fingering(root_pc: u8, steps: &[u8]) -> Fingering {
    let table = if steps == MAJOR {
        Some(&MAJORS)
    } else if steps == NAT_MINOR || steps == HARM_MINOR {
        Some(&MINORS)
    } else {
        None
    };
    if let Some((_, r, l)) = table.and_then(|t| t.iter().find(|x| x.0 == root_pc % 12)) {
        return Fingering { right: r.to_vec(), left: l.to_vec(), standard: true };
    }
    let base = 60 + root_pc;
    let mut keys: Vec<u8> = steps.iter().map(|s| base + s).collect();
    keys.push(base + 12);
    Fingering { right: work_out(&keys, true), left: work_out(&keys, false), standard: false }
}

/// Fingers for a run of notes going up, by the rules. Right hand: fingers climb 1→5, the thumb
/// passes under after 3 or 4. Left hand: fingers fall 5→1, 3 or 4 cross over after the thumb.
/// The thumb stays off black keys; 5 only at the top (right) or the bottom (left).
fn work_out(keys: &[u8], right: bool) -> Vec<u8> {
    let n = keys.len();
    const INF: i32 = i32::MAX / 4;
    // cost[i][f]: the cheapest way to play note i with finger f (1..=5)
    let mut cost = vec![[INF; 6]; n];
    let mut from = vec![[0u8; 6]; n];
    let finger_cost = |i: usize, f: u8| -> i32 {
        let mut c = 0;
        if f == 1 && is_black(keys[i]) {
            c += 20;
        }
        // the little finger only at the far end of the run
        let end = if right { i == n - 1 } else { i == 0 };
        if f == 5 && !end {
            c += 6;
        }
        c
    };
    for f in 1..=5u8 {
        // start the right hand on 1 (or 2–4 off a black key), the left on 5 (or 3/4)
        let pref = if right { if f == 1 { 0 } else { 3 } } else if f == 5 { 0 } else { 3 };
        cost[0][f as usize] = finger_cost(0, f) + pref;
    }
    for i in 1..n {
        let span = keys[i] as i32 - keys[i - 1] as i32;
        for f in 1..=5u8 {
            for g in 1..=5u8 {
                if cost[i - 1][g as usize] >= INF {
                    continue;
                }
                // going up: the right hand climbs, the left hand descends in finger numbers
                let (normal, cross) = if right { (f > g, f == 1 && (g == 3 || g == 4)) } else { (f < g, g == 1 && (f == 3 || f == 4)) };
                let step = if normal {
                    // fingers apart enough for the gap (about two semitones a finger)
                    let gap = (f as i32 - g as i32).abs();
                    // stretched too far, or fingers skipped for a small step
                    (if span > gap * 2 + 1 { 4 } else { 0 }) + if span < gap * 2 { (gap - 1) * 2 } else { 0 }
                } else if cross {
                    // passing the thumb (or crossing over it): a little effort; where the thumb
                    // lands is priced by finger_cost
                    2
                } else {
                    continue;
                };
                let c = cost[i - 1][g as usize] + step + finger_cost(i, f);
                if c < cost[i][f as usize] {
                    cost[i][f as usize] = c;
                    from[i][f as usize] = g;
                }
            }
        }
    }
    // the right hand's top note: 5 if it can, else whatever's cheapest; the left's: 1
    let last = n - 1;
    let mut f = (1..=5u8).min_by_key(|f| cost[last][*f as usize] + if right { if *f >= 4 { 0 } else { 2 } } else if *f == 1 { 0 } else { 3 }).unwrap_or(1);
    let mut out = vec![0u8; n];
    for i in (0..n).rev() {
        out[i] = f;
        f = from[i][f as usize];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(root: u8, steps: &[u8]) -> Vec<u8> {
        let mut k: Vec<u8> = steps.iter().map(|s| 60 + root + s).collect();
        k.push(72 + root);
        k
    }

    #[test]
    fn standard_fingerings_keep_the_thumb_off_black_keys() {
        for (table, steps) in [(&MAJORS, &MAJOR), (&MINORS, &HARM_MINOR), (&MINORS, &NAT_MINOR)] {
            for (root, r, l) in table.iter() {
                let k = keys(*root, steps);
                for i in 0..8 {
                    assert!(!(r[i] == 1 && is_black(k[i])), "RH root {root} note {i}");
                    assert!(!(l[i] == 1 && is_black(k[i])), "LH root {root} note {i}");
                }
                // two thumbs an octave in each hand: the passes are where they should be
                assert_eq!(r.iter().filter(|f| **f == 1).count() + l.iter().filter(|f| **f == 1).count() >= 3, true, "root {root}");
            }
        }
    }

    #[test]
    fn the_well_known_ones() {
        let c = fingering(0, &MAJOR);
        assert!(c.standard);
        assert_eq!(c.right, vec![1, 2, 3, 1, 2, 3, 4, 5]);
        assert_eq!(c.left, vec![5, 4, 3, 2, 1, 3, 2, 1]);
        let f = fingering(5, &MAJOR);
        assert_eq!(f.right, vec![1, 2, 3, 4, 1, 2, 3, 4]);
        let bb = fingering(10, &MAJOR);
        assert_eq!(bb.right[0], 4);
    }

    #[test]
    fn worked_out_ones_follow_the_rules() {
        for scale in crate::theory::SCALES.iter().filter(|s| s.steps.len() >= 5 && s.steps.len() <= 9) {
            for root in 0..12u8 {
                let fg = fingering(root, scale.steps);
                let k = keys(root, scale.steps);
                for (hand, fs) in [("RH", &fg.right), ("LH", &fg.left)] {
                    assert_eq!(fs.len(), k.len(), "{} {root}", scale.name);
                    assert!(fs.iter().all(|f| (1..=5).contains(f)));
                    if !fg.standard {
                        // the thumb stays off black keys whenever a scale lets it
                        // …unless four or more black keys come in a row (F♯ G♯ A♯ C♯): then once
                        let mut run = 0;
                        let mut longest = 0;
                        for x in &k {
                            run = if is_black(*x) { run + 1 } else { 0 };
                            longest = longest.max(run);
                        }
                        let bad = (0..k.len()).filter(|i| fs[*i] == 1 && is_black(k[*i])).count();
                        assert!(bad <= if longest >= 4 { 1 } else { 0 }, "{hand} {} root {root}: {fs:?}", scale.name);
                    }
                }
            }
        }
        // a worked-out C major comes out like the standard one
        let k = keys(0, &MAJOR);
        let r = work_out(&k, true);
        assert!(r == vec![1, 2, 3, 1, 2, 3, 4, 5] || r == vec![1, 2, 3, 4, 1, 2, 3, 4], "{r:?}");
    }
}
#[cfg(test)]
#[test]
#[ignore]
fn print_some() {
    for (name, root) in [("Freygish", 2u8), ("Blues", 9), ("Dorian", 2), ("Mi Sheberach", 2), ("Major pentatonic", 7), ("Hirajoshi", 9), ("Bebop dominant", 7), ("Whole tone", 0)] {
        let sc = crate::theory::SCALES.iter().find(|s| s.name.starts_with(name)).unwrap();
        let f = fingering(root, sc.steps);
        println!("{name:<20} {root:>2}  RH {:?}  LH {:?}", f.right, f.left);
    }
}
