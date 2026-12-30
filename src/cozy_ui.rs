// Noodle — Cozy: lo-fi in one place. A cassette that rolls while the groove plays (soft drums on
// the dusty or recorded lo-fi kit, swung, under the tape), a key and a lo-fi progression, big
// chord pads with its sevenths and ninths, the band playing the progression with the drums if you
// like, a keyboard with the key's pentatonic lit for the melody, and the looper.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

/// Chord shapes, from the root (semitones): their name's ending and their notes.
const M7: (&str, &[u8]) = ("maj7", &[0, 4, 7, 11]);
const M9: (&str, &[u8]) = ("maj9", &[0, 4, 7, 11, 14]);
const MIN7: (&str, &[u8]) = ("m7", &[0, 3, 7, 10]);
const MIN9: (&str, &[u8]) = ("m9", &[0, 3, 7, 10, 14]);
const MIN11: (&str, &[u8]) = ("m11", &[0, 3, 7, 10, 14, 17]);
const DOM13: (&str, &[u8]) = ("13", &[0, 4, 10, 14, 21]);
const SHARP9: (&str, &[u8]) = ("7♯9", &[0, 4, 10, 15]);
const SUS: (&str, &[u8]) = ("9sus", &[0, 5, 10, 14]);

type Chord = (i8, (&'static str, &'static [u8]));

/// The lo-fi progressions, in a major key (degree in semitones from the key, shape): their name,
/// and what they're like.
const PROGS: [(&str, &[Chord], &str); 6] = [
    ("Late night", &[(2, MIN9), (7, DOM13), (0, M9), (9, MIN9)], "ii–V–I–vi, the jazz turnaround everything comes back to"),
    ("Rainy window", &[(5, M7), (4, MIN7), (2, MIN7), (0, M7)], "IV–iii–ii–I, stepping down like rain on glass"),
    ("Study session", &[(0, M9), (9, MIN9), (2, MIN11), (7, SUS)], "I–vi–ii–V, round and round, never quite landing"),
    ("Sunday coffee", &[(5, M9), (4, MIN9), (9, MIN9), (2, MIN9)], "IV–iii–vi–ii: soft and unhurried"),
    ("Neo-soul", &[(5, M9), (4, MIN7), (9, MIN9), (4, SHARP9)], "IV–iii–vi and a sharp-nine turn back"),
    ("Melancholy", &[(9, MIN9), (5, M7), (0, M7), (4, MIN7)], "vi–IV–I–iii: the minor side of the key"),
];

const KEYS: [&str; 12] = ["C", "D♭", "D", "E♭", "E", "F", "G♭", "G", "A♭", "A", "B♭", "B"];

impl App {
    /// A chord's notes in the cozy key: the root low, the rest close together around middle C.
    fn cozy_voicing(&self, ch: &Chord) -> Vec<u8> {
        let root = (self.s.cozy_key as i32 + ch.0 as i32).rem_euclid(12);
        let mut v = vec![(36 + root) as u8];
        let mut up: Vec<u8> = ch.1 .1.iter().skip(1).map(|t| {
            let mut n = 48 + (root + *t as i32) % 12;
            while n < 55 {
                n += 12;
            }
            n as u8
        }).collect();
        up.sort();
        up.dedup();
        v.extend(up);
        v
    }

    fn cozy_name(&self, ch: &Chord) -> String {
        let root = (self.s.cozy_key as i32 + ch.0 as i32).rem_euclid(12) as usize;
        format!("{}{}", KEYS[root], ch.1 .0)
    }

    /// Into Cozy: the lo-fi groove set up (soft drums, the tape, a dusty sound), not yet playing.
    pub(super) fn cozy_enter(&mut self) {
        let was = self.p.drums_on.load(Relaxed);
        self.cozy_groove();
        self.p.drums_on.store(was, Relaxed);
        self.set_preset(false, (sounds::LOFI_BANK, self.s.cozy_sound as i32));
        // the key's major pentatonic lit on the keys: notes that can't clash with the chords
        if let Some(i) = SCALES.iter().position(|s| s.name.starts_with("Major pentatonic")) {
            self.s.scale_idx = i;
        }
        self.s.scale_root = self.s.cozy_key as usize;
        self.scale_on = true;
        self.s.scale_on = true;
    }

    /// Out of Cozy: the band's chord let go.
    pub(super) fn cozy_leave(&mut self) {
        self.cozy_ready = false;
        self.cozy_band_off();
        self.cozy_pad_off();
    }

    fn cozy_band_off(&mut self) {
        for n in std::mem::take(&mut self.cozy_band_notes) {
            self.send_note(n, false);
        }
        self.cozy_band_at = -1;
    }

    fn cozy_pad_off(&mut self) {
        if let Some((_, notes)) = self.cozy_pad.take() {
            for n in notes {
                self.send_note(n, false);
            }
        }
    }

    pub(super) fn cozy_screen(&mut self, ui: &mut egui::Ui) {
        // set up the first time it's shown, however you came (a mode tab, the phone, a restart in it)
        if !self.cozy_ready {
            self.cozy_ready = true;
            self.cozy_enter();
        }
        let p = self.p.clone();
        let t = now_s(&self.t0);
        let prog = PROGS[self.s.cozy_prog.min(PROGS.len() - 1)];
        let playing = p.drums_on.load(Relaxed);
        // the band: a chord a bar, on the drums' bar
        let o = p.grid_origin.get();
        if self.s.cozy_band && playing && !o.is_nan() {
            let gb = (p.grid_bar.get() as f64).max(1.0);
            let bar = ((p.beat.get() - o) / gb).floor() as i64;
            if bar >= 0 && bar != self.cozy_band_at {
                self.cozy_band_off();
                self.cozy_band_at = bar;
                let ch = prog.1[(bar as usize) % prog.1.len()];
                let notes = self.cozy_voicing(&ch);
                for n in &notes {
                    self.send_note(*n, true);
                }
                self.cozy_band_notes = notes;
            }
        } else if !self.cozy_band_notes.is_empty() {
            self.cozy_band_off();
        }
        let band_chord = (self.cozy_band_at >= 0 && !self.cozy_band_notes.is_empty()).then(|| (self.cozy_band_at as usize) % prog.1.len());

        let warm = Color32::from_rgb(0xf2, 0xd6, 0xa8);
        let ink = Color32::from_rgb(0x2a, 0x1e, 0x14);
        egui::Frame::new().fill(Color32::from_rgb(0x1e, 0x1a, 0x17)).corner_radius(14.0).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            // ---- the cassette and the groove ----
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new(230.0, 120.0), Sense::hover());
                let pa = ui.painter();
                pa.rect_filled(r, 10.0, Color32::from_rgb(0x2a, 0x24, 0x20));
                let label = r.shrink2(Vec2::new(14.0, 12.0));
                pa.rect_filled(label, 5.0, Color32::from_rgb(0xf0, 0xe4, 0xc8));
                pa.text(label.left_top() + Vec2::new(10.0, 6.0), Align2::LEFT_TOP, format!("cozy · {} · {}", prog.0.to_lowercase(), KEYS[self.s.cozy_key as usize % 12]), FontId::proportional(13.0), ink);
                pa.line_segment([label.left_top() + Vec2::new(8.0, 25.0), label.right_top() + Vec2::new(-8.0, 25.0)], Stroke::new(1.5_f32, Color32::from_rgb(0xd8, 0x6b, 0x2e)));
                let window = Rect::from_center_size(label.center() + Vec2::new(0.0, 12.0), Vec2::new(label.width() * 0.72, label.height() * 0.45));
                pa.rect_filled(window, 10.0, Color32::from_rgb(0x30, 0x2a, 0x26));
                let ang = if playing { (t * 2.0) as f32 } else { 0.0 };
                for cx in [window.left() + window.width() * 0.25, window.left() + window.width() * 0.75] {
                    let c = Pos2::new(cx, window.center().y);
                    let rad = window.height() * 0.4;
                    pa.circle_filled(c, rad, Color32::from_rgb(0xe8, 0xe2, 0xd4));
                    for s in 0..6 {
                        let a = ang + s as f32 * std::f32::consts::TAU / 6.0;
                        pa.line_segment([c, c + Vec2::new(a.cos(), a.sin()) * rad * 0.9], Stroke::new(1.5_f32, Color32::from_rgb(0x5a, 0x50, 0x46)));
                    }
                    pa.circle_filled(c, rad * 0.35, Color32::from_rgb(0x30, 0x2a, 0x26));
                }
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let counting = p.count_in_left.load(Relaxed);
                        let label = if counting > 0 { format!("{counting}…") } else if playing { "■ Stop".into() } else { "▶ Play".into() };
                        if ui.add(egui::Button::new(RichText::new(label).size(20.0).strong().color(ink)).fill(warm).corner_radius(10.0).min_size(Vec2::new(120.0, 48.0))).on_hover_text("The groove: the drums (and the band, if it's on), under the tape").clicked() {
                            if playing || counting > 0 {
                                self.groove_stop();
                                self.cozy_band_off();
                            } else {
                                let _ = self.tx.send(Cmd::Transport { count_in: self.s.count_in, drums: true, tracker: false, looper: false });
                            }
                        }
                        ui.vertical(|ui| {
                            if ui.selectable_label(self.s.cozy_band, RichText::new("🎹 The band plays the chords").size(14.0)).on_hover_text("On: the progression plays itself, a chord a bar, with the drums. Off: you play the chords on the pads").clicked() {
                                self.s.cozy_band = !self.s.cozy_band;
                            }
                            if ui.selectable_label(self.s.count_in, RichText::new("1 2 3 4 count-in").size(13.0)).on_hover_text("Four clicks before the groove starts, to come in on the one").clicked() {
                                self.s.count_in = !self.s.count_in;
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let mut bpm = p.bpm.get();
                        ui.label(RichText::new("Tempo").size(13.0).color(warm));
                        if ui.add(egui::Slider::new(&mut bpm, 60.0..=96.0).integer().suffix(" bpm")).on_hover_text("Tempo: lo-fi lives around 70 to 90").changed() {
                            p.bpm.set(bpm);
                        }
                        let mut sw = p.swing.get();
                        ui.label(RichText::new("Swing").size(13.0).color(warm));
                        if ui.add(egui::Slider::new(&mut sw, 0.0..=1.0).show_value(false)).on_hover_text("Swing: from straight to lazy and laid back").changed() {
                            p.swing.set(sw);
                        }
                    });
                    ui.horizontal(|ui| {
                        let mut dv = p.drum_vol.get();
                        ui.label(RichText::new("Drums").size(13.0).color(warm));
                        if ui.add(egui::Slider::new(&mut dv, 0.0..=0.6).show_value(false)).on_hover_text("How loud the drums are: cozy keeps them well under the keys").changed() {
                            p.drum_vol.set(dv);
                        }
                        let mut c = self.s.tape_cozy;
                        ui.label(RichText::new("Cozy").size(13.0).color(warm));
                        if ui.add(egui::Slider::new(&mut c, 0.0..=1.0).show_value(false)).on_hover_text("How worn the tape is: wow, hiss, crunch, warmth and pump together").changed() {
                            self.s.tape_cozy = c;
                            let k = crate::lofi::cozy(c);
                            self.s.tape_knobs = [k.wow, k.noise, k.crunch, k.warmth, k.pump];
                            self.s.tape_on = c > 0.01;
                            self.tape_apply();
                        }
                    });
                });
                ui.add_space(14.0);
                // the looper: record over the groove, keep it going, layer more
                ui.vertical(|ui| {
                    let st = p.loop_state.load(Relaxed);
                    let (txt, tip) = match st {
                        lstate::EMPTY => ("● Record a loop", "Record what you play; press again to close the loop (it's cut to whole bars)"),
                        lstate::REC => ("◉ Close the loop", "Close the loop here: it plays round from now"),
                        lstate::PLAY => ("+ Layer", "Record more over the loop"),
                        lstate::DUB => ("◉ Stop layering", "Keep what you layered"),
                        _ => ("▶ Loop", "Play the loop again"),
                    };
                    if ui.add(egui::Button::new(RichText::new(txt).size(15.0)).min_size(Vec2::new(150.0, 36.0))).on_hover_text(tip).clicked() {
                        let _ = self.tx.send(Cmd::LoopButton);
                    }
                    ui.horizontal(|ui| {
                        if st != lstate::EMPTY && ui.button("■ Stop loop").on_hover_text("Stop the loop (it's kept: play it again any time)").clicked() {
                            let _ = self.tx.send(Cmd::LoopStop);
                        }
                        if st != lstate::EMPTY && ui.button("✕ Clear").on_hover_text("Throw the loop away").clicked() {
                            let _ = self.tx.send(Cmd::LoopClear);
                        }
                    });
                });
            });
            ui.add_space(8.0);
            // ---- key, progression, sound ----
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Key").size(14.0).color(warm));
                let mut key = self.s.cozy_key;
                egui::ComboBox::from_id_salt("cozy_key").selected_text(KEYS[key as usize % 12]).width(56.0).show_ui(ui, |ui| {
                    for (i, k) in KEYS.iter().enumerate() {
                        ui.selectable_value(&mut key, i as u8, *k);
                    }
                });
                if key != self.s.cozy_key {
                    self.s.cozy_key = key;
                    self.s.scale_root = key as usize;
                    self.cozy_band_at = -1;
                }
                ui.add_space(8.0);
                for (i, (name, _, about)) in PROGS.iter().enumerate() {
                    let on = self.s.cozy_prog == i;
                    if ui.add(egui::Button::new(RichText::new(*name).size(14.0).color(if on { ink } else { warm })).fill(if on { warm } else { Color32::TRANSPARENT }).corner_radius(8.0)).on_hover_text(*about).clicked() {
                        self.s.cozy_prog = i;
                        self.cozy_band_at = -1;
                    }
                }
                ui.add_space(8.0);
                ui.label(RichText::new("Sound").size(14.0).color(warm));
                let cur = self.s.cozy_sound as usize;
                let mut pick = None;
                egui::ComboBox::from_id_salt("cozy_sound").selected_text(self.preset_name((sounds::LOFI_BANK, cur as i32))).width(170.0).show_ui(ui, |ui| {
                    for i in 0..crate::analog::LOFI.len() {
                        if ui.selectable_label(i == cur, self.preset_name((sounds::LOFI_BANK, i as i32))).on_hover_text("Play the keys with this lo-fi sound").clicked() {
                            pick = Some(i);
                        }
                    }
                });
                if let Some(i) = pick {
                    self.s.cozy_sound = i as u8;
                    self.set_preset(false, (sounds::LOFI_BANK, i as i32));
                }
            });
            ui.add_space(8.0);
            // ---- the chord pads: hold one to play it ----
            let n = prog.1.len();
            let avail = ui.available_width();
            let pw = ((avail - 10.0 * (n as f32 - 1.0)) / n as f32).max(80.0);
            ui.horizontal(|ui| {
                for (i, ch) in prog.1.iter().enumerate() {
                    let name = self.cozy_name(ch);
                    let lit = band_chord == Some(i) || self.cozy_pad.as_ref().is_some_and(|x| x.0 == i);
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(pw, 92.0), Sense::click_and_drag());
                    let pa = ui.painter();
                    let base = Color32::from_rgb(0x3a, 0x30, 0x28);
                    pa.rect_filled(r, 14.0, if lit { warm } else { base });
                    pa.text(r.center() - Vec2::new(0.0, 10.0), Align2::CENTER_CENTER, &name, FontId::proportional(24.0), if lit { ink } else { warm });
                    pa.text(r.center() + Vec2::new(0.0, 22.0), Align2::CENTER_CENTER, format!("{}", i + 1), FontId::proportional(12.0), if lit { ink } else { Color32::from_gray(140) });
                    let down = resp.is_pointer_button_down_on();
                    let mine = self.cozy_pad.as_ref().is_some_and(|x| x.0 == i);
                    if down && !mine {
                        self.cozy_pad_off();
                        let notes = self.cozy_voicing(ch);
                        for nn in &notes {
                            self.send_note(*nn, true);
                        }
                        self.cozy_pad = Some((i, notes));
                    } else if !down && mine {
                        self.cozy_pad_off();
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new(format!("{} — {}. The keys marked underneath are the key's pentatonic (orange: the key note): any of them sounds right over every chord.", prog.0, prog.2)).size(12.5).color(Color32::from_gray(170)));
        });
        // ---- the keys, for the melody ----
        ui.add_space(8.0);
        let rect = ui.available_rect_before_wrap();
        self.pocket_keys(ui, rect, 1);
        ui.ctx().request_repaint();
    }
}
