// Noodle — a stylus keyboard, after the 1960s pocket stylophones: a row of twenty metal
// tabs (A to E, chromatic, all in one line) that you touch with a pen. One note at a time,
// on or off like a switch, slide along for a glissando that steps note by note, and a
// vibrato switch. Its own buzzy voice; your sound comes back with one click.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

/// The Synthwave bank's two stylophone patches (plain, vibrato).
const PLAIN: (i32, i32) = (sounds::SYNTH_BANK, 12);
const VIB: (i32, i32) = (sounds::SYNTH_BANK, 13);
/// Twenty tabs, A to E.
const TABS: u8 = 20;
const NAMES: [&str; 12] = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];

#[derive(Default)]
pub(super) struct StyloState {
    /// the tab the pen is on
    note: Option<u8>,
    /// the sound you had before the pen first touched
    prev: Option<(i32, i32)>,
}

impl App {
    fn stylo_voice(&self) -> (i32, i32) {
        if self.s.stylo_vib {
            VIB
        } else {
            PLAIN
        }
    }

    fn stylo_on(&self) -> bool {
        self.s.main == PLAIN || self.s.main == VIB
    }

    /// The lowest tab: A2, A3 or A4.
    fn stylo_base(&self) -> u8 {
        45 + 12 * self.s.stylo_oct.min(2)
    }

    pub(super) fn stylo_card(&mut self, ui: &mut egui::Ui) {
        card_h(ui, "STYLOPHONE", 560.0, 176.0, |ui| {
            let k = knob_k();
            ui.horizontal(|ui| {
                ui.label(RichText::new("Octave").color(text_dim()));
                for (i, l) in ["Low", "Mid", "High"].iter().enumerate() {
                    if ui.selectable_label(self.s.stylo_oct == i as u8, *l).on_hover_text("Where the twenty tabs sit: A2, A3 or A4 up to the E a fifth past the next A").clicked() {
                        self.stylo_off();
                        self.s.stylo_oct = i as u8;
                    }
                }
                ui.separator();
                let v = self.s.stylo_vib;
                if big_toggle(ui, v, "VIBRATO", Color32::from_rgb(0xe8, 0xc0, 0x50), Vec2::new(90.0, 24.0) * k.powf(0.8)).on_hover_text("The wobble switch").clicked() {
                    self.s.stylo_vib = !v;
                    if self.stylo_on() {
                        let to = self.stylo_voice();
                        self.set_preset(false, to);
                    }
                }
                ui.separator();
                if self.stylo_on() {
                    if let Some(p) = self.stylo.prev {
                        let name = self.preset_name(p);
                        if ui.button(format!("↩ {name}")).on_hover_text("Back to the sound you had; the tabs then play that").clicked() {
                            self.stylo_off();
                            self.stylo.prev = None;
                            self.set_preset(false, p);
                        }
                    }
                } else if ui.button("🔌 Stylophone voice").on_hover_text("The tabs play whatever sound is up; this puts the stylophone's own buzz back").clicked() {
                    self.stylo.prev = Some(self.s.main);
                    let to = self.stylo_voice();
                    self.set_preset(false, to);
                }
            });
            ui.add_space(4.0);
            self.stylo_tabs(ui, k);
        });
    }

    fn stylo_off(&mut self) {
        if let Some(n) = self.stylo.note.take() {
            self.send_note(n, false);
        }
    }

    fn stylo_tabs(&mut self, ui: &mut egui::Ui, k: f32) {
        let w = ui.available_width().max(300.0);
        let h = (w * 0.3).clamp(120.0, 260.0 * k);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
        let pa = ui.painter_at(rect.expand(2.0));
        // the case and the plate the tabs sit on
        pa.rect_filled(rect, 10.0, Color32::from_rgb(0x1c, 0x1c, 0x20));
        let plate = rect.shrink2(Vec2::new(14.0, 10.0) * k.min(1.4));
        let names_h = 14.0 * k.min(1.4);
        let tabs = Rect::from_min_max(plate.min, Pos2::new(plate.right(), plate.bottom() - names_h));
        pa.rect_filled(tabs.expand(3.0), 3.0, Color32::from_rgb(0x08, 0x08, 0x0a));
        let base = self.stylo_base();
        let tw = tabs.width() / TABS as f32;
        let gap = (tw * 0.12).clamp(1.5, 5.0);
        // which tab is the pen on?
        let pen = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on());
        let at = pen.map(|p| (((p.x - tabs.left()) / tw).floor() as i32).clamp(0, TABS as i32 - 1) as u8);
        for i in 0..TABS {
            let note = base + i;
            let x0 = tabs.left() + i as f32 * tw + gap / 2.0;
            let r = Rect::from_min_max(Pos2::new(x0, tabs.top()), Pos2::new(x0 + tw - gap, tabs.bottom()));
            let sounding = self.held.iter().any(|h| h[note as usize] > 0) || self.stylo.note == Some(note);
            // brushed metal: a light top, a darker foot, a shine line
            let (hi, lo) = if sounding { (Color32::from_rgb(0xff, 0xe0, 0x90), Color32::from_rgb(0xd8, 0xa8, 0x40)) } else { (Color32::from_rgb(0xd8, 0xdc, 0xe2), Color32::from_rgb(0x98, 0x9e, 0xa8)) };
            pa.rect_filled(r, 2.0, lo);
            pa.rect_filled(Rect::from_min_max(r.min, Pos2::new(r.right(), r.top() + r.height() * 0.62)), 2.0, hi);
            pa.line_segment([Pos2::new(r.left() + r.width() * 0.3, r.top() + 3.0), Pos2::new(r.left() + r.width() * 0.3, r.bottom() - 3.0)], Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 70)));
            let pc = (note % 12) as usize;
            let sharp = matches!(pc, 1 | 3 | 6 | 8 | 10);
            if tw > 14.0 {
                pa.text(Pos2::new(r.center().x, plate.bottom() - names_h / 2.0 + 2.0), Align2::CENTER_CENTER, NAMES[pc], FontId::proportional((10.0 * k.min(1.5)).min(tw * 0.5)), if sharp { text_dim() } else { fg() });
            }
        }
        // the pen and its cord, while you're over the tabs
        let hover = resp.hover_pos().or(pen);
        if let Some(p) = hover {
            let tip = Pos2::new(p.x, p.y.clamp(tabs.top() + 4.0, tabs.bottom() - 4.0));
            let back = tip + Vec2::new(34.0, -46.0) * k.min(1.4);
            let cord_end = Pos2::new(rect.left() + 6.0, rect.top() + 8.0);
            let mid = Pos2::new((back.x + cord_end.x) / 2.0, rect.top() - 6.0);
            pa.add(egui::epaint::QuadraticBezierShape::from_points_stroke([back, mid, cord_end], false, Color32::TRANSPARENT, Stroke::new(1.5_f32, Color32::from_rgb(0x40, 0x40, 0x48))));
            pa.line_segment([tip, back], Stroke::new(7.0 * k.min(1.4), Color32::from_rgb(0x30, 0x30, 0x36)));
            pa.line_segment([tip, tip + (back - tip) * 0.18], Stroke::new(3.0_f32, Color32::from_rgb(0xc8, 0xcc, 0xd2)));
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        }
        // playing: touch to sound, slide for the next tab, lift to stop
        match at {
            Some(i) => {
                let n = base + i;
                if self.stylo.note != Some(n) {
                    if self.stylo.note.is_none() && !self.stylo_on() {
                        // the first touch: the stylophone's own voice (yours waits behind ↩)
                        self.stylo.prev = Some(self.s.main);
                        let to = self.stylo_voice();
                        self.set_preset(false, to);
                    }
                    // the new tab first, then the old one off: the pen never leaves the metal
                    self.send_note(n, true);
                    if let Some(o) = self.stylo.note {
                        self.send_note(o, false);
                    }
                    self.stylo.note = Some(n);
                }
            }
            None => self.stylo_off(),
        }
        if resp.hovered() || self.stylo.note.is_some() {
            ui.ctx().request_repaint();
        }
    }
}
