// Noodle — Learn › Strings: guitar, bass, ukuleles, mandolin, violin family, banjo. A neck that
// lights up wherever the notes you're playing are (keyboard or mic), the scale you've picked
// faintly under it, and chord boxes for any chord — also under each progression in Chords.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;
use crate::fretboard::{chord_shapes, positions, shape_notes, Shape, Strung, INSTRUMENTS, QUALITIES};
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    /// chord shapes found so far (the search takes a moment; the screen redraws often)
    static SHAPES: RefCell<HashMap<(usize, u8, String), Vec<Shape>>> = RefCell::new(HashMap::new());
}

/// Shapes for a chord on instrument `ii`, cached.
pub(super) fn shapes_for(ii: usize, root_pc: u8, sym: &str, max: usize) -> Vec<Shape> {
    let key = (ii, root_pc % 12, sym.to_string());
    SHAPES.with(|c| {
        if let Some(v) = c.borrow().get(&key) {
            return v.iter().take(max).cloned().collect();
        }
        let tones = QUALITIES.iter().find(|q| q.0 == sym).map(|q| q.1).unwrap_or(&[0, 4, 7]);
        let v = chord_shapes(&INSTRUMENTS[ii], root_pc % 12, sym, tones, 4);
        c.borrow_mut().insert(key, v.clone());
        v.into_iter().take(max).collect()
    })
}

const NAMES: [&str; 12] = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];

impl App {
    pub(super) fn strings_page(&mut self, ui: &mut egui::Ui) {
        let ii = self.s.strung.min(INSTRUMENTS.len() - 1);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Instrument").color(text_dim()));
            egui::ComboBox::from_id_salt("strung").selected_text(RichText::new(INSTRUMENTS[ii].name).size(15.0)).width(320.0).show_ui(ui, |ui| {
                for (i, s) in INSTRUMENTS.iter().enumerate() {
                    ui.selectable_value(&mut self.s.strung, i, s.name);
                }
            });
            ui.separator();
            self.mic_row(ui);
        });
        let inst = &INSTRUMENTS[self.s.strung.min(INSTRUMENTS.len() - 1)];
        ui.label(RichText::new(format!("{}  Play on your keyboard (or with 🎤 Listen on) and every place that note lives lights up. Click the neck to hear a note.", inst.note)).size(12.0).color(text_dim()));
        // what's sounding: keys held, and the mic
        let mut now: Vec<u8> = (0..128u8).filter(|k| self.held[0][*k as usize] > 0 || self.held[2][*k as usize] > 0).collect();
        if let Some(r) = self.reading(0) {
            let k = r.written.round().clamp(0.0, 127.0) as u8;
            if !now.contains(&k) {
                now.push(k);
            }
        }
        let scale = if self.scale_on { Some(self.scale_mask()) } else { None };
        let w = ui.available_width().min(1500.0);
        let h = 44.0 + inst.strings.len() as f32 * 30.0;
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
        if let Some(k) = draw_neck(ui.painter(), r, inst, &now, scale, resp.interact_pointer_pos().filter(|_| resp.clicked())) {
            let tx = self.tx.clone();
            let _ = tx.send(Cmd::RawNote { key: k, vel: 96 });
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(700));
                let _ = tx.send(Cmd::RawNote { key: k, vel: 0 });
            });
        }
        if scale.is_some() {
            ui.label(RichText::new(format!("Faint dots: {} {} (the scale from Play or Learn › Scales).", ROOTS[self.s.scale_root].0, SCALES[self.s.scale_idx.min(SCALES.len() - 1)].name)).size(11.5).color(text_dim()));
        }
        ui.add_space(10.0);
        if !inst.chords {
            ui.label(RichText::new(if inst.fretted { "Bass parts are lines, not chords — play the notes above, or a chord's root, 5th and octave." } else { "Bowed strings play one or two notes at a time; the neck above shows where each note is." }).color(text_dim()));
            return;
        }
        ui.heading("Chord shapes");
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Root").color(text_dim()));
            for (i, n) in NAMES.iter().enumerate() {
                if ui.selectable_label(self.s.strung_root == i as u8, *n).clicked() {
                    self.s.strung_root = i as u8;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Chord").color(text_dim()));
            for (q, _) in QUALITIES {
                let label = if q.is_empty() { "major" } else if *q == "m" { "minor" } else { q };
                if ui.selectable_label(self.s.strung_q == *q, label).clicked() {
                    self.s.strung_q = q.to_string();
                }
            }
        });
        let root = self.s.strung_root % 12;
        let q = self.s.strung_q.clone();
        let shapes = shapes_for(self.s.strung.min(INSTRUMENTS.len() - 1), root, &q, 4);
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
                    if ui.button("▶ Strum").clicked() {
                        strum = Some(shape_notes(inst, sh));
                    }
                });
                ui.add_space(14.0);
            }
        });
        ui.label(RichText::new("The first shape is the one most people learn; the others are further up the neck. × = don't play that string, ○ = play it open.").size(11.5).color(text_dim()));
        if let Some(notes) = strum {
            self.strum(notes);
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
fn draw_neck(p: &egui::Painter, r: Rect, inst: &Strung, now: &[u8], scale: Option<u16>, click: Option<Pos2>) -> Option<u8> {
    let p = p.with_clip_rect(r);
    let wood = Color32::from_rgb(0x3a, 0x2a, 0x1e);
    let n = inst.strings.len();
    let left = r.left() + 46.0;
    let right = r.right() - 10.0;
    let top = r.top() + 22.0;
    let bottom = r.bottom() - 18.0;
    let frets = inst.frets as f32;
    // frets get closer up the neck, like a real one (a gentle version of the 12th-root rule)
    let fx = |f: f32| left + (right - left) * (1.0 - 2f32.powf(-f / 17.0)) / (1.0 - 2f32.powf(-frets / 17.0));
    let sy = |i: usize| bottom - (bottom - top) * i as f32 / (n.max(2) - 1) as f32;
    p.rect_filled(Rect::from_min_max(Pos2::new(left, top - 10.0), Pos2::new(right, bottom + 10.0)), 4.0, wood);
    // inlays
    for f in [3u8, 5, 7, 9, 15] {
        if f <= inst.frets {
            p.circle_filled(Pos2::new((fx(f as f32 - 1.0) + fx(f as f32)) / 2.0, (top + bottom) / 2.0), 5.0, Color32::from_gray(200).gamma_multiply(0.35));
        }
    }
    if inst.frets >= 12 {
        let x = (fx(11.0) + fx(12.0)) / 2.0;
        let d = (bottom - top) / 4.0;
        p.circle_filled(Pos2::new(x, (top + bottom) / 2.0 - d), 5.0, Color32::from_gray(200).gamma_multiply(0.35));
        p.circle_filled(Pos2::new(x, (top + bottom) / 2.0 + d), 5.0, Color32::from_gray(200).gamma_multiply(0.35));
    }
    // frets (or, without frets, faint semitone marks), and the nut
    for f in 1..=inst.frets {
        let x = fx(f as f32);
        let st = if inst.fretted { Stroke::new(2.0_f32, Color32::from_gray(190)) } else { Stroke::new(1.0_f32, Color32::from_gray(140).gamma_multiply(0.35)) };
        p.line_segment([Pos2::new(x, top - 10.0), Pos2::new(x, bottom + 10.0)], st);
        p.text(Pos2::new(x - (x - fx(f as f32 - 1.0)) / 2.0, bottom + 14.0), Align2::CENTER_CENTER, f.to_string(), FontId::proportional(10.5), text_dim());
    }
    p.line_segment([Pos2::new(left, top - 10.0), Pos2::new(left, bottom + 10.0)], Stroke::new(5.0_f32, Color32::from_gray(230)));
    // strings, thicker at the bottom
    for (i, &s) in inst.strings.iter().enumerate() {
        let y = sy(i);
        let th = 1.0 + (1.0 - (s as f32 - 20.0) / 60.0).clamp(0.0, 1.0) * 2.2;
        p.line_segment([Pos2::new(left - 6.0, y), Pos2::new(right, y)], Stroke::new(th, Color32::from_gray(215)));
        p.text(Pos2::new(r.left() + 4.0, y), Align2::LEFT_CENTER, theory::note_name_oct(s), FontId::proportional(12.0), fg());
    }
    // where a fret's dot goes: open strings just left of the nut, others mid-fret
    let at = |i: usize, f: u8| Pos2::new(if f == 0 { left - 14.0 } else { (fx(f as f32 - 1.0) + fx(f as f32)) / 2.0 }, sy(i));
    if let Some(mask) = scale {
        for (i, &s) in inst.strings.iter().enumerate() {
            for f in 0..=inst.frets {
                if mask & (1 << ((s + f) % 12)) != 0 {
                    p.circle_filled(at(i, f), 6.0, LIVE.gamma_multiply(0.35));
                }
            }
        }
    }
    for &k in now {
        for (i, f) in positions(inst, k) {
            let c = at(i, f);
            p.circle_filled(c, 11.0, YOURS);
            p.text(c, Align2::CENTER_CENTER, NAMES[(k % 12) as usize], FontId::proportional(11.0), Color32::BLACK);
        }
    }
    // click: the nearest string and fret
    let pos = click?;
    let i = (0..n).min_by(|a, b| (sy(*a) - pos.y).abs().partial_cmp(&(sy(*b) - pos.y).abs()).unwrap())?;
    let f = if pos.x < left { 0 } else { (1..=inst.frets).find(|f| pos.x < fx(*f as f32)).unwrap_or(inst.frets) };
    Some(inst.strings[i] + f)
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
