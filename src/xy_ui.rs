// Noodle — the XY pad: a touch synth after the style of the pocket "slide your finger" synths.
// Left–right picks the note (snapped to a scale, so it always sounds right), up–down opens the
// filter. Press to play, slide to change note, let go to stop. It plays whatever sound is up.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

pub(super) const XY_SCALES: [(&str, &[u8]); 11] = [
    ("Minor pent.", &[0, 3, 5, 7, 10]),
    ("Major pent.", &[0, 2, 4, 7, 9]),
    ("Minor", &[0, 2, 3, 5, 7, 8, 10]),
    ("Major", &[0, 2, 4, 5, 7, 9, 11]),
    ("Dorian", &[0, 2, 3, 5, 7, 9, 10]),
    ("Blues", &[0, 3, 5, 6, 7, 10]),
    ("Freygish / Hijaz", &[0, 1, 4, 5, 7, 8, 10]),
    ("Hijazkar (double harm.)", &[0, 1, 4, 5, 7, 8, 11]),
    ("Ukrainian Dorian", &[0, 2, 3, 6, 7, 9, 10]),
    ("Phrygian / Kurd", &[0, 1, 3, 5, 7, 8, 10]),
    ("Chromatic", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
];
const NAMES: [&str; 12] = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];

#[derive(Default)]
pub(super) struct XyState {
    /// the note sounding now
    note: Option<u8>,
    /// the filter as it was before the pad took it over
    saved_cut: Option<f32>,
    /// where the finger has been: (position 0..1, time)
    trail: std::collections::VecDeque<(Vec2, f64)>,
}

impl App {
    /// the notes across the pad, low to high
    fn xy_notes(&self) -> Vec<u8> {
        let sc = XY_SCALES[self.s.xy_scale.min(XY_SCALES.len() - 1)].1;
        let low = 12 * (self.s.xy_oct as i32 + 1) + self.s.xy_key as i32;
        let mut v = Vec::new();
        for o in 0..self.s.xy_span.max(1) as i32 {
            for d in sc {
                v.push(low + o * 12 + *d as i32);
            }
        }
        v.push(low + self.s.xy_span.max(1) as i32 * 12);
        v.into_iter().filter(|n| (0..128).contains(n)).map(|n| n as u8).collect()
    }

    pub(super) fn xy_card(&mut self, ui: &mut egui::Ui) {
        card(ui, "XY PAD", 300.0, |ui| {
            let k = knob_k().powf(0.8);
            ui.horizontal_wrapped(|ui| {
                let mut key = self.s.xy_key;
                egui::ComboBox::from_id_salt("xy_key").selected_text(NAMES[key as usize % 12]).width(46.0 * k).show_ui(ui, |ui| {
                    for (i, n) in NAMES.iter().enumerate() {
                        ui.selectable_value(&mut key, i as u8, *n);
                    }
                });
                self.s.xy_key = key;
                let mut sc = self.s.xy_scale;
                egui::ComboBox::from_id_salt("xy_scale").selected_text(XY_SCALES[sc.min(XY_SCALES.len() - 1)].0).width(110.0 * k).show_ui(ui, |ui| {
                    for (i, (n, _)) in XY_SCALES.iter().enumerate() {
                        ui.selectable_value(&mut sc, i, *n);
                    }
                });
                self.s.xy_scale = sc;
                ui.label(RichText::new("Oct").size(11.5).color(text_dim()));
                for o in 2..=5u8 {
                    if ui.selectable_label(self.s.xy_oct == o, RichText::new(o.to_string()).size(11.5)).on_hover_text("Which octave the pad starts on").clicked() {
                        self.s.xy_oct = o;
                    }
                }
                ui.label(RichText::new("Span").size(11.5).color(text_dim()));
                for s in 1..=3u8 {
                    if ui.selectable_label(self.s.xy_span == s, RichText::new(format!("{s} oct")).size(11.5)).on_hover_text("How many octaves the pad spans").clicked() {
                        self.s.xy_span = s;
                    }
                }
                ui.checkbox(&mut self.s.xy_hold, "Hold").on_hover_text("Keep the note sounding after you let go (tap the pad again to stop)");
            });
            let notes = self.xy_notes();
            let w = ui.available_width().min(760.0 * k);
            let h = (w * 0.34).clamp(140.0, 280.0 * k);
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
            let pa = ui.painter_at(rect);
            let t = now_s(&self.t0);
            // the pad: dark glass with a glow along the bottom, a column for each note
            pa.rect_filled(rect, 8.0, Color32::from_rgb(0x0a, 0x0c, 0x14));
            let n = notes.len().max(1);
            let cw = rect.width() / n as f32;
            for (i, nt) in notes.iter().enumerate() {
                let x = rect.left() + i as f32 * cw;
                let root = (*nt as i32 - self.s.xy_key as i32).rem_euclid(12) == 0;
                if root {
                    pa.rect_filled(Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(cw, rect.height())), 0.0, Color32::from_rgba_unmultiplied(0xff, 0x3e, 0xa5, 18));
                }
                if i > 0 {
                    pa.line_segment([Pos2::new(x, rect.top() + 4.0), Pos2::new(x, rect.bottom() - 4.0)], Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0x40, 0xd0, 0xff, if root { 70 } else { 26 })));
                }
                if cw > 16.0 {
                    pa.text(Pos2::new(x + cw / 2.0, rect.bottom() - 9.0 * k), Align2::CENTER_CENTER, NAMES[*nt as usize % 12], FontId::monospace(9.0 * k), Color32::from_rgba_unmultiplied(0x9a, 0xd8, 0xff, if root { 200 } else { 90 }));
                }
            }
            for f in [0.25f32, 0.5, 0.75] {
                let y = rect.bottom() - rect.height() * f;
                pa.line_segment([Pos2::new(rect.left() + 4.0, y), Pos2::new(rect.right() - 4.0, y)], Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0x40, 0xd0, 0xff, 18)));
            }
            pa.text(rect.left_top() + Vec2::new(8.0, 8.0), Align2::LEFT_TOP, "FILTER ↑", FontId::monospace(9.0 * k), Color32::from_rgba_unmultiplied(0x9a, 0xd8, 0xff, 110));
            pa.text(rect.right_top() + Vec2::new(-8.0, 8.0), Align2::RIGHT_TOP, "NOTE →", FontId::monospace(9.0 * k), Color32::from_rgba_unmultiplied(0x9a, 0xd8, 0xff, 110));
            pa.rect_stroke(rect, 8.0, Stroke::new(1.5_f32, Color32::from_rgb(0x2a, 0x40, 0x60)), StrokeKind::Inside);

            // playing it
            let pos = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on());
            if let Some(pos) = pos {
                let u = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 0.9999);
                let v = (1.0 - (pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
                let nt = notes[((u * n as f32) as usize).min(n - 1)];
                if resp.drag_started() || resp.is_pointer_button_down_on() && self.xy.note.is_none() {
                    if self.xy.saved_cut.is_none() {
                        self.xy.saved_cut = Some(self.p.cutoff.get());
                    }
                }
                if self.xy.note != Some(nt) {
                    // slide to a new note: the new one first, then the old one off (legato)
                    self.send_note(nt, true);
                    if let Some(o) = self.xy.note {
                        self.send_note(o, false);
                    }
                    self.xy.note = Some(nt);
                }
                // up = open: from a dark 0.25 to fully open
                self.p.cutoff.set(0.25 + v * 0.75);
                self.xy.trail.push_back((Vec2::new(u, v), t));
            } else if self.xy.note.is_some() && !self.s.xy_hold {
                if let Some(o) = self.xy.note.take() {
                    self.send_note(o, false);
                }
                if let Some(c) = self.xy.saved_cut.take() {
                    self.p.cutoff.set(c);
                }
            }
            // the trail: glowing dots that fade over half a second
            while self.xy.trail.front().is_some_and(|(_, tt)| t - tt > 0.5) {
                self.xy.trail.pop_front();
            }
            for (p, tt) in self.xy.trail.iter() {
                let age = ((t - tt) / 0.5) as f32;
                let c = Pos2::new(rect.left() + p.x * rect.width(), rect.bottom() - p.y * rect.height());
                let col = Color32::from_rgb(0xff, 0x3e, 0xa5).lerp_to_gamma(Color32::from_rgb(0x40, 0xd0, 0xff), age);
                pa.circle_filled(c, (14.0 - age * 10.0) * k, col.gamma_multiply((1.0 - age) * 0.35));
            }
            if let (Some(nt), Some((p, _))) = (self.xy.note, self.xy.trail.back()) {
                let c = Pos2::new(rect.left() + p.x * rect.width(), rect.bottom() - p.y * rect.height());
                pa.circle_filled(c, 22.0 * k, Color32::from_rgba_unmultiplied(0xff, 0x3e, 0xa5, 40));
                pa.circle_filled(c, 9.0 * k, Color32::from_rgb(0xff, 0x9a, 0xd0));
                pa.text(c + Vec2::new(0.0, -26.0 * k), Align2::CENTER_CENTER, format!("{}{}", NAMES[nt as usize % 12], nt as i32 / 12 - 1), FontId::monospace(13.0 * k), Color32::WHITE);
            }
            if !self.xy.trail.is_empty() || self.xy.note.is_some() {
                ui.ctx().request_repaint();
            }
            let resp = resp.on_hover_text("Press and slide: left–right picks the note (always in the scale), up–down opens the filter. Plays the sound that's up; the arpeggiator and looper work with it.");
            let _ = resp;
        });
    }
}
