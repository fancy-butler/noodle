// Noodle — ear training: Noodle plays an interval, a chord or a scale, you say which. Wrong
// answers come back more often, and you can hear yours beside the right one to learn the
// difference. Levels add more to tell apart.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;
use std::collections::HashMap;
use std::sync::atomic::AtomicU32;

/// (name, semitones above the root, from level)
const INTERVALS: [(&str, &[u8], u8); 13] = [
    ("Unison", &[0], 3),
    ("Minor 2nd", &[1], 2),
    ("Major 2nd", &[2], 2),
    ("Minor 3rd", &[3], 1),
    ("Major 3rd", &[4], 1),
    ("Perfect 4th", &[5], 2),
    ("Tritone", &[6], 3),
    ("Perfect 5th", &[7], 1),
    ("Minor 6th", &[8], 3),
    ("Major 6th", &[9], 2),
    ("Minor 7th", &[10], 3),
    ("Major 7th", &[11], 3),
    ("Octave", &[12], 1),
];

const CHORDS: [(&str, &[u8], u8); 16] = [
    ("Major", &[0, 4, 7], 1),
    ("Minor", &[0, 3, 7], 1),
    ("Diminished", &[0, 3, 6], 2),
    ("Augmented", &[0, 4, 8], 2),
    ("Sus4", &[0, 5, 7], 2),
    ("Sus2", &[0, 2, 7], 4),
    ("Major 7", &[0, 4, 7, 11], 3),
    ("Dominant 7", &[0, 4, 7, 10], 3),
    ("Minor 7", &[0, 3, 7, 10], 3),
    ("Half-diminished", &[0, 3, 6, 10], 3),
    ("Diminished 7", &[0, 3, 6, 9], 3),
    ("Major 6", &[0, 4, 7, 9], 4),
    ("Minor 6", &[0, 3, 7, 9], 4),
    ("Minor-major 7", &[0, 3, 7, 11], 4),
    ("Dominant 9", &[0, 4, 7, 10, 14], 4),
    ("7sus4", &[0, 5, 7, 10], 4),
];

/// scales by Noodle's own names (theory::SCALES), and from which level
const SCALE_SET: [(&str, u8); 16] = [
    ("Major (Ionian)", 1),
    ("Natural minor (Aeolian)", 1),
    ("Harmonic minor", 2),
    ("Major pentatonic", 2),
    ("Minor pentatonic", 2),
    ("Blues", 2),
    ("Dorian", 3),
    ("Mixolydian", 3),
    ("Phrygian", 3),
    ("Lydian", 3),
    ("Freygish (Ahava Rabboh)", 3),
    ("Melodic minor", 4),
    ("Double harmonic (Byzantine)", 4),
    ("Hungarian minor (Gypsy minor)", 4),
    ("Hirajoshi", 4),
    ("Whole tone", 4),
];

const M: &[u8] = &[0, 4, 7];
const MI: &[u8] = &[0, 3, 7];
const D7: &[u8] = &[0, 4, 7, 10];
const M7: &[u8] = &[0, 4, 7, 11];
const MI7: &[u8] = &[0, 3, 7, 10];

/// chord progressions: (name, chords as (root above the key, chord), from level)
const PROGS: [(&str, &[(u8, &[u8])], u8); 17] = [
    ("I – IV – V – I", &[(0, M), (5, M), (7, M), (0, M)], 1),
    ("I – V – vi – IV", &[(0, M), (7, M), (9, MI), (5, M)], 1),
    ("I – vi – IV – V", &[(0, M), (9, MI), (5, M), (7, M)], 1),
    ("ii – V – I", &[(2, MI), (7, M), (0, M)], 2),
    ("vi – IV – I – V", &[(9, MI), (5, M), (0, M), (7, M)], 2),
    ("I – ♭VII – IV – I", &[(0, M), (10, M), (5, M), (0, M)], 2),
    ("I – IV – vi – V", &[(0, M), (5, M), (9, MI), (7, M)], 2),
    ("i – iv – V – i", &[(0, MI), (5, MI), (7, M), (0, MI)], 3),
    ("i – VI – III – VII", &[(0, MI), (8, M), (3, M), (10, M)], 3),
    ("Andalusian: i – ♭VII – ♭VI – V", &[(0, MI), (10, M), (8, M), (7, M)], 3),
    ("Freygish: I – iv – ♭VII – I", &[(0, M), (5, MI), (10, M), (0, M)], 3),
    ("i – iv – i – V", &[(0, MI), (5, MI), (0, MI), (7, M)], 3),
    ("ii7 – V7 – Imaj7", &[(2, MI7), (7, D7), (0, M7)], 4),
    ("Turnaround: I – vi – ii – V", &[(0, M7), (9, MI7), (2, MI7), (7, D7)], 4),
    ("iii – vi – ii – V – I", &[(4, MI7), (9, MI7), (2, MI7), (7, D7), (0, M7)], 4),
    ("Tritone sub: ii – ♭II7 – I", &[(2, MI7), (1, D7), (0, M7)], 4),
    ("Blues: I7 – IV7 – I7 – V7", &[(0, D7), (5, D7), (0, D7), (7, D7)], 4),
];

/// Tunes that start with each interval, to hang it on: (interval index, going up, the tune,
/// its opening as (semitones from its first note, beats), the note the interval starts on).
/// Openings are only of tunes old enough to be anyone's (traditional, or long out of copyright);
/// newer ones are just named.
type Opening = &'static [(i8, f32)];
const TUNE_REFS: [(usize, bool, &str, Opening, usize); 23] = [
    (1, false, "Für Elise (Beethoven)", &[(0, 0.5), (-1, 0.5), (0, 0.5), (-1, 0.5), (0, 0.5), (-5, 0.5), (-2, 0.5), (-4, 0.5), (-7, 1.5)], 0),
    (1, true, "Jaws", &[], 0),
    (2, true, "Frère Jacques", &[(0, 1.0), (2, 1.0), (4, 1.0), (0, 1.0)], 0),
    (2, false, "Mary Had a Little Lamb", &[(0, 1.0), (-2, 1.0), (-4, 1.0), (-2, 1.0), (0, 1.0), (0, 1.0), (0, 2.0)], 0),
    (3, true, "Greensleeves", &[(0, 1.0), (3, 2.0), (5, 1.0), (7, 1.5), (8, 0.5), (7, 1.0), (5, 2.0), (2, 1.0)], 0),
    (3, false, "This Old Man", &[(0, 1.0), (-3, 1.0), (0, 2.0)], 0),
    (4, true, "Oh When the Saints", &[(0, 1.0), (4, 1.0), (5, 1.0), (7, 4.0)], 0),
    (4, false, "Swing Low, Sweet Chariot", &[(0, 1.5), (-4, 2.5)], 0),
    (5, true, "Here Comes the Bride (Wagner)", &[(0, 1.0), (5, 0.75), (5, 0.25), (5, 2.0)], 0),
    (5, true, "Amazing Grace", &[(0, 1.0), (5, 2.0), (9, 0.5), (5, 0.5), (9, 2.0), (7, 1.0), (5, 2.0), (2, 1.0), (0, 2.0)], 0),
    (5, false, "Eine kleine Nachtmusik (Mozart)", &[(0, 1.0), (-5, 0.5), (0, 1.0), (-5, 0.5), (0, 0.5), (-5, 0.5), (0, 0.5), (4, 0.5), (7, 1.5)], 0),
    (6, true, "Maria (West Side Story), The Simpsons", &[], 0),
    (7, true, "Twinkle Twinkle Little Star", &[(0, 1.0), (0, 1.0), (7, 1.0), (7, 1.0), (9, 1.0), (9, 1.0), (7, 2.0)], 1),
    (7, false, "The Flintstones", &[], 0),
    (8, true, "The Entertainer (Joplin)", &[(0, 0.5), (1, 0.5), (2, 0.5), (10, 1.0), (2, 0.5), (10, 1.0), (2, 0.5), (10, 2.0)], 2),
    (8, false, "Love Story", &[], 0),
    (9, true, "My Bonnie Lies Over the Ocean", &[(0, 1.0), (9, 1.5), (7, 0.5), (5, 1.0), (7, 1.0), (5, 1.0), (2, 1.0), (0, 2.0)], 0),
    (9, false, "Nobody Knows the Trouble I've Seen", &[(0, 1.0), (-9, 2.0)], 0),
    (10, true, "Somewhere (West Side Story), the Star Trek theme", &[], 0),
    (10, false, "Watermelon Man", &[], 0),
    (11, true, "Take On Me (the chorus)", &[], 0),
    (12, true, "Somewhere Over the Rainbow", &[], 0),
    (12, false, "Willow Weep for Me", &[], 0),
];

/// a word on each chord, for its tooltip
const CHORD_HINTS: [&str; 16] = [
    "Bright and settled: root, major 3rd, 5th",
    "Darker, sadder: root, minor 3rd, 5th",
    "Tense and squeezed: two minor 3rds stacked",
    "Dreamy, unresolved: two major 3rds stacked",
    "Open, waiting: the 3rd swapped for a 4th, wants to fall back to major",
    "Open and airy: the 3rd swapped for a 2nd",
    "Soft, jazzy, lush: major with the major 7th (a semitone under the octave)",
    "Bluesy, pulling home: major with a flat 7th (the V7 sound)",
    "Mellow: minor with a flat 7th",
    "Dark and restless (m7♭5): a diminished triad with a flat 7th",
    "Spooky, symmetrical: minor 3rds all the way up",
    "Sweet, old-fashioned: major with a 6th on top",
    "Bittersweet, Bond-ish: minor with a major 6th",
    "Noir, suspenseful: minor with a major 7th",
    "Rich funk/jazz colour: dominant 7 plus the 9th",
    "Floating dominant: a 7th with the 4th instead of the 3rd",
];

/// the drills a daily mix draws from (not the mic ones), and how many questions it is
const MIX_KINDS: [u8; 5] = [0, 1, 2, 3, 5];
const MIX_LEN: u32 = 15;

const KINDS: [&str; 8] = ["Intervals", "Chords", "Scales", "Progressions", "🎤 Sing it", "Notes", "🎤 Match it", "Phrases"];

/// Phrases: the scales a phrase is made from (major at first; then the session modes)
const PHRASE_MODES: [(&str, [u8; 7]); 4] = [
    ("major", [0, 2, 4, 5, 7, 9, 11]),
    ("minor", [0, 2, 3, 5, 7, 8, 10]),
    ("Dorian", [0, 2, 3, 5, 7, 9, 10]),
    ("Mixolydian", [0, 2, 4, 5, 7, 9, 10]),
];
/// Phrases at each level: (notes, biggest step in scale degrees, the scales it may use)
const PHRASE_LV: [(usize, i32, usize); 4] = [(3, 1, 1), (4, 2, 1), (5, 4, 4), (6, 7, 4)];
const PHRASE_NAMES: [&str; 4] = ["3 notes, steps", "4 notes, small leaps", "5 notes, leaps, modes", "6 notes, any leap"];

/// the twelve notes, for naming one by ear
const NOTE_NAMES: [&str; 12] = ["C", "C♯ / D♭", "D", "E♭ / D♯", "E", "F", "F♯ / G♭", "G", "A♭ / G♯", "A", "B♭ / A♯", "B"];
/// Notes: which ones at each level (C E G; the white keys; all twelve; all twelve, any octave)
fn notes_at(lv: u8) -> &'static [usize] {
    match lv {
        1 => &[0, 4, 7],
        2 => &[0, 2, 4, 5, 7, 9, 11],
        _ => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    }
}
/// Match it: how close counts, by level (in semitones: 40, 25, 15, 8 cents)
const MATCH_TOL: [f32; 4] = [0.4, 0.25, 0.15, 0.08];
const LEVEL_TIPS: [[&str; 4]; 8] = [
    ["3rds, 5th, octave", "+ 2nds, 4th, 6th", "every interval", "every interval"],
    ["major, minor", "+ dim, aug, sus4", "+ the 7th chords", "+ 6ths, 9th, sus2…"],
    ["major, minor", "+ harmonic minor, pentatonics, blues", "+ the modes, Freygish", "+ double harmonic, Hungarian…"],
    ["the big three pop ones", "+ ii–V–I, ♭VII rock", "+ minor, Andalusian, Freygish", "+ jazz: 7ths, turnarounds, tritone subs"],
    ["3rds, 5th, octave", "+ 2nds, 4th, 6th", "every interval", "every interval"],
    ["C, E and G", "the white keys", "all twelve", "all twelve, any octave"],
    ["within 40 cents", "within 25 cents", "within 15 cents", "within 8 cents"],
    ["3 notes by step, major", "4 notes, small leaps", "5 notes, leaps; minor, Dorian, Mixolydian too", "6 notes, any leap in an octave"],
];

/// What you've practised, kept between sessions: each thing asked (by drill and name) how
/// often and how often right, the time spent, and the days you practised.
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct EarStats {
    #[serde(default)]
    items: HashMap<String, (u32, u32)>,
    #[serde(default)]
    secs: f64,
    #[serde(default)]
    days: Vec<u32>,
}

impl EarStats {
    fn path() -> std::path::PathBuf {
        crate::sounds::user_dir().join("ear_stats.json")
    }
    fn load() -> Self {
        std::fs::read(Self::path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    fn save(&self) {
        if let Ok(b) = serde_json::to_vec(self) {
            let tmp = Self::path().with_extension("part");
            if std::fs::write(&tmp, b).is_ok() {
                let _ = std::fs::rename(tmp, Self::path());
            }
        }
    }
    fn today() -> u32 {
        (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) / 86400) as u32
    }
    /// days in a row, up to today (or yesterday: today's not over yet)
    fn run(&self) -> u32 {
        let t = Self::today();
        let mut d = if self.days.contains(&t) { t } else if self.days.contains(&(t.saturating_sub(1))) { t - 1 } else { return 0 };
        let mut n = 0;
        while self.days.contains(&d) {
            n += 1;
            d = d.saturating_sub(1);
        }
        n
    }
}

pub(super) struct Ear {
    /// what's being asked: the right answer (index into the kind's list), its notes
    q: Option<(usize, Vec<u8>)>,
    /// the answer given, and when
    picked: Option<(usize, f64)>,
    right: u32,
    asked: u32,
    streak: u32,
    best: u32,
    /// how often each item was missed lately (asked more often)
    missed: HashMap<(u8, usize), u32>,
    play: Arc<AtomicU32>,
    rng: u64,
    /// sing it: since when the right note has been held, and whether the mic was opened here
    hold: Option<f64>,
    opened_mic: bool,
    stats: EarStats,
    show_stats: bool,
    /// phrases: the notes played back so far, the mode, and from when your playing counts
    got: Vec<u8>,
    mode: usize,
    listen_from: f64,
    /// the How-it-works card is open
    guide: bool,
    /// a demonstration under way: (round, its stage, when the stage began). Its answers aren't scored.
    demo: Option<(u8, u8, f64)>,
    /// what the demonstration is saying
    demo_say: String,
    /// a daily mix under way: (questions asked, right); and how the last one went
    mix: Option<(u32, u32)>,
    mix_done: Option<(u32, u32, String)>,
}

/// How each kind works: three steps, and what to listen for.
const GUIDES: [(&str, [&str; 3], &str); 8] = [
    ("Intervals", ["Noodle plays two notes (up, down, or together: your choice).", "Tap the distance between them.", "Right: on to the next. Wrong: hear yours and the right one side by side."], "Hang each on a tune you know: a major 2nd starts \"Frère Jacques\", a major 3rd \"Oh When the Saints\", a 4th \"Here Comes the Bride\", a 5th \"Twinkle Twinkle\", a major 6th \"My Bonnie\", an octave \"Somewhere Over the Rainbow\"."),
    ("Chords", ["Noodle plays a chord (together, or broken one note at a time).", "Tap what kind of chord it is.", "Missed ones come back more often."], "Major sounds bright and settled, minor darker, diminished tense and squeezed, augmented dreamy and unresolved. A 7th adds a pull towards somewhere else."),
    ("Scales", ["Noodle plays a scale up (or up and down).", "Tap which scale.", "Tap any answer afterwards to hear it from the same note."], "Listen to the third note first: major or minor? Then for what's different: a raised 4th (Lydian), a flat 7th (Mixolydian, Dorian), a big gap (harmonic minor)."),
    ("Progressions", ["Noodle plays a chord progression in a random key.", "Tap which one it is.", "Hear it again as often as you like."], "Follow the bass: where does it go after the first chord? Up a 4th (to IV), up a 5th (to V), down to the minor vi?"),
    ("Sing it", ["Noodle plays a note and names an interval.", "Sing that interval above (or below) it into the mic, or play it on an instrument.", "Hold it in tune until the bar fills."], "Hum the first note to yourself, then think of a tune that starts with that interval."),
    ("Notes", ["Noodle plays one note.", "Tap its name. (\"After a C\" plays a C first, to measure from: easier.)", "Right ones move you on; wrong ones show where it was."], "Every note has its own colour once you've heard it enough: start with \"After a C\" and count up from there."),
    ("Match it", ["Noodle plays a note.", "Sing it (or play it) into the mic.", "The needle shows sharp or flat: hold it in the middle. Higher levels want it closer."], "Slide slowly towards the note rather than jumping at it; the needle tells you which way to go."),
    ("Phrases", ["Noodle plays the key note, then a short phrase.", "Play it back: on your keyboard, or tap the note buttons.", "Each note is checked as you go; a wrong one shows the phrase written out."], "Sing it back in your head first, then find the first note: every other note is a step from the one before."),
];

impl Default for Ear {
    fn default() -> Self {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7) | 1;
        Ear { q: None, picked: None, right: 0, asked: 0, streak: 0, best: 0, missed: HashMap::new(), play: Arc::new(AtomicU32::new(0)), rng: seed, hold: None, opened_mic: false, stats: EarStats::load(), show_stats: std::env::var_os("NOODLE_EAR_STATS").is_some(), got: Vec::new(), mode: 0, listen_from: f64::MAX, guide: false, demo: None, demo_say: String::new(), mix: None, mix_done: None }
    }
}

impl Ear {
    fn rand(&mut self) -> u64 {
        // xorshift
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x
    }
}

impl App {
    fn ear_level(&self) -> u8 {
        self.s.ear_level.get(self.s.ear_kind as usize).copied().unwrap_or(1).clamp(1, 4)
    }

    /// The items at this level: (index, name, intervals).
    fn ear_items(&self) -> Vec<(usize, &'static str, Vec<u8>)> {
        let lv = self.ear_level();
        match self.s.ear_kind {
            0 | 4 => INTERVALS.iter().enumerate().filter(|(_, x)| x.2 <= lv).map(|(i, x)| (i, x.0, x.1.to_vec())).collect(),
            1 => CHORDS.iter().enumerate().filter(|(_, x)| x.2 <= lv).map(|(i, x)| (i, x.0, x.1.to_vec())).collect(),
            3 => PROGS.iter().enumerate().filter(|(_, x)| x.2 <= lv).map(|(i, x)| (i, x.0, Vec::new())).collect(),
            5 => notes_at(lv).iter().map(|&i| (i, NOTE_NAMES[i], Vec::new())).collect(),
            6 => (0..12).map(|i| (i, NOTE_NAMES[i], Vec::new())).collect(),
            7 => vec![(lv as usize - 1, PHRASE_NAMES[lv as usize - 1], Vec::new())],
            _ => SCALE_SET
                .iter()
                .enumerate()
                .filter(|(_, x)| x.1 <= lv)
                .filter_map(|(i, (n, _))| SCALES.iter().find(|s| s.name == *n).map(|s| (i, *n, s.steps.to_vec())))
                .collect(),
        }
    }

    /// A daily mix: 15 questions across intervals, chords, scales, progressions and notes, more
    /// of the drills (and things) you get wrong most.
    fn ear_mix_start(&mut self) {
        self.ear.mix = Some((0, 0));
        self.ear.mix_done = None;
        self.ear.demo = None;
        self.ear.guide = false;
        self.ear_new();
    }

    /// how often wrong in a drill, from the stats (things never tried count as half wrong)
    fn ear_kind_miss(&self, kind: u8) -> f32 {
        let (mut a, mut r) = (0u32, 0u32);
        for (k, v) in &self.ear.stats.items {
            if k.split(':').next() == Some(&kind.to_string()) {
                a += v.0;
                r += v.1;
            }
        }
        if a < 4 { 0.5 } else { 1.0 - r as f32 / a as f32 }
    }

    pub(super) fn ear_new(&mut self) {
        if let Some((n, right)) = self.ear.mix {
            if n >= MIX_LEN {
                // done: the score, and the thing missed most often in it
                let worst = self.ear.missed.iter().max_by_key(|(_, m)| **m).filter(|(_, m)| **m > 0).map(|((k, i), _)| (*k, *i));
                let say = worst
                    .and_then(|(k, i)| {
                        let was = self.s.ear_kind;
                        self.s.ear_kind = k;
                        let n = self.ear_items().into_iter().find(|x| x.0 == i).map(|x| format!("{} ({})", x.1, KINDS[k as usize]));
                        self.s.ear_kind = was;
                        n
                    })
                    .map(|n| format!("Worth another look: {n}."))
                    .unwrap_or_else(|| "Nothing missed twice. Lovely.".into());
                self.ear.mix = None;
                self.ear.mix_done = Some((right, n, say));
                self.ear.q = None;
                self.ear.picked = None;
                return;
            }
            // the next drill: weighted to the ones you miss most
            let w: Vec<f32> = MIX_KINDS.iter().map(|k| 0.4 + self.ear_kind_miss(*k)).collect();
            let total: f32 = w.iter().sum();
            let mut r = (self.ear.rand() % 10_000) as f32 / 10_000.0 * total;
            let mut pick = MIX_KINDS[0];
            for (k, x) in MIX_KINDS.iter().zip(&w) {
                if r < *x {
                    pick = *k;
                    break;
                }
                r -= x;
            }
            self.s.ear_kind = pick;
            if self.s.ear_kind == 0 && self.s.ear_style > 2 {
                self.s.ear_style = 0;
            }
        }
        let items = self.ear_items();
        if items.is_empty() {
            return;
        }
        let kind = self.s.ear_kind;
        // missed ones come round more often; never the same one three times running is fine
        // (and the ones your stats say you get wrong, from earlier days)
        let w: Vec<u32> = items
            .iter()
            .map(|(i, n, _)| {
                let old = self.ear.stats.items.get(&format!("{kind}:{n}")).map(|(a, r)| if *a >= 3 && r * 5 < a * 4 { 2 } else { 0 }).unwrap_or(0);
                2 + old + 3 * self.ear.missed.get(&(kind, *i)).copied().unwrap_or(0).min(4)
            })
            .collect();
        let total: u32 = w.iter().sum();
        let mut r = (self.ear.rand() % total as u64) as u32;
        let mut pick = 0;
        for (k, x) in w.iter().enumerate() {
            if r < *x {
                pick = k;
                break;
            }
            r -= x;
        }
        let root = match kind {
            0 => 55 + (self.ear.rand() % 12) as u8,
            1 => 50 + (self.ear.rand() % 12) as u8,
            3 => 53 + (self.ear.rand() % 12) as u8,
            // singing: a root most voices can sing a fifth or so above
            4 => 48 + (self.ear.rand() % 10) as u8,
            _ => 55 + (self.ear.rand() % 8) as u8,
        };
        let lvl = self.ear_level();
        let phrase = (kind == 7).then(|| {
            // a walk through the scale: from the key note (level 1) or near it, steps no bigger
            // than the level allows, kept within about an octave
            let (n, big, modes) = PHRASE_LV[lvl as usize - 1];
            let mode = (self.ear.rand() % modes as u64) as usize;
            self.ear.mode = mode;
            let tonic = 55 + (self.ear.rand() % 10) as u8;
            let mut d: i32 = if lvl == 1 { 0 } else { (self.ear.rand() % 5) as i32 };
            let mut v = Vec::new();
            for k in 0..n {
                if k > 0 {
                    loop {
                        let s = (self.ear.rand() % (2 * big as u64 + 1)) as i32 - big;
                        let nd = d + s;
                        let (lo, hi) = if lvl == 1 { (0, 4) } else { (-3, 9) };
                        if s != 0 && (lo..=hi).contains(&nd) {
                            d = nd;
                            break;
                        }
                    }
                }
                let st = PHRASE_MODES[mode].1[d.rem_euclid(7) as usize] as i32 + 12 * d.div_euclid(7);
                v.push((tonic as i32 + st) as u8);
            }
            (tonic, v)
        });
        let notes: Vec<u8> = match kind {
            // the key note, then the phrase
            7 => {
                let (tonic, v) = phrase.clone().unwrap();
                std::iter::once(tonic).chain(v).collect()
            }
            // a note to name: the middle octave, or (level 4) any of three
            5 => vec![if self.ear_level() >= 4 { 48 + 12 * (self.ear.rand() % 3) as u8 } else { 60 } + items[pick].0 as u8],
            // a note to match: where most voices reach
            6 => vec![if items[pick].0 < 5 { 60 } else { 48 } + items[pick].0 as u8],
            _ if items[pick].2.is_empty() => vec![root],
            _ => items[pick].2.iter().map(|s| root + s).collect(),
        };
        let first = notes[0];
        self.ear.q = Some((items[pick].0, notes));
        self.ear.picked = None;
        self.ear.hold = None;
        self.ear.got.clear();
        if kind == 7 {
            self.ear_play(None);
        } else if kind == 6 {
            let n = first;
            self.ear_play_notes(vec![(0, n, true), (1200, n, false)]);
        } else if kind == 4 {
            // just the starting note: the interval is for you to sing
            self.ear_play_notes(vec![(0, root, true), (900, root, false)]);
        } else {
            self.ear_play(None);
        }
    }

    /// Play the question (or, given an item, that item from the same root).
    fn ear_play(&mut self, item: Option<usize>) {
        let Some((ans, notes)) = self.ear.q.clone() else { return };
        let root = notes[0];
        let iv: Vec<u8> = match item {
            Some(i) => self.ear_items().into_iter().find(|x| x.0 == i).map(|x| x.2).unwrap_or_default(),
            None => notes.iter().map(|n| n - root).collect(),
        };
        let _ = ans;
        let keys: Vec<u8> = iv.iter().map(|s| root + s).collect();
        // (ms from now, key, on)
        let mut ev: Vec<(u64, u8, bool)> = Vec::new();
        if self.s.ear_kind == 7 {
            // the key note (soft, a moment), then the phrase; you play from when it ends
            let fast = self.ear_level() >= 3;
            let gap = if fast { 330 } else { 430 };
            ev.extend([(0, notes[0], true), (650, notes[0], false)]);
            let mut t = 900u64;
            for n in &notes[1..] {
                ev.push((t, *n, true));
                ev.push((t + gap - 30, *n, false));
                t += gap;
            }
            self.ear.listen_from = now_s(&self.t0) + t as f64 / 1000.0 - 0.15;
            self.ear_play_notes(ev);
            return;
        }
        if matches!(self.s.ear_kind, 5 | 6) {
            // that note (or the one asked about) in the question's octave; after a C, if asked
            let n = root - root % 12 + item.unwrap_or(ans) as u8;
            if self.s.ear_kind == 5 && self.s.ear_style == 1 {
                ev.extend([(0, 60, true), (600, 60, false), (800, n, true), (1800, n, false)]);
            } else {
                ev.extend([(0, n, true), (1200, n, false)]);
            }
            self.ear_play_notes(ev);
            return;
        }
        match self.s.ear_kind {
            3 => {
                let which = item.unwrap_or(ans);
                let chords = PROGS.get(which).map(|p| p.1).unwrap_or(&[]);
                for (k, (r, q)) in chords.iter().enumerate() {
                    let t = k as u64 * 950;
                    // the bass on the root, low; the chord's notes gathered around middle C
                    let pc = (root + r) % 12;
                    let bass = 36 + pc;
                    let mut voice: Vec<u8> = q.iter().map(|i| {
                        let p = (pc + i) % 12;
                        if 55 + (p + 12 - 55 % 12) % 12 >= 67 { 55 + (p + 12 - 55 % 12) % 12 - 12 } else { 55 + (p + 12 - 55 % 12) % 12 }
                    }).collect();
                    voice.push(bass);
                    for n in voice {
                        ev.push((t, n, true));
                        ev.push((t + 900, n, false));
                    }
                }
            }
            4 => {
                let target = *keys.last().unwrap();
                ev.extend([(0, root, true), (700, root, false), (700, target, true), (1600, target, false)]);
            }
            0 => match self.s.ear_style {
                // up, down, together
                1 => {
                    let (a, b) = (keys[0], *keys.last().unwrap());
                    ev.extend([(0, b, true), (650, b, false), (650, a, true), (1500, a, false)]);
                }
                2 => ev.extend([(0, root, true), (0, *keys.last().unwrap(), true), (1500, root, false), (1500, *keys.last().unwrap(), false)]),
                _ => {
                    let b = *keys.last().unwrap();
                    ev.extend([(0, root, true), (650, root, false), (650, b, true), (1500, b, false)]);
                }
            },
            1 => {
                if self.s.ear_style == 1 {
                    // broken: up, then together
                    for (k, n) in keys.iter().enumerate() {
                        ev.push((k as u64 * 260, *n, true));
                    }
                    let end = keys.len() as u64 * 260 + 1200;
                    for n in &keys {
                        ev.push((end, *n, false));
                    }
                } else {
                    for n in &keys {
                        ev.push((0, *n, true));
                        ev.push((1600, *n, false));
                    }
                }
            }
            _ => {
                // up to the octave, and back down if asked
                let mut run: Vec<u8> = keys.clone();
                run.push(root + 12);
                if self.s.ear_style == 1 {
                    let down: Vec<u8> = run.iter().rev().skip(1).copied().collect();
                    run.extend(down);
                }
                for (k, n) in run.iter().enumerate() {
                    let t = k as u64 * 230;
                    ev.push((t, *n, true));
                    ev.push((t + 220, *n, false));
                }
            }
        }
        self.ear_play_notes(ev);
    }

    fn ear_play_notes(&mut self, mut ev: Vec<(u64, u8, bool)>) {
        ev.sort_by_key(|e| (e.0, e.2));
        let gen = self.ear.play.fetch_add(1, Relaxed) + 1;
        let play = self.ear.play.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let t0 = std::time::Instant::now();
            let mut sounding: Vec<u8> = Vec::new();
            for (at, k, on) in ev {
                let wait = std::time::Duration::from_millis(at).saturating_sub(t0.elapsed());
                std::thread::sleep(wait);
                if play.load(Relaxed) != gen {
                    break;
                }
                let _ = tx.send(Cmd::RawNote { key: k, vel: if on { 92 } else { 0 } });
                if on {
                    sounding.push(k);
                } else {
                    sounding.retain(|x| *x != k);
                }
            }
            for k in sounding {
                let _ = tx.send(Cmd::RawNote { key: k, vel: 0 });
            }
        });
    }

    pub(super) fn ear_page(&mut self, ui: &mut egui::Ui) {
        let big = |s: &str| egui::Button::new(RichText::new(s).size(15.0)).min_size(Vec2::new(0.0, 36.0));
        // ---- what to train, how hard, how it's played ----
        ui.horizontal_wrapped(|ui| {
            const KIND_TIPS: [&str; 8] = [
                "Two notes: name the distance between them",
                "A chord: say what kind (major, minor, 7th…)",
                "A scale: say which (major, the modes, pentatonics…)",
                "A chord progression in a random key: say which",
                "Noodle plays a note and names an interval: sing it into the mic",
                "One note: name it (perfect pitch practice; \"After a C\" makes it relative)",
                "Noodle plays a note: sing it into the mic and hold it in tune",
                "A short phrase: play it back, the way tunes are learnt by ear",
            ];
            let in_mix = self.ear.mix.is_some();
            for (i, k) in KINDS.iter().enumerate() {
                if ui.add(big(k).selected(!in_mix && self.s.ear_kind == i as u8)).on_hover_text(KIND_TIPS[i]).clicked() && (in_mix || self.s.ear_kind != i as u8) {
                    self.ear.mix = None;
                    self.s.ear_kind = i as u8;
                    self.ear.q = None;
                    if i != 4 && i != 6 && self.ear.opened_mic {
                        self.ear.opened_mic = false;
                        self.set_listening(false);
                    }
                }
            }
            if ui.add(big("🔀 Daily mix").selected(in_mix)).on_hover_text(format!("{MIX_LEN} questions across intervals, chords, scales, progressions and notes, each at its own level: more of what you get wrong (today and on other days). A few minutes a day.")).clicked() && !in_mix {
                self.ear_mix_start();
            }
            ui.separator();
            ui.label(RichText::new("Level").size(14.0).color(text_dim())).on_hover_text("How much there is to tell apart in this drill (each drill keeps its own level)");
            let kind = (self.s.ear_kind as usize).min(KINDS.len() - 1);
            if self.s.ear_level.len() < KINDS.len() {
                self.s.ear_level.resize(KINDS.len(), 1);
            }
            for lv in 1..=4u8 {
                let on = self.ear_level() == lv;
                if ui.add(big(&lv.to_string()).selected(on)).on_hover_text(LEVEL_TIPS[kind][lv as usize - 1]).clicked() && !on {
                    self.s.ear_level[kind] = lv;
                    self.ear.q = None;
                }
            }
            ui.separator();
            let styles: &[&str] = match kind {
                0 => &["Up", "Down", "Together"],
                1 => &["Together", "Broken"],
                2 => &["Up", "Up & down"],
                5 => &["Cold", "After a C"],
                _ => &[],
            };
            let style_tip = |k: usize, i: usize| -> &'static str {
                match (k, i) {
                    (0, 0) => "The lower note first, then the higher",
                    (0, 1) => "The higher note first, then the lower",
                    (0, 2) => "Both notes at once (harder: listen for how smooth or clashing)",
                    (1, 0) => "All the chord's notes at once",
                    (1, 1) => "One note at a time going up, then all together",
                    (2, 0) => "Up to the octave",
                    (2, 1) => "Up to the octave and back down",
                    (5, 0) => "Just the note: name it from nothing (perfect pitch)",
                    (5, 1) => "A C first, then the note: count up from the C (relative pitch)",
                    _ => "",
                }
            };
            for (i, s) in styles.iter().enumerate() {
                if ui.add(big(s).selected(self.s.ear_style == i as u8)).on_hover_text(style_tip(kind, i)).clicked() {
                    self.s.ear_style = i as u8;
                }
            }
            if !styles.is_empty() && self.s.ear_style as usize >= styles.len() {
                self.s.ear_style = 0;
            }
            ui.separator();
            let pct = if self.ear.asked > 0 { format!(" ({:.0}%)", 100.0 * self.ear.right as f32 / self.ear.asked as f32) } else { String::new() };
            ui.label(RichText::new(format!("{} / {}{pct}   streak {}   best {}", self.ear.right, self.ear.asked, self.ear.streak, self.ear.best)).size(14.0)).on_hover_text("This session: right / asked, right in a row, and your best run");
            ui.separator();
            if ui.toggle_value(&mut self.ear.guide, RichText::new("? How it works").size(15.0)).on_hover_text("What this drill does and what to listen for, with a demonstration").changed() && !self.ear.guide {
                self.ear.demo = None;
            }
            ui.toggle_value(&mut self.ear.show_stats, RichText::new("📊 Stats").size(15.0)).on_hover_text("How you're doing: every interval, chord, note… how often right, time spent, days in a row");
        });
        // the first time with each kind: how it works, open
        let kind = (self.s.ear_kind as usize).min(KINDS.len() - 1);
        if self.s.ear_intro_seen & (1 << kind) == 0 {
            self.s.ear_intro_seen |= 1 << kind;
            self.ear.guide = true;
        }
        if self.ear.guide {
            self.ear_guide(ui, kind);
        }
        self.ear_demo_tick(ui.input(|i| i.time), kind);
        // time practised: while a question's up (a frame's worth at a time, so a pause doesn't count)
        if self.ear.q.is_some() && self.ear.demo.is_none() {
            self.ear.stats.secs += (ui.input(|i| i.stable_dt) as f64).min(0.25);
        }
        if self.ear.show_stats {
            self.ear_stats(ui);
            ui.separator();
        }
        if let Some((n, r)) = self.ear.mix {
            ui.label(RichText::new(format!("🔀 Daily mix: question {} of {MIX_LEN}, {r} right so far. Now: {}", (n + 1).min(MIX_LEN), KINDS[self.s.ear_kind as usize])).size(15.0).color(LIVE));
        } else if let Some((r, n, say)) = &self.ear.mix_done {
            ui.label(RichText::new(format!("🔀 Today's mix: {r} of {n} right. {say}")).size(15.0).color(GOOD));
        }
        ui.add_space(6.0);
        // ---- the question ----
        let now = ui.input(|i| i.time);
        ui.horizontal(|ui| {
            if self.ear.q.is_none() {
                if ui.add(egui::Button::new(RichText::new("▶ Start").size(20.0).color(Color32::BLACK)).fill(YOURS).min_size(Vec2::new(160.0, 48.0))).on_hover_text("Start the drill: Noodle plays the first question").clicked() {
                    self.ear_new();
                }
                let what = match self.s.ear_kind {
                    7 => "Noodle plays the key note, then a short phrase; play it back (on your keyboard, or tap the notes). How tunes are learnt by ear.",
                    5 => "Noodle plays a note, you name it (\"After a C\": a C first, to measure from).",
                    6 => "Noodle plays a note; sing it (or play it) into the mic and hold it in tune. Levels set how close.",
                    0 => "Noodle plays an interval, you say which.",
                    1 => "Noodle plays a chord, you say which.",
                    2 => "Noodle plays a scale, you say which.",
                    3 => "Noodle plays a chord progression in a random key, you say which.",
                    _ => "Noodle plays a note and names an interval; sing it (or play it on an instrument) into the mic.",
                };
                ui.label(RichText::new(format!("{what} Missed ones come back more often.")).color(text_dim()));
            } else {
                if !matches!(self.s.ear_kind, 4 | 6) && ui.add(egui::Button::new(RichText::new("↻ Hear it again").size(17.0)).min_size(Vec2::new(170.0, 44.0))).on_hover_text("Play the question again (as often as you like)").clicked() {
                    self.ear_play(None);
                }
                if self.ear.picked.is_some() && ui.add(egui::Button::new(RichText::new("Next ▶").size(17.0).color(Color32::BLACK)).fill(YOURS).min_size(Vec2::new(120.0, 44.0))).on_hover_text("On to the next question").clicked() {
                    self.ear_new();
                }
            }
        });
        if self.s.ear_kind == 7 && self.ear.q.is_some() {
            self.ear_phrase(ui, now);
            return;
        }
        if matches!(self.s.ear_kind, 4 | 6) && self.ear.q.is_some() {
            self.ear_sing(ui, now);
            return;
        }
        // feedback
        if let (Some((ans, _)), Some((p, t))) = (self.ear.q.clone(), self.ear.picked) {
            let items = self.ear_items();
            let name = |i: usize| items.iter().find(|x| x.0 == i).map(|x| x.1).unwrap_or("?");
            ui.add_space(4.0);
            if p == ans {
                ui.label(RichText::new(format!("✓ {}", name(ans))).size(20.0).color(GOOD).strong());
                // right: on to the next by itself (not in a demonstration: it moves on at its own pace)
                if self.ear.demo.is_some() {
                } else if now - t > if self.s.ear_kind == 0 { 2.4 } else { 1.1 } {
                    self.ear_new();
                } else {
                    ui.ctx().request_repaint();
                }
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("✗ It was {} — you said {}.", name(ans), name(p))).size(18.0).color(BAD).strong());
                    if ui.add(big(&format!("▶ {}", name(ans)))).on_hover_text("The right one").clicked() {
                        self.ear_play(Some(ans));
                    }
                    if ui.add(big(&format!("▶ {}", name(p)))).on_hover_text("What you said, from the same note").clicked() {
                        self.ear_play(Some(p));
                    }
                });
            }
        }
        if self.s.ear_kind == 0 {
            if let (Some((ans, notes)), Some(_)) = (self.ear.q.clone(), self.ear.picked) {
                self.ear_tunes(ui, ans, notes[0]);
            }
        }
        ui.add_space(8.0);
        // ---- the answers, big ----
        if self.ear.q.is_some() {
            let items = self.ear_items();
            let ans = self.ear.q.as_ref().map(|q| q.0).unwrap_or(0);
            let w = ui.available_width();
            let cols = ((w / if self.s.ear_kind == 3 { 280.0 } else { 190.0 }).floor() as usize).clamp(2, 6);
            let bw = w / cols as f32 - 8.0;
            egui::Grid::new("ear_answers").spacing(Vec2::new(8.0, 8.0)).show(ui, |ui| {
                for (k, (i, n, _)) in items.iter().enumerate() {
                    let fill = match self.ear.picked {
                        Some(_) if *i == ans => GOOD,
                        Some((p, _)) if p == *i => BAD,
                        _ => card_hi(),
                    };
                    let ink = if self.ear.picked.is_some() && (*i == ans || self.ear.picked.map(|p| p.0) == Some(*i)) { Color32::BLACK } else { fg() };
                    let tip = self.ear_item_tip(*i);
                    let r = ui.add(egui::Button::new(RichText::new(*n).size(17.0).color(ink)).fill(fill).min_size(Vec2::new(bw, 56.0)));
                    let r = if tip.is_empty() { r } else { r.on_hover_text(tip) };
                    if r.clicked() && self.ear.demo.is_some() {
                        // (a tap during a demonstration ends it: your turn)
                        self.ear.demo = None;
                        self.ear.q = None;
                        self.ear.picked = None;
                    } else if r.clicked() {
                        if self.ear.picked.is_none() {
                            self.ear.picked = Some((*i, now));
                            self.ear_score(ans, *i == ans);
                        } else {
                            // after answering: tap any of them to hear it from the same note
                            self.ear_play(Some(*i));
                        }
                    }
                    if (k + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
            if self.ear.picked.is_some() {
                ui.label(RichText::new("Tap any answer to hear it from the same note.").size(12.0).color(text_dim()));
            }
        }
    }

    /// The tooltip for an answer: what it is, and (intervals) the tunes that start with it.
    fn ear_item_tip(&self, i: usize) -> String {
        match self.s.ear_kind {
            0 | 4 => {
                let st = INTERVALS.get(i).map(|x| x.1[0]).unwrap_or(0);
                let mut s = format!("{st} semitone{} apart", if st == 1 { "" } else { "s" });
                for up in [true, false] {
                    let names: Vec<&str> = TUNE_REFS.iter().filter(|r| r.0 == i && r.1 == up).map(|r| r.2).collect();
                    if !names.is_empty() {
                        s += &format!("\n{} like: {}", if up { "Up," } else { "Down," }, names.join("; "));
                    }
                }
                s
            }
            1 => CHORD_HINTS.get(i).map(|h| h.to_string()).unwrap_or_default(),
            2 => SCALE_SET.get(i).and_then(|(n, _)| SCALES.iter().find(|s| s.name == *n)).map(|s| if s.aka.is_empty() { s.hint.to_string() } else { format!("{} Also: {}", s.hint, s.aka) }).unwrap_or_default(),
            3 => PROGS.get(i).map(|p| format!("{} chords; the numbers are each chord's place in the key (capitals major, small minor)", p.1.len())).unwrap_or_default(),
            5 | 6 => "Tap to answer; afterwards, tap to hear it".into(),
            _ => String::new(),
        }
    }

    /// Tunes that start with this interval (in the direction it was played), each to hear from
    /// the same note.
    fn ear_tunes(&mut self, ui: &mut egui::Ui, ans: usize, root: u8) {
        let up = self.s.ear_style != 1;
        let refs: Vec<_> = TUNE_REFS.iter().filter(|r| r.0 == ans && r.1 == up).collect();
        if refs.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("🎵 {} {} starts:", INTERVALS[ans].0, if up { "up" } else { "down" })).size(14.0).color(text_dim()));
            for r in refs {
                if r.3.is_empty() {
                    ui.label(RichText::new(r.2).size(14.0)).on_hover_text("(not played here: it isn't old enough to be anyone's)");
                } else if ui.button(RichText::new(format!("▶ {}", r.2)).size(14.0)).on_hover_text("Hear its opening, from the same note").clicked() {
                    // the interval's first note on the question's: the tune around it
                    let base = root as i32 - r.3[r.4].0 as i32;
                    let beat = 420.0;
                    let mut t = 0.0f32;
                    let mut ev = Vec::new();
                    for (s, b) in r.3.iter() {
                        let k = (base + *s as i32).clamp(24, 108) as u8;
                        ev.push((t as u64, k, true));
                        ev.push(((t + b * beat - 30.0) as u64, k, false));
                        t += b * beat;
                    }
                    self.ear_play_notes(ev);
                }
            }
        });
    }

    /// How this kind works, and ▶ Show me.
    fn ear_guide(&mut self, ui: &mut egui::Ui, kind: usize) {
        let (title, steps, listen) = GUIDES[kind];
        egui::Frame::new().fill(card_hi()).corner_radius(10.0).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("How {title} works")).size(17.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("✕").on_hover_text("Close (? How it works brings it back)").clicked() {
                        self.ear.guide = false;
                        self.ear.demo = None;
                    }
                    let running = self.ear.demo.is_some();
                    if ui.add(egui::Button::new(RichText::new(if running { "■ Stop the demonstration" } else { "▶ Show me" }).size(15.0).color(Color32::BLACK)).fill(YOURS).min_size(Vec2::new(0.0, 32.0))).on_hover_text("Noodle plays a few rounds itself, answering out loud, so you can see (and hear) what to do. They don't count to your score.").clicked() {
                        if running {
                            self.ear.demo = None;
                            self.ear.q = None;
                            self.ear.picked = None;
                        } else {
                            self.ear.demo = Some((0, 0, 0.0));
                            self.ear.demo_say = String::new();
                        }
                    }
                });
            });
            for (i, s) in steps.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{}", i + 1)).size(15.0).strong().color(YOURS));
                    ui.label(RichText::new(*s).size(14.0));
                });
            }
            ui.label(RichText::new(format!("Listen for: {listen}")).size(13.0).color(text_dim()));
            if !self.ear.demo_say.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(&self.ear.demo_say).size(15.0).color(YOURS).strong());
            }
        });
        ui.add_space(6.0);
    }

    /// The demonstration, a stage at a time: ask, wait, answer out loud, three rounds, then over to you.
    fn ear_demo_tick(&mut self, now: f64, kind: usize) {
        let Some((round, stage, t)) = self.ear.demo else { return };
        let picking = !matches!(kind, 4 | 6 | 7);
        match stage {
            0 => {
                self.ear.picked = None;
                self.ear_new();
                self.ear.demo_say = format!("Round {} of 3: listen…", round + 1);
                self.ear.demo = Some((round, 1, now));
            }
            1 if now - t > 2.8 => {
                if picking {
                    if let Some((ans, _)) = self.ear.q.clone() {
                        self.ear.picked = Some((ans, now));
                        let name = self.ear_items().into_iter().find(|x| x.0 == ans).map(|x| x.1).unwrap_or("?");
                        self.ear.demo_say = format!("That was {name}. You'd tap it, just like that.");
                    }
                } else if kind == 7 {
                    self.ear_play(None);
                    self.ear.demo_say = "That's the phrase again: now you'd play it back, note by note.".into();
                } else {
                    self.ear.demo_say = "Now you'd sing (or play) it into the mic and hold it until it's in tune.".into();
                }
                self.ear.demo = Some((round, 2, now));
            }
            2 if now - t > 3.2 => {
                if round + 1 < 3 {
                    self.ear.demo = Some((round + 1, 0, now));
                } else {
                    self.ear.demo = None;
                    self.ear.q = None;
                    self.ear.picked = None;
                    self.ear.demo_say = "Your turn: press ▶ Start.".into();
                }
            }
            _ => {}
        }
    }

    /// Phrases: play it back. Your keyboard (anything you play after the phrase ends) or the
    /// note buttons; each note is checked as it comes (any octave), and a wrong one shows the
    /// phrase written out.
    fn ear_phrase(&mut self, ui: &mut egui::Ui, now: f64) {
        let Some((ans, notes)) = self.ear.q.clone() else { return };
        let phrase = &notes[1..];
        let tonic = notes[0];
        // what you played on a keyboard (or the on-screen keys) since the phrase ended
        let from = self.ear.listen_from;
        let played: Vec<(f64, u8)> = self.bars.iter().filter(|b| b.src == src::LIVE && b.start > from).map(|b| (b.start, b.key)).collect();
        let mut tapped: Option<u8> = None;
        for (t, k) in played {
            self.ear.listen_from = self.ear.listen_from.max(t);
            tapped = Some(k);
            self.ear_phrase_note(k, ans, phrase.len(), now, phrase);
        }
        let _ = tapped;
        ui.add_space(6.0);
        ui.label(RichText::new(format!("Play it back: {} notes, {} key of {}", phrase.len(), PHRASE_MODES[self.ear.mode].0, NOTE_NAMES[(tonic % 12) as usize].split(" ").next().unwrap_or(""))).size(20.0).strong());
        // the slots: ✓ for each right so far, the rest to come
        ui.horizontal(|ui| {
            for (k, n) in phrase.iter().enumerate() {
                let (txt, col) = if k < self.ear.got.len() {
                    (NOTE_NAMES[(*n % 12) as usize].split(' ').next().unwrap_or("").to_string(), GOOD)
                } else if self.ear.picked.is_some() {
                    (NOTE_NAMES[(*n % 12) as usize].split(' ').next().unwrap_or("").to_string(), BAD)
                } else {
                    ("·".to_string(), text_dim())
                };
                ui.add(egui::Button::new(RichText::new(txt).size(22.0).color(Color32::BLACK)).fill(col).min_size(Vec2::new(54.0, 48.0)));
            }
        });
        match self.ear.picked {
            Some((p, t)) if p == ans => {
                ui.label(RichText::new("✓ That's it").size(20.0).color(GOOD).strong());
                if now - t > 1.4 {
                    self.ear_new();
                }
            }
            Some(_) => {
                ui.label(RichText::new("✗ Not quite: there it is, written out. Hear it again and try it once more, or go on.").size(16.0).color(BAD));
                if ui.button("Try it again").on_hover_text("Have another go at this phrase").clicked() {
                    self.ear.got.clear();
                    self.ear.picked = None;
                    self.ear_play(None);
                }
            }
            None => {}
        }
        ui.add_space(8.0);
        // the twelve notes to tap (they sound, too)
        let w = ui.available_width();
        let cols = ((w / 90.0).floor() as usize).clamp(4, 12);
        let bw = w / cols as f32 - 6.0;
        egui::Grid::new("ear_phrase_notes").spacing(Vec2::new(6.0, 6.0)).show(ui, |ui| {
            for pc in 0..12u8 {
                // in the key's octave, so a tap sounds where the phrase was
                let key = tonic - tonic % 12 + pc + if pc < tonic % 12 { 12 } else { 0 };
                let black = [1, 3, 6, 8, 10].contains(&pc);
                let r = ui.add(egui::Button::new(RichText::new(NOTE_NAMES[pc as usize]).size(15.0).color(if black { Color32::WHITE } else { Color32::BLACK })).fill(if black { Color32::from_gray(40) } else { Color32::from_gray(225) }).min_size(Vec2::new(bw, 52.0))).on_hover_text("Play this note (your answer, in order)");
                if r.clicked() {
                    self.ear_play_notes(vec![(0, key, true), (350, key, false)]);
                    self.ear_phrase_note(key, ans, phrase.len(), now, phrase);
                }
                if (pc as usize + 1) % cols == 0 {
                    ui.end_row();
                }
            }
        });
        ui.label(RichText::new("Or play it on your keyboard, any octave.").size(12.0).color(text_dim()));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
    }

    /// One note played back: right (the next one), the whole phrase (scored), or wrong (scored).
    fn ear_phrase_note(&mut self, key: u8, ans: usize, len: usize, now: f64, phrase: &[u8]) {
        if self.ear.picked.is_some() {
            return;
        }
        let want = phrase[self.ear.got.len()];
        if key % 12 == want % 12 {
            self.ear.got.push(key);
            if self.ear.got.len() == len {
                self.ear.picked = Some((ans, now));
                self.ear_score(ans, true);
            }
        } else {
            self.ear.picked = Some((usize::MAX, now));
            self.ear_score(ans, false);
        }
    }

    /// One answer, right or wrong: the session's count, the misses that come round again, and
    /// the kept stats (each thing asked, time spent, today).
    fn ear_score(&mut self, ans: usize, right: bool) {
        let kind = self.s.ear_kind;
        self.ear.asked += 1;
        if let Some(m) = &mut self.ear.mix {
            m.0 += 1;
            m.1 += right as u32;
        }
        if right {
            self.ear.right += 1;
            self.ear.streak += 1;
            self.ear.best = self.ear.best.max(self.ear.streak);
            if let Some(m) = self.ear.missed.get_mut(&(kind, ans)) {
                *m = m.saturating_sub(1);
            }
        } else {
            self.ear.streak = 0;
            *self.ear.missed.entry((kind, ans)).or_insert(0) += 1;
        }
        let name = self.ear_items().into_iter().find(|x| x.0 == ans).map(|x| x.1).unwrap_or("?");
        let e = self.ear.stats.items.entry(format!("{kind}:{name}")).or_insert((0, 0));
        e.0 += 1;
        e.1 += right as u32;
        let today = EarStats::today();
        if !self.ear.stats.days.contains(&today) {
            self.ear.stats.days.push(today);
        }
        self.ear.stats.save();
    }

    /// How you're doing: totals, days in a row, and each thing in this drill (at this level) with
    /// how often you've got it right; mastered = right 4 in 5 times over 5 or more tries.
    fn ear_stats(&mut self, ui: &mut egui::Ui) {
        let st = &self.ear.stats;
        let (asked, right): (u32, u32) = st.items.values().fold((0, 0), |a, v| (a.0 + v.0, a.1 + v.1));
        let mins = (st.secs / 60.0).round() as u32;
        let kind = self.s.ear_kind;
        let items = self.ear_items();
        let rows: Vec<(&str, u32, u32)> = items.iter().map(|(_, n, _)| {
            let (a, r) = st.items.get(&format!("{kind}:{n}")).copied().unwrap_or((0, 0));
            (*n, a, r)
        }).collect();
        let mastered = rows.iter().filter(|(_, a, r)| *a >= 5 && *r * 5 >= *a * 4).count();
        ui.horizontal_wrapped(|ui| {
            let big = |s: String| RichText::new(s).size(16.0).strong();
            ui.label(big(format!("{asked} answered")));
            ui.separator();
            ui.label(big(if asked > 0 { format!("{:.0}% right", 100.0 * right as f32 / asked as f32) } else { "—".into() }));
            ui.separator();
            ui.label(big(format!("{}h {:02}m practised", mins / 60, mins % 60)));
            ui.separator();
            ui.label(big(format!("{} day{} in a row", st.run(), if st.run() == 1 { "" } else { "s" })));
            ui.separator();
            ui.label(big(format!("{mastered} / {} mastered here", rows.len()))).on_hover_text("Right at least 4 times in 5, over 5 or more tries");
        });
        // each one: a bar of how often right (grey: not tried yet)
        let w = ui.available_width();
        let cols = ((w / 260.0).floor() as usize).clamp(1, 4);
        egui::Grid::new("ear_stats").spacing(Vec2::new(14.0, 4.0)).show(ui, |ui| {
            for (k, (n, a, r)) in rows.iter().enumerate() {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(w / cols as f32 - 18.0, 22.0), egui::Sense::hover());
                let p = ui.painter();
                p.rect_filled(rect, 4.0, card_hi());
                if *a > 0 {
                    let f = *r as f32 / *a as f32;
                    let col = if f >= 0.8 { GOOD } else if f >= 0.5 { YOURS } else { BAD };
                    p.rect_filled(Rect::from_min_size(rect.min, Vec2::new(rect.width() * f, rect.height())), 4.0, col.gamma_multiply(0.55));
                }
                p.text(rect.left_center() + Vec2::new(6.0, 0.0), egui::Align2::LEFT_CENTER, *n, egui::FontId::proportional(13.0), fg());
                let tail = if *a > 0 { format!("{r}/{a}") } else { "not yet".into() };
                p.text(rect.right_center() - Vec2::new(6.0, 0.0), egui::Align2::RIGHT_CENTER, tail, egui::FontId::proportional(12.0), text_dim());
                if (k + 1) % cols == 0 {
                    ui.end_row();
                }
            }
        });
        if ui.small_button("Reset the stats").on_hover_text("Start counting again from nothing").clicked() {
            self.ear.stats = EarStats::default();
            self.ear.stats.save();
        }
    }

    /// Sing it: the starting note sounds, the interval is named, and the mic listens for the
    /// note that far above (in any octave, so it fits your voice). Hold it in tune to score.
    fn ear_sing(&mut self, ui: &mut egui::Ui, now: f64) {
        // open the mic once (if it can't open, say why, and don't keep trying every frame)
        if self.mic.is_none() && !self.ear.opened_mic {
            self.ear.opened_mic = true;
            self.set_listening(true);
        }
        let Some((ans, notes)) = self.ear.q.clone() else { return };
        let items = self.ear_items();
        let name = items.iter().find(|x| x.0 == ans).map(|x| x.1).unwrap_or("?");
        let root = notes[0];
        let target = *notes.last().unwrap();
        ui.add_space(6.0);
        let match_it = self.s.ear_kind == 6;
        let tol = if match_it { MATCH_TOL[self.ear_level() as usize - 1] } else { 0.4 };
        if match_it {
            ui.label(RichText::new(format!("Sing (or play) this note: {}", theory::note_name_oct(target))).size(26.0).strong());
        } else {
            ui.label(RichText::new(format!("Sing a {} above {}", name.to_lowercase(), theory::note_name_oct(root))).size(26.0).strong());
        }
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(RichText::new(if match_it { "▶ Hear it again" } else { "▶ The starting note" }).size(16.0)).min_size(Vec2::new(0.0, 40.0))).on_hover_text("Play the note again").clicked() {
                self.ear_play_notes(vec![(0, root, true), (if match_it { 1200 } else { 900 }, root, false)]);
            }
            if !match_it && ui.add(egui::Button::new(RichText::new("Show me").size(16.0)).min_size(Vec2::new(0.0, 40.0))).on_hover_text("Hear it (counts as a miss)").clicked() {
                if self.ear.picked.is_none() {
                    self.ear_score(ans, false);
                    self.ear.picked = Some((usize::MAX, now));
                }
                self.ear_play(None);
            }
            if ui.add(egui::Button::new(RichText::new("Next ▶").size(16.0).color(Color32::BLACK)).fill(YOURS).min_size(Vec2::new(110.0, 40.0))).on_hover_text("On to the next one").clicked() {
                self.ear_new();
            }
        });
        ui.add_space(10.0);
        // what the mic hears, against the target
        let r = self.reading(0);
        let mut off: Option<f32> = None;
        let (line, col, good) = match r {
            Some(rd) => {
                let mut d = (rd.written - target as f32) % 12.0;
                if d > 6.0 {
                    d -= 12.0;
                }
                if d < -6.0 {
                    d += 12.0;
                }
                let n = rd.written.round() as i32;
                let heard = theory::note_name_oct(n.clamp(0, 127) as u8);
                let cents = ((rd.written - n as f32) * 100.0).round();
                let good = d.abs() < tol;
                off = Some(d);
                let txt = if good {
                    format!("🎤 {heard}  {cents:+.0}¢  — that's it, hold it…")
                } else if d < 0.0 {
                    format!("🎤 {heard}  {cents:+.0}¢  — higher")
                } else {
                    format!("🎤 {heard}  {cents:+.0}¢  — lower")
                };
                (txt, if good { GOOD } else { YOURS }, good)
            }
            None => ("🎤 Listening… (sing or play the note)".to_string(), text_dim(), false),
        };
        ui.label(RichText::new(line).size(22.0).color(col));
        // a needle: how far off, in cents, the band in the middle is close enough
        {
            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().min(560.0), 34.0), egui::Sense::hover());
            let p = ui.painter();
            p.rect_filled(r, 6.0, card_hi());
            let x = |c: f32| r.center().x + (c / 100.0).clamp(-1.0, 1.0) * r.width() / 2.0;
            let band = Rect::from_x_y_ranges(x(-tol * 100.0)..=x(tol * 100.0), r.y_range());
            p.rect_filled(band, 4.0, GOOD.gamma_multiply(0.35));
            for c in [-50.0, 0.0, 50.0] {
                p.line_segment([Pos2::new(x(c), r.bottom() - 8.0), Pos2::new(x(c), r.bottom())], Stroke::new(1.0_f32, text_dim()));
            }
            p.text(Pos2::new(r.left() + 6.0, r.center().y), egui::Align2::LEFT_CENTER, "flat", egui::FontId::proportional(11.0), text_dim());
            p.text(Pos2::new(r.right() - 6.0, r.center().y), egui::Align2::RIGHT_CENTER, "sharp", egui::FontId::proportional(11.0), text_dim());
            if let Some(d) = off {
                let nx = x(d * 100.0);
                p.line_segment([Pos2::new(nx, r.top() + 2.0), Pos2::new(nx, r.bottom() - 2.0)], Stroke::new(4.0_f32, col));
            }
        }
        let status = self.heard.status.lock().map(|s| s.clone()).unwrap_or_default();
        if self.mic.is_none() && !status.is_empty() {
            ui.label(RichText::new(status).size(12.0).color(BAD));
        }
        if self.ear.picked.is_none() {
            if good {
                let since = *self.ear.hold.get_or_insert(now);
                if now - since > if match_it { 0.8 } else { 0.6 } {
                    self.ear.picked = Some((ans, now));
                    self.ear_score(ans, true);
                }
            } else {
                self.ear.hold = None;
            }
        }
        if let Some((p, t)) = self.ear.picked {
            if p == ans {
                ui.label(RichText::new(format!("✓ {name}")).size(20.0).color(GOOD).strong());
                if now - t > 1.2 {
                    self.ear_new();
                }
            }
        }
        ui.ctx().request_repaint();
    }

    /// Noodle's own log (what the Android side and Noodle said lately), to send in with a bug.
    pub(super) fn log_window(&mut self, ctx: &egui::Context) {
        if !self.show_log {
            return;
        }
        let text = format!("Noodle {} log\n{}", env!("CARGO_PKG_VERSION"), crate::platform::log_text());
        let mut open = true;
        egui::Window::new("Noodle's log").open(&mut open).resizable(true).default_width(620.0).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if crate::platform::HAS_CAMERA && ui.add(egui::Button::new(RichText::new("📤 Send").size(15.0)).min_size(Vec2::new(0.0, 34.0))).on_hover_text("Send this to another app").clicked() {
                    crate::platform::share_text(&text);
                }
                if ui.add(egui::Button::new(RichText::new("📋 Copy").size(15.0)).min_size(Vec2::new(0.0, 34.0))).on_hover_text("Copy it, to paste anywhere").clicked() {
                    ui.ctx().copy_text(text.clone());
                }
            });
            egui::ScrollArea::vertical().max_height(360.0).stick_to_bottom(true).show(ui, |ui| {
                ui.label(RichText::new(&text).monospace().size(11.0));
            });
        });
        if !open {
            self.show_log = false;
        }
    }

    /// Noodle crashed last time: say so, show what it said, and let it be copied to send in.
    pub(super) fn crash_window(&mut self, ctx: &egui::Context) {
        let Some(text) = self.last_crash.clone() else { return };
        let mut close = false;
        egui::Window::new("Noodle stopped last time").collapsible(false).resizable(true).default_width(560.0).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            ui.label("Sorry about that. This is what went wrong; copy it and send it in so it can be fixed.");
            ui.horizontal(|ui| {
                if crate::platform::HAS_CAMERA && ui.add(egui::Button::new(RichText::new("📤 Send").size(15.0)).min_size(Vec2::new(0.0, 34.0))).on_hover_text("Email or message it").clicked() {
                    crate::platform::share_text(&text);
                }
                if ui.add(egui::Button::new(RichText::new("📋 Copy").size(15.0)).min_size(Vec2::new(0.0, 34.0))).on_hover_text("Copy it, to paste anywhere").clicked() {
                    ui.ctx().copy_text(text.clone());
                    self.notice("Copied".into(), GOOD, 3.0);
                }
                if ui.add(egui::Button::new(RichText::new("Close").size(15.0)).min_size(Vec2::new(0.0, 34.0))).on_hover_text("Close").clicked() {
                    close = true;
                }
            });
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                ui.label(RichText::new(text.lines().take(60).collect::<Vec<_>>().join("\n")).monospace().size(11.0));
            });
        });
        if close {
            self.last_crash = None;
            let _ = std::fs::remove_file(crate::sounds::user_dir().join("last-crash.txt"));
        }
    }
}

#[cfg(test)]
mod tune_tests {
    use super::*;

    /// Every tune played for an interval really starts with it: from its marked note to the
    /// next, that many semitones, that way.
    #[test]
    fn each_tune_starts_with_its_interval() {
        for (iv, up, name, tune, at) in TUNE_REFS {
            if tune.is_empty() {
                continue;
            }
            let step = tune[at + 1].0 as i32 - tune[at].0 as i32;
            let want = INTERVALS[iv].1[0] as i32 * if up { 1 } else { -1 };
            assert_eq!(step, want, "{name}");
        }
        assert_eq!(CHORD_HINTS.len(), CHORDS.len());
    }
}

