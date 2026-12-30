// Noodle — Omnichord: Suzuki's chord buttons and strumplate. Hold a chord button (major, minor
// or seventh, the roots round the circle of fifths) and run a finger along the strumplate: it
// plays that chord's notes up and down like a harp. The chord stays on the plate after you let
// go of the button, so one hand picks chords and the other strums.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;

/// The roots as the Omnichord lays them out: round the circle of fifths.
const ROOTS_5THS: [u8; 12] = [1, 8, 3, 10, 5, 0, 7, 2, 9, 4, 11, 6];
const ROOT_NAMES: [&str; 12] = ["C", "D♭", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];
/// (row name, suffix, the chord's notes above the root)
const KINDS: [(&str, &str, &[u8]); 3] = [("Major", "", &[0, 4, 7]), ("Minor", "m", &[0, 3, 7]), ("7th", "7", &[0, 4, 7, 10])];
/// Strumplate sizes: (label, zones)
const PLATES: [(&str, u8); 3] = [("13", 13), ("19", 19), ("26", 26)];

const PLATE: Color32 = Color32::from_rgb(0x2b, 0x30, 0x38);

impl App {
    pub(super) fn pocket_omnichord(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let voice = self.s.omni_voice;
            if big_toggle(ui, voice, "Chord sound", Color32::from_rgb(0x9a, 0xe6, 0x6e), Vec2::new(120.0, 34.0)).on_hover_text("On: a chord button sounds its chord while held. Off: it only chooses the chord for the strumplate").clicked() {
                self.pocket_release_all();
                self.s.omni_voice = !voice;
            }
            ui.separator();
            ui.label(RichText::new("Plate").size(14.0).color(text_dim()));
            for (l, z) in PLATES {
                if ui.add(egui::Button::new(RichText::new(l).size(14.0)).selected(self.s.omni_zones == z).min_size(Vec2::new(38.0, 34.0))).on_hover_text("How many notes along the strumplate (the real one has 13)").clicked() {
                    self.pocket_release_all();
                    self.s.omni_zones = z;
                }
            }
            ui.separator();
            let b = |s: &str| egui::Button::new(RichText::new(s).size(18.0)).min_size(Vec2::new(42.0, 34.0));
            if ui.add(b("−")).on_hover_text("Down an octave").clicked() {
                self.pocket_release_all();
                self.s.omni_base = self.s.omni_base.saturating_sub(12).max(24);
            }
            ui.label(RichText::new(theory::note_name_oct(self.s.omni_base)).size(16.0).strong()).on_hover_text("Where the strumplate starts");
            if ui.add(b("+")).clicked() {
                self.pocket_release_all();
                self.s.omni_base = (self.s.omni_base + 12).min(84);
            }
            ui.separator();
            let (r, k) = (self.s.omni_root as usize % 12, (self.s.omni_kind as usize).min(KINDS.len() - 1));
            ui.label(RichText::new(format!("{}{}", ROOT_NAMES[r], KINDS[k].1)).size(20.0).strong().color(YOURS)).on_hover_text("The chord on the strumplate");
        });
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::click_and_drag());
        let gap = 10.0;
        // the plate on the right, about a quarter of the width (a hand's width at least)
        let plate_w = (rect.width() * 0.26).clamp(110.0, 260.0);
        let plate = Rect::from_min_max(Pos2::new(rect.right() - plate_w, rect.top()), rect.max);
        let grid = Rect::from_min_max(rect.min, Pos2::new(plate.left() - gap, rect.bottom()));
        self.omni_buttons(ui, grid);
        self.omni_plate(ui, plate);
    }

    /// The chord's notes from the plate's lowest, `n` of them going up.
    fn omni_plate_notes(&self, n: usize) -> Vec<u8> {
        let root = self.s.omni_root % 12;
        let iv = KINDS[(self.s.omni_kind as usize).min(KINDS.len() - 1)].2;
        let mut pcs: Vec<u8> = iv.iter().map(|i| (root + i) % 12).collect();
        pcs.sort();
        let mut out = Vec::with_capacity(n);
        let mut k = self.s.omni_base as u16;
        while out.len() < n && k < 128 {
            if pcs.contains(&((k % 12) as u8)) {
                out.push(k as u8);
            }
            k += 1;
        }
        out
    }

    fn omni_buttons(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let cols = 12;
        let rows = KINDS.len();
        let label_w = 0.0;
        let gx = 5.0;
        let gy = 8.0;
        let bw = (rect.width() - label_w - gx * (cols - 1) as f32) / cols as f32;
        let bh = ((rect.height() - gy * (rows - 1) as f32) / rows as f32).min(bw * 1.6);
        let top = rect.top() + (rect.height() - (bh * rows as f32 + gy * (rows - 1) as f32)) / 2.0;
        let mut zones: Vec<(Rect, Vec<u8>)> = Vec::with_capacity(cols * rows);
        let mut ids: Vec<(u8, u8)> = Vec::with_capacity(cols * rows);
        for (ri, kind) in KINDS.iter().enumerate() {
            for (ci, root) in ROOTS_5THS.iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(rect.left() + label_w + ci as f32 * (bw + gx), top + ri as f32 * (bh + gy)), Vec2::new(bw, bh));
                // the chord as it sounds while held: close round middle C
                let notes: Vec<u8> = if self.s.omni_voice { kind.2.iter().map(|i| 48 + root + i).collect() } else { Vec::new() };
                zones.push((r, notes));
                ids.push((*root, ri as u8));
            }
        }
        let was = self.pocket.zdown.get("omni_btn").cloned().unwrap_or_default();
        let held = self.touch_chords(ui, "omni_btn", &zones);
        // a new press chooses the chord (it stays on the plate after you let go)
        if let Some(i) = held.iter().find(|i| !was.contains(i)) {
            let (root, kind) = ids[*i];
            self.s.omni_root = root;
            self.s.omni_kind = kind;
        }
        let p = ui.painter_at(rect);
        let row_cols = [Color32::from_rgb(0xf2, 0xc1, 0x4e), Color32::from_rgb(0x6c, 0xb8, 0xf0), Color32::from_rgb(0xe8, 0x7a, 0x5a)];
        for (i, (r, _)) in zones.iter().enumerate() {
            let (root, kind) = ids[i];
            let down = held.contains(&i);
            let chosen = self.s.omni_root == root && self.s.omni_kind == kind;
            let c = row_cols[kind as usize % 3];
            // each root its own colour, a rainbow round the circle of fifths (neighbouring chords
            // look alike, as they sound): major pale, minor deeper, sevenths deepest
            let ci = ROOTS_5THS.iter().position(|x| *x == root).unwrap_or(0);
            let (s, v) = [(0.32, 0.97), (0.5, 0.88), (0.62, 0.8)][kind as usize % 3];
            let tint: Color32 = egui::ecolor::Hsva::new(ci as f32 / 12.0, s, v, 1.0).into();
            let fill = if down { YOURS } else { tint };
            p.rect_filled(*r, 7.0, Color32::from_black_alpha(90));
            p.rect_filled(r.translate(Vec2::new(0.0, -2.0)), 7.0, fill);
            if chosen && !down {
                p.rect_stroke(r.translate(Vec2::new(0.0, -2.0)), 7.0, Stroke::new(3.5_f32, YOURS), egui::StrokeKind::Inside);
            }
            // a coloured stripe on top says which row (major, minor, 7th)
            let stripe = Rect::from_min_size(r.min + Vec2::new(4.0, 2.0), Vec2::new(r.width() - 8.0, 4.0));
            p.rect_filled(stripe, 2.0, if down { Color32::from_black_alpha(80) } else { c });
            let name = format!("{}{}", ROOT_NAMES[root as usize], KINDS[kind as usize].1);
            p.text(r.center() - Vec2::new(0.0, 1.0), Align2::CENTER_CENTER, name, FontId::proportional((bw * 0.3).clamp(11.0, 18.0)), Color32::from_rgb(0x20, 0x20, 0x20));
        }
        // the row names, faint, in the first column's corner
        for (ri, kind) in KINDS.iter().enumerate() {
            let y = top + ri as f32 * (bh + gy) + bh - 9.0;
            p.text(Pos2::new(rect.left() + 5.0, y), Align2::LEFT_CENTER, kind.0, FontId::proportional(9.5), Color32::from_black_alpha(130));
        }
    }

    fn omni_plate(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let n = self.s.omni_zones.clamp(6, 40) as usize;
        let notes = self.omni_plate_notes(n);
        let zh = rect.height() / n as f32;
        // low notes at the bottom, as you'd strum up the plate
        let zones: Vec<(Rect, u8)> = notes.iter().enumerate().map(|(i, k)| (Rect::from_min_size(Pos2::new(rect.left(), rect.bottom() - (i + 1) as f32 * zh), Vec2::new(rect.width(), zh)), *k)).collect();
        let on = self.touch_play(ui, "omni_plate", &zones);
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 12.0, PLATE);
        p.rect_stroke(rect, 12.0, Stroke::new(1.5_f32, Color32::from_gray(90)), egui::StrokeKind::Inside);
        let root = self.s.omni_root % 12;
        for (r, k) in &zones {
            let lit = on.contains(k);
            if lit {
                p.rect_filled(r.shrink2(Vec2::new(4.0, 1.0)), 4.0, YOURS.gamma_multiply(0.55));
            }
            // a thin rail between notes, like the plate's printed lines
            p.line_segment([Pos2::new(r.left() + 10.0, r.bottom()), Pos2::new(r.right() - 10.0, r.bottom())], Stroke::new(1.0_f32, Color32::from_gray(70)));
            let is_root = k % 12 == root;
            if is_root || zh > 22.0 {
                let txt = self.key_name(*k, is_root);
                p.text(Pos2::new(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, txt, FontId::proportional((zh * 0.45).clamp(9.0, 14.0)), if lit { Color32::WHITE } else if is_root { YOURS } else { Color32::from_gray(140) });
            }
        }
    }
}
