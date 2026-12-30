// Noodle — the BASS device in the Synth rack: the bass sequencer's grid and knobs.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;
use crate::bass::Step;

/// A note (semitones from the root) as (grid row 0–12, octave): the root an octave up sits on
/// the top row, so a line can be written in one octave and moved with 8va.
fn split(n: i8) -> (i8, i8) {
    let (pc, o) = (n.rem_euclid(12), n.div_euclid(12));
    if pc == 0 && o >= 1 {
        (12, o - 1)
    } else {
        (pc, o)
    }
}

const PCS: [&str; 12] = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];

impl App {
    /// The bass and the mixer, settings → engine (every frame; they're a handful of atomics).
    pub(super) fn groove_push(&mut self) {
        self.gran_push();
        self.orb_tick();
        let s = &self.s;
        let p = &self.p;
        p.bass_on.store(s.bass_on, Relaxed);
        for i in 0..16 {
            p.bass_steps[i].store(s.bass_steps.get(i).copied().unwrap_or_default().pack(), Relaxed);
        }
        p.bass_len.store(s.bass_len.clamp(1, 16), Relaxed);
        p.bass_root.store(s.bass_root, Relaxed);
        p.bass_patch.store(s.bass_sound, Relaxed);
        for (i, k) in s.bass_knobs.iter().enumerate() {
            p.bass_knobs[i].set(*k);
        }
        p.bass_vol.set(s.bass_vol);
        p.mix_synth.set(s.mix_synth);
        p.mix_mute.store(s.mix_mute, Relaxed);
        p.mix_solo.store(s.mix_solo, Relaxed);
        p.pump.set(s.pump);
        self.pads_push();
    }

    /// The scale for a new line, as semitones above the bass root: the Play scale if it's on,
    /// else minor pentatonic.
    fn bass_scale(&self) -> Vec<u8> {
        let m = self.scale_mask();
        if m == 0 {
            return vec![0, 3, 5, 7, 10];
        }
        let r = self.s.bass_root % 12;
        (0..12u8).filter(|i| m & (1 << ((r + i) % 12)) != 0).collect()
    }

    pub(super) fn bass_card(&mut self, ui: &mut egui::Ui) {
        if self.s.bass_steps.len() < 16 {
            self.s.bass_steps.resize(16, Step::default());
        }
        card_h(ui, "BASS", 900.0, 260.0, |ui| {
            let k = knob_k();
            ui.horizontal_wrapped(|ui| {
                let on = self.s.bass_on;
                if big_toggle(ui, on, if on { "BASS ON" } else { "BASS OFF" }, Color32::from_rgb(0x4d, 0xc8, 0xff), Vec2::new(96.0, 28.0) * k.powf(0.8))
                    .on_hover_text("The bassline plays with the drums (start them with ▶ PLAY)")
                    .clicked()
                {
                    self.s.bass_on = !on;
                }
                let sounds = crate::bass::sounds();
                let cur = (self.s.bass_sound as usize).min(sounds.len() - 1);
                egui::ComboBox::from_id_salt("bass_sound").selected_text(sounds[cur].0).width(150.0).show_ui(ui, |ui| {
                    for (i, (n, _)) in sounds.iter().enumerate() {
                        ui.selectable_value(&mut self.s.bass_sound, i as u8, *n);
                    }
                });
                ui.label(RichText::new("Key").color(text_dim()));
                let mut pc = self.s.bass_root % 12;
                let oct = self.s.bass_root / 12;
                egui::ComboBox::from_id_salt("bass_key").selected_text(PCS[pc as usize]).width(52.0).show_ui(ui, |ui| {
                    for (i, n) in PCS.iter().enumerate() {
                        ui.selectable_value(&mut pc, i as u8, *n);
                    }
                });
                let mut o = oct;
                for (lo, l) in [(2u8, "Low"), (3, "Mid"), (4, "High")] {
                    if ui.selectable_label(o == lo, l).on_hover_text("Which octave the bottom row sits in").clicked() {
                        o = lo;
                    }
                }
                self.s.bass_root = (o * 12 + pc).clamp(24, 60);
                ui.separator();
                ui.label(RichText::new("Steps").color(text_dim()));
                for n in [8u8, 16] {
                    if ui.selectable_label(self.s.bass_len == n, n.to_string()).on_hover_text("How many bars the bass line runs before it repeats").clicked() {
                        self.s.bass_len = n;
                    }
                }
                ui.separator();
                if ui.button("🎲 New line").on_hover_text("A new bassline in the Play scale (minor pentatonic when Scale is off)").clicked() {
                    self.s.bass_seed = self.s.bass_seed.wrapping_add(1);
                    let sc = self.bass_scale();
                    self.s.bass_steps = crate::bass::random_line(&sc, 16, self.s.bass_seed);
                }
                if ui.button("◀").on_hover_text("Shift the line a step earlier").clicked() {
                    let n = self.s.bass_len as usize;
                    self.s.bass_steps[..n].rotate_left(1);
                }
                if ui.button("▶").on_hover_text("Shift the line a step later").clicked() {
                    let n = self.s.bass_len as usize;
                    self.s.bass_steps[..n].rotate_right(1);
                }
                if ui.button("Clear").on_hover_text("Wipe the bass line and start again").clicked() {
                    self.s.bass_steps = vec![Step::default(); 16];
                }
            });
            ui.horizontal_top(|ui| {
                self.bass_grid(ui, k);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let names = ["Cutoff", "Reso", "Env", "Decay", "Accent"];
                        let defaults = [0.35, 0.7, 0.6, 0.35, 0.5];
                        for i in 0..5 {
                            let mut v = self.s.bass_knobs[i];
                            if knob(ui, names[i], &mut v, defaults[i], Color32::from_rgb(0x4d, 0xc8, 0xff), pct) {
                                self.s.bass_knobs[i] = v;
                            }
                        }
                    });
                    let mut v = self.s.bass_vol;
                    if knob(ui, "Level", &mut v, 0.8, fg(), pct) {
                        self.s.bass_vol = v;
                    }
                    ui.add(egui::Label::new(RichText::new("Click a square for a note (again to rest). SLIDE glides into the next note; ACC hits harder and brighter. 8va moves a step up or down an octave.").size(11.0).color(text_dim())).wrap());
                });
            });
        });
        if self.p.bass_pos.load(Relaxed) != 255 {
            ui.ctx().request_repaint();
        }
    }

    fn bass_grid(&mut self, ui: &mut egui::Ui, k: f32) {
        let len = self.s.bass_len.clamp(1, 16) as usize;
        let lw = 34.0 * k.powf(0.8);
        let cw = ((ui.available_width() * 0.62 - lw) / 16.0).clamp(18.0, 40.0 * k);
        let rh = (12.0 * k).clamp(11.0, 18.0);
        let rows = 13; // root … octave above
        let extra = 3; // 8va, slide, accent
        let size = Vec2::new(lw + cw * 16.0, rh * (rows + extra) as f32 + 10.0);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let pa = ui.painter_at(rect.expand(1.0));
        pa.rect_filled(rect, 4.0, Color32::from_rgb(0x0c, 0x12, 0x18));
        let mask = self.scale_mask();
        let root = self.s.bass_root;
        let playing = self.p.bass_pos.load(Relaxed);
        let blue = Color32::from_rgb(0x4d, 0xc8, 0xff);
        let x_of = |i: usize| rect.left() + lw + cw * i as f32;
        let y_of = |r: usize| rect.top() + 4.0 + rh * r as f32;
        // note rows, the octave at the top
        for r in 0..rows {
            let semi = (rows - 1 - r) as u8;
            let pc = (root + semi) % 12;
            let in_scale = mask == 0 || mask & (1 << pc) != 0;
            let y = y_of(r);
            if semi % 12 == 0 {
                pa.rect_filled(Rect::from_min_size(Pos2::new(rect.left() + lw, y), Vec2::new(cw * 16.0, rh)), 0.0, Color32::from_rgb(0x16, 0x22, 0x2c));
            }
            pa.text(Pos2::new(rect.left() + lw - 4.0, y + rh / 2.0), Align2::RIGHT_CENTER, PCS[pc as usize], FontId::proportional(rh * 0.78), if in_scale { fg() } else { text_dim().gamma_multiply(0.6) });
        }
        let labels = ["8va", "SLIDE", "ACC"];
        for (j, l) in labels.iter().enumerate() {
            pa.text(Pos2::new(rect.left() + lw - 4.0, y_of(rows + j) + rh / 2.0 + 4.0), Align2::RIGHT_CENTER, *l, FontId::proportional(rh * 0.62), text_dim());
        }
        for i in 0..16 {
            let x = x_of(i);
            let off = i >= len;
            if i % 4 == 0 {
                pa.line_segment([Pos2::new(x, rect.top() + 2.0), Pos2::new(x, y_of(rows))], Stroke::new(1.0_f32, gray(60)));
            }
            if playing as usize == i {
                pa.rect_filled(Rect::from_min_size(Pos2::new(x, rect.top() + 2.0), Vec2::new(cw, y_of(rows) - rect.top() - 2.0)), 0.0, Color32::from_rgba_unmultiplied(0x4d, 0xc8, 0xff, 30));
            }
            let s = self.s.bass_steps[i];
            if let Some(n) = s.note {
                let r = rows - 1 - split(n).0 as usize;
                let c = Rect::from_min_size(Pos2::new(x + 1.5, y_of(r) + 1.0), Vec2::new(cw - 3.0, rh - 2.0));
                let col = if off { gray(70) } else if s.accent { Color32::from_rgb(0xff, 0x8a, 0x4d) } else { blue };
                pa.rect_filled(c, 2.0, col);
                if s.slide && i + 1 < 16 {
                    pa.line_segment([Pos2::new(c.right(), c.center().y), Pos2::new(c.right() + 3.0, c.center().y)], Stroke::new(2.0_f32, col));
                }
            }
            // 8va, slide, accent toggles
            let oct = s.note.map(|n| split(n).1).unwrap_or(0);
            let cells = [(match oct { -1 => "↓", 1 => "↑", 2 => "⇑", _ => "·" }, oct != 0), ("⁀", s.slide), ("●", s.accent)];
            for (j, (sym, lit)) in cells.iter().enumerate() {
                let c = Rect::from_min_size(Pos2::new(x + 1.5, y_of(rows + j) + 5.0), Vec2::new(cw - 3.0, rh - 2.0));
                pa.rect_filled(c, 2.0, if *lit && !off { [blue, Color32::from_rgb(0x9a, 0xe6, 0xff), Color32::from_rgb(0xff, 0x8a, 0x4d)][j] } else { gray(30) });
                pa.text(c.center(), Align2::CENTER_CENTER, *sym, FontId::proportional(rh * 0.7), if *lit { Color32::BLACK } else { text_dim() });
            }
        }
        // clicks
        if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let i = ((pos.x - rect.left() - lw) / cw).floor();
                let r = ((pos.y - rect.top() - 4.0) / rh).floor() as i32;
                if i >= 0.0 && (i as usize) < 16 {
                    let i = i as usize;
                    let s = &mut self.s.bass_steps[i];
                    if (0..rows as i32).contains(&r) {
                        let row_semi = (rows as i32 - 1 - r) as i8;
                        let oct = s.note.map(|n| split(n).1).unwrap_or(0);
                        let want = row_semi + 12 * oct;
                        if s.note == Some(want) {
                            *s = Step::default();
                        } else {
                            s.note = Some(want.clamp(-12, 35));
                        }
                    } else {
                        let j = (pos.y - y_of(rows) - 5.0) / rh;
                        match j.floor() as i32 {
                            0 => {
                                if let Some(n) = s.note {
                                    // cycle: here → up an octave → down an octave → here
                                    let (row, oct) = split(n);
                                    let next = match oct {
                                        0 => 1,
                                        1 => -1,
                                        _ => 0,
                                    };
                                    s.note = Some((row + 12 * next).clamp(-12, 35));
                                }
                            }
                            1 => s.slide = !s.slide,
                            2 => s.accent = !s.accent,
                            _ => {}
                        }
                    }
                }
            }
        }
    }
}
