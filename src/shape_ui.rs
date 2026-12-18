// Noodle — Shape: the synth in plain words. Four Character sliders (Dark–Bright, Thin–Fat,
// Soft–Punchy, Short–Long) each move several of the synth's real knobs at once; Movement is a
// verb (vibrato, wobble, wah, pulse, sweep) with one speed; the pedals are tiles to tap on. A
// shaped sound can be saved as your own, and every change can be undone. The full knobs are
// still under the hood (the synth device).
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;
use crate::analog::{Patch, Wave};
use crate::settings::{MySound, Shape};

/// (name, what it does) for each pedal, in the order the sound goes through them
pub(super) const PEDALS: [(&str, &str); 8] = [
    ("Grit", "warm overdrive"),
    ("Crush", "lo-fi, 8-bit"),
    ("Fold", "metallic, buzzy"),
    ("Chorus", "wide and shimmery"),
    ("Flanger", "jet whoosh"),
    ("Echo", "in time with the beat"),
    ("Room", "space around it"),
    ("Squash", "even and loud"),
];

const MOVES: [(&str, &str); 7] = [
    ("As made", "The preset's own movement"),
    ("Still", "No movement at all"),
    ("Vibrato", "A singer's wavering pitch"),
    ("Wobble", "The filter swings: dubstep, reese"),
    ("Wah", "A slow wah on the tone"),
    ("Pulse", "The wave's width breathes: a moving, hollow tone"),
    ("Sweep", "A long, slow filter sweep"),
];

const KINDS: [&str; 8] = ["Lead", "Bass", "Pad", "Keys", "Pluck", "Brass", "8-bit", "FX"];

/// Undo / redo for the Shape screen: the shape and the pedals.
#[derive(Default)]
pub(super) struct ShapeHist {
    undo: Vec<(Shape, [f32; 8])>,
    redo: Vec<(Shape, [f32; 8])>,
    naming: Option<(String, usize)>,
}

/// A preset reshaped: Character moves several real knobs, Movement sets the LFO.
pub(super) fn shaped(base: Patch, s: &Shape) -> Patch {
    let mut p = base;
    let x2 = |v: f32| 2f32.powf(v);
    // Bright: the filter opens (and rings a little more), the envelope sweeps further
    p.cutoff = (base.cutoff * x2(s.bright * 2.5)).clamp(60.0, 18000.0);
    p.res = (base.res + s.bright.max(0.0) * 0.15).min(0.9);
    p.env_amt = (base.env_amt + s.bright * 1.0).max(0.0);
    // Fat: a second oscillator detuned against the first, a sub, spread and chorus
    if s.fat > 0.0 {
        if p.w2 == Wave::Off {
            p.w2 = if base.w1 == Wave::Super { Wave::Saw } else { base.w1 };
            p.semi2 = 0.0;
            p.det2 = 0.0;
            p.mix2 = 0.0;
        }
        p.det2 = base.det2 + s.fat * 12.0;
        p.mix2 = (p.mix2 + s.fat * 0.7).min(1.0);
        p.sub = (base.sub + s.fat * 0.35).min(0.8);
        p.spread = (base.spread + s.fat * 0.5).min(1.0);
        p.chorus = (base.chorus + s.fat * 0.35).min(1.0);
        p.level = base.level * (1.0 - s.fat * 0.2);
    } else {
        let k = 1.0 + s.fat;
        p.mix2 = base.mix2 * k;
        p.sub = base.sub * k;
        p.chorus = base.chorus * k;
        p.spread = base.spread * k;
    }
    // Punchy: faster attack, a snappier filter, more of the touch in the tone
    let (a, d, su, r) = base.a_adsr;
    let (fa, fd, fs, fr) = base.f_adsr;
    p.a_adsr.0 = (a * x2(-s.punch * 3.0)).clamp(0.001, 4.0);
    p.f_adsr.0 = (fa * x2(-s.punch * 3.0)).clamp(0.001, 4.0);
    p.f_adsr.1 = (fd * x2(-s.punch)).clamp(0.01, 6.0);
    p.env_amt = (p.env_amt + s.punch * 0.8).max(0.0);
    p.vel_filter = (base.vel_filter + s.punch * 0.3).clamp(0.0, 1.0);
    // Long: longer decay and release, more sustain
    p.a_adsr.3 = (r * x2(s.long * 3.0)).clamp(0.01, 12.0);
    p.a_adsr.1 = (d * x2(s.long * 1.5)).clamp(0.01, 8.0);
    p.f_adsr.3 = (fr * x2(s.long * 2.0)).clamp(0.01, 12.0);
    p.a_adsr.2 = if s.long > 0.0 { su + (1.0 - su) * s.long * 0.5 } else { su * (1.0 + s.long * 0.7) };
    let _ = fs;
    // Movement
    let rate = 0.15 * x2(s.speed * 6.0);
    match s.movement {
        1 => p.lfo = (base.lfo.0, 0.0, 0.0, 0.0, 0.0),
        2 => p.lfo = (4.0 + s.speed * 3.0, 0.18, 0.0, 0.0, 0.25),
        3 => p.lfo = (rate, 0.0, 0.0, 2.2, 0.0),
        4 => {
            p.lfo = (rate * 0.5, 0.0, 0.0, 1.3, 0.0);
            p.res = (p.res + 0.2).min(0.9);
        }
        5 => {
            p.lfo = (rate, 0.0, 0.8, 0.0, 0.0);
            if matches!(p.w1, Wave::Saw | Wave::Square) {
                p.w1 = Wave::Pwm;
            }
        }
        6 => p.lfo = (0.05 + s.speed * 0.4, 0.0, 0.3, 2.5, 0.0),
        _ => {}
    }
    p
}

impl App {
    /// The synth preset the playing sound starts from (one of your own: its preset), if it's one
    /// of Noodle's analog synths.
    pub(super) fn shape_base(&self) -> Option<Patch> {
        let (mut b, mut p) = self.s.main;
        if b == sounds::MY_BANK {
            (b, p) = self.s.my_sounds.get(p as usize)?.base;
        }
        if !(sounds::SYNTH_BANK..=sounds::LOFI_BANK).contains(&b) {
            return None;
        }
        crate::analog::BANKS.get((b - sounds::SYNTH_BANK) as usize)?.get(p as usize).copied()
    }

    /// Send the playing synth its shaped patch.
    pub(super) fn shape_apply(&mut self) {
        if let Some(base) = self.shape_base() {
            let pt = shaped(base, &self.s.shape);
            self.synth_edit = Some((self.s.main, pt));
            let _ = self.tx.send(Cmd::SynthEdit(pt));
        }
    }

    /// Each pedal's amount as it is now (0 = off).
    pub(super) fn pedals_now(&self) -> [f32; 8] {
        let p = &self.p;
        [p.drive.get(), p.crush.get(), p.fold.get(), p.chorus.get(), p.flanger.get(), p.delay_mix.get(), p.reverb.get(), p.squash.get()]
    }

    pub(super) fn pedals_set(&mut self, v: [f32; 8]) {
        let p = &self.p;
        p.drive.set(v[0]);
        p.crush.set(v[1]);
        p.fold.set(v[2]);
        p.chorus.set(v[3]);
        p.flanger.set(v[4]);
        p.delay_mix.set(v[5]);
        p.reverb.set(v[6]);
        p.squash.set(v[7]);
    }

    fn shape_snapshot(&mut self) {
        let snap = (self.s.shape, self.pedals_now());
        if self.shape_hist.undo.last() != Some(&snap) {
            self.shape_hist.undo.push(snap);
            if self.shape_hist.undo.len() > 100 {
                self.shape_hist.undo.remove(0);
            }
        }
        self.shape_hist.redo.clear();
    }

    /// A sound of your own was picked: its preset, shaped, with its pedals.
    pub(super) fn my_sound_load(&mut self, layer: bool, i: usize) {
        let Some(m) = self.s.my_sounds.get(i).cloned() else { return };
        let (b, p) = m.base;
        if let Some(base) = (sounds::SYNTH_BANK..=sounds::LOFI_BANK).contains(&b).then(|| crate::analog::BANKS[(b - sounds::SYNTH_BANK) as usize].get(p as usize).copied()).flatten() {
            let pt = shaped(base, &m.shape);
            let _ = self.tx.send(Cmd::Program { layer, bank: 0, prog: 0, inst: Some(Arc::new(crate::native::InstDef::Analog(pt))) });
            if !layer {
                self.s.shape = m.shape;
                self.synth_edit = Some(((sounds::MY_BANK, i as i32), pt));
                self.pedals_set(m.pedals);
            }
        }
    }

    /// The Shape screen: the sound in plain words.
    pub(super) fn shape_page(&mut self, ui: &mut egui::Ui) {
        let big = |s: &str| egui::Button::new(RichText::new(s).size(15.0)).min_size(Vec2::new(0.0, 36.0));
        // ---- which sound, browse, undo, save ----
        ui.horizontal_wrapped(|ui| {
            if ui.add(big("‹")).on_hover_text("The sound before").clicked() {
                self.step_preset(false, -1);
            }
            let name = self.preset_name(self.s.main);
            if ui.add(egui::Button::new(RichText::new(&name).size(18.0).strong()).min_size(Vec2::new(200.0, 36.0))).on_hover_text("Browse the sounds").clicked() {
                self.browser = Some(false);
            }
            if ui.add(big("›")).on_hover_text("The sound after").clicked() {
                self.step_preset(false, 1);
            }
            ui.separator();
            if ui.add_enabled(!self.shape_hist.undo.is_empty(), big("↶ Undo")).clicked() {
                if let Some((sh, pd)) = self.shape_hist.undo.pop() {
                    self.shape_hist.redo.push((self.s.shape, self.pedals_now()));
                    self.s.shape = sh;
                    self.pedals_set(pd);
                    self.shape_apply();
                }
            }
            if ui.add_enabled(!self.shape_hist.redo.is_empty(), big("↷ Redo")).clicked() {
                if let Some((sh, pd)) = self.shape_hist.redo.pop() {
                    self.shape_hist.undo.push((self.s.shape, self.pedals_now()));
                    self.s.shape = sh;
                    self.pedals_set(pd);
                    self.shape_apply();
                }
            }
            if ui.add(egui::Button::new(RichText::new("💾 Save as mine").size(15.0).color(Color32::BLACK)).fill(YOURS).min_size(Vec2::new(0.0, 36.0))).clicked() {
                let base = if self.s.main.0 == sounds::MY_BANK { name.clone() } else { format!("My {name}") };
                self.shape_hist.naming = Some((base, 0));
            }
        });
        // naming a new sound of your own
        let mut save: Option<(String, usize)> = None;
        if let Some((n, k)) = self.shape_hist.naming.as_mut() {
            ui.horizontal_wrapped(|ui| {
                ui.label("Name");
                ui.add(egui::TextEdit::singleline(n).desired_width(200.0).font(FontId::proportional(16.0)));
                for (i, kind) in KINDS.iter().enumerate() {
                    if ui.add(egui::Button::new(RichText::new(*kind).size(14.0)).selected(*k == i)).clicked() {
                        *k = i;
                    }
                }
                if ui.add(egui::Button::new(RichText::new("✓ Save").size(15.0))).clicked() && !n.trim().is_empty() {
                    save = Some((n.trim().to_string(), *k));
                }
                if ui.button("Cancel").clicked() {
                    save = Some((String::new(), usize::MAX));
                }
            });
        }
        if let Some((name, k)) = save {
            self.shape_hist.naming = None;
            if k != usize::MAX {
                let base = if self.s.main.0 == sounds::MY_BANK { self.s.my_sounds.get(self.s.main.1 as usize).map(|m| m.base).unwrap_or(self.s.main) } else { self.s.main };
                let m = MySound { name: name.clone(), kind: KINDS[k].to_string(), base, shape: self.s.shape, pedals: self.pedals_now() };
                // the same name again replaces it
                let i = match self.s.my_sounds.iter().position(|x| x.name == name) {
                    Some(i) => {
                        self.s.my_sounds[i] = m;
                        i
                    }
                    None => {
                        self.s.my_sounds.push(m);
                        self.s.my_sounds.len() - 1
                    }
                };
                self.add_native_presets();
                self.s.main = (sounds::MY_BANK, i as i32);
                self.synth_edit = self.synth_edit.map(|(_, p)| (self.s.main, p));
                self.notice(format!("Saved: {name} (in My sounds)"), GOOD, 4.0);
            }
        }
        ui.add_space(6.0);
        let Some(_) = self.shape_base() else {
            ui.label(RichText::new("Character and Movement shape Noodle's own synths: pick one from Synthwave, Eurodance, Italo disco, 90s house, Balkan or Lo-fi. The pedals below work on every sound.").color(text_dim()));
            self.pedal_tiles(ui);
            return;
        };
        // ---- Character ----
        ui.label(RichText::new("CHARACTER").size(11.0).color(text_dim()));
        let mut changed = false;
        let mut started = false;
        let mut sh = self.s.shape;
        // the creature beside the sliders
        let pic = Vec2::new((ui.available_width() * 0.28).clamp(140.0, 260.0), 150.0);
        let left = ui.available_width() - pic.x - 12.0;
        let mut col = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(ui.cursor().min, Vec2::new(left, 1000.0))).layout(egui::Layout::top_down(egui::Align::Min)));
        {
        let ui = &mut col;
        for (l, r, v) in [("Dark", "Bright", &mut sh.bright), ("Thin", "Fat", &mut sh.fat), ("Soft", "Punchy", &mut sh.punch), ("Short", "Long", &mut sh.long)] {
            ui.horizontal(|ui| {
                ui.add_sized(Vec2::new(56.0, 30.0), egui::Label::new(RichText::new(l).size(15.0)));
                let w = (ui.available_width() - 70.0).max(120.0);
                ui.spacing_mut().slider_width = w;
                let resp = ui.add(egui::Slider::new(v, -1.0..=1.0).show_value(false));
                started |= resp.drag_started() || resp.clicked();
                changed |= resp.changed();
                if resp.double_clicked() {
                    *v = 0.0;
                    changed = true;
                }
                ui.label(RichText::new(r).size(15.0));
            });
        }
        }
        let used = col.min_rect();
        let mut picui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(used.right() + 12.0, used.top()), pic)));
        let pic_h = pic.y.max(used.height());
        self.shape_cartoon(&mut picui, Vec2::new(pic.x, pic_h));
        ui.allocate_space(Vec2::new(ui.available_width(), pic_h.max(used.height())));
        // ---- Movement ----
        ui.add_space(6.0);
        ui.label(RichText::new("MOVEMENT").size(11.0).color(text_dim()));
        ui.horizontal_wrapped(|ui| {
            for (i, (m, tip)) in MOVES.iter().enumerate() {
                if ui.add(big(m).selected(sh.movement == i as u8)).on_hover_text(*tip).clicked() && sh.movement != i as u8 {
                    started = true;
                    sh.movement = i as u8;
                    changed = true;
                }
            }
        });
        if sh.movement >= 2 {
            ui.horizontal(|ui| {
                ui.add_sized(Vec2::new(56.0, 30.0), egui::Label::new(RichText::new("Slow").size(15.0)));
                ui.spacing_mut().slider_width = (ui.available_width() - 70.0).max(120.0);
                let resp = ui.add(egui::Slider::new(&mut sh.speed, 0.0..=1.0).show_value(false));
                started |= resp.drag_started();
                changed |= resp.changed();
                ui.label(RichText::new("Fast").size(15.0));
            });
        }
        if started {
            self.shape_snapshot();
        }
        if changed {
            self.s.shape = sh;
            self.shape_apply();
        }
        ui.horizontal(|ui| {
            if ui.button("↺ As made").on_hover_text("Character back to the middle, the preset's own movement").clicked() {
                self.shape_snapshot();
                self.s.shape = Shape::default();
                self.shape_apply();
            }
            ui.label(RichText::new("Double-tap a slider to centre it. The full knobs are under the hood, in Full Noodle's Synth view.").size(11.5).color(text_dim()));
        });
        ui.add_space(6.0);
        self.pedal_tiles(ui);
    }

    /// The pedals: a tile each, tap for on/off, its strength below when on.
    fn pedal_tiles(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("PEDALS").size(11.0).color(text_dim()));
        let now = self.pedals_now();
        let cols = ((ui.available_width() / 180.0).floor() as usize).clamp(2, 4);
        let w = ui.available_width() / cols as f32 - 8.0;
        let mut set: Option<[f32; 8]> = None;
        egui::Grid::new("pedals").spacing(Vec2::new(8.0, 8.0)).show(ui, |ui| {
            for (i, (name, what)) in PEDALS.iter().enumerate() {
                let on = now[i] > 0.001;
                ui.vertical(|ui| {
                    let b = egui::Button::new(RichText::new(format!("{name}\n")).size(16.0).color(if on { Color32::BLACK } else { fg() }))
                        .fill(if on { YOURS } else { card_hi() })
                        .min_size(Vec2::new(w, 50.0));
                    let r = ui.add(b);
                    ui.painter().text(r.rect.center_bottom() - Vec2::new(0.0, 9.0), Align2::CENTER_BOTTOM, *what, FontId::proportional(11.5), if on { Color32::from_gray(40) } else { text_dim() });
                    if r.clicked() {
                        let mut v = now;
                        v[i] = if on { 0.0 } else { self.s.pedal_amt[i].max(0.05) };
                        set = Some(v);
                    }
                    if on {
                        let mut a = now[i];
                        ui.spacing_mut().slider_width = w - 8.0;
                        if ui.add(egui::Slider::new(&mut a, 0.02..=1.0).show_value(false)).changed() {
                            self.s.pedal_amt[i] = a;
                            let mut v = now;
                            v[i] = a;
                            set = Some(v);
                        }
                    }
                });
                if (i + 1) % cols == 0 {
                    ui.end_row();
                }
            }
        });
        if let Some(v) = set {
            self.shape_snapshot();
            self.pedals_set(v);
        }
        ui.label(RichText::new("Echo follows the tempo. The sound goes through them in this order.").size(11.5).color(text_dim()));
    }
}

impl App {
    /// The sound as a little creature (the OP-1's cartoons): Fat makes it wide, Bright lights it
    /// up and makes it sparkle, Punchy opens its eyes and makes it jump harder, Long gives it a
    /// tail; Movement is how it moves (shivers, sways, talks, throbs, changes colour). It sings
    /// when you play.
    pub(super) fn shape_cartoon(&mut self, ui: &mut egui::Ui, size: Vec2) {
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let p = ui.painter_at(rect);
        let t = now_s(&self.t0) as f32;
        let sh = self.s.shape;
        let notes = self.held.first().map(|h| h.iter().filter(|v| **v > 0).count()).unwrap_or(0);
        // a note just started: remember when, for the jump
        let playing = notes > 0;
        if playing && !self.cartoon_was {
            self.cartoon_hit = t;
        }
        self.cartoon_was = playing;
        let since = t - self.cartoon_hit;
        let rate = 0.6 + sh.speed * 6.0;
        let ph = t * rate * std::f32::consts::TAU;
        p.rect_filled(rect, 12.0, Color32::from_rgb(0x12, 0x14, 0x1a));
        // ---- how it moves ----
        let (mut dx, mut tilt, mut throb, mut talk, mut hue) = (0.0f32, 0.0f32, 1.0f32, 0.0f32, 0.0f32);
        match sh.movement {
            2 => dx = (ph * 3.0).sin() * 2.5,           // vibrato: a shiver
            3 => tilt = ph.sin() * 0.25,                // wobble: a sway
            4 => talk = ph.sin() * 0.5 + 0.5,           // wah: its mouth goes wah-wah
            5 => throb = 1.0 + (ph.sin() * 0.5 + 0.5) * 0.12, // pulse
            6 => hue = (ph * 0.25).sin() * 0.5 + 0.5,   // sweep: its colour slides
            _ => {}
        }
        // a jump when a note starts, harder with Punchy; a gentle breath otherwise
        let punch = (sh.punch + 1.0) / 2.0;
        let jump = if since < 0.5 { (since / 0.5 * std::f32::consts::PI).sin() * (8.0 + punch * 26.0) } else { 0.0 };
        let squash = if since < 0.08 { 1.0 - punch * 0.25 * (1.0 - since / 0.08) } else { 1.0 };
        let breathe = if sh.movement == 1 { 0.0 } else { (t * 1.6).sin() * 1.5 };
        let fat = (sh.fat + 1.0) / 2.0;
        let bright = (sh.bright + 1.0) / 2.0;
        let long = (sh.long + 1.0) / 2.0;
        let base_r = rect.height().min(rect.width()) * 0.26;
        let w = base_r * (0.75 + fat * 0.7) * throb / squash.sqrt();
        let h = base_r * (1.15 - fat * 0.25) * throb * squash;
        let c = Pos2::new(rect.center().x + dx + rect.width() * 0.08, rect.bottom() - h - 12.0 - jump + breathe);
        // its colour: deep blue when dark, hot pink-orange when bright (sweep slides it about)
        let dark = Color32::from_rgb(0x3b, 0x3f, 0x9e);
        let lit = Color32::from_rgb(0xff, 0x7a, 0x9c);
        let gold = Color32::from_rgb(0xff, 0xd2, 0x4a);
        let mut body = dark.lerp_to_gamma(lit, bright);
        if hue > 0.0 {
            body = body.lerp_to_gamma(gold, hue);
        }
        // ---- the tail: Long ----
        if long > 0.05 {
            let n = (4.0 + long * 14.0) as usize;
            for i in 0..n {
                let k = (i + 1) as f32 / n as f32;
                let at = Pos2::new(c.x - w * 0.8 - k * rect.width() * 0.32 * long, c.y + h * 0.4 + (t * 3.0 - k * 6.0).sin() * 6.0 * k);
                p.circle_filled(at, (w * 0.32 * (1.0 - k)).max(1.5), body.gamma_multiply(0.85 - k * 0.6));
            }
        }
        // ---- the body ----
        let shadow_w = w * (1.0 - jump / 80.0).max(0.4);
        p.add(egui::Shape::ellipse_filled(Pos2::new(c.x, rect.bottom() - 10.0), Vec2::new(shadow_w, 4.0), Color32::from_black_alpha(120)));
        let pts: Vec<Pos2> = (0..48).map(|i| {
            let a = i as f32 / 48.0 * std::f32::consts::TAU;
            // a blob: flatter underneath, wobbling a little
            let wob = 1.0 + (a * 3.0 + t * 2.0).sin() * 0.02;
            let v = Vec2::new(a.cos() * w * wob, a.sin() * h * if a.sin() > 0.0 { 0.85 } else { 1.0 });
            let rot = Vec2::new(v.x * tilt.cos() - v.y * tilt.sin(), v.x * tilt.sin() + v.y * tilt.cos());
            c + rot
        }).collect();
        p.add(egui::Shape::convex_polygon(pts, body, Stroke::new(2.0_f32, body.lerp_to_gamma(Color32::WHITE, 0.3))));
        // a shine
        p.circle_filled(c + Vec2::new(-w * 0.45, -h * 0.5), w * 0.12, Color32::from_white_alpha(60));
        // ---- the face: Punchy opens the eyes and frowns ----
        let eye_y = c.y - h * 0.22 + tilt * w * 0.4;
        let blink = ((t * 0.7).sin() > 0.985) as i32 as f32;
        for side in [-1.0f32, 1.0] {
            let e = Pos2::new(c.x + side * w * 0.33 + tilt * h * 0.3, eye_y + side * tilt * w * 0.3);
            let er = (w * 0.16).max(3.0);
            let open = ((0.25 + punch * 0.75) * (1.0 - blink)).max(0.08);
            p.add(egui::Shape::ellipse_filled(e, Vec2::new(er, er * open), Color32::WHITE));
            p.circle_filled(e + Vec2::new(side * er * 0.15, 0.0), er * 0.5 * open.max(0.4), Color32::from_rgb(0x18, 0x18, 0x22));
            if punch > 0.65 {
                // determined eyebrows
                let lift = er * 1.3;
                p.line_segment([e + Vec2::new(-side * er * 1.1, -lift * 1.05), e + Vec2::new(side * er * 0.9, -lift * 0.7)], Stroke::new(2.5_f32, Color32::from_rgb(0x18, 0x18, 0x22)));
            }
        }
        // the mouth: sings with the notes (wider for chords), talks with wah, smiles at rest
        let sing = if playing { (0.35 + (notes as f32 * 0.15).min(0.5)) * (0.8 + (t * 9.0).sin() * 0.2) } else { 0.0 };
        let open = sing.max(talk * 0.6);
        let m = Pos2::new(c.x + tilt * h * 0.2, c.y + h * 0.25);
        if open > 0.05 {
            p.add(egui::Shape::ellipse_filled(m, Vec2::new(w * 0.2, h * 0.25 * open), Color32::from_rgb(0x40, 0x10, 0x20)));
        } else {
            let pts: Vec<Pos2> = (0..9).map(|i| {
                let x = (i as f32 / 8.0 - 0.5) * w * 0.4;
                m + Vec2::new(x, (1.0 - (x / (w * 0.2)).powi(2)) * h * 0.08)
            }).collect();
            p.add(egui::Shape::line(pts, Stroke::new(2.5_f32, Color32::from_rgb(0x18, 0x18, 0x22))));
        }
        // ---- Bright: sparkles round it ----
        if bright > 0.55 {
            let n = ((bright - 0.55) * 18.0) as usize + 1;
            for i in 0..n {
                let a = i as f32 * 2.399 + t * 0.6;
                let r = w * 1.25 + (i as f32 * 7.0) % (rect.height() * 0.2);
                let s = Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r * 0.7);
                let tw = ((t * 4.0 + i as f32).sin() * 0.5 + 0.5) * 4.0 + 1.5;
                p.line_segment([s - Vec2::new(tw, 0.0), s + Vec2::new(tw, 0.0)], Stroke::new(1.5_f32, gold));
                p.line_segment([s - Vec2::new(0.0, tw), s + Vec2::new(0.0, tw)], Stroke::new(1.5_f32, gold));
            }
        }
        // music notes floating off while it sings
        if playing {
            for i in 0..notes.min(3) {
                let k = ((t * 0.8 + i as f32 * 0.33) % 1.0) as f32;
                let at = Pos2::new(c.x + w * 0.9 + k * 30.0 + i as f32 * 8.0, c.y - h * 0.6 - k * rect.height() * 0.4);
                p.text(at, Align2::CENTER_CENTER, "♪", FontId::proportional(16.0), Color32::from_white_alpha((255.0 * (1.0 - k)) as u8));
            }
        }
        ui.ctx().request_repaint();
    }
}
