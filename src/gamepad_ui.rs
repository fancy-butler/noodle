// Noodle — game controllers in the UI: the pad thread gets the key and scale to play in, a note
// says hello when a pad is plugged in, and Setup › Controllers shows what's connected, a live
// picture of what you're pressing, and what everything does.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

impl App {
    /// Once a frame: the key/scale/octave the pads play in (the XY pad's), and a hello.
    pub(super) fn gamepad_sync(&mut self) {
        if let Ok(mut c) = self.pads.cfg.lock() {
            c.key = self.s.xy_key;
            c.octave = self.s.xy_oct;
            c.scale = xy_ui::XY_SCALES[self.s.xy_scale.min(xy_ui::XY_SCALES.len() - 1)].1.to_vec();
            c.on = self.s.gamepad_on;
        }
        let hello = self.pads.status.lock().ok().and_then(|mut s| s.hello.take());
        if let Some(name) = hello {
            self.notice(format!("🎮 {name} is ready: left stick plays notes, A B X Y drums, d-pad chords (Setup › Controllers has the map)"), GOOD, 8.0);
        }
    }

    pub(super) fn gamepad_panel(&mut self, ui: &mut egui::Ui) {
        let st = self.pads.status.lock().map(|s| s.clone()).unwrap_or_default();
        ui.heading("🎮 Game controllers");
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.s.gamepad_on, "Play with game controllers");
            if let Some(e) = &st.error {
                ui.label(RichText::new(format!("Controllers aren't available here: {e}")).color(BAD));
            } else if st.pads.is_empty() {
                ui.label(RichText::new("Plug one in (USB or wired) — it works straight away, no setup.").color(text_dim()));
            } else {
                for n in &st.pads {
                    ui.label(RichText::new(format!("● {n}")).color(GOOD));
                }
            }
        });
        ui.label(
            RichText::new(format!(
                "Plays in the XY pad's key and scale: {} {}, from octave {} ({:+} from LB/RB). Change them on the XY pad.",
                ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"][self.s.xy_key as usize % 12],
                xy_ui::XY_SCALES[self.s.xy_scale.min(xy_ui::XY_SCALES.len() - 1)].0,
                self.s.xy_oct,
                st.octave_shift
            ))
            .size(12.0)
            .color(text_dim()),
        );
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            self.gamepad_picture(ui, &st);
            ui.add_space(16.0);
            egui::Grid::new("pad_map").num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
                for (k, v) in [
                    ("Left stick", "push a direction: a note (8 directions = an octave; up is the root)"),
                    ("A  B  X  Y", "kick, snare, hat, clap — through the drum machine, so ● REC records them"),
                    ("D-pad", "chords: up I, left IV, right V, down vi"),
                    ("LB / RB", "octave down / up"),
                    ("LT", "sustain"),
                    ("RT (hold)", "arpeggiator"),
                    ("Right stick", "up/down the filter, sideways vibrato"),
                    ("Start (+)", "drums play / stop"),
                    ("Back (−)", "stop everything: all notes off, arpeggiator off"),
                ] {
                    ui.label(RichText::new(k).strong());
                    ui.label(RichText::new(v).color(text_dim()));
                    ui.end_row();
                }
            });
        });
        // the input monitor: what the pad is really sending (if a button does the wrong thing,
        // this says what it arrived as)
        ui.collapsing("Input monitor (what your controller is sending)", |ui| {
            for id in &st.ids {
                ui.label(RichText::new(id).monospace().size(11.0).color(text_dim()));
            }
            ui.label(RichText::new(if st.raw.is_empty() { "Move a stick…".to_string() } else { st.raw.clone() }).monospace().size(12.0).color(Color32::from_rgb(0x6c, 0xd8, 0xff)));
            ui.label(RichText::new("Buttons, newest first:").size(11.0).color(text_dim()));
            if st.log.is_empty() {
                ui.label(RichText::new("Press a button on the controller…").color(text_dim()));
            }
            for l in st.log.iter().rev() {
                ui.label(RichText::new(l).monospace().size(12.0));
            }
        });
        if !st.pads.is_empty() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
        }
        ui.add_space(10.0);
        ui.separator();
    }

    /// A generic pad, lit up where you're pressing.
    #[cfg(not(feature = "desktop"))]
    fn gamepad_picture(&self, _ui: &mut egui::Ui, _st: &crate::gamepad::Status) {}

    #[cfg(feature = "desktop")]
    fn gamepad_picture(&self, ui: &mut egui::Ui, st: &crate::gamepad::Status) {
        use gilrs::Button as B;
        let (r, _) = ui.allocate_exact_size(Vec2::new(300.0, 190.0), Sense::hover());
        let p = ui.painter();
        let body = Color32::from_rgb(0x2a, 0x2e, 0x36);
        let edge = Color32::from_rgb(0x4a, 0x50, 0x5c);
        let lit = Color32::from_rgb(0x6c, 0xff, 0x8c);
        let on = |b: B| st.held.contains(&b);
        let c = r.center();
        // body and grips
        p.rect_filled(Rect::from_center_size(c + Vec2::new(0.0, -8.0), Vec2::new(230.0, 100.0)), 40.0, body);
        for dx in [-80.0, 80.0] {
            p.circle_filled(c + Vec2::new(dx, 30.0), 42.0, body);
        }
        p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, -8.0), Vec2::new(230.0, 100.0)), 40.0, Stroke::new(1.0_f32, edge), StrokeKind::Inside);
        // shoulders and triggers
        for (dx, b, t) in [(-80.0, B::LeftTrigger, st.lt), (80.0, B::RightTrigger, st.rt)] {
            let sh = Rect::from_center_size(c + Vec2::new(dx, -64.0), Vec2::new(56.0, 12.0));
            p.rect_filled(sh, 5.0, if on(b) { lit } else { edge });
            let tr = Rect::from_center_size(c + Vec2::new(dx, -80.0), Vec2::new(40.0, 14.0));
            p.rect_filled(tr, 5.0, edge);
            p.rect_filled(Rect::from_min_size(tr.min, Vec2::new(tr.width() * t.clamp(0.0, 1.0), tr.height())), 5.0, lit);
        }
        // sticks: the ring and where the stick is
        for (pos, s, b) in [(c + Vec2::new(-62.0, 0.0), st.lstick, B::LeftThumb), (c + Vec2::new(32.0, 30.0), st.rstick, B::RightThumb)] {
            p.circle_stroke(pos, 20.0, Stroke::new(2.0_f32, edge));
            let dot = pos + Vec2::new(s.0, -s.1) * 14.0;
            p.circle_filled(dot, 9.0, if on(b) || (s.0 * s.0 + s.1 * s.1) > 0.3 { lit } else { Color32::from_gray(120) });
        }
        // d-pad
        let dp = c + Vec2::new(-32.0, 30.0);
        for (v, b) in [(Vec2::new(0.0, -11.0), B::DPadUp), (Vec2::new(0.0, 11.0), B::DPadDown), (Vec2::new(-11.0, 0.0), B::DPadLeft), (Vec2::new(11.0, 0.0), B::DPadRight)] {
            p.rect_filled(Rect::from_center_size(dp + v, Vec2::splat(10.0)), 2.0, if on(b) { lit } else { Color32::from_gray(120) });
        }
        // face buttons, in their usual colours
        let fb = c + Vec2::new(62.0, -2.0);
        for (v, b, col, lab) in [
            (Vec2::new(0.0, 14.0), B::South, Color32::from_rgb(0x5c, 0xc8, 0x5c), "A"),
            (Vec2::new(14.0, 0.0), B::East, Color32::from_rgb(0xe0, 0x50, 0x50), "B"),
            (Vec2::new(-14.0, 0.0), B::West, Color32::from_rgb(0x50, 0x90, 0xe8), "X"),
            (Vec2::new(0.0, -14.0), B::North, Color32::from_rgb(0xe8, 0xc8, 0x40), "Y"),
        ] {
            p.circle_filled(fb + v, 8.0, if on(b) { col } else { col.gamma_multiply(0.35) });
            p.text(fb + v, Align2::CENTER_CENTER, lab, FontId::proportional(9.0), Color32::WHITE);
        }
        for (dx, b) in [(-14.0, B::Select), (14.0, B::Start)] {
            p.rect_filled(Rect::from_center_size(c + Vec2::new(dx, -22.0), Vec2::new(14.0, 6.0)), 3.0, if on(b) { lit } else { Color32::from_gray(110) });
        }
        if let Some(n) = st.note {
            p.text(c + Vec2::new(0.0, 4.0), Align2::CENTER_CENTER, format!("♪ {}", crate::theory::note_name_oct(n)), FontId::proportional(13.0), lit);
        }
    }
}
