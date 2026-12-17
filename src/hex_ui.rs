// Noodle — Hex: an isomorphic keyboard (the Lumatone / C-Thru AXiS / Pegboard idea). Every
// interval is the same shape wherever you play it, so a chord or a scale learned once works in
// every key. Buttons sit in staggered columns; a layout says what one step up a column and one
// step up-right are worth, and everything else follows.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;

/// (name, up a column, up-right, what it's like)
pub(super) const HEX_LAYOUTS: [(&str, i32, i32, &str); 5] = [
    ("Harmonic table", 7, 4, "Up a fifth, up-right a major third, down-right a minor third. Every major chord is the same little triangle (C-Thru AXiS, Pegboard)."),
    ("Wicki-Hayden", 2, 7, "Up a whole tone, up-right a fifth, down-right a fourth. Scales run up the columns (concertinas, bandoneon-style)."),
    ("Jankó", 2, 1, "Up a whole tone, up-right a semitone. Columns of whole tones (the Jankó keyboard, turned on its side)."),
    ("Fourths", 5, 1, "Up a fourth, up-right a semitone: like a bass or guitar neck (Linnstrument-ish)."),
    ("Gerhard", 1, 4, "Up a semitone, up-right a major third. The harmonic table turned around."),
];


const SIZES: [(&str, f32); 3] = [("S", 54.0), ("M", 68.0), ("L", 86.0)];

impl App {
    pub(super) fn pocket_hex(&mut self, ui: &mut egui::Ui) {
        // ---- the controls: layout, key, size, octave ----
        ui.horizontal_wrapped(|ui| {
            let li = (self.s.hex_layout as usize).min(HEX_LAYOUTS.len() - 1);
            egui::ComboBox::from_id_salt("hex_layout").selected_text(RichText::new(HEX_LAYOUTS[li].0).size(16.0)).width(150.0).show_ui(ui, |ui| {
                for (i, l) in HEX_LAYOUTS.iter().enumerate() {
                    if ui.selectable_label(li == i, RichText::new(l.0).size(16.0)).on_hover_text(l.3).clicked() {
                        self.pocket_release_all();
                        self.s.hex_layout = i as u8;
                    }
                }
            });
            ui.separator();
            let b = |s: &str| egui::Button::new(RichText::new(s).size(18.0)).min_size(Vec2::new(42.0, 34.0));
            if ui.add(b("−")).clicked() {
                self.pocket_release_all();
                self.s.hex_base = self.s.hex_base.saturating_sub(12).max(12);
            }
            ui.label(RichText::new(theory::note_name_oct(self.s.hex_base)).size(16.0).strong());
            if ui.add(b("+")).clicked() {
                self.pocket_release_all();
                self.s.hex_base = (self.s.hex_base + 12).min(84);
            }
            ui.separator();
            for (i, (l, _)) in SIZES.iter().enumerate() {
                if ui.add(egui::Button::new(RichText::new(*l).size(14.0)).selected(self.s.hex_size == i as u8).min_size(Vec2::new(34.0, 34.0))).on_hover_text("Button size").clicked() {
                    self.pocket_release_all();
                    self.s.hex_size = i as u8;
                }
            }
            ui.separator();
            let lock = self.s.hex_lock == 1;
            if ui.add(egui::Button::new(RichText::new("Scale only").size(14.0)).selected(lock).min_size(Vec2::new(0.0, 34.0))).on_hover_text("On: only the scale's notes are there to play. Off: every note plays, the scale's are lit").clicked() {
                self.pocket_release_all();
                self.s.hex_lock = if lock { 0 } else { 1 };
            }
            ui.separator();
            self.pocket_scale_row(ui, false);
        });
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::click_and_drag());
        self.hex_grid(ui, rect);
    }

    fn hex_grid(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let li = (self.s.hex_layout as usize).min(HEX_LAYOUTS.len() - 1);
        let (_, up, ur, _) = HEX_LAYOUTS[li];
        let d = SIZES[(self.s.hex_size as usize).min(SIZES.len() - 1)].1;
        // staggered columns: dx across, dy up a column, odd columns half a step lower
        // cells tile the area exactly (each finger lands in one); the buttons sit inside them
        let dx = d * 0.92;
        let dy = d;
        let ncol = ((rect.width() - d) / dx).floor().max(0.0) as i32 + 1;
        let nrow = ((rect.height() - dy * 0.5 - d) / dy).floor().max(0.0) as i32 + 1;
        let left = rect.left() + (rect.width() - ((ncol - 1) as f32 * dx + d)) / 2.0;
        let bottom = rect.bottom() - (rect.height() - (nrow as f32 * dy + dy * 0.5 - (dy - d))) / 2.0;
        let ri = self.s.scale_root.min(ROOTS.len() - 1);
        let mask = theory::scale_mask(ROOTS[ri].1 % 12, &SCALES[self.s.scale_idx.min(SCALES.len() - 1)]);
        let root_pc = ROOTS[ri].1 % 12;
        let names = super::pocket_ui::pc_names(root_pc, SCALES[self.s.scale_idx.min(SCALES.len() - 1)].steps);
        let lock = self.s.hex_lock == 1;
        // h counts half-steps up a column; a cell sits where h ≡ c (mod 2), so the bottom of an
        // odd column is half a step up. note(c, h) = base + c·ur + (h − c)/2 · up
        let base = self.s.hex_base as i32;
        let mut cells: Vec<(Rect, u8, bool)> = Vec::new();
        for c in 0..ncol {
            for k in 0..nrow {
                let h = 2 * k + (c & 1);
                let n = base + c * ur + (h - c) / 2 * up;
                if !(0..=127).contains(&n) {
                    continue;
                }
                let cx = left + d / 2.0 + c as f32 * dx;
                let cy = bottom - d / 2.0 - h as f32 * dy / 2.0;
                let r = Rect::from_center_size(Pos2::new(cx, cy), Vec2::new(dx, dy));
                if r.top() < rect.top() - 1.0 {
                    continue;
                }
                let inside = mask & (1 << (n as u16 % 12)) != 0;
                cells.push((r, n as u8, inside));
            }
        }
        let zones: Vec<(Rect, u8)> = cells.iter().filter(|(_, _, inside)| *inside || !lock).map(|(r, n, _)| (*r, *n)).collect();
        let pressed = self.touch_play(ui, "hex", &zones);
        let p = ui.painter_at(rect);
        for (r, n, inside) in &cells {
            if lock && !inside {
                continue;
            }
            let on = pressed.contains(n) || self.held.iter().any(|h| h[*n as usize] > 0);
            let c = r.center();
            let rad = dx.min(dy) * 0.47;
            let (fill, ink, edge) = if on {
                (YOURS, Color32::BLACK, YOURS)
            } else if !inside {
                (Color32::TRANSPARENT, Color32::from_gray(80), Color32::from_gray(50))
            } else {
                // coloured by what the note does in the key: home, rest, away, tension
                let col = super::pocket_ui::degree_colour(((*n as i32 - root_pc as i32).rem_euclid(12)) as u8).1;
                (col, Color32::BLACK, col)
            };
            p.circle_filled(c, rad, fill);
            p.circle_stroke(c, rad, Stroke::new(1.5_f32, edge));
            let name = if *n % 12 == 0 { theory::note_name_oct(*n) } else { names[(*n % 12) as usize].to_string() };
            p.text(c, Align2::CENTER_CENTER, name, FontId::proportional((d * 0.26).clamp(12.0, 22.0)), ink);
        }
    }
}
