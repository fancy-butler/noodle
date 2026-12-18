// Noodle — Wave: a ribbon keyboard in the spirit of the ROLI Seaboard. Every finger is its own
// note with its own expression:
//   strike — how hard the finger lands (where the screen says) sets the velocity,
//   glide  — sliding sideways bends that note alone (free, settling on notes, or scale notes only),
//   slide  — how high up the key the finger is shapes its tone (higher is brighter),
//   press  — pressing harder (where the screen reports it) swells it.
// Noodle's synths and recorded instruments take it per note; MIDI out sends it as MPE.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;
use std::collections::HashMap;

/// One finger on the ribbon: its note, where it landed (in lanes), and what was last sent.
struct Finger {
    key: u8,
    lane0: f32,
    sent: (f32, f32, f32),
}

#[derive(Default)]
pub(super) struct Wave {
    fingers: HashMap<u64, Finger>,
}

const SPANS: [u8; 3] = [12, 18, 25];
const GLIDES: [(&str, &str); 3] = [
    ("Free", "Pitch follows your finger exactly: slide for any bend, vibrato with a wiggle"),
    ("Settle", "Slides glide, but a finger that stops settles onto the nearest note"),
    ("Scale", "Only the scale's notes are on the ribbon: slides step through the scale"),
];

impl App {
    pub(super) fn pocket_wave(&mut self, ui: &mut egui::Ui) {
        let big = |s: &str| egui::Button::new(RichText::new(s).size(15.0)).min_size(Vec2::new(0.0, 34.0));
        ui.horizontal_wrapped(|ui| {
            if ui.add(big("−")).clicked() {
                self.wave_release();
                self.s.wave_base = self.s.wave_base.saturating_sub(12).max(24);
            }
            ui.label(RichText::new(theory::note_name_oct(self.s.wave_base)).size(16.0).strong());
            if ui.add(big("+")).clicked() {
                self.wave_release();
                self.s.wave_base = (self.s.wave_base + 12).min(84);
            }
            ui.separator();
            for s in SPANS {
                if ui.add(big(&format!("{}", s - 1)).selected(self.s.wave_span == s)).on_hover_text("Notes across the screen").clicked() {
                    self.wave_release();
                    self.s.wave_span = s;
                }
            }
            ui.separator();
            for (i, (l, tip)) in GLIDES.iter().enumerate() {
                if ui.add(big(l).selected(self.s.wave_glide == i as u8)).on_hover_text(*tip).clicked() {
                    self.wave_release();
                    self.s.wave_glide = i as u8;
                }
            }
            ui.separator();
            let slide = self.s.wave_slide;
            if ui.add(big("Slide = tone").selected(slide)).on_hover_text("Higher up the key is brighter, lower is darker").clicked() {
                self.s.wave_slide = !slide;
            }
            if self.s.wave_glide == 2 {
                ui.separator();
                self.pocket_scale_row(ui, false);
            }
        });
        let native = self.inst_is_native();
        ui.label(
            RichText::new(if native {
                "Each finger is its own note: slide sideways to bend it, up the key to brighten it, press to swell it."
            } else {
                "This sound is a General MIDI one: bends move all its notes together. Noodle's synths and recorded instruments bend each finger on its own."
            })
            .size(11.5)
            .color(text_dim()),
        );
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::click_and_drag());
        self.wave_surface(ui, rect);
    }

    /// Is the main sound one of Noodle's own (synth, recorded, chip) rather than the SoundFont?
    fn inst_is_native(&self) -> bool {
        self.s.main.0 >= sounds::SAMPLE_BANK
    }

    /// The notes on the ribbon, left to right.
    fn wave_lanes(&self) -> Vec<u8> {
        let base = self.s.wave_base;
        let span = self.s.wave_span.max(8) as usize;
        if self.s.wave_glide == 2 {
            let ri = self.s.scale_root.min(ROOTS.len() - 1);
            let mask = theory::scale_mask(ROOTS[ri].1 % 12, &SCALES[self.s.scale_idx.min(SCALES.len() - 1)]);
            (base..=127).filter(|n| mask & (1 << (n % 12)) != 0).take(span * 7 / 12 + 1).collect()
        } else {
            (base..=127).take(span).collect()
        }
    }

    /// The pitch (in semitones, fractional) at a position along the lanes.
    fn wave_pitch(lanes: &[u8], pos: f32) -> f32 {
        let p = pos.clamp(0.0, lanes.len() as f32 - 1.0);
        let i = p.floor() as usize;
        let j = (i + 1).min(lanes.len() - 1);
        let f = p - i as f32;
        lanes[i] as f32 + (lanes[j] as f32 - lanes[i] as f32) * f
    }

    fn wave_release(&mut self) {
        for (_, f) in self.wave.fingers.drain() {
            let _ = self.tx.send(Cmd::ExprNote { key: f.key, vel: 0 });
        }
    }

    fn wave_surface(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let lanes = self.wave_lanes();
        if lanes.len() < 2 {
            return;
        }
        let n = lanes.len();
        let w = rect.width() / n as f32;
        let ri = self.s.scale_root.min(ROOTS.len() - 1);
        let root_pc = ROOTS[ri].1 % 12;
        // ---- the fingers: land, slide, lift ----
        let mut now: HashMap<u64, (Pos2, f32)> = HashMap::new();
        if self.touch_seen {
            for (id, p) in &self.touches {
                if rect.contains(*p) {
                    now.insert(*id, (*p, self.touch_force.get(id).copied().unwrap_or(-1.0)));
                }
            }
        } else if let Some(p) = ui.input(|i| if i.pointer.primary_down() { i.pointer.interact_pos() } else { None }) {
            if rect.contains(p) {
                now.insert(0, (p, -1.0));
            }
        }
        let gone: Vec<u64> = self.wave.fingers.keys().filter(|id| !now.contains_key(id)).copied().collect();
        for id in gone {
            if let Some(f) = self.wave.fingers.remove(&id) {
                let _ = self.tx.send(Cmd::ExprNote { key: f.key, vel: 0 });
            }
        }
        let glide = self.s.wave_glide;
        let slide = self.s.wave_slide;
        for (id, (p, force)) in &now {
            let lane = ((p.x - rect.left()) / w - 0.5).clamp(0.0, n as f32 - 1.0);
            // finger height: 0 at the bottom of the ribbon, 1 at the top
            let up = ((rect.bottom() - p.y) / rect.height()).clamp(0.0, 1.0);
            let timbre = if slide { 0.15 + up * 0.85 } else { 0.5 };
            // pressure, where the screen reports it; otherwise as played
            let press = if *force >= 0.0 { (0.25 + force * 1.2).clamp(0.0, 1.0) } else { 0.5 };
            if !self.wave.fingers.contains_key(id) {
                // landing: the nearest note, exactly in tune wherever in the key it lands
                let li = lane.round() as usize;
                let key = lanes[li.min(n - 1)];
                let vel = if *force >= 0.0 { (40.0 + force * 110.0).clamp(20.0, 127.0) as u8 } else { 100 };
                let _ = self.tx.send(Cmd::ExprNote { key, vel });
                self.wave.fingers.insert(*id, Finger { key, lane0: li as f32, sent: (0.0, 0.5, 0.5) });
            }
            let f = self.wave.fingers.get_mut(id).unwrap();
            // sliding: lanes moved since landing, as pitch
            let moved = lane - f.lane0;
            let target = Self::wave_pitch(&lanes, f.lane0 + moved);
            let at = f.lane0 as usize;
            let mut bend = target - lanes[at.min(n - 1)] as f32;
            if glide >= 1 {
                // settle: pull toward the nearest note, harder the closer it is
                let near = Self::wave_pitch(&lanes, (f.lane0 + moved).round()) - lanes[at.min(n - 1)] as f32;
                let d = bend - near;
                bend = near + d * (d.abs() * 2.0).min(1.0);
            }
            let new = (bend, timbre, press);
            let (a, b) = (f.sent, new);
            if (a.0 - b.0).abs() > 0.004 || (a.1 - b.1).abs() > 0.01 || (a.2 - b.2).abs() > 0.01 {
                f.sent = new;
                let _ = self.tx.send(Cmd::Expr { key: f.key, bend, timbre, press });
            }
        }
        if !now.is_empty() {
            ui.ctx().request_repaint();
        }
        // ---- the ribbon: soft keywaves, raised on the black notes ----
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 10.0, Color32::from_rgb(0x14, 0x16, 0x1c));
        for (i, k) in lanes.iter().enumerate() {
            let x0 = rect.left() + i as f32 * w;
            let lr = Rect::from_min_size(Pos2::new(x0 + 1.0, rect.top() + 2.0), Vec2::new(w - 2.0, rect.height() - 4.0));
            let black = matches!(k % 12, 1 | 3 | 6 | 8 | 10);
            let pc = k % 12;
            let (_, col, _) = super::pocket_ui::degree_colour(((pc + 12 - root_pc) % 12) as u8);
            let base = if black { Color32::from_rgb(0x1c, 0x1f, 0x27) } else { Color32::from_rgb(0x2a, 0x2e, 0x38) };
            p.rect_filled(lr, 8.0, base);
            // the keywave: a rounded ridge down the middle of each key, darker toward the bottom
            let ridge = Rect::from_center_size(lr.center(), Vec2::new(w * if black { 0.62 } else { 0.42 }, lr.height() * 0.92));
            p.rect_filled(ridge, w * 0.3, if black { Color32::from_rgb(0x10, 0x12, 0x18) } else { Color32::from_rgb(0x34, 0x39, 0x45) });
            // a thin line of the note's colour in the key's scale role
            p.rect_filled(Rect::from_min_size(Pos2::new(lr.left() + 3.0, lr.bottom() - 6.0), Vec2::new(lr.width() - 6.0, 3.0)), 1.5, col.gamma_multiply(if glide == 2 || pc == root_pc { 0.9 } else { 0.45 }));
            if pc == 0 || pc == root_pc || glide == 2 {
                p.text(Pos2::new(lr.center().x, lr.bottom() - 14.0), Align2::CENTER_BOTTOM, if pc == 0 { theory::note_name_oct(*k) } else { crate::theory::note_name_oct(*k).trim_end_matches(|c: char| c.is_ascii_digit() || c == '-').to_string() }, FontId::proportional((w * 0.3).clamp(10.0, 16.0)), text_dim());
            }
        }
        // ---- the fingers, glowing where they are: size is pressure, colour is tone ----
        for (id, (pt, _)) in &now {
            if let Some(f) = self.wave.fingers.get(id) {
                let (bend, timbre, press) = f.sent;
                let r = 20.0 + press * 26.0;
                let c = Color32::from_rgb((120.0 + timbre * 135.0) as u8, (90.0 + timbre * 110.0) as u8, (255.0 - timbre * 160.0) as u8);
                p.circle_filled(*pt, r * 1.6, c.gamma_multiply(0.12));
                p.circle_filled(*pt, r, c.gamma_multiply(0.35));
                p.circle_stroke(*pt, r, Stroke::new(2.0_f32, c));
                let pitch = f.key as f32 + bend;
                let nm = theory::note_name_oct(pitch.round().clamp(0.0, 127.0) as u8);
                let cents = ((pitch - pitch.round()) * 100.0).round();
                let label = if cents.abs() >= 3.0 { format!("{nm} {cents:+.0}") } else { nm };
                p.text(*pt - Vec2::new(0.0, r + 10.0), Align2::CENTER_BOTTOM, label, FontId::proportional(15.0), fg());
            }
        }
    }
}
