// Noodle — Learn › Strings: guitar, bass, ukuleles, mandolin, violin family, banjo. A neck that
// lights up wherever the notes you're playing are (keyboard or mic), the scale you've picked
// faintly under it, and chord boxes for any chord — also under each progression in Chords.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;
use crate::fretboard::{chord_shapes, finger, positions, starts_at, scale_in_position, shape_notes, tuned, tunings, Shape, Strung, INSTRUMENTS, QUALITIES};
use crate::theory::SCALES;
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    /// chord shapes found so far (the search takes a moment; the screen redraws often)
    static SHAPES: RefCell<HashMap<(&'static str, Vec<u8>, u8, String), Vec<Shape>>> = RefCell::new(HashMap::new());
}

/// Shapes for a chord on an instrument (in whatever tuning it's in), cached.
pub(super) fn shapes_for(inst: &'static Strung, root_pc: u8, sym: &str, max: usize) -> Vec<Shape> {
    let key = (inst.name, inst.strings.to_vec(), root_pc % 12, sym.to_string());
    SHAPES.with(|c| {
        if let Some(v) = c.borrow().get(&key) {
            return v.iter().take(max).cloned().collect();
        }
        let tones = QUALITIES.iter().find(|q| q.0 == sym).map(|q| q.1).unwrap_or(&[0, 4, 7]);
        let v = chord_shapes(inst, root_pc % 12, sym, tones, 4);
        c.borrow_mut().insert(key, v.clone());
        v.into_iter().take(max).collect()
    })
}

const NAMES: [&str; 12] = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];
/// a scale note's name by how far above the root it is
const DEGREES: [&str; 12] = ["1", "♭2", "2", "♭3", "3", "4", "♯4", "5", "♭6", "6", "♭7", "7"];

/// What a dot on the neck is.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum DotKind {
    /// in the scale, out of the position you're working on
    Faint,
    Scale,
    Root,
}

pub(super) struct Dot {
    pub string: usize,
    pub fret: u8,
    pub label: String,
    pub kind: DotKind,
}

/// Walking a scale on the neck: Noodle plays it, or waits for you to.
pub(super) struct StrWalk {
    seq: Vec<(usize, u8)>,
    i: usize,
    next: f64,
    wait: bool,
    sounding: Option<u8>,
    prev: Vec<u8>,
    miss: f64,
}

impl App {
    /// The instrument on the Strings page, in the tuning picked for it.
    pub(super) fn strung_inst(&self, ii: usize) -> &'static Strung {
        let ii = ii.min(INSTRUMENTS.len() - 1);
        match self.s.strung_tune.get(&ii) {
            Some(s) => tuned(ii, s),
            None => &INSTRUMENTS[ii],
        }
    }

    fn strung_mask(&self) -> u16 {
        theory::scale_mask(self.s.strung_sc_root % 12, &SCALES[self.s.strung_sc.min(SCALES.len() - 1)])
    }

    fn walk_seq(&self, inst: &Strung) -> Vec<(usize, u8)> {
        let pos = self.s.strung_pos.max(0) as u8;
        let up: Vec<(usize, u8)> = scale_in_position(inst, pos, self.strung_mask()).into_iter().map(|(s, f, _)| (s, f)).collect();
        // start and finish on the root where the position has one low down
        let root = self.s.strung_sc_root % 12;
        let first = up.iter().position(|(s, f)| (inst.strings[*s] + f) % 12 == root).unwrap_or(0);
        let last = up.iter().rposition(|(s, f)| (inst.strings[*s] + f) % 12 == root).filter(|l| *l > first).unwrap_or(up.len().saturating_sub(1));
        let up = &up[first..=last.min(up.len().saturating_sub(1)).max(first)];
        let mut seq = up.to_vec();
        seq.extend(up.iter().rev().skip(1));
        seq
    }

    fn walk_tick(&mut self, inst: &Strung, now_keys: &[u8]) {
        let now = now_s(&self.t0);
        let Some(w) = self.str_walk.as_mut() else { return };
        if w.i >= w.seq.len() {
            if let Some(k) = w.sounding.take() {
                let _ = self.tx.send(Cmd::RawNote { key: k, vel: 0 });
            }
            let wait = w.wait;
            self.str_walk = None;
            if wait {
                self.notice("Every note, up and back down ✓".into(), YOURS, 2.0);
            }
            return;
        }
        if w.wait {
            let fresh: Vec<u8> = now_keys.iter().filter(|k| !w.prev.contains(k)).copied().collect();
            w.prev = now_keys.to_vec();
            let (s, f) = w.seq[w.i];
            let want = (inst.strings[s] + f) % 12;
            for k in fresh {
                if k % 12 == want {
                    w.i += 1;
                    break;
                } else {
                    w.miss = now;
                }
            }
        } else if now >= w.next {
            if let Some(k) = w.sounding.take() {
                let _ = self.tx.send(Cmd::RawNote { key: k, vel: 0 });
            }
            if w.next > 0.0 {
                w.i += 1;
            }
            if let Some(&(s, f)) = w.seq.get(w.i) {
                let k = inst.strings[s] + f;
                let _ = self.tx.send(Cmd::RawNote { key: k, vel: 92 });
                w.sounding = Some(k);
            }
            w.next = now + 60.0 / self.p.bpm.get().clamp(40.0, 240.0) as f64;
        }
    }

    pub(super) fn strings_page(&mut self, ui: &mut egui::Ui) {
        let ii = self.s.strung.min(INSTRUMENTS.len() - 1);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Instrument").color(text_dim()));
            egui::ComboBox::from_id_salt("strung").selected_text(RichText::new(INSTRUMENTS[ii].name.split(" (").next().unwrap_or("")).size(15.0)).width(240.0).show_ui(ui, |ui| {
                for (i, s) in INSTRUMENTS.iter().enumerate() {
                    if ui.selectable_value(&mut self.s.strung, i, s.name).clicked() {
                        self.str_walk = None;
                    }
                }
            });
            ui.separator();
            self.tuning_row(ui, ii);
            ui.separator();
            self.mic_row(ui);
        });
        let inst = self.strung_inst(ii);
        // the scale row
        ui.horizontal_wrapped(|ui| {
            ui.toggle_value(&mut self.s.strung_sc_on, RichText::new("Scale on the neck").size(14.0));
            ui.add_enabled_ui(self.s.strung_sc_on, |ui| {
                egui::ComboBox::from_id_salt("strung_root").selected_text(NAMES[(self.s.strung_sc_root % 12) as usize]).width(50.0).show_ui(ui, |ui| {
                    for (i, n) in NAMES.iter().enumerate() {
                        ui.selectable_value(&mut self.s.strung_sc_root, i as u8, *n);
                    }
                });
                let si = self.s.strung_sc.min(SCALES.len() - 1);
                egui::ComboBox::from_id_salt("strung_sc").selected_text(SCALES[si].name).width(240.0).height(520.0).show_ui(ui, |ui| {
                    let mut group = "";
                    for (i, sc) in SCALES.iter().enumerate() {
                        if sc.group != group {
                            group = sc.group;
                            ui.label(RichText::new(group).size(11.0).strong().color(text_dim()));
                        }
                        let r = ui.selectable_value(&mut self.s.strung_sc, i, sc.name);
                        let tip = if sc.aka.is_empty() { sc.hint.to_string() } else { format!("{}\n{}", sc.hint, sc.aka) };
                        r.on_hover_text(tip);
                    }
                });
                ui.label(RichText::new("Dots show").color(text_dim()));
                for (v, l) in [(0u8, "notes"), (1, "degrees"), (2, "fingers")] {
                    ui.selectable_value(&mut self.s.strung_label, v, l);
                }
                ui.label(RichText::new("Where").color(text_dim()));
                let pos_name = |p: i8, fretted: bool| match p {
                    -1 => "Whole neck".to_string(),
                    0 => if fretted { "Open position".into() } else { "1st position".into() },
                    p => if fretted { format!("Fret {p}") } else { format!("{} position", ["", "2nd", "3rd", "4th", "5th"][(p as usize).min(4)]) },
                };
                let maxp: i8 = if inst.fretted { inst.frets as i8 - 4 } else { 4 };
                egui::ComboBox::from_id_salt("strung_pos").selected_text(pos_name(self.s.strung_pos, inst.fretted)).width(130.0).show_ui(ui, |ui| {
                    for p in -1..=maxp {
                        ui.selectable_value(&mut self.s.strung_pos, p, pos_name(p, inst.fretted));
                    }
                });
            });
        });
        let sc = &SCALES[self.s.strung_sc.min(SCALES.len() - 1)];
        if self.s.strung_sc_on {
            let aka = if sc.aka.is_empty() { String::new() } else { format!("  ·  {}", sc.aka) };
            let notes: Vec<&str> = sc.steps.iter().map(|s| NAMES[((self.s.strung_sc_root + s) % 12) as usize]).collect();
            let degs: Vec<&str> = sc.steps.iter().map(|s| DEGREES[*s as usize % 12]).collect();
            ui.label(RichText::new(format!("{} {} — {}   ({})  {}{}", NAMES[(self.s.strung_sc_root % 12) as usize], sc.name, notes.join(" "), degs.join(" "), sc.hint, aka)).size(12.5).color(fg()));
        }
        // what's sounding: keys held, and the mic
        let mut now: Vec<u8> = (0..128u8).filter(|k| self.held[0][*k as usize] > 0 || self.held[2][*k as usize] > 0).collect();
        if let Some(r) = self.reading(0) {
            let k = r.written.round().clamp(0.0, 127.0) as u8;
            if !now.contains(&k) {
                now.push(k);
            }
        }
        self.walk_tick(inst, &now);
        if let Some(k) = self.str_walk.as_ref().and_then(|w| w.sounding) {
            if !now.contains(&k) {
                now.push(k);
            }
        }
        // the dots
        let mut dots: Vec<Dot> = Vec::new();
        if self.s.strung_sc_on {
            let mask = self.strung_mask();
            let root = self.s.strung_sc_root % 12;
            let pos = self.s.strung_pos;
            let inpos: Vec<(usize, u8, u8)> = if pos >= 0 { scale_in_position(inst, pos as u8, mask) } else { Vec::new() };
            for (i, &s) in inst.strings.iter().enumerate() {
                let st = starts_at(inst, i);
                for f in 0..=(inst.frets - st) {
                    let pc = (s + f) % 12;
                    if mask & (1 << pc) == 0 {
                        continue;
                    }
                    let fing = if pos >= 0 {
                        inpos.iter().find(|d| d.0 == i && d.1 == f).map(|d| d.2)
                    } else {
                        finger(inst, if inst.fretted { f.saturating_sub(1).max(1) } else { 0 }, f).filter(|_| !inst.fretted || f <= 7).filter(|_| st == 0 || f == 0)
                    };
                    let kind = if pos >= 0 && fing.is_none() { DotKind::Faint } else if pc == root { DotKind::Root } else { DotKind::Scale };
                    let label = match self.s.strung_label {
                        1 => DEGREES[((pc + 12 - root) % 12) as usize].to_string(),
                        2 => match fing {
                            Some(0) => "○".into(),
                            Some(n) if pos >= 0 || !inst.fretted => n.to_string(),
                            _ => String::new(),
                        },
                        _ => NAMES[pc as usize].to_string(),
                    };
                    dots.push(Dot { string: i, fret: f, label, kind });
                }
            }
        }
        let target = self.str_walk.as_ref().and_then(|w| w.seq.get(w.i).copied());
        let miss = self.str_walk.as_ref().is_some_and(|w| now_s(&self.t0) - w.miss < 0.35);
        let w = ui.available_width().min(1600.0);
        let h = 74.0 + inst.strings.len() as f32 * 34.0;
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
        let t = now_s(&self.t0) as f32;
        if let Some(k) = draw_neck(ui.painter(), r, ii, inst, &now, &dots, target, miss, t, resp.interact_pointer_pos().filter(|_| resp.clicked())) {
            if let Some(w) = self.str_walk.as_mut().filter(|w| w.wait) {
                if let Some(&(s, f)) = w.seq.get(w.i) {
                    if (inst.strings[s] + f) % 12 == k % 12 {
                        w.i += 1;
                    } else {
                        w.miss = now_s(&self.t0);
                    }
                }
            }
            let tx = self.tx.clone();
            let _ = tx.send(Cmd::RawNote { key: k, vel: 96 });
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(700));
                let _ = tx.send(Cmd::RawNote { key: k, vel: 0 });
            });
        }
        if self.str_walk.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
        }
        // practice
        ui.horizontal_wrapped(|ui| {
            let walking = self.str_walk.as_ref().map(|w| w.wait);
            ui.add_enabled_ui(self.s.strung_sc_on, |ui| {
                if ui.selectable_label(walking == Some(false), RichText::new("▶ Walk it").size(14.0)).on_hover_text("Play the scale up and back down in this position, lighting each note (speed: the bpm up top)").clicked() {
                    self.start_walk(inst, false);
                }
                if ui.selectable_label(walking == Some(true), RichText::new("🎯 Your turn").size(14.0)).on_hover_text("The next note lights up and waits for you: play it on your keyboard, click it, or play your real instrument with 🎤 Listen on").clicked() {
                    self.start_walk(inst, true);
                }
            });
            if let Some(w) = &self.str_walk {
                ui.label(RichText::new(format!("{} / {}", (w.i + 1).min(w.seq.len()), w.seq.len())).color(text_dim()));
            }
            let hint = if self.s.strung_pos < 0 && self.s.strung_sc_on {
                "Pick a position (Where) to get one box with finger numbers; walking a whole-neck scale uses the open position."
            } else if self.s.strung_label == 2 {
                if inst.fretted { "Fingers: 1 index, 2 middle, 3 ring, 4 pinky, ○ open — one finger per fret." } else { "Fingers: 1 index … 4 pinky, ○ open. Two notes on one finger number = a low and a high placing (e.g. low 2 / high 2)." }
            } else {
                "Big ring: root. Play on your keyboard (or 🎤 Listen) and every place that note lives lights up. Click the neck to hear a note."
            };
            ui.label(RichText::new(hint).size(11.5).color(text_dim()));
        });
        ui.label(RichText::new(inst.note).size(11.5).color(text_dim()));
        ui.add_space(10.0);
        if !inst.chords {
            ui.label(RichText::new(if inst.fretted { "Bass parts are lines, not chords — play the notes above, or a chord's root, 5th and octave." } else { "Bowed strings play one or two notes at a time; the neck above shows where each note is." }).color(text_dim()));
            return;
        }
        ui.heading("Chord shapes");
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Root").color(text_dim()));
            for (i, n) in NAMES.iter().enumerate() {
                if ui.selectable_label(self.s.strung_root == i as u8, *n).on_hover_text("The chord's root note").clicked() {
                    self.s.strung_root = i as u8;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Chord").color(text_dim()));
            for (q, _) in QUALITIES {
                let label = if q.is_empty() { "major" } else if *q == "m" { "minor" } else { q };
                if ui.selectable_label(self.s.strung_q == *q, label).on_hover_text("The kind of chord").clicked() {
                    self.s.strung_q = q.to_string();
                }
            }
        });
        let root = self.s.strung_root % 12;
        let q = self.s.strung_q.clone();
        let shapes = shapes_for(inst, root, &q, 4);
        let name = format!("{}{}", NAMES[root as usize], q);
        if shapes.is_empty() {
            ui.label(RichText::new(format!("{name} has more notes than this instrument has strings: try it without the 5th or 9th.")).color(text_dim()));
            return;
        }
        let mut strum: Option<Vec<u8>> = None;
        ui.horizontal_top(|ui| {
            for (i, sh) in shapes.iter().enumerate() {
                ui.vertical(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(150.0, 190.0), Sense::hover());
                    draw_box(ui.painter(), r, sh, &name, i == 0, self.s.score_dark);
                    if ui.button("▶ Strum").on_hover_text("Hear the chord strummed").clicked() {
                        strum = Some(shape_notes(inst, sh));
                    }
                });
                ui.add_space(14.0);
            }
        });
        let open = if self.s.strung_tune.contains_key(&ii) { "Shapes for this tuning, found on the neck. " } else { "The first shape is the one most people learn; the others are further up the neck. " };
        ui.label(RichText::new(format!("{open}× = don't play that string, ○ = play it open.")).size(11.5).color(text_dim()));
        if let Some(notes) = strum {
            self.strum(notes);
        }
    }

    fn start_walk(&mut self, inst: &Strung, wait: bool) {
        if let Some(k) = self.str_walk.take().and_then(|w| w.sounding) {
            let _ = self.tx.send(Cmd::RawNote { key: k, vel: 0 });
            return;
        }
        let seq = self.walk_seq(inst);
        if seq.is_empty() {
            return;
        }
        self.str_walk = Some(StrWalk { seq, i: 0, next: 0.0, wait, sounding: None, prev: Vec::new(), miss: -1.0 });
    }

    /// Tuning: the usual ones for this instrument, or any string up or down.
    fn tuning_row(&mut self, ui: &mut egui::Ui, ii: usize) {
        let base = INSTRUMENTS[ii].strings;
        let cur: Vec<u8> = self.s.strung_tune.get(&ii).cloned().unwrap_or_else(|| base.to_vec());
        let list = tunings(ii);
        let name = list.iter().find(|t| t.1 == cur.as_slice()).map(|t| t.0.to_string()).unwrap_or_else(|| {
            let n: Vec<&str> = cur.iter().map(|k| NAMES[(*k % 12) as usize]).collect();
            format!("Your own  {}", n.join(" "))
        });
        ui.label(RichText::new("Tuning").color(text_dim()));
        let mut pick: Option<Vec<u8>> = None;
        egui::ComboBox::from_id_salt("strung_tune").selected_text(name).width(230.0).show_ui(ui, |ui| {
            for (n, s) in list {
                if ui.selectable_label(cur.as_slice() == *s, *n).on_hover_text("Use this tuning").clicked() {
                    pick = Some(s.to_vec());
                }
            }
        });
        // nudge any string
        ui.menu_button("Retune a string…", |ui| {
            ui.label(RichText::new("Lowest-sounding side first, as on a chord box").size(11.0).color(text_dim()));
            let mut c = cur.clone();
            for i in 0..c.len() {
                ui.horizontal(|ui| {
                    if ui.small_button(" − ").on_hover_text("Tune this string down a semitone").clicked() && c[i] > base[i].saturating_sub(7) {
                        c[i] -= 1;
                    }
                    ui.label(RichText::new(format!("{:>4}", theory::note_name_oct(c[i]))).monospace().size(14.0));
                    if ui.small_button(" + ").on_hover_text("Tune this string up a semitone").clicked() && c[i] < base[i] + 5 {
                        c[i] += 1;
                    }
                    let d = c[i] as i32 - base[i] as i32;
                    if d != 0 {
                        ui.label(RichText::new(format!("{d:+}")).size(11.0).color(text_dim()));
                    }
                });
            }
            if c != cur {
                pick = Some(c);
            }
        });
        if let Some(s) = pick {
            if s.as_slice() == base {
                self.s.strung_tune.remove(&ii);
            } else {
                self.s.strung_tune.insert(ii, s);
            }
            self.str_walk = None;
        }
    }

    /// Strum a chord on your sound: low to high, a few ms apart, let ring a moment.
    pub(super) fn strum(&mut self, notes: Vec<u8>) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            for &k in &notes {
                let _ = tx.send(Cmd::RawNote { key: k, vel: 88 });
                std::thread::sleep(std::time::Duration::from_millis(28));
            }
            std::thread::sleep(std::time::Duration::from_millis(1400));
            for &k in &notes {
                let _ = tx.send(Cmd::RawNote { key: k, vel: 0 });
            }
        });
    }
}

/// The neck, sideways: the highest string at the top (as in tab), the nut at the left. Lit:
/// `now` at every position; faint: the scale. Returns the note clicked, if any.
/// A little random-looking number from a seed (grain lines, so they stay put frame to frame).
fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// The instrument, drawn: headstock (or a fiddle's scroll), the neck's wood, fret wire, inlays,
/// strings of the right thickness, a bit of the body — and the dots on top. Returns a clicked note.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_neck(p: &egui::Painter, r: Rect, ii: usize, inst: &Strung, now: &[u8], dots: &[Dot], target: Option<(usize, u8)>, miss: bool, t: f32, click: Option<Pos2>) -> Option<u8> {
    let p = p.with_clip_rect(r);
    let n = inst.strings.len();
    let bowed = !inst.fretted;
    let head_w = if bowed { 150.0 } else { 160.0 };
    let left = r.left() + head_w;
    let right = r.right() - if bowed { 16.0 } else { 70.0 };
    let top = r.top() + 26.0;
    let bottom = r.bottom() - 30.0;
    let pad = 14.0;
    let frets = inst.frets as f32;
    // real fret spacing (the 12th root of 2), scaled to fit
    let fx = |f: f32| left + (right - left) * (1.0 - 2f32.powf(-f / 12.0)) / (1.0 - 2f32.powf(-frets / 12.0));
    let sy = |i: usize| bottom - pad - (bottom - top - 2.0 * pad) * i as f32 / (n.max(2) - 1) as f32;
    let (wood, wood_dark) = if bowed {
        (Color32::from_rgb(0x1c, 0x18, 0x16), Color32::from_rgb(0x0e, 0x0c, 0x0b))
    } else {
        (Color32::from_rgb(0x4a, 0x2c, 0x1c), Color32::from_rgb(0x30, 0x1b, 0x10))
    };
    let mid = (top + bottom) / 2.0;
    // the body, just showing at the end of the neck
    if !bowed {
        let body = match ii {
            1 | 2 | 7 => Color32::from_rgb(0x1d, 0x1d, 0x22),       // basses: black
            3..=6 => Color32::from_rgb(0xb5, 0x7a, 0x42),           // ukes: koa
            12 => Color32::from_rgb(0xc9, 0xbf, 0xa8),              // banjo: the head
            _ => Color32::from_rgb(0xa8, 0x5a, 0x22),               // sunburst-ish
        };
        let c = Pos2::new(right + (bottom - top) * 1.9, mid);
        p.circle_filled(c, (bottom - top) * 2.05, body.gamma_multiply(0.55));
        p.circle_filled(c, (bottom - top) * 1.95, body);
        if ii == 12 {
            p.circle_stroke(c, (bottom - top) * 1.95, Stroke::new(4.0_f32, Color32::from_gray(170)));
        } else if !matches!(ii, 1 | 2 | 7) {
            // the sound hole's rosette
            p.circle_filled(c, (bottom - top) * 0.75, Color32::from_rgb(0x12, 0x0c, 0x08));
            p.circle_stroke(c, (bottom - top) * 0.85, Stroke::new(3.0_f32, Color32::from_rgb(0xe8, 0xd8, 0xb0).gamma_multiply(0.6)));
        }
    } else {
        // a fiddle's fingerboard has a lighter edge so it reads against the page
        p.rect_stroke(Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, bottom)), 3.0, Stroke::new(1.5_f32, Color32::from_rgb(0x6a, 0x5a, 0x50)), egui::StrokeKind::Outside);
    }
    // headstock / pegbox
    let hs_l = r.left() + 6.0;
    let nut = left;
    if bowed {
        let pb = Rect::from_min_max(Pos2::new(hs_l + 44.0, top + 4.0), Pos2::new(nut - 54.0, bottom - 4.0));
        p.rect_filled(pb, 6.0, Color32::from_rgb(0x7a, 0x34, 0x10));
        p.rect_filled(pb.shrink2(Vec2::new(10.0, 9.0)), 3.0, Color32::from_rgb(0x2a, 0x12, 0x06));
        // the scroll
        let sc = Pos2::new(hs_l + 26.0, mid);
        for (k, rr) in [22.0f32, 15.0, 9.0, 4.0].iter().enumerate() {
            p.circle_filled(sc, *rr, if k % 2 == 0 { Color32::from_rgb(0x8a, 0x3c, 0x12) } else { Color32::from_rgb(0x5a, 0x24, 0x08) });
        }
    } else {
        let hn = nut - 54.0;
        let pts = vec![Pos2::new(hn, top - 2.0), Pos2::new(hs_l + 8.0, top - 14.0), Pos2::new(hs_l, mid), Pos2::new(hs_l + 8.0, bottom + 14.0), Pos2::new(hn, bottom + 2.0)];
        p.add(egui::Shape::convex_polygon(pts, Color32::from_rgb(0x2a, 0x1a, 0x10), Stroke::new(1.5_f32, Color32::from_rgb(0x6a, 0x48, 0x2c))));
    }
    // tuning pegs: half on each side, strings fan in to them
    let peg = |i: usize| -> Pos2 {
        let half = n.div_ceil(2);
        let (side, k) = if i < half { (1.0, i) } else { (-1.0, n - 1 - i) };
        let x0 = hs_l + if bowed { 52.0 } else { 20.0 };
        let x = x0 + k as f32 * ((nut - 60.0 - x0) / half.max(1) as f32);
        Pos2::new(x, if side > 0.0 { bottom + 4.0 } else { top - 4.0 })
    };
    // between the headstock and the nut: room for the open strings' dots
    p.rect_filled(Rect::from_min_max(Pos2::new(nut - 54.0, top), Pos2::new(nut, bottom)), 0.0, wood_dark.gamma_multiply(0.6));
    // the neck: wood, grain, binding
    let neck = Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, bottom));
    p.rect_filled(neck, 0.0, wood);
    for g in 0..22u32 {
        let y = top + (bottom - top) * hash(g * 7 + 1);
        let a = 0.10 + 0.25 * hash(g * 13 + 5);
        let x0 = left + (right - left) * hash(g * 3 + 2) * 0.6;
        let x1 = (x0 + (right - left) * (0.3 + hash(g * 11 + 9) * 0.7)).min(right);
        let dy = (hash(g * 17 + 3) - 0.5) * 3.0;
        p.line_segment([Pos2::new(x0, y), Pos2::new(x1, y + dy)], Stroke::new(1.0 + hash(g) * 1.2, wood_dark.gamma_multiply(a * 2.5)));
    }
    if !bowed {
        for y in [top, bottom] {
            p.line_segment([Pos2::new(left, y), Pos2::new(right, y)], Stroke::new(2.5_f32, Color32::from_rgb(0xee, 0xe4, 0xcc)));
        }
    }
    // inlays: pearl dots (fretted) — a fiddle gets none, just faint tape-marks where teachers put them
    let pearl = |c: Pos2, rr: f32| {
        p.circle_filled(c, rr, Color32::from_rgb(0xe6, 0xe2, 0xd8));
        p.circle_filled(c + Vec2::new(-rr * 0.25, -rr * 0.25), rr * 0.45, Color32::from_rgb(0xff, 0xff, 0xf6).gamma_multiply(0.7));
    };
    let mid_fret = |f: u8| (fx(f as f32 - 1.0) + fx(f as f32)) / 2.0;
    if !bowed {
        for f in [3u8, 5, 7, 9, 15, 17] {
            if f <= inst.frets {
                pearl(Pos2::new(mid_fret(f), mid), 6.0);
            }
        }
        if inst.frets >= 12 {
            let d = (bottom - top) / 4.0;
            pearl(Pos2::new(mid_fret(12), mid - d), 6.0);
            pearl(Pos2::new(mid_fret(12), mid + d), 6.0);
        }
    } else {
        for f in [2u8, 4, 5, 7] {
            let x = mid_fret(f);
            p.line_segment([Pos2::new(x, top), Pos2::new(x, bottom)], Stroke::new(3.0_f32, Color32::from_gray(220).gamma_multiply(0.18)));
        }
    }
    // frets: nickel wire with a highlight; fret numbers under
    for f in 1..=inst.frets {
        let x = fx(f as f32);
        if !bowed {
            p.line_segment([Pos2::new(x + 1.5, top), Pos2::new(x + 1.5, bottom)], Stroke::new(1.5_f32, Color32::from_black_alpha(120)));
            p.line_segment([Pos2::new(x, top), Pos2::new(x, bottom)], Stroke::new(3.0_f32, Color32::from_rgb(0xb8, 0xb8, 0xb0)));
            p.line_segment([Pos2::new(x - 0.6, top), Pos2::new(x - 0.6, bottom)], Stroke::new(1.0_f32, Color32::from_gray(245)));
        }
        p.text(Pos2::new(mid_fret(f), bottom + 16.0), Align2::CENTER_CENTER, f.to_string(), FontId::proportional(11.0), if [3, 5, 7, 9, 12, 15].contains(&f) { fg() } else { text_dim() });
    }
    // the nut
    p.rect_filled(Rect::from_min_max(Pos2::new(nut - 4.0, top - 2.0), Pos2::new(nut + 3.0, bottom + 2.0)), 1.0, if bowed { Color32::from_gray(30) } else { Color32::from_rgb(0xf0, 0xea, 0xd8) });
    // strings: wound ones bronze, plain ones steel (gut-ish for bowed), thicker when lower
    for (i, &s) in inst.strings.iter().enumerate() {
        let y = sy(i);
        let th = 0.9 + (1.0 - (s as f32 - 23.0) / 55.0).clamp(0.0, 1.0) * 2.8;
        let wound = s < 53 || (bowed && s < 62);
        let col = if wound { Color32::from_rgb(0xc8, 0xa0, 0x6a) } else { Color32::from_gray(222) };
        let st = starts_at(inst, i);
        // a banjo's drone string starts at its own peg by the 5th fret
        let sx = if st > 0 { fx(st as f32) + 4.0 } else { nut };
        if st > 0 {
            p.circle_filled(Pos2::new(sx + 6.0, y + 10.0), 5.5, Color32::from_gray(200));
            p.circle_filled(Pos2::new(sx, y), 2.5, Color32::from_gray(235));
        } else {
            let pg = peg(i);
            p.line_segment([Pos2::new(nut, y), pg], Stroke::new(th * 0.8, col.gamma_multiply(0.8)));
            p.circle_filled(pg, 5.5, Color32::from_gray(200));
            p.circle_filled(pg, 3.0, Color32::from_gray(120));
        }
        p.line_segment([Pos2::new(sx, y + th * 0.6), Pos2::new(r.right(), y + th * 0.6)], Stroke::new(th, Color32::from_black_alpha(90)));
        p.line_segment([Pos2::new(sx, y), Pos2::new(r.right(), y)], Stroke::new(th, col));
        if wound && th > 1.6 {
            let mut x = sx + 2.0;
            while x < r.right() {
                p.line_segment([Pos2::new(x, y - th / 2.0), Pos2::new(x + 1.0, y + th / 2.0)], Stroke::new(0.6_f32, Color32::from_black_alpha(60)));
                x += 3.0;
            }
        }
        // the string's name, on the headstock side
        p.text(Pos2::new(nut - 54.0 - 4.0, y), Align2::RIGHT_CENTER, theory::note_name_oct(s), FontId::proportional(11.5), Color32::from_gray(235));
    }
    // where a dot goes: open strings just behind the nut, others in the middle of the fret
    let at = |i: usize, f: u8| {
        let st = starts_at(inst, i);
        let nf = f + st;
        let x = if f == 0 && st == 0 { nut - 22.0 } else if f == 0 { fx(st as f32) - 12.0 } else { mid_fret(nf) - if bowed { 0.0 } else { (fx(nf as f32) - fx(nf as f32 - 1.0)) * 0.12 } };
        Pos2::new(x, sy(i))
    };
    let rad = ((bottom - top) / n as f32 * 0.36).clamp(7.0, 12.5);
    for d in dots {
        let c = at(d.string, d.fret);
        match d.kind {
            DotKind::Faint => {
                p.circle_filled(c, rad * 0.45, LIVE.gamma_multiply(0.35));
            }
            DotKind::Scale | DotKind::Root => {
                let col = if d.kind == DotKind::Root { Color32::from_rgb(0xff, 0x8c, 0x2a) } else { Color32::from_rgb(0x3d, 0xc8, 0xc0) };
                p.circle_filled(c + Vec2::new(1.0, 1.5), rad, Color32::from_black_alpha(110));
                p.circle_filled(c, rad, col);
                if d.kind == DotKind::Root {
                    p.circle_stroke(c, rad + 2.0, Stroke::new(1.5_f32, Color32::WHITE.gamma_multiply(0.8)));
                }
                p.text(c, Align2::CENTER_CENTER, &d.label, FontId::proportional(rad * 1.05), Color32::BLACK);
            }
        }
    }
    for &k in now {
        for (i, f) in positions(inst, k) {
            let c = at(i, f);
            p.circle_filled(c, rad + 3.0, YOURS);
            p.circle_stroke(c, rad + 3.0, Stroke::new(2.0_f32, Color32::WHITE));
            p.text(c, Align2::CENTER_CENTER, NAMES[(k % 12) as usize], FontId::proportional(rad * 1.05), Color32::BLACK);
        }
    }
    if let Some((s, f)) = target {
        let c = at(s, f);
        let pulse = 0.5 + 0.5 * (t * 6.0).sin();
        let col = if miss { Color32::from_rgb(0xff, 0x40, 0x40) } else { Color32::WHITE };
        p.circle_stroke(c, rad + 5.0 + pulse * 4.0, Stroke::new(3.0_f32, col));
    }
    // click: the nearest string and fret
    let pos = click?;
    let i = (0..n).min_by(|a, b| (sy(*a) - pos.y).abs().partial_cmp(&(sy(*b) - pos.y).abs()).unwrap())?;
    let f = if pos.x < left { 0 } else { (1..=inst.frets).find(|f| pos.x < fx(*f as f32)).unwrap_or(inst.frets) };
    let st = starts_at(inst, i);
    Some(inst.strings[i] + f.saturating_sub(st))
}

/// A chord box: strings upright (lowest on the left), the nut on top (or the fret number),
/// dots where the fingers go, × and ○ above.
pub(super) fn draw_box(p: &egui::Painter, r: Rect, sh: &Shape, name: &str, lit: bool, dark: bool) {
    let p = p.with_clip_rect(r);
    let ink = if dark { Color32::from_gray(225) } else { Color32::from_gray(30) };
    let col = if lit { Color32::from_rgb(0xd9, 0x5f, 0x0e) } else { ink };
    let bg = if dark { Color32::from_rgb(0x16, 0x18, 0x1d) } else { Color32::from_rgb(0xf6, 0xf2, 0xe8) };
    p.rect_filled(r, 6.0, bg);
    let n = sh.len();
    let fretted: Vec<u8> = sh.iter().flatten().copied().filter(|f| *f > 0).collect();
    let hi = fretted.iter().max().copied().unwrap_or(0);
    let base = if hi <= 4 { 1 } else { fretted.iter().min().copied().unwrap_or(1) };
    let rows = 4.max((hi + 1).saturating_sub(base)) as usize;
    let gl = r.left() + 26.0;
    let gr = r.right() - 14.0;
    let gt = r.top() + 46.0;
    let gb = r.bottom() - 12.0;
    let x_of = |i: usize| gl + (gr - gl) * i as f32 / (n.max(2) - 1) as f32;
    let y_of = |row: f32| gt + (gb - gt) * row / rows as f32;
    p.text(Pos2::new(r.center().x, r.top() + 6.0), Align2::CENTER_TOP, name, FontId::proportional(16.0), col);
    for i in 0..n {
        p.line_segment([Pos2::new(x_of(i), gt), Pos2::new(x_of(i), gb)], Stroke::new(1.2_f32, ink));
    }
    for row in 0..=rows {
        let y = y_of(row as f32);
        let w = if row == 0 && base == 1 { 4.0_f32 } else { 1.2 };
        p.line_segment([Pos2::new(gl, y), Pos2::new(gr, y)], Stroke::new(w, ink));
    }
    if base > 1 {
        p.text(Pos2::new(gl - 6.0, y_of(0.5)), Align2::RIGHT_CENTER, format!("{base}fr"), FontId::proportional(11.0), ink);
    }
    // a barre: the lowest fret, held on 3+ strings with nothing lower between
    let lo = fretted.iter().min().copied().unwrap_or(0);
    let on_lo: Vec<usize> = (0..n).filter(|i| sh[*i] == Some(lo)).collect();
    if lo > 0 && on_lo.len() >= 3 {
        let (a, b) = (on_lo[0], *on_lo.last().unwrap());
        if (a..=b).all(|i| sh[i].map(|f| f >= lo).unwrap_or(false)) {
            let y = y_of(lo as f32 - base as f32 + 0.5);
            p.line_segment([Pos2::new(x_of(a), y), Pos2::new(x_of(b), y)], Stroke::new(9.0_f32, col));
        }
    }
    for (i, f) in sh.iter().enumerate() {
        let x = x_of(i);
        match f {
            None => {
                p.text(Pos2::new(x, gt - 10.0), Align2::CENTER_CENTER, "×", FontId::proportional(13.0), ink);
            }
            Some(0) => {
                p.circle_stroke(Pos2::new(x, gt - 10.0), 4.5, Stroke::new(1.3_f32, ink));
            }
            Some(f) => {
                p.circle_filled(Pos2::new(x, y_of(*f as f32 - base as f32 + 0.5)), 7.0, col);
            }
        }
    }
}
