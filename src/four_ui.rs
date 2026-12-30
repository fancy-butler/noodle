// Noodle — Four knobs (the OP-1's idea): four colour-coded knobs across the top of the Synth
// view, blue, green, white and orange, that always work the four things that matter most on the
// page you're on. Four pages: Sound (the synth in plain words), Filter, Space, Groove. Your
// controller's first four knobs turn them, whatever page is up.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;

pub(super) const FOUR_COLS: [Color32; 4] = [
    Color32::from_rgb(0x2f, 0x8f, 0xe8),
    Color32::from_rgb(0x3c, 0xc4, 0x5a),
    Color32::from_rgb(0xe8, 0xe8, 0xe8),
    Color32::from_rgb(0xff, 0x6a, 0x2a),
];

/// (page name, its four knobs)
const PAGES: [(&str, [&str; 4]); 4] = [
    ("Sound", ["Bright", "Fat", "Punch", "Long"]),
    ("Filter", ["Filter", "Reso", "Drive", "Squash"]),
    ("Space", ["Reverb", "Delay", "Repeats", "Chorus"]),
    ("Groove", ["Tempo", "Swing", "Drums", "Bass"]),
];

impl App {
    /// A knob's value now, 0..1.
    fn four_get(&self, page: usize, i: usize) -> f32 {
        let p = &self.p;
        let sh = &self.s.shape;
        match (page, i) {
            (0, 0) => (sh.bright + 1.0) / 2.0,
            (0, 1) => (sh.fat + 1.0) / 2.0,
            (0, 2) => (sh.punch + 1.0) / 2.0,
            (0, 3) => (sh.long + 1.0) / 2.0,
            (1, 0) => p.cutoff.get(),
            (1, 1) => p.resonance.get(),
            (1, 2) => p.drive.get(),
            (1, 3) => p.squash.get(),
            (2, 0) => p.reverb.get(),
            (2, 1) => p.delay_mix.get(),
            (2, 2) => p.delay_fb.get(),
            (2, 3) => p.chorus.get(),
            (3, 0) => ((p.bpm.get() - 60.0) / 140.0).clamp(0.0, 1.0),
            (3, 1) => p.swing.get(),
            (3, 2) => p.drum_vol.get(),
            _ => p.bass_vol.get(),
        }
        .clamp(0.0, 1.0)
    }

    fn four_set(&mut self, page: usize, i: usize, v: f32) {
        let v = v.clamp(0.0, 1.0);
        let p = self.p.clone();
        match (page, i) {
            (0, _) => {
                let x = v * 2.0 - 1.0;
                match i {
                    0 => self.s.shape.bright = x,
                    1 => self.s.shape.fat = x,
                    2 => self.s.shape.punch = x,
                    _ => self.s.shape.long = x,
                }
                self.shape_apply();
            }
            (1, 0) => p.cutoff.set(v),
            (1, 1) => p.resonance.set(v),
            (1, 2) => p.drive.set(v),
            (1, 3) => p.squash.set(v),
            (2, 0) => p.reverb.set(v),
            (2, 1) => p.delay_mix.set(v),
            (2, 2) => p.delay_fb.set(v),
            (2, 3) => p.chorus.set(v),
            (3, 0) => p.bpm.set((60.0 + v * 140.0).round()),
            (3, 1) => p.swing.set(v),
            (3, 2) => p.drum_vol.set(v),
            _ => p.bass_vol.set(v),
        }
    }

    fn four_fmt(page: usize, i: usize, v: f32) -> String {
        match (page, i) {
            (0, _) => {
                let x = v * 2.0 - 1.0;
                if x.abs() < 0.03 { "as made".into() } else { format!("{:+.0}", x * 100.0) }
            }
            (3, 0) => format!("{:.0} bpm", 60.0 + v * 140.0),
            _ => format!("{:.0}%", v * 100.0),
        }
    }

    /// A controller knob turned that's one of the four (cc_map says which).
    pub(super) fn four_cc(&mut self, slot: usize, val: u8) {
        let page = (self.s.four_page as usize).min(PAGES.len() - 1);
        self.four_set(page, slot.min(3), val as f32 / 127.0);
        self.four_touched = Some((slot.min(3), now_s(&self.t0)));
    }

    /// The strip: the page buttons (1–4) and the four knobs.
    pub(super) fn four_strip(&mut self, ui: &mut egui::Ui) {
        let page = (self.s.four_page as usize).min(PAGES.len() - 1);
        let now = now_s(&self.t0);
        egui::Frame::new().fill(Color32::from_rgb(0xe4, 0xe4, 0xe0)).corner_radius(12.0).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.horizontal(|ui| {
                // the pages, like the OP-1's 1-2-3-4
                ui.vertical(|ui| {
                    ui.label(RichText::new("FOUR KNOBS").size(11.0).strong().color(Color32::from_gray(90)));
                    ui.horizontal(|ui| {
                        for (i, (name, _)) in PAGES.iter().enumerate() {
                            let on = i == page;
                            let b = egui::Button::new(RichText::new(format!("{} {}", i + 1, name)).size(14.0).color(if on { Color32::WHITE } else { Color32::from_gray(40) }))
                                .fill(if on { Color32::from_gray(40) } else { Color32::from_gray(245) })
                                .corner_radius(14.0)
                                .min_size(Vec2::new(0.0, 30.0));
                            if ui.add(b).on_hover_text("What the four knobs do: this page of controls").clicked() {
                                self.s.four_page = i as u8;
                            }
                        }
                    });
                    ui.label(RichText::new("Your controller's first four knobs turn these · right-click a knob to pick another").size(10.5).color(Color32::from_gray(110)));
                });
                ui.add_space(16.0);
                for i in 0..4 {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(96.0, 84.0), Sense::click_and_drag());
                    let mut v = self.four_get(page, i);
                    if resp.dragged() {
                        let d = resp.drag_delta();
                        let fine = if ui.input(|i| i.modifiers.shift) { 0.2 } else { 1.0 };
                        v = (v + (d.x - d.y) * 0.006 * fine).clamp(0.0, 1.0);
                        self.four_set(page, i, v);
                    }
                    if resp.hovered() {
                        let sc = ui.input(|i| i.smooth_scroll_delta.y);
                        if sc.abs() > 0.0 {
                            v = (v + sc * 0.002).clamp(0.0, 1.0);
                            self.four_set(page, i, v);
                        }
                    }
                    if resp.double_clicked() {
                        let d = match page {
                            0 => 0.5,
                            3 if i == 0 => (110.0 - 60.0) / 140.0,
                            _ => v,
                        };
                        self.four_set(page, i, d);
                    }
                    if resp.secondary_clicked() {
                        self.learning = Some(target::FOUR0 + i as u8);
                        self.p.learn.store(true, Relaxed);
                    }
                    let v = self.four_get(page, i);
                    let col = FOUR_COLS[i];
                    let p = ui.painter();
                    let c = Pos2::new(rect.center().x, rect.top() + 32.0);
                    let r = 27.0;
                    // a white body with a coloured cap, like the OP-1's encoders
                    p.circle_filled(c + Vec2::new(0.0, 2.0), r + 4.0, Color32::from_black_alpha(40));
                    p.circle_filled(c, r + 4.0, Color32::from_gray(250));
                    p.circle_stroke(c, r + 4.0, Stroke::new(1.0_f32, Color32::from_gray(190)));
                    let a0 = std::f32::consts::PI * 0.75;
                    let a1 = std::f32::consts::PI * 2.25;
                    let av = a0 + (a1 - a0) * v;
                    // the value as an arc round it
                    let pts: Vec<Pos2> = (0..=40).map(|k| {
                        let a = a0 + (av - a0) * k as f32 / 40.0;
                        c + Vec2::new(a.cos(), a.sin()) * (r + 9.0)
                    }).collect();
                    p.add(egui::Shape::line(pts, Stroke::new(3.0_f32, if i == 2 { Color32::from_gray(120) } else { col })));
                    p.circle_filled(c, r * 0.62, col);
                    p.circle_stroke(c, r * 0.62, Stroke::new(1.0_f32, Color32::from_black_alpha(60)));
                    let d = Vec2::new(av.cos(), av.sin());
                    p.line_segment([c - d * r * 0.3, c + d * r * 0.45], Stroke::new(4.0_f32, Color32::from_black_alpha(if i == 2 { 120 } else { 70 })));
                    let hot = resp.hovered() || resp.dragged() || self.four_touched.is_some_and(|(s, t)| s == i && now - t < 1.2);
                    let name = PAGES[page].1[i];
                    let txt = if hot { Self::four_fmt(page, i, v) } else { name.to_string() };
                    p.text(Pos2::new(c.x, rect.bottom() - 8.0), Align2::CENTER_CENTER, txt, FontId::proportional(13.0), Color32::from_gray(if hot { 10 } else { 60 }));
                    resp.on_hover_text(format!("{name}: drag or scroll · double-click resets · right-click: pick a knob on your controller for it"));
                }
            });
        });
        if self.four_touched.is_some_and(|(_, t)| now - t < 1.3) {
            ui.ctx().request_repaint();
        }
    }
}
