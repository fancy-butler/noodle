// Noodle — the lo-fi tape as a rack device, and the "Cozy groove" button that sets the whole
// Synth view up for lo-fi in one go.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

impl App {
    /// Push the tape's settings to the engine.
    pub(super) fn tape_apply(&self) {
        self.p.tape_on.store(self.s.tape_on, Relaxed);
        self.p.tape_drums.store(self.s.tape_drums, Relaxed);
        for (i, v) in self.s.tape_knobs.iter().enumerate() {
            self.p.tape[i].set(*v);
        }
    }

    /// One button: a lazy boom-bap on the dusty kit, swung, at 78, a dusty e-piano up, the
    /// tape on and cozy, and the drums rolling.
    pub(super) fn cozy_groove(&mut self) {
        let p = self.p.clone();
        p.bpm.set(78.0);
        p.swing.set(0.5);
        if let Some((n, rows, len)) = PATTERNS.iter().find(|x| x.0 == "Boom bap (lazy)") {
            for r in 0..DRUM_ROWS {
                p.drum_bank[0][r].store(rows[r], Relaxed);
            }
            p.drum_bank_len[0].store(*len, Relaxed);
            p.drum_accent[0].store(0, Relaxed);
            p.drum_eighth[0].store(false, Relaxed);
            if let Some(g) = self.s.drum_groups.get_mut(0) {
                g.clear();
            }
            if let Some(name) = self.s.drum_slot_names.get_mut(0) {
                *name = n.to_string();
            }
        }
        self.s.drum_sel = 0;
        p.drum_cur.store(0, Relaxed);
        // the recorded lo-fi kit; the first time, the dusty synth kit plays while it downloads
        if crate::packs::KITS.get(1).is_some_and(crate::packs::installed) {
            self.set_drum_kit_chip(Some(201));
        } else {
            self.set_drum_kit_chip(Some(103));
            self.set_drum_kit_chip(Some(201));
        }
        self.set_preset(false, (sounds::LOFI_BANK, 0));
        p.reverb.set(0.3);
        // lo-fi drums sit well behind the keys, and dark: measured in the engine (cozy_in_the_engine),
        // the boom-bap loop on the dusty kit sits ~13 dB under the jazzy chord and its hits no higher
        // than the keys (they were ~5 dB over, through two saturators: what made it sound harsh)
        p.drum_vol.set(0.34);
        self.s.drum_filter = 0.32;
        p.drum_filter.set(0.32);
        self.s.tape_on = true;
        self.s.tape_cozy = 0.6;
        let k = crate::lofi::cozy(0.6);
        self.s.tape_knobs = [k.wow, k.noise, k.crunch, k.warmth, k.pump];
        self.tape_apply();
        self.s.show_drums = true;
        p.drums_on.store(true, Relaxed);
    }

    pub(super) fn tape_card(&mut self, ui: &mut egui::Ui) {
        let t = now_s(&self.t0);
        card(ui, "LO-FI TAPE", 420.0, |ui| {
            let k = knob_k();
            ui.horizontal(|ui| {
                let on = self.s.tape_on;
                if big_toggle(ui, on, if on { "TAPE ON" } else { "TAPE OFF" }, Color32::from_rgb(0xe8, 0xa8, 0x5a), Vec2::new(96.0, 28.0)).on_hover_text("The tape runs on the whole mix, drums included").clicked() {
                    self.s.tape_on = !on;
                }
                if ui
                    .add(egui::Button::new(RichText::new("☕ Cozy groove").strong().size(14.0).color(Color32::from_rgb(0x2a, 0x1e, 0x14))).fill(Color32::from_rgb(0xf2, 0xd6, 0xa8)).corner_radius(8.0).min_size(Vec2::new(0.0, 28.0)))
                    .on_hover_text("Set up a lo-fi groove: a lazy boom-bap on the recorded lo-fi kit at 78, swung, a dusty e-piano, the tape on — and the drums rolling. The first time, the kit downloads (about 130 MB) while a synth kit fills in.")
                    .clicked()
                {
                    self.cozy_groove();
                }
                // a cassette: the reels turn while the tape runs and the drums or a loop play
                let (r, _) = ui.allocate_exact_size(Vec2::new(116.0, 50.0) * k.powf(0.8), Sense::hover());
                let pa = ui.painter();
                pa.rect_filled(r, 5.0, Color32::from_rgb(0x2a, 0x24, 0x20));
                let label = r.shrink2(Vec2::new(8.0, 6.0) * k);
                pa.rect_filled(label, 3.0, Color32::from_rgb(0xf0, 0xe4, 0xc8));
                pa.line_segment([label.left_top() + Vec2::new(4.0, 6.0), label.right_top() + Vec2::new(-4.0, 6.0)], Stroke::new(1.0_f32, Color32::from_rgb(0xd8, 0x6b, 0x2e)));
                let window = Rect::from_center_size(label.center() + Vec2::new(0.0, 4.0 * k), Vec2::new(label.width() * 0.7, label.height() * 0.45));
                pa.rect_filled(window, 6.0, Color32::from_rgb(0x30, 0x2a, 0x26));
                let rolling = self.s.tape_on && (self.p.drums_on.load(Relaxed) || self.p.trk_playing.load(Relaxed) || self.p.loop_state.load(Relaxed) != 0);
                let ang = if rolling { (t * 2.2) as f32 } else { 0.0 };
                for cx in [window.left() + window.width() * 0.25, window.left() + window.width() * 0.75] {
                    let c = Pos2::new(cx, window.center().y);
                    let rad = window.height() * 0.38;
                    pa.circle_filled(c, rad, Color32::from_rgb(0xe8, 0xe2, 0xd4));
                    for s in 0..6 {
                        let a = ang + s as f32 * std::f32::consts::TAU / 6.0;
                        pa.line_segment([c, c + Vec2::new(a.cos(), a.sin()) * rad * 0.9], Stroke::new(1.2_f32, Color32::from_rgb(0x5a, 0x50, 0x46)));
                    }
                    pa.circle_filled(c, rad * 0.35, Color32::from_rgb(0x30, 0x2a, 0x26));
                }
                if rolling {
                    ui.ctx().request_repaint();
                }
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let mut c = self.s.tape_cozy;
                if knob(ui, "Cozy", &mut c, 0.6, Color32::from_rgb(0xe8, 0xa8, 0x5a), pct) {
                    // the one knob: sets the rest to taste
                    self.s.tape_cozy = c;
                    let k = crate::lofi::cozy(c);
                    self.s.tape_knobs = [k.wow, k.noise, k.crunch, k.warmth, k.pump];
                }
                ui.add_space(10.0);
                let names = ["Wow", "Noise", "Crunch", "Warmth", "Pump"];
                let cols = [Color32::from_rgb(0x7a, 0x9e, 0x9f), Color32::from_rgb(0xb0, 0x9a, 0x80), Color32::from_rgb(0xc8, 0x6a, 0x4a), Color32::from_rgb(0xe8, 0xa8, 0x5a), Color32::from_rgb(0xff, 0x6a, 0x55)];
                for i in 0..5 {
                    let mut v = self.s.tape_knobs[i];
                    if knob(ui, names[i], &mut v, 0.0, cols[i], pct) {
                        self.s.tape_knobs[i] = v;
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.s.tape_drums, "Tape on the drums too").on_hover_text("Off: the tape is on the music only, and the drums stay as they are");
                ui.label(RichText::new("Wow · noise · crunch · warmth · pump. Lo-fi sounds and kits sound their best through it.").size(11.0).color(text_dim()));
            });
        });
        self.tape_apply();
    }
}
