// Noodle — the Grains device: granular playback of recorded instruments (sampler::Gran).
// Hold a note and the recording turns into a cloud of short grains from one spot in it:
// a drone frozen into a pad, a whistle note smeared into air.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;

/// knob position (0–1) → the engine's values
fn size_s(n: f32) -> f32 {
    0.01 * 50f32.powf(n)
}
fn density(n: f32) -> f32 {
    2.0 + n * 78.0
}

impl App {
    pub(super) fn gran_push(&self) {
        let g = &self.s.gran;
        let p = &self.p;
        p.gran_on.store(self.s.gran_on && self.s.show_grain, Relaxed);
        for (i, v) in [g[0], g[1], size_s(g[2]), density(g[3]), g[4] * 0.5, g[5] * 50.0, g[6]].into_iter().enumerate() {
            p.gran[i].set(v);
        }
    }

    pub(super) fn grain_card(&mut self, ui: &mut egui::Ui) {
        let teal = Color32::from_rgb(0x3c, 0xd0, 0xc0);
        card_h(ui, "GRAINS", 560.0, 176.0, |ui| {
            let k = knob_k().powf(0.8);
            ui.horizontal(|ui| {
                let on = self.s.gran_on;
                if big_toggle(ui, on, if on { "GRAINS ON" } else { "GRAINS OFF" }, teal, Vec2::new(104.0, 28.0) * k)
                    .on_hover_text("Play the recorded instrument as a cloud of grains: hold a note and it goes on for as long as you hold it")
                    .clicked()
                {
                    self.s.gran_on = !on;
                }
                for (name, g) in [("Frozen pad", [0.35, 0.0, 0.7, 0.45, 0.05, 0.12, 0.7]), ("Slow drift", [0.1, 0.15, 0.62, 0.36, 0.1, 0.2, 0.6]), ("Shimmer", [0.4, 0.05, 0.45, 0.8, 0.2, 0.5, 1.0]), ("Stutter", [0.2, 1.0, 0.3, 0.12, 0.0, 0.0, 0.3])] {
                    if ui.small_button(name).on_hover_text("A starting point for the knobs").clicked() {
                        self.s.gran = g;
                        self.s.gran_on = true;
                    }
                }
            });
            ui.horizontal(|ui| {
                let g = &mut self.s.gran;
                let d = [0.3, 0.0, 0.64, 0.36, 0.08, 0.16, 0.6];
                knob(ui, "Position", &mut g[0], d[0], teal, |v| format!("{:.0}%", v * 100.0));
                knob(ui, "Scan", &mut g[1], d[1], teal, |v| if v < 0.01 { "frozen".into() } else { format!("{:.0}%", v * 100.0) });
                knob(ui, "Size", &mut g[2], d[2], teal, |v| format!("{:.0} ms", size_s(v) * 1000.0));
                knob(ui, "Density", &mut g[3], d[3], teal, |v| format!("{:.0}/s", density(v)));
                knob(ui, "Spray", &mut g[4], d[4], teal, |v| format!("{:.0}%", v * 50.0));
                knob(ui, "Detune", &mut g[5], d[5], teal, |v| format!("{:.0}¢", v * 50.0));
                knob(ui, "Width", &mut g[6], d[6], teal, |v| format!("{:.0}%", v * 100.0));
            });
            ui.label(RichText::new("For recorded instruments (the Samples in the sound list, and ones you make from your own recordings). Position: where in the recording; Scan: how fast that spot moves on while you hold the note.").size(11.0).color(text_dim()));
        });
    }
}
