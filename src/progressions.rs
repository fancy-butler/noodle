// Noodle — chord progressions by genre: the moves each style leans on, written as Roman
// numerals (so they work in any key), with a line on how they sound. Hear them, see them on a
// staff, or drill them in the game.
//
// Numerals are relative to the major scale of the key: I = 1st, ♭VII = a whole step below
// the root, and so on. Upper case = major, lower case = minor. Suffixes: 7, maj7, 9, maj9, 6,
// ° (diminished), °7, ø7 (half-diminished), + (augmented), sus2, sus4, add9, 7♭9.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

pub struct Prog {
    /// the numerals, separated by spaces or dashes
    pub numerals: &'static str,
    /// how it sounds / where you hear it
    pub feel: &'static str,
    pub bpm: u16,
    /// beats each chord lasts
    pub beats: u8,
}

pub struct Genre {
    pub name: &'static str,
    pub blurb: &'static str,
    /// a usual key for it (pitch class)
    pub key: u8,
    pub progs: &'static [Prog],
}

const fn p(numerals: &'static str, feel: &'static str, bpm: u16, beats: u8) -> Prog {
    Prog { numerals, feel, bpm, beats }
}

pub const GENRES: &[Genre] = &[
    Genre {
        name: "Pop",
        blurb: "Four chords, endlessly reshuffled. Triads, a strong I and a sad vi.",
        key: 0,
        progs: &[
            p("I V vi IV", "The four chords of a thousand choruses.", 112, 4),
            p("vi IV I V", "The same four starting on the sad one: emotional, anthemic.", 100, 4),
            p("I vi IV V", "1950s doo-wop: slow-dance ballads.", 80, 4),
            p("IV I V vi", "Starts away from home, so it always feels like it's lifting.", 118, 4),
            p("I IV vi V", "Bright and open, feel-good pop.", 120, 4),
        ],
    },
    Genre {
        name: "Rock",
        blurb: "Power and swagger: the ♭VII borrowed from Mixolydian, I–IV–V riffs.",
        key: 4,
        progs: &[
            p("I ♭VII IV I", "Mixolydian rock: the classic stadium move.", 120, 4),
            p("I IV V IV", "Garage-band three chords, back and forth.", 132, 4),
            p("i ♭VII ♭VI ♭VII", "Aeolian: brooding, epic rock.", 96, 4),
            p("I ♭III IV I", "Bluesy rock with the borrowed ♭III.", 118, 4),
            p("I V ♭VII IV", "Big open-string chords, guitar-friendly.", 124, 4),
        ],
    },
    Genre {
        name: "Blues",
        blurb: "Dominant 7ths on I, IV and V, in twelve bars.",
        key: 9,
        progs: &[
            p("I7 I7 I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 V7", "The 12-bar blues, with the turnaround back to the top.", 96, 4),
            p("I7 IV7 I7 I7 IV7 IV7 I7 I7 V7 IV7 I7 V7", "Quick-change 12-bar: the IV comes in bar 2.", 104, 4),
            p("i7 i7 i7 i7 iv7 iv7 i7 i7 ♭VI7 V7 i7 V7", "Minor blues: late-night and moody.", 72, 4),
        ],
    },
    Genre {
        name: "Jazz",
        blurb: "ii–V–I in every key, 7ths on everything, chords that pull to the next.",
        key: 5,
        progs: &[
            p("ii7 V7 Imaj7 Imaj7", "The ii–V–I: the sentence jazz is made of.", 120, 4),
            p("Imaj7 vi7 ii7 V7", "The turnaround: round and round at the end of a tune.", 140, 2),
            p("iiø7 V7♭9 i6 i6", "The minor ii–V–i: darker, with the ♭9 bite.", 110, 4),
            p("iii7 VI7 ii7 V7", "Back-door chain of dominants into the top of the tune.", 150, 2),
            p("Imaj7 I7 IVmaj7 iv7", "Major to minor IV: the bittersweet bridge.", 100, 4),
        ],
    },
    Genre {
        name: "Bossa nova",
        blurb: "Soft maj7s, a II7 that brightens, and tritone substitutes sliding down.",
        key: 2,
        progs: &[
            p("Imaj7 II7 ii7 V7", "That bright II7 lift, then home through ii–V.", 132, 4),
            p("ii7 ♭II7 Imaj7 Imaj7", "The tritone sub: the bass slides down a half step home.", 128, 4),
            p("i6 iiø7 V7♭9 i6", "Minor bossa: wistful, beach at dusk.", 124, 4),
        ],
    },
    Genre {
        name: "City pop",
        blurb: "Late-70s/80s Japanese pop: soul and fusion harmony, maj7s and 9ths, two chords a bar.",
        key: 5,
        progs: &[
            p("IVmaj7 V7 iii7 vi7", "The \"royal road\" — the most Japanese-pop move there is.", 104, 2),
            p("Imaj7 vi7 ii7 V7", "A smooth loop for a night drive.", 118, 2),
            p("IVmaj7 iii7 vi7 ii7 V7", "Falling through the key, down to the V.", 108, 2),
            p("ii7 V7 iii7 vi7", "A ii–V that dodges home and lands on vi instead.", 112, 2),
            p("Imaj9 IVmaj9", "Two dreamy chords, back and forth.", 96, 4),
        ],
    },
    Genre {
        name: "Funk",
        blurb: "One or two chords and all the groove: dominant 9ths and Dorian minor 7ths.",
        key: 4,
        progs: &[
            p("i7 IV7", "Dorian vamp: the minor i and the major IV.", 104, 4),
            p("I9 I9 IV9 I9", "The dominant-9th vamp, chicken-scratch guitar.", 100, 4),
            p("i7 ♭VII i7 IV7", "A tight minor groove with a lift.", 108, 4),
        ],
    },
    Genre {
        name: "Soul / R&B",
        blurb: "Lush 7ths and 9ths, ii–V moves, chords falling stepwise.",
        key: 3,
        progs: &[
            p("Imaj7 iii7 vi7 IVmaj7", "Smooth and warm, slow-jam.", 76, 4),
            p("IVmaj7 iii7 ii7 Imaj7", "Neo-soul: walking down the key to home.", 84, 4),
            p("ii9 V9 Imaj9 vi9", "Every chord a 9th: classic R&B ballad.", 70, 4),
        ],
    },
    Genre {
        name: "Gospel",
        blurb: "Church harmony: the minor iv, passing diminished chords, the Amen cadence.",
        key: 0,
        progs: &[
            p("I I7 IV ♯iv°7 I V7 I", "The I7 into IV, then a diminished chord pushing up.", 72, 4),
            p("IV iv I", "The minor-iv plagal: the \"Amen\" with a sigh.", 66, 4),
            p("I vi ii V", "The standard turnaround, shouted.", 96, 2),
        ],
    },
    Genre {
        name: "Country",
        blurb: "I, IV, V — and a II7 that leans on the V.",
        key: 7,
        progs: &[
            p("I IV V I", "Three chords and the truth.", 110, 4),
            p("I I IV IV V V I I", "Two-step: two bars of each.", 120, 4),
            p("I II7 V7 I", "The secondary dominant: that country-swing lift.", 116, 4),
        ],
    },
    Genre {
        name: "Folk",
        blurb: "Open triads round a campfire.",
        key: 2,
        progs: &[
            p("I IV I V", "Singalong.", 100, 4),
            p("I V IV I", "Strummed and simple.", 96, 4),
            p("vi IV I V", "A modern folk ballad.", 84, 4),
        ],
    },
    Genre {
        name: "House",
        blurb: "Piano stabs and minor-7th vamps over four-on-the-floor.",
        key: 9,
        progs: &[
            p("i7 iv7", "Deep house: two minor 7ths, hypnotic.", 122, 4),
            p("vi IV I V", "Piano house: the hands-in-the-air chords.", 124, 4),
            p("i ♭VII ♭VI ♭VII", "Melancholy, late in the night.", 120, 4),
        ],
    },
    Genre {
        name: "Disco",
        blurb: "Minor-7th vamps with the strings swooping in.",
        key: 9,
        progs: &[
            p("i7 IV7", "Dorian disco vamp.", 118, 4),
            p("i7 iv7 ♭VII7 ♭IIImaj7", "Falling fifths in minor: the strings section.", 120, 4),
            p("ii7 V7", "The two-chord groove.", 116, 4),
        ],
    },
    Genre {
        name: "Lo-fi",
        blurb: "Jazzy 7ths and 9ths, slow and a bit sleepy.",
        key: 5,
        progs: &[
            p("ii9 V9 Imaj9 vi9", "The jazzy loop for studying.", 78, 4),
            p("IVmaj7 iii7 vi7 Imaj7", "Rainy window, stepping down.", 72, 4),
            p("Imaj7 vi7 ii7 V7", "The turnaround, slowed right down.", 80, 4),
        ],
    },
    Genre {
        name: "Reggae",
        blurb: "Off-beat skank on simple chords.",
        key: 7,
        progs: &[
            p("I IV", "One drop, two chords.", 76, 4),
            p("I V vi IV", "Roots-pop.", 80, 4),
            p("i ♭VII", "Minor and moody dub.", 72, 4),
        ],
    },
    Genre {
        name: "Latin",
        blurb: "Montunos round minor i–iv–V, and the Andalusian walk down.",
        key: 9,
        progs: &[
            p("i iv V7 i", "Minor montuno.", 100, 2),
            p("i ♭VII ♭VI V7", "The Andalusian cadence: flamenco, tango, and more.", 96, 4),
            p("I IV V7 IV", "Major son montuno.", 104, 2),
        ],
    },
    Genre {
        name: "Metal",
        blurb: "Aeolian and Phrygian, power and doom.",
        key: 4,
        progs: &[
            p("i ♭VI ♭VII i", "Aeolian: heroic, galloping.", 140, 4),
            p("i ♭II i ♭II", "Phrygian: the flat 2nd's menace.", 120, 4),
            p("i ♭VI ♭III ♭VII", "Epic-minor sweep.", 110, 4),
        ],
    },
    Genre {
        name: "Punk",
        blurb: "Fast, loud, three or four chords.",
        key: 4,
        progs: &[
            p("I IV V IV", "Three chords, 180 bpm.", 180, 2),
            p("I V vi IV", "Pop-punk singalong.", 170, 2),
            p("I ♭VII IV I", "Snotty Mixolydian.", 176, 2),
        ],
    },
    Genre {
        name: "Cinematic",
        blurb: "Big minor sweeps, chromatic mediants, rising tension.",
        key: 0,
        progs: &[
            p("i ♭VI ♭III ♭VII", "Epic trailer music.", 90, 4),
            p("I ♭VI I ♭VI", "Chromatic mediant: wonder and mystery.", 70, 4),
            p("i iv ♭VI V", "Dark and dramatic, with a strong pull home.", 80, 4),
        ],
    },
    Genre {
        name: "Classical",
        blurb: "Cadences and the circle of fifths.",
        key: 0,
        progs: &[
            p("I IV V7 I", "The perfect cadence.", 80, 4),
            p("I V vi iii IV I IV V", "The canon pattern (as in Pachelbel's).", 70, 4),
            p("I IV vii° iii vi ii V I", "Round the circle of fifths.", 90, 2),
        ],
    },
    Genre {
        name: "Klezmer",
        blurb: "Freygish (the major I with a flat 2nd) and harmonic-minor moves.",
        key: 2,
        progs: &[
            p("I ♭II I I", "Freygish: the ♭II leaning on the root.", 120, 4),
            p("I iv ♭vii I", "Freygish with its minor iv and ♭vii.", 116, 4),
            p("i iv V7 i", "Harmonic minor: the bulgar and the hora.", 132, 2),
        ],
    },
    Genre {
        name: "Balkan",
        blurb: "Andalusian walks down and Phrygian-dominant brass, often in odd meters.",
        key: 9,
        progs: &[
            p("i ♭VII ♭VI V7", "The descending brass line.", 140, 4),
            p("I ♭II I ♭II", "Phrygian dominant: the čoček sway.", 110, 4),
            p("i iv V7 i", "In 7/8: two chords per bar of 2+2+3.", 150, 2),
        ],
    },
    Genre {
        name: "Irish / Celtic",
        blurb: "Modal: Mixolydian ♭VII, Dorian minors, chords that drone more than move.",
        key: 2,
        progs: &[
            p("I ♭VII I I", "Mixolydian: a pipe tune's harmony.", 110, 4),
            p("i ♭VII i ♭VII", "Dorian session: E minor and D.", 112, 4),
            p("I IV I V", "A simple dance-tune backing.", 116, 4),
        ],
    },
];

/// One chord: root (semitones above the key), its tones above the root, and how to name it.
#[derive(Clone, Debug, PartialEq)]
pub struct Chord {
    pub root: i32,
    pub tones: Vec<i32>,
    /// the quality's symbol ("", "m", "7", "maj7", "m7", "ø7", "°", "°7", "9"…)
    pub sym: String,
    pub numeral: String,
    /// scale degree (0 = I … 6 = VII) and the numeral's own ♭/♯, for spelling the root
    pub degree: usize,
    pub acc: i32,
}

/// Read one numeral ("♭VII", "ii7", "V7♭9", "♯iv°7").
pub fn parse_numeral(t: &str) -> Option<Chord> {
    let s = t.trim();
    let (acc, rest) = if let Some(r) = s.strip_prefix('♭').or_else(|| s.strip_prefix('b')) {
        (-1, r)
    } else if let Some(r) = s.strip_prefix('♯').or_else(|| s.strip_prefix('#')) {
        (1, r)
    } else {
        (0, s)
    };
    const NUMS: [(&str, i32, usize); 7] = [("VII", 11, 6), ("III", 4, 2), ("VI", 9, 5), ("IV", 5, 3), ("II", 2, 1), ("V", 7, 4), ("I", 0, 0)];
    let up = rest.to_uppercase();
    let (num, semis, degree) = NUMS.iter().find(|(n, _, _)| up.starts_with(n))?;
    let lower = rest.chars().next()?.is_lowercase();
    let suffix = &rest[num.len()..];
    let base: Vec<i32> = if lower { vec![0, 3, 7] } else { vec![0, 4, 7] };
    let (tones, sym): (Vec<i32>, String) = match (suffix, lower) {
        ("", false) => (base, "".into()),
        ("", true) => (base, "m".into()),
        ("7", false) => (vec![0, 4, 7, 10], "7".into()),
        ("7", true) => (vec![0, 3, 7, 10], "m7".into()),
        ("maj7", _) => (vec![0, 4, 7, 11], "maj7".into()),
        ("maj9", _) => (vec![0, 4, 7, 11, 14], "maj9".into()),
        ("9", false) => (vec![0, 4, 7, 10, 14], "9".into()),
        ("9", true) => (vec![0, 3, 7, 10, 14], "m9".into()),
        ("6", false) => (vec![0, 4, 7, 9], "6".into()),
        ("6", true) => (vec![0, 3, 7, 9], "m6".into()),
        ("°", _) => (vec![0, 3, 6], "°".into()),
        ("°7", _) => (vec![0, 3, 6, 9], "°7".into()),
        ("ø7", _) => (vec![0, 3, 6, 10], "ø7".into()),
        ("+", _) => (vec![0, 4, 8], "+".into()),
        ("sus2", _) => (vec![0, 2, 7], "sus2".into()),
        ("sus4", _) => (vec![0, 5, 7], "sus4".into()),
        ("add9", false) => (vec![0, 4, 7, 14], "add9".into()),
        ("7♭9", _) | ("7b9", _) => (vec![0, 4, 7, 10, 13], "7♭9".into()),
        _ => return None,
    };
    Some(Chord { root: (semis + acc).rem_euclid(12), tones, sym, numeral: s.to_string(), degree: *degree, acc })
}

/// A progression's chords.
pub fn chords(numerals: &str) -> Vec<Chord> {
    numerals.split_whitespace().filter_map(parse_numeral).collect()
}

/// A playable voicing in close position near middle C: the root between F3 and E4, the rest
/// stacked above (a 9th is kept, a 5th dropped when there are five notes).
pub fn voicing(key_pc: u8, c: &Chord) -> Vec<u8> {
    let mut root = 48 + ((key_pc as i32 + c.root).rem_euclid(12));
    if root < 53 {
        root += 12;
    }
    let mut tones = c.tones.clone();
    if tones.len() > 4 {
        tones.retain(|t| *t != 7);
    }
    tones.iter().map(|t| (root + t).clamp(0, 127) as u8).collect()
}

/// The chord's name in a key: the degree's letter in that major key, raised or lowered by the
/// numeral's own ♯/♭ (♭VII in C is B♭, not A♯; in E it's D).
pub fn chord_name(key_pc: u8, c: &Chord) -> String {
    const MAJOR: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
    const LETTERS: [&str; 7] = ["C", "D", "E", "F", "G", "A", "B"];
    let ri = crate::theory::ROOTS.iter().position(|r| r.1 == key_pc % 12).unwrap_or(0);
    let sp = crate::theory::Speller::for_scale(ri, &crate::theory::SCALES[0]);
    let deg = sp.table[((key_pc + MAJOR[c.degree]) % 12) as usize];
    let acc = deg.acc as i32 + c.acc;
    let a = match acc {
        -2 => "𝄫",
        -1 => "♭",
        1 => "♯",
        2 => "𝄪",
        _ => "",
    };
    format!("{}{a}{}", LETTERS[deg.letter as usize], c.sym)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_progression_parses() {
        for g in GENRES {
            for pr in g.progs {
                let n = pr.numerals.split_whitespace().count();
                assert_eq!(chords(pr.numerals).len(), n, "{}: {}", g.name, pr.numerals);
            }
        }
    }

    #[test]
    fn numerals_mean_what_they_say() {
        let c = parse_numeral("♭VII").unwrap();
        assert_eq!((c.root, c.tones.clone(), c.sym.as_str()), (10, vec![0, 4, 7], ""));
        let c = parse_numeral("ii7").unwrap();
        assert_eq!((c.root, c.tones.clone(), c.sym.as_str()), (2, vec![0, 3, 7, 10], "m7"));
        let c = parse_numeral("♯iv°7").unwrap();
        assert_eq!((c.root, c.sym.as_str()), (6, "°7"));
        let c = parse_numeral("V7♭9").unwrap();
        assert_eq!((c.root, c.tones.len()), (7, 5));
        // in F, the royal road is B♭maj7 C7 Am7 Dm7
        let v: Vec<i32> = chords("IVmaj7 V7 iii7 vi7").iter().map(|c| (5 + c.root) % 12).collect();
        assert_eq!(v, vec![10, 0, 9, 2]);
    }

    #[test]
    fn chords_are_spelled_from_their_numerals() {
        let n = |k: u8, t: &str| chord_name(k, &parse_numeral(t).unwrap());
        assert_eq!(n(0, "♭VII"), "B♭");
        assert_eq!(n(4, "♭VII"), "D");
        assert_eq!(n(5, "IVmaj7"), "B♭maj7");
        assert_eq!(n(0, "♯iv°7"), "F♯°7");
        assert_eq!(n(9, "♭VI7"), "F7");
        assert_eq!(n(2, "iiø7"), "Eø7");
        assert_eq!(n(3, "ii9"), "Fm9");
    }

    #[test]
    fn voicings_sit_round_middle_c() {
        for g in GENRES {
            for pr in g.progs {
                for c in chords(pr.numerals) {
                    let v = voicing(g.key, &c);
                    assert!(v.len() >= 3 && v.len() <= 4, "{}", c.numeral);
                    assert!(v[0] >= 53 && v[0] <= 64 && *v.last().unwrap() <= 80, "{} {:?}", c.numeral, v);
                }
            }
        }
    }
}
