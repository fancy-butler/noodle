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
            if ui.add(egui::Button::new(RichText::new("💾 Save as mine").size(15.0).color(Color32::BLACK)).fill(YOURS).min_size(Vec2::new(0.0, 36.0))).on_hover_text("Keep this sound as one of yours").clicked() {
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
                    if ui.add(egui::Button::new(RichText::new(*kind).size(14.0)).selected(*k == i)).on_hover_text("File it under this kind of sound").clicked() {
                        *k = i;
                    }
                }
                if ui.add(egui::Button::new(RichText::new("✓ Save").size(15.0))).on_hover_text("Save it with this name").clicked() && !n.trim().is_empty() {
                    save = Some((n.trim().to_string(), *k));
                }
                if ui.button("Cancel").on_hover_text("Don't save").clicked() {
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
        // the sound, as a spectrum, beside the sliders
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
                let resp = ui.add(egui::Slider::new(v, -1.0..=1.0).show_value(false)).on_hover_text(format!("From {l} to {r}: drag either way"));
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
                    let r = ui.add(b).on_hover_text(format!("{name}: {what} (click to switch on or off)"));
                    ui.painter().text(r.rect.center_bottom() - Vec2::new(0.0, 9.0), Align2::CENTER_BOTTOM, *what, FontId::proportional(11.5), if on { Color32::from_gray(40) } else { text_dim() });
                    if r.clicked() {
                        let mut v = now;
                        v[i] = if on { 0.0 } else { self.s.pedal_amt[i].max(0.05) };
                        set = Some(v);
                    }
                    if on {
                        let mut a = now[i];
                        ui.spacing_mut().slider_width = w - 8.0;
                        if ui.add(egui::Slider::new(&mut a, 0.02..=1.0).show_value(false)).on_hover_text("How much").changed() {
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
    /// The sound as a spectrum: bars rise at the harmonics of the notes you play. Bright tilts it
    /// up and warms the colours (deep blue to pink and gold), Fat thickens the lows and widens the
    /// peaks, Punchy makes the bars jump on each note, Long is how slowly they fall (with caps
    /// that hang on); Movement shimmers, sways, sweeps a wah peak across, throbs or slides the
    /// colours. With nothing playing it breathes, showing the sound's outline.
    pub(super) fn shape_cartoon(&mut self, ui: &mut egui::Ui, size: Vec2) {
        const N: usize = 48;
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let p = ui.painter_at(rect);
        let t = now_s(&self.t0) as f32;
        let dt = (t - self.spec_t).clamp(0.0, 0.1);
        self.spec_t = t;
        if self.spec.len() != N {
            self.spec = vec![0.0; N];
            self.spec_cap = vec![0.0; N];
        }
        let sh = self.s.shape;
        let keys: Vec<u8> = (0..128u8).filter(|k| self.held[0][*k as usize] > 0).collect();
        let playing = !keys.is_empty();
        if playing && !self.cartoon_was {
            self.cartoon_hit = t;
        }
        self.cartoon_was = playing;
        let since = t - self.cartoon_hit;
        let (bright, fat, punch, long) = ((sh.bright + 1.0) / 2.0, (sh.fat + 1.0) / 2.0, (sh.punch + 1.0) / 2.0, (sh.long + 1.0) / 2.0);
        let rate = 0.6 + sh.speed * 6.0;
        let ph = t * rate * std::f32::consts::TAU;
        // how it moves
        let (mut shimmer, mut sway, mut wah, mut throb, mut slide) = (0.0f32, 1.0f32, -1.0f32, 1.0f32, 0.0f32);
        match sh.movement {
            2 => shimmer = 0.5,                                    // vibrato: the peaks shimmer
            3 => sway = 0.8 + 0.2 * ph.sin(),                      // wobble: the whole spectrum sways
            4 => wah = 0.25 + 0.5 * (ph.sin() * 0.5 + 0.5),        // wah: a peak sweeping across
            5 => throb = 0.75 + 0.25 * (ph.sin() * 0.5 + 0.5),     // pulse: it throbs
            6 => slide = ph * 0.04,                                // sweep: the colours slide
            _ => {}
        }
        // the axis: 40 Hz .. 12 kHz, log
        let (f_lo, f_hi) = (40.0f32, 12000.0f32);
        let pos_of = |f: f32| ((f / f_lo).ln() / (f_hi / f_lo).ln()).clamp(0.0, 1.0);
        // the sound's outline: Bright tilts it up, Fat lifts the lows
        let outline = |x: f32| -> f32 {
            let tilt = (1.0 - x) * (1.6 - bright * 1.3) - 0.3 * x * bright;
            let low = fat * 0.5 * (-((x - 0.15) / (0.12 + fat * 0.1)).powi(2)).exp();
            ((-tilt).exp() * 0.55 + low).min(1.2)
        };
        // targets: harmonics of what's held (a peak each, wider with Fat), on the outline
        let mut target = [0.0f32; N];
        let width = 0.6 + fat * 1.4;
        for &k in &keys {
            let f0 = 440.0 * 2f32.powf((k as f32 - 69.0) / 12.0);
            for h in 1..=16 {
                let f = f0 * h as f32 * (1.0 + shimmer * 0.004 * (ph * 3.0 + h as f32).sin());
                if f > f_hi {
                    break;
                }
                let x = pos_of(f);
                let amp = outline(x) / (h as f32).powf(1.2 - bright * 0.9);
                let c = x * (N - 1) as f32;
                for (i, v) in target.iter_mut().enumerate() {
                    let d = (i as f32 - c) / width;
                    *v += amp * (-d * d).exp();
                }
            }
        }
        if wah >= 0.0 && playing {
            for (i, v) in target.iter_mut().enumerate() {
                let d = (i as f32 / (N - 1) as f32 - wah) / 0.08;
                *v *= 1.0 + 1.6 * (-d * d).exp();
            }
        }
        // Punchy: a burst when a note starts
        let burst = if since < 0.25 { 1.0 + punch * 0.8 * (1.0 - since / 0.25) } else { 1.0 };
        // rise fast; fall by Long (0.08 s short .. 1.6 s long)
        let fall = (dt / (0.08 + long * 1.5)).min(1.0);
        let idle = if sh.movement == 1 { 0.0 } else { 0.08 + 0.04 * (t * 1.3).sin() };
        for i in 0..N {
            let x = i as f32 / (N - 1) as f32;
            let want = (target[i] * burst * throb * sway).min(1.3).max(if playing { 0.0 } else { outline(x) * idle });
            let v = &mut self.spec[i];
            *v = if want > *v { *v + (want - *v) * (dt * 30.0).min(1.0) } else { *v + (want - *v) * fall };
            let cap = &mut self.spec_cap[i];
            *cap = if *v > *cap { *v } else { (*cap - dt * (0.9 - long * 0.7)).max(*v) };
        }
        // ---- draw ----
        p.rect_filled(rect, 12.0, Color32::from_rgb(0x12, 0x14, 0x1a));
        let inner = rect.shrink2(Vec2::new(12.0, 14.0));
        let bw = inner.width() / N as f32;
        let base = inner.bottom();
        // the colours: deep blue (dark) to pink and gold (bright), across the bars
        let col_at = |x: f32| -> Color32 {
            // blue → violet → pink, and across the bars on towards red and gold (never through green)
            let h = (0.6 + bright * 0.32 + x * (0.08 + bright * 0.14) + slide).rem_euclid(1.0);
            let c = egui::ecolor::Hsva::new(h, 0.55 + bright * 0.35, 0.7 + bright * 0.3, 1.0);
            Color32::from(c)
        };
        // the outline, faint, so the shape shows even in silence
        let pts: Vec<Pos2> = (0..N).map(|i| {
            let x = i as f32 / (N - 1) as f32;
            Pos2::new(inner.left() + bw * (i as f32 + 0.5), base - outline(x).min(1.2) / 1.3 * inner.height())
        }).collect();
        p.add(egui::Shape::line(pts, Stroke::new(1.0_f32, Color32::from_white_alpha(28))));
        for i in 0..N {
            let x = i as f32 / (N - 1) as f32;
            let v = (self.spec[i] / 1.3).clamp(0.0, 1.0);
            let col = col_at(x);
            let x0 = inner.left() + bw * i as f32 + bw * (0.18 - fat * 0.12);
            let x1 = inner.left() + bw * (i + 1) as f32 - bw * (0.18 - fat * 0.12);
            if v > 0.003 {
                let top = base - v * inner.height();
                p.rect_filled(Rect::from_min_max(Pos2::new(x0, top), Pos2::new(x1, base)), 2.0, col.gamma_multiply(0.55 + 0.45 * v));
                // a soft glow over the loud ones
                if v > 0.5 {
                    p.rect_filled(Rect::from_min_max(Pos2::new(x0 - 1.0, top - 2.0), Pos2::new(x1 + 1.0, base)), 3.0, col.gamma_multiply(0.12));
                }
            }
            let c = (self.spec_cap[i] / 1.3).clamp(0.0, 1.0);
            if c > 0.02 {
                let y = base - c * inner.height() - 2.0;
                p.line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], Stroke::new(2.0_f32, col));
            }
        }
        // its reflection
        for i in 0..N {
            let v = (self.spec[i] / 1.3).clamp(0.0, 1.0) * 0.18;
            if v > 0.003 {
                let x = inner.left() + bw * i as f32 + bw * 0.18;
                p.rect_filled(Rect::from_min_max(Pos2::new(x, base + 2.0), Pos2::new(x + bw * 0.64, base + 2.0 + v * 30.0)), 1.0, col_at(i as f32 / (N - 1) as f32).gamma_multiply(0.15));
            }
        }
        ui.ctx().request_repaint();
    }
}
