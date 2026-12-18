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

const KINDS: [&str; 5] = ["Intervals", "Chords", "Scales", "Progressions", "🎤 Sing it"];
const LEVEL_TIPS: [[&str; 4]; 5] = [
    ["3rds, 5th, octave", "+ 2nds, 4th, 6th", "every interval", "every interval"],
    ["major, minor", "+ dim, aug, sus4", "+ the 7th chords", "+ 6ths, 9th, sus2…"],
    ["major, minor", "+ harmonic minor, pentatonics, blues", "+ the modes, Freygish", "+ double harmonic, Hungarian…"],
    ["the big three pop ones", "+ ii–V–I, ♭VII rock", "+ minor, Andalusian, Freygish", "+ jazz: 7ths, turnarounds, tritone subs"],
    ["3rds, 5th, octave", "+ 2nds, 4th, 6th", "every interval", "every interval"],
];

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
}

impl Default for Ear {
    fn default() -> Self {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7) | 1;
        Ear { q: None, picked: None, right: 0, asked: 0, streak: 0, best: 0, missed: HashMap::new(), play: Arc::new(AtomicU32::new(0)), rng: seed, hold: None, opened_mic: false }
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
            _ => SCALE_SET
                .iter()
                .enumerate()
                .filter(|(_, x)| x.1 <= lv)
                .filter_map(|(i, (n, _))| SCALES.iter().find(|s| s.name == *n).map(|s| (i, *n, s.steps.to_vec())))
                .collect(),
        }
    }

    pub(super) fn ear_new(&mut self) {
        let items = self.ear_items();
        if items.is_empty() {
            return;
        }
        let kind = self.s.ear_kind;
        // missed ones come round more often; never the same one three times running is fine
        let w: Vec<u32> = items.iter().map(|(i, _, _)| 2 + 3 * self.ear.missed.get(&(kind, *i)).copied().unwrap_or(0).min(4)).collect();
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
        let notes: Vec<u8> = if items[pick].2.is_empty() { vec![root] } else { items[pick].2.iter().map(|s| root + s).collect() };
        self.ear.q = Some((items[pick].0, notes));
        self.ear.picked = None;
        self.ear.hold = None;
        if kind == 4 {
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
            for (i, k) in KINDS.iter().enumerate() {
                if ui.add(big(k).selected(self.s.ear_kind == i as u8)).clicked() && self.s.ear_kind != i as u8 {
                    self.s.ear_kind = i as u8;
                    self.ear.q = None;
                    if i != 4 && self.ear.opened_mic {
                        self.ear.opened_mic = false;
                        self.set_listening(false);
                    }
                }
            }
            ui.separator();
            ui.label(RichText::new("Level").size(14.0).color(text_dim()));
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
                _ => &[],
            };
            for (i, s) in styles.iter().enumerate() {
                if ui.add(big(s).selected(self.s.ear_style == i as u8)).clicked() {
                    self.s.ear_style = i as u8;
                }
            }
            if !styles.is_empty() && self.s.ear_style as usize >= styles.len() {
                self.s.ear_style = 0;
            }
            ui.separator();
            let pct = if self.ear.asked > 0 { format!(" ({:.0}%)", 100.0 * self.ear.right as f32 / self.ear.asked as f32) } else { String::new() };
            ui.label(RichText::new(format!("{} / {}{pct}   streak {}   best {}", self.ear.right, self.ear.asked, self.ear.streak, self.ear.best)).size(14.0));
        });
        ui.add_space(6.0);
        // ---- the question ----
        let now = ui.input(|i| i.time);
        ui.horizontal(|ui| {
            if self.ear.q.is_none() {
                if ui.add(egui::Button::new(RichText::new("▶ Start").size(20.0).color(Color32::BLACK)).fill(YOURS).min_size(Vec2::new(160.0, 48.0))).clicked() {
                    self.ear_new();
                }
                let what = match self.s.ear_kind {
                    0 => "Noodle plays an interval, you say which.",
                    1 => "Noodle plays a chord, you say which.",
                    2 => "Noodle plays a scale, you say which.",
                    3 => "Noodle plays a chord progression in a random key, you say which.",
                    _ => "Noodle plays a note and names an interval; sing it (or play it on an instrument) into the mic.",
                };
                ui.label(RichText::new(format!("{what} Missed ones come back more often.")).color(text_dim()));
            } else {
                if self.s.ear_kind != 4 && ui.add(egui::Button::new(RichText::new("↻ Hear it again").size(17.0)).min_size(Vec2::new(170.0, 44.0))).clicked() {
                    self.ear_play(None);
                }
                if self.ear.picked.is_some() && ui.add(egui::Button::new(RichText::new("Next ▶").size(17.0).color(Color32::BLACK)).fill(YOURS).min_size(Vec2::new(120.0, 44.0))).clicked() {
                    self.ear_new();
                }
            }
        });
        if self.s.ear_kind == 4 && self.ear.q.is_some() {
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
                // right: on to the next by itself
                if now - t > 1.1 {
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
                    let r = ui.add(egui::Button::new(RichText::new(*n).size(17.0).color(ink)).fill(fill).min_size(Vec2::new(bw, 56.0)));
                    if r.clicked() {
                        if self.ear.picked.is_none() {
                            self.ear.picked = Some((*i, now));
                            self.ear.asked += 1;
                            let key = (self.s.ear_kind, ans);
                            if *i == ans {
                                self.ear.right += 1;
                                self.ear.streak += 1;
                                self.ear.best = self.ear.best.max(self.ear.streak);
                                if let Some(m) = self.ear.missed.get_mut(&key) {
                                    *m = m.saturating_sub(1);
                                }
                            } else {
                                self.ear.streak = 0;
                                *self.ear.missed.entry(key).or_insert(0) += 1;
                            }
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
        ui.label(RichText::new(format!("Sing a {} above {}", name.to_lowercase(), theory::note_name_oct(root))).size(26.0).strong());
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(RichText::new("▶ The starting note").size(16.0)).min_size(Vec2::new(0.0, 40.0))).clicked() {
                self.ear_play_notes(vec![(0, root, true), (900, root, false)]);
            }
            if ui.add(egui::Button::new(RichText::new("Show me").size(16.0)).min_size(Vec2::new(0.0, 40.0))).on_hover_text("Hear it (counts as a miss)").clicked() {
                if self.ear.picked.is_none() {
                    self.ear.asked += 1;
                    self.ear.streak = 0;
                    *self.ear.missed.entry((4, ans)).or_insert(0) += 1;
                    self.ear.picked = Some((usize::MAX, now));
                }
                self.ear_play(None);
            }
            if ui.add(egui::Button::new(RichText::new("Next ▶").size(16.0).color(Color32::BLACK)).fill(YOURS).min_size(Vec2::new(110.0, 40.0))).clicked() {
                self.ear_new();
            }
        });
        ui.add_space(10.0);
        // what the mic hears, against the target
        let r = self.reading(0);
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
                let good = d.abs() < 0.4;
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
        let status = self.heard.status.lock().map(|s| s.clone()).unwrap_or_default();
        if self.mic.is_none() && !status.is_empty() {
            ui.label(RichText::new(status).size(12.0).color(BAD));
        }
        if self.ear.picked.is_none() {
            if good {
                let since = *self.ear.hold.get_or_insert(now);
                if now - since > 0.6 {
                    self.ear.picked = Some((ans, now));
                    self.ear.asked += 1;
                    self.ear.right += 1;
                    self.ear.streak += 1;
                    self.ear.best = self.ear.best.max(self.ear.streak);
                    if let Some(m) = self.ear.missed.get_mut(&(4, ans)) {
                        *m = m.saturating_sub(1);
                    }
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
                if crate::platform::HAS_CAMERA && ui.add(egui::Button::new(RichText::new("📤 Send").size(15.0)).min_size(Vec2::new(0.0, 34.0))).clicked() {
                    crate::platform::share_text(&text);
                }
                if ui.add(egui::Button::new(RichText::new("📋 Copy").size(15.0)).min_size(Vec2::new(0.0, 34.0))).clicked() {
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
                if ui.add(egui::Button::new(RichText::new("📋 Copy").size(15.0)).min_size(Vec2::new(0.0, 34.0))).clicked() {
                    ui.ctx().copy_text(text.clone());
                    self.notice("Copied".into(), GOOD, 3.0);
                }
                if ui.add(egui::Button::new(RichText::new("Close").size(15.0)).min_size(Vec2::new(0.0, 34.0))).clicked() {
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
