// Noodle — the Orb (after Omnisphere's): one dot in a circle moves a handful of the sound's
// controls at once. Each compass point holds its own setting of filter, resonance, drive,
// delay, reverb, repeats, chorus and the stack blend; the dot's angle picks between them and
// its distance from the middle how far to go. Drag it, or let it spin.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;

/// what the Orb moves (the last one is the Layer stack's blend)
const ORB_T: [u8; 7] = [target::FILTER, target::RESO, target::DRIVE, target::DELAY, target::REVERB, target::REPEATS, target::CHORUS];
const POINTS: [&str; 4] = ["N", "E", "S", "W"];

#[derive(Default)]
pub(super) struct OrbState {
    /// the sound as it was when the Orb took over (restored when it lets go)
    base: Option<[f32; 8]>,
    last: f64,
}

impl App {
    fn orb_now(&self) -> [f32; 8] {
        let mut v = [0.0; 8];
        for (i, t) in ORB_T.iter().enumerate() {
            v[i] = tget(&self.p, *t);
        }
        v[7] = self.p.blend_x.get();
        v
    }

    fn orb_set(&self, v: &[f32; 8]) {
        for (i, t) in ORB_T.iter().enumerate() {
            tset(&self.p, *t, v[i].clamp(0.0, 1.0));
        }
        self.p.blend_x.set(v[7].clamp(0.0, 1.0));
    }

    /// Every frame: move the sound to where the dot is (and spin it).
    pub(super) fn orb_tick(&mut self) {
        let now = now_s(&self.t0);
        let dt = (now - self.orb.last).clamp(0.0, 0.1) as f32;
        self.orb.last = now;
        let on = self.s.orb_on && self.s.show_orb;
        match (on, self.orb.base) {
            (false, Some(b)) => {
                self.orb_set(&b);
                self.orb.base = None;
                return;
            }
            (false, None) => return,
            (true, None) => self.orb.base = Some(self.orb_now()),
            _ => {}
        }
        if self.s.orb_spin.abs() > 0.01 {
            self.s.orb_a = (self.s.orb_a + self.s.orb_spin * dt * std::f32::consts::TAU * 0.25).rem_euclid(std::f32::consts::TAU);
        }
        let base = self.orb.base.unwrap();
        let mut v = base;
        for (ci, corner) in self.s.orb_corners.iter().enumerate() {
            // the compass point's angle: N at the top, clockwise
            let th = ci as f32 * std::f32::consts::FRAC_PI_2;
            let w = (self.s.orb_a - th).cos().max(0.0) * self.s.orb_r;
            for i in 0..8 {
                v[i] += w * (corner[i] - base[i]);
            }
        }
        self.orb_set(&v);
    }

    pub(super) fn orb_card(&mut self, ui: &mut egui::Ui) {
        let col = Color32::from_rgb(0xe0, 0x5a, 0xd0);
        card_h(ui, "ORB", 520.0, 200.0, |ui| {
            let k = knob_k().powf(0.8);
            ui.horizontal_top(|ui| {
                // the orb itself
                let size = 150.0 * k;
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
                let c = r.center();
                let rad = size * 0.46;
                let p = ui.painter();
                p.circle_filled(c, rad, Color32::from_rgb(0x1b, 0x14, 0x22));
                for (i, n) in POINTS.iter().enumerate() {
                    let th = i as f32 * std::f32::consts::FRAC_PI_2;
                    let d = Vec2::new(th.sin(), -th.cos());
                    p.circle_filled(c + d * rad * 0.62, rad * 0.32, col.gamma_multiply(0.10 + 0.05 * i as f32));
                    p.text(c + d * (rad + 0.0) * 0.92, Align2::CENTER_CENTER, *n, FontId::proportional(10.0 * k), text_dim());
                }
                p.circle_stroke(c, rad, Stroke::new(1.5_f32, col.gamma_multiply(0.6)));
                if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
                    let v = (pos - c) / rad;
                    self.s.orb_r = v.length().min(1.0);
                    // angle from the top, clockwise
                    self.s.orb_a = v.x.atan2(-v.y).rem_euclid(std::f32::consts::TAU);
                    self.s.orb_on = true;
                }
                let dot = c + Vec2::new(self.s.orb_a.sin(), -self.s.orb_a.cos()) * self.s.orb_r * rad;
                p.line_segment([c, dot], Stroke::new(1.0_f32, col.gamma_multiply(0.5)));
                p.circle_filled(dot, 7.0 * k, if self.s.orb_on { col } else { text_dim() });
                ui.vertical(|ui| {
                    let on = self.s.orb_on;
                    if big_toggle(ui, on, if on { "ORB ON" } else { "ORB OFF" }, col, Vec2::new(90.0, 26.0) * k)
                        .on_hover_text("Off: the sound goes back to how it was before")
                        .clicked()
                    {
                        self.s.orb_on = !on;
                    }
                    ui.horizontal(|ui| {
                        let mut s = (self.s.orb_spin + 1.0) / 2.0;
                        if knob(ui, "Spin", &mut s, 0.5, col, |v| {
                            let sp = v * 2.0 - 1.0;
                            if sp.abs() < 0.02 { "still".into() } else { format!("{:+.1}", sp) }
                        }) {
                            self.s.orb_spin = s * 2.0 - 1.0;
                            if self.s.orb_spin.abs() < 0.04 {
                                self.s.orb_spin = 0.0;
                            }
                        }
                        let mut rr = self.s.orb_r;
                        if knob(ui, "Depth", &mut rr, 0.6, col, |v| format!("{:.0}%", v * 100.0)) {
                            self.s.orb_r = rr;
                        }
                    });
                    if ui.button("🎲 New places").on_hover_text("Give each compass point a new random setting of the sound").clicked() {
                        let base = self.orb.base.unwrap_or_else(|| self.orb_now());
                        let mut seed = (now_s(&self.t0) * 1e6) as u64 | 1;
                        let mut rnd = move || {
                            seed ^= seed << 13;
                            seed ^= seed >> 7;
                            seed ^= seed << 17;
                            (seed >> 11) as f32 / (1u64 << 53) as f32
                        };
                        for corner in self.s.orb_corners.iter_mut() {
                            for i in 0..8 {
                                corner[i] = (base[i] + (rnd() - 0.5) * 0.9).clamp(0.0, 1.0);
                            }
                        }
                    }
                    ui.label(RichText::new("Each point (N E S W) is its own setting of the filter, drive, delay, reverb, chorus — and the Layer blend. Drag the dot; let it spin.").size(11.0).color(text_dim()));
                });
            });
        });
    }
}
