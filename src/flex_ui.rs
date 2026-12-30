// Noodle — Flex-mod (after Omnisphere's): wire anything that moves — two LFOs, the mod wheel,
// breath, expression, how hard you play, how long you hold, how high you play — to any of the
// sound's controls, each wire with its own depth, up or down. The knob keeps where you put it;
// the wire swings it around that.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;
use crate::settings::FlexWire;
use std::collections::HashMap;

/// what can move things
pub(super) const SRCS: [&str; 9] = ["—", "LFO A (smooth)", "LFO B", "Mod wheel", "Breath / pressure", "Expression pedal", "How hard you play", "Holding notes", "How high you play"];
/// what can be moved
const TGTS: [u8; 9] = [target::FILTER, target::RESO, target::DRIVE, target::DELAY, target::REVERB, target::REPEATS, target::CHORUS, target::LAYER_VOL, target::SWING];

#[derive(Default)]
pub(super) struct FlexState {
    /// each moved control's own setting (what the wires swing around)
    base: HashMap<u8, f32>,
    /// what we last wrote, so a hand on the knob (or the Orb) moves the base instead
    wrote: HashMap<u8, f32>,
    last: f64,
    ph: [f64; 2],
    rnd: f32,
    seed: u64,
    hold: f32,
    /// the latest value of each source, for the little meters
    pub vals: [f32; 9],
}

fn hz(n: f32) -> f64 {
    0.05 * 160f64.powf(n as f64)
}

impl App {
    fn flex_sources(&mut self, dt: f64) {
        let f = &mut self.flex;
        let [ra, rb, shape] = self.s.flex_lfo;
        f.ph[0] = (f.ph[0] + dt * hz(ra)).fract();
        let before = f.ph[1];
        f.ph[1] = (f.ph[1] + dt * hz(rb)).fract();
        if f.ph[1] < before || f.seed == 0 {
            f.seed = f.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407) | 1;
            f.rnd = ((f.seed >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0;
        }
        let a = (f.ph[0] * std::f64::consts::TAU).sin() as f32;
        let tri = (1.0 - 4.0 * (f.ph[1] as f32 - 0.5).abs()) * -1.0;
        let sq = if f.ph[1] < 0.5 { 1.0 } else { -1.0 };
        let b = if shape < 0.33 { tri } else if shape < 0.67 { sq } else { f.rnd };
        let held = self.held[src::LIVE as usize].iter().any(|v| *v > 0);
        // holding: rises over ~1.5 s while keys are down, falls back over ~0.5 s
        f.hold = if held { (f.hold + dt as f32 / 1.5).min(1.0) } else { (f.hold - dt as f32 / 0.5).max(0.0) };
        let last_vel = self.bars.iter().rev().find(|b| b.src == src::LIVE).map(|b| b.vel as f32 / 127.0).unwrap_or(0.0);
        let high = self.last_live.map(|k| ((k as f32 - 36.0) / 60.0).clamp(0.0, 1.0)).unwrap_or(0.0);
        // LFOs swing both ways; the rest go from nothing (0) to all the way (1)
        f.vals = [0.0, a, b, self.cc_vals[1] as f32 / 127.0, self.p.breath_val.get().clamp(0.0, 1.0), self.cc_vals[11] as f32 / 127.0, last_vel, f.hold, high];
    }

    /// Every frame: swing the wired controls.
    pub(super) fn flex_tick(&mut self, ctx: &egui::Context) {
        let now = now_s(&self.t0);
        let dt = (now - self.flex.last).clamp(0.0, 0.1);
        self.flex.last = now;
        let on = self.s.flex_on && self.s.show_flex && !self.s.flex.is_empty();
        if !on {
            // let go: everything back where its knob was
            for (t, b) in self.flex.base.drain() {
                if self.flex.wrote.get(&t).is_some_and(|w| (tget(&self.p, t) - w).abs() < 1e-4) {
                    tset(&self.p, t, b);
                }
            }
            self.flex.wrote.clear();
            if self.s.show_flex {
                self.flex_sources(dt);
            }
            return;
        }
        self.flex_sources(dt);
        let mut off: HashMap<u8, f32> = HashMap::new();
        for w in &self.s.flex {
            if w.src == 0 || w.src as usize >= SRCS.len() {
                continue;
            }
            *off.entry(w.tgt).or_default() += self.flex.vals[w.src as usize] * w.depth;
        }
        // controls no longer wired go back to their own setting
        let gone: Vec<u8> = self.flex.base.keys().filter(|t| !off.contains_key(t)).copied().collect();
        for t in gone {
            let b = self.flex.base.remove(&t).unwrap();
            if self.flex.wrote.remove(&t).is_some_and(|w| (tget(&self.p, t) - w).abs() < 1e-4) {
                tset(&self.p, t, b);
            }
        }
        for (t, o) in off {
            let cur = tget(&self.p, t);
            let moved = self.flex.wrote.get(&t).is_none_or(|w| (cur - w).abs() > 1e-4);
            if moved {
                // first time, or someone (a hand, the Orb, a scene) moved the knob: that's the new centre
                self.flex.base.insert(t, cur);
            }
            let v = (self.flex.base[&t] + o).clamp(0.0, 1.0);
            tset(&self.p, t, v);
            self.flex.wrote.insert(t, tget(&self.p, t));
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }

    pub(super) fn flex_card(&mut self, ui: &mut egui::Ui) {
        let col = Color32::from_rgb(0x4f, 0xc8, 0xff);
        card_h(ui, "FLEX-MOD", 520.0, 110.0, |ui| {
            let k = knob_k().powf(0.8);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    let on = self.s.flex_on;
                    if big_toggle(ui, on, if on { "FLEX ON" } else { "FLEX OFF" }, col, Vec2::new(90.0, 26.0) * k)
                        .on_hover_text("Off: every wired control goes back to where its knob is")
                        .clicked()
                    {
                        self.s.flex_on = !on;
                    }
                    ui.horizontal(|ui| {
                        let [mut a, mut b, mut sh] = self.s.flex_lfo;
                        if knob(ui, "LFO A", &mut a, 0.35, col, |v| format!("{:.2} Hz", hz(v))) {
                            self.s.flex_lfo[0] = a;
                        }
                        if knob(ui, "LFO B", &mut b, 0.6, col, |v| format!("{:.2} Hz", hz(v))) {
                            self.s.flex_lfo[1] = b;
                        }
                        if knob(ui, "B shape", &mut sh, 1.0, col, |v| (if v < 0.33 { "triangle" } else if v < 0.67 { "square" } else { "random steps" }).into()) {
                            self.s.flex_lfo[2] = sh;
                        }
                    });
                });
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    let mut kill = None;
                    let n = self.s.flex.len();
                    for i in 0..n {
                        ui.horizontal(|ui| {
                            let w: &mut FlexWire = &mut self.s.flex[i];
                            // a little meter of the source, live
                            let v = self.flex.vals.get(w.src as usize).copied().unwrap_or(0.0);
                            let (r, _) = ui.allocate_exact_size(Vec2::new(6.0, 20.0) * k, Sense::hover());
                            let p = ui.painter();
                            p.rect_filled(r, 2.0, card_hi());
                            let h = r.height() * if w.src <= 2 { (v + 1.0) / 2.0 } else { v };
                            p.rect_filled(Rect::from_min_max(egui::pos2(r.min.x, r.max.y - h), r.max), 2.0, col);
                            egui::ComboBox::from_id_salt(("flex_src", i))
                                .width(150.0 * k)
                                .selected_text(SRCS.get(w.src as usize).copied().unwrap_or("—"))
                                .show_ui(ui, |ui| {
                                    for (si, s) in SRCS.iter().enumerate().skip(1) {
                                        ui.selectable_value(&mut w.src, si as u8, *s);
                                    }
                                });
                            ui.label(RichText::new("→").color(text_dim()));
                            egui::ComboBox::from_id_salt(("flex_tgt", i))
                                .width(90.0 * k)
                                .selected_text(target::name(w.tgt))
                                .show_ui(ui, |ui| {
                                    for t in TGTS {
                                        ui.selectable_value(&mut w.tgt, t, target::name(t));
                                    }
                                });
                            ui.add(egui::Slider::new(&mut w.depth, -1.0..=1.0).show_value(false).custom_formatter(|v, _| format!("{:+.0}%", v * 100.0)))
                                .on_hover_text("How far, and which way: left of the middle turns the control down as the source rises");
                            ui.label(RichText::new(format!("{:+.0}%", w.depth * 100.0)).size(11.0).color(text_dim()));
                            if ui.small_button("✕").on_hover_text("Unplug this wire").clicked() {
                                kill = Some(i);
                            }
                        });
                    }
                    if let Some(i) = kill {
                        self.s.flex.remove(i);
                    }
                    ui.horizontal(|ui| {
                        if n < 6 && ui.button("+ Add a wire").on_hover_text("Connect another control to something it changes").clicked() {
                            let used: Vec<u8> = self.s.flex.iter().map(|w| w.tgt).collect();
                            let tgt = TGTS.iter().copied().find(|t| !used.contains(t)).unwrap_or(target::FILTER);
                            self.s.flex.push(FlexWire { src: 1, tgt, depth: 0.4 });
                            self.s.flex_on = true;
                        }
                        if n == 0 {
                            ui.label(RichText::new("Wire an LFO, the mod wheel, your breath or how hard you play to any knob: it swings around wherever that knob sits.").size(11.0).color(text_dim()));
                        }
                    });
                    if self.s.flex.iter().any(|w| w.src == 3) {
                        ui.label(RichText::new("The mod wheel still adds vibrato too.").size(11.0).color(text_dim()));
                    }
                });
            });
        });
    }
}
