// Noodle — the mixer: a fader for each part (the whole mix, the layered sound, drums, bass, the
// accordion, the click, the 4-track's tracks) and a 5-band EQ on the whole mix.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;

impl App {
    pub(super) fn mixer_card(&mut self, ui: &mut egui::Ui) {
        card_h(ui, "MIXER", 900.0, 230.0, |ui| {
            let p = self.p.clone();
            let k = knob_k().powf(0.8);
            let fh = 120.0 * k;
            ui.horizontal_top(|ui| {
                // (name, the level, its range, its colour)
                let cols = super::four_ui::FOUR_COLS;
                let faders: Vec<(&str, &AF32, f32, Color32)> = vec![
                    ("Master", &p.master, 2.0, YOURS),
                    ("Layer", &p.layer_vol, 1.5, fg()),
                    ("Drums", &p.drum_vol, 1.0, Color32::from_rgb(0xff, 0x6a, 0x5a)),
                    ("Bass", &p.bass_vol, 1.0, Color32::from_rgb(0x9a, 0xe6, 0x6e)),
                    ("Accordion", &p.acc_vol, 4.0, Color32::from_rgb(0xc7, 0x8b, 0xff)),
                    ("Click", &p.metro_vol, 1.0, text_dim()),
                    ("Tape 1", &p.deck_level[0], 1.0, cols[0]),
                    ("Tape 2", &p.deck_level[1], 1.0, cols[1]),
                    ("Tape 3", &p.deck_level[2], 1.0, cols[2]),
                    ("Tape 4", &p.deck_level[3], 1.0, cols[3]),
                ];
                for (name, a, top, col) in faders {
                    ui.vertical(|ui| {
                        ui.set_width(58.0 * k);
                        let mut v = a.get();
                        let r = ui.add_sized(Vec2::new(40.0 * k, fh), egui::Slider::new(&mut v, 0.0..=top).vertical().show_value(false));
                        if r.changed() {
                            a.set(v);
                        }
                        let db = if v > 0.0001 { format!("{:+.0}", 20.0 * (v / top.min(1.0).max(1e-3)).log10()) } else { "off".into() };
                        ui.label(RichText::new(db).size(10.5 * k).monospace().color(text_dim()));
                        ui.label(RichText::new(name).size(12.0 * k).color(col));
                    });
                }
                ui.separator();
                // the EQ on the whole mix
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("EQ").strong());
                        if ui.small_button("Flat").on_hover_text("All five bands back to 0 dB").clicked() {
                            for b in &p.eq {
                                b.set(0.0);
                            }
                        }
                    });
                    ui.horizontal_top(|ui| {
                        for (i, (name, f)) in crate::eq::BANDS.iter().enumerate() {
                            ui.vertical(|ui| {
                                ui.set_width(56.0 * k);
                                let mut g = p.eq[i].get();
                                let r = ui.add_sized(Vec2::new(40.0 * k, fh - 24.0), egui::Slider::new(&mut g, -12.0..=12.0).vertical().show_value(false));
                                if r.changed() {
                                    // a little pull to 0
                                    p.eq[i].set(if g.abs() < 0.4 { 0.0 } else { g });
                                }
                                if r.double_clicked() {
                                    p.eq[i].set(0.0);
                                }
                                r.on_hover_text(format!("{name}: around {} Hz · double-click for 0 dB", *f as u32));
                                ui.label(RichText::new(format!("{:+.0} dB", p.eq[i].get())).size(10.5 * k).monospace().color(text_dim()));
                                let hz = if *f >= 1000.0 { format!("{:.0}k", f / 1000.0) } else { format!("{}", *f as u32) };
                                ui.label(RichText::new(format!("{name}\n{hz}")).size(11.0 * k).color(fg()));
                            });
                        }
                    });
                });
            });
        });
    }
}
