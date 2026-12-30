// Noodle — Hex: an isomorphic keyboard (the Lumatone / C-Thru AXiS / Pegboard idea). Every
// interval is the same shape wherever you play it, so a chord or a scale learned once works in
// every key. Buttons sit in staggered columns; a layout says what one step up a column and one
// step up-right are worth, and everything else follows.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;

/// (name, up a column, up-right, what it's like)
pub(super) const HEX_LAYOUTS: [(&str, i32, i32, &str); 5] = [
    ("Harmonic table", 7, 4, "Up a fifth, up-right a major third, down-right a minor third. Every major chord is the same little triangle (C-Thru AXiS, Pegboard)."),
    ("Wicki-Hayden", 2, 7, "Up a whole tone, up-right a fifth, down-right a fourth. Scales run up the columns (concertinas, bandoneon-style)."),
    ("Jankó", 2, 1, "Up a whole tone, up-right a semitone. Columns of whole tones (the Jankó keyboard, turned on its side)."),
    ("Fourths", 5, 1, "Up a fourth, up-right a semitone: like a bass or guitar neck (Linnstrument-ish)."),
    ("Gerhard", 1, 4, "Up a semitone, up-right a major third. The harmonic table turned around."),
];

/// How Hex is tuned.
#[derive(Clone, Copy)]
pub(super) enum Tun {
    /// ordinary twelve-note equal temperament
    Equal,
    /// twelve notes, each retuned: cents above the key's root for each of the twelve
    Twelve([f32; 12]),
    /// the octave split into this many equal steps (each button a step of its own)
    Edo(i32),
}

/// (name, tuning, what it's like)
pub(super) const HEX_TUNINGS: [(&str, Tun, &str); 10] = [
    ("Equal (12)", Tun::Equal, "Ordinary equal temperament: twelve equal semitones, like a piano."),
    ("Just intonation", Tun::Twelve([0.0, 111.7, 203.9, 315.6, 386.3, 498.0, 590.2, 702.0, 813.7, 884.4, 996.1, 1088.3]), "Pure whole-number ratios on the key's root (5-limit): major thirds sit still without beating. Lovely in the key, out of tune far from it."),
    ("Pythagorean", Tun::Twelve([0.0, 90.2, 203.9, 294.1, 407.8, 498.0, 611.7, 702.0, 792.2, 905.9, 996.1, 1109.8]), "Pure fifths stacked from the key's root: bright, wide thirds, the sound of medieval music and a lot of fiddle playing."),
    ("Meantone (¼-comma)", Tun::Twelve([0.0, 76.0, 193.2, 310.3, 386.3, 503.4, 579.5, 696.6, 772.6, 889.7, 1006.8, 1082.9]), "Renaissance and early Baroque keyboards: pure major thirds, slightly narrow fifths, on the key's root."),
    ("Werckmeister III", Tun::Twelve([0.0, 90.2, 192.2, 294.1, 390.2, 498.0, 588.3, 696.1, 792.2, 888.3, 996.1, 1092.2]), "A Baroque well temperament (Bach's era): every key plays, each with its own colour. Set on the key's root."),
    ("19 equal", Tun::Edo(19), "19 equal steps to the octave: meantone-like thirds, and sharps and flats are different notes (C♯ isn't D♭)."),
    ("22 equal", Tun::Edo(22), "22 equal steps: close to the shrutis of Indian music, with very pure 7th-harmonic intervals."),
    ("24 equal (quarter tones)", Tun::Edo(24), "Quarter tones: the 24-note octave of Arabic maqam (Rast, Bayati, Saba…) and a lot of modern music."),
    ("31 equal", Tun::Edo(31), "31 equal steps: almost pure thirds and the 7th harmonic, the tuning of Huygens and Fokker's organ."),
    ("53 equal", Tun::Edo(53), "53 equal steps (commas): near-perfect fifths and thirds, used to describe Turkish makam."),
];

impl Tun {
    /// The tuning as semitones off each key's equal-tempered pitch, with the key's root (0..11):
    /// None for plain equal temperament. An equal-steps tuning numbers its keys in steps
    /// (key 60 = the root at middle C, each key one step up).
    pub(super) fn table(self, root: u8) -> Option<Box<[f32; 128]>> {
        match self {
            Tun::Equal => None,
            Tun::Twelve(c) => Some(Box::new(std::array::from_fn(|k| {
                let iv = (k as i32 - root as i32).rem_euclid(12) as usize;
                (c[iv] - 100.0 * iv as f32) / 100.0
            }))),
            // (each button's key is tuned as it's pressed)
            Tun::Edo(_) => Some(Box::new([0.0; 128])),
        }
    }
}

/// An equal-steps tuning's version of a layout: each 12-note step size taken as the interval it
/// stands for (along the chain of fifths), so a fifth stays a fifth and a third a third. Where
/// that wouldn't reach every step (24 equal's quarter tones), up-right becomes one step.
fn edo_steps(n: i32, up: i32, ur: i32) -> (i32, i32) {
    let fifth = (n as f32 * 1.5f32.log2()).round() as i32;
    let map = |s: i32| {
        let mut a = (7 * s).rem_euclid(12);
        if a > 6 {
            a -= 12;
        }
        let b = (s - 7 * a) / 12;
        a * fifth + b * n
    };
    let gcd = |mut a: i32, mut b: i32| {
        (a, b) = (a.abs(), b.abs());
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let (u, r) = (map(up), map(ur));
    // (nudged a step or two, which keeps the layout's shape; not so far that one column only
    // repeats the next, which is up-right being exactly half of up)
    for r2 in [r, r + 1, r - 1, r + 2, r - 2] {
        if u != 0 && r2 != 0 && 2 * r2 != u && gcd(gcd(u, r2), n) == 1 {
            return (u, r2);
        }
    }
    (fifth, 1)
}

const SIZES: [(&str, f32); 3] = [("S", 54.0), ("M", 68.0), ("L", 86.0)];

impl App {
    pub(super) fn pocket_hex(&mut self, ui: &mut egui::Ui) {
        // ---- the controls: layout, key, size, octave ----
        ui.horizontal_wrapped(|ui| {
            let li = (self.s.hex_layout as usize).min(HEX_LAYOUTS.len() - 1);
            egui::ComboBox::from_id_salt("hex_layout").selected_text(RichText::new(HEX_LAYOUTS[li].0).size(16.0)).width(150.0).show_ui(ui, |ui| {
                for (i, l) in HEX_LAYOUTS.iter().enumerate() {
                    if ui.selectable_label(li == i, RichText::new(l.0).size(16.0)).on_hover_text(l.3).clicked() {
                        self.pocket_release_all();
                        self.s.hex_layout = i as u8;
                    }
                }
            });
            let ti = (self.s.hex_tuning as usize).min(HEX_TUNINGS.len() - 1);
            egui::ComboBox::from_id_salt("hex_tuning").selected_text(RichText::new(HEX_TUNINGS[ti].0).size(16.0)).width(170.0).show_ui(ui, |ui| {
                for (i, tn) in HEX_TUNINGS.iter().enumerate() {
                    if ui.selectable_label(ti == i, RichText::new(tn.0).size(16.0)).on_hover_text(tn.2).clicked() {
                        self.pocket_release_all();
                        self.s.hex_tuning = i as u8;
                    }
                }
            })
            .response
            .on_hover_text(HEX_TUNINGS[ti].2);
            ui.separator();
            let b = |s: &str| egui::Button::new(RichText::new(s).size(18.0)).min_size(Vec2::new(42.0, 34.0));
            if ui.add(b("−")).on_hover_text("Down an octave").clicked() {
                self.pocket_release_all();
                self.s.hex_base = self.s.hex_base.saturating_sub(12).max(12);
            }
            ui.label(RichText::new(theory::note_name_oct(self.s.hex_base)).size(16.0).strong());
            if ui.add(b("+")).on_hover_text("Up an octave").clicked() {
                self.pocket_release_all();
                self.s.hex_base = (self.s.hex_base + 12).min(84);
            }
            ui.separator();
            for (i, (l, _)) in SIZES.iter().enumerate() {
                if ui.add(egui::Button::new(RichText::new(*l).size(14.0)).selected(self.s.hex_size == i as u8).min_size(Vec2::new(34.0, 34.0))).on_hover_text("Button size").clicked() {
                    self.pocket_release_all();
                    self.s.hex_size = i as u8;
                }
            }
            ui.separator();
            let lock = self.s.hex_lock == 1;
            if ui.add(egui::Button::new(RichText::new("Scale only").size(14.0)).selected(lock).min_size(Vec2::new(0.0, 34.0))).on_hover_text("On: only the scale's notes are there to play. Off: every note plays, the scale's are lit").clicked() {
                self.pocket_release_all();
                self.s.hex_lock = if lock { 0 } else { 1 };
            }
            // every note, none picked out: the chromatic "scale", Scale only off
            let chrom = SCALES.iter().position(|s| s.name == "Chromatic").unwrap_or(0);
            let all = self.s.scale_idx == chrom && !lock;
            if ui.add(egui::Button::new(RichText::new("All 12").size(14.0)).selected(all).min_size(Vec2::new(0.0, 34.0))).on_hover_text("Fully chromatic: every note there to play and lit the same, no scale (in an equal-steps tuning, every step)").clicked() {
                self.pocket_release_all();
                self.s.scale_idx = chrom;
                self.s.hex_lock = 0;
            }
            if ui.add(egui::Button::new(RichText::new("?").size(16.0)).selected(self.hex_guide).min_size(Vec2::new(34.0, 34.0))).on_hover_text("What the layouts and tunings are, with a picture of each").clicked() {
                self.hex_guide = !self.hex_guide;
            }
            ui.separator();
            self.pocket_scale_row(ui, false);
        });
        if self.hex_guide {
            self.hex_guide_window(ui.ctx());
        }
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::click_and_drag());
        self.hex_grid(ui, rect);
        self.hex_seen = Some(std::time::Instant::now());
    }

    /// The guide: each layout as a little patch of buttons (what every neighbour of the middle one
    /// is worth), and each tuning in plain words. Picking one from here sets it.
    fn hex_guide_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        egui::Window::new("Hex: layouts and tunings").open(&mut open).default_width(640.0).default_height(560.0).collapsible(false).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.label(RichText::new("An isomorphic keyboard: every interval is the same shape wherever you play it. Learn a chord or a scale once and it works in every key, just moved.").size(14.0));
                ui.add_space(6.0);
                ui.label(RichText::new("LAYOUTS: what each button next to another is worth").size(12.0).strong().color(text_dim()));
                let iv = |s: i32| -> String {
                    const N: [&str; 12] = ["octave", "semitone", "whole tone", "minor 3rd", "major 3rd", "4th", "tritone", "5th", "minor 6th", "major 6th", "minor 7th", "major 7th"];
                    let name = if s.abs() == 0 { "same" } else { N[(s.abs() % 12) as usize] };
                    format!("{}{name}", if s > 0 { "+" } else if s < 0 { "−" } else { "" })
                };
                let li_now = (self.s.hex_layout as usize).min(HEX_LAYOUTS.len() - 1);
                for (i, (name, up, ur, what)) in HEX_LAYOUTS.iter().enumerate() {
                    ui.horizontal(|ui| {
                        // the middle button and its six neighbours
                        let (r, _) = ui.allocate_exact_size(Vec2::new(200.0, 170.0), Sense::hover());
                        let p = ui.painter_at(r);
                        let c = r.center();
                        let (dx, dy) = (42.0f32, 30.0f32);
                        let nb: [(Vec2, i32); 6] = [
                            (Vec2::new(0.0, -2.0 * dy), *up),
                            (Vec2::new(0.0, 2.0 * dy), -*up),
                            (Vec2::new(dx * 1.5, -dy), *ur),
                            (Vec2::new(-dx * 1.5, dy), -*ur),
                            (Vec2::new(dx * 1.5, dy), *ur - *up),
                            (Vec2::new(-dx * 1.5, -dy), *up - *ur),
                        ];
                        p.circle_filled(c, 23.0, Color32::from_rgb(0xff, 0x8c, 0x2a));
                        p.text(c, Align2::CENTER_CENTER, "C", FontId::proportional(15.0), Color32::BLACK);
                        for (off, s) in nb {
                            let at = c + off;
                            p.circle_filled(at, 23.0, card_hi());
                            p.circle_stroke(at, 23.0, Stroke::new(1.0_f32, Color32::from_gray(90)));
                            let note = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"][((60 + s).rem_euclid(12)) as usize];
                            p.text(at - Vec2::new(0.0, 5.0), Align2::CENTER_CENTER, note, FontId::proportional(13.0), fg());
                            p.text(at + Vec2::new(0.0, 8.0), Align2::CENTER_CENTER, iv(s), FontId::proportional(9.0), text_dim());
                        }
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(*name).size(16.0).strong().color(if i == li_now { YOURS } else { fg() }));
                                if i != li_now && ui.small_button("Use it").on_hover_text("Switch to this layout").clicked() {
                                    self.pocket_release_all();
                                    self.s.hex_layout = i as u8;
                                }
                            });
                            ui.label(RichText::new(*what).size(13.0));
                            ui.label(RichText::new(format!("Up a column: {} · up-right: {}", iv(*up), iv(*ur))).size(12.0).color(text_dim()));
                        });
                    });
                    ui.separator();
                }
                ui.label(RichText::new("TUNINGS: how far apart the notes are").size(12.0).strong().color(text_dim()));
                ui.label(RichText::new("The first five keep twelve notes and nudge each one: the buttons stay the same, the sound gets sweeter in some keys. The \"equal\" ones split the octave into more steps than twelve: more buttons to an octave, notes between the piano's keys. The layouts keep their shapes (a fifth still a fifth).").size(13.0));
                ui.add_space(4.0);
                let ti_now = (self.s.hex_tuning as usize).min(HEX_TUNINGS.len() - 1);
                for (i, (name, _, what)) in HEX_TUNINGS.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(*name).size(14.0).strong().color(if i == ti_now { YOURS } else { fg() }));
                        if i != ti_now && ui.small_button("Use it").on_hover_text("Switch to this tuning").clicked() {
                            self.pocket_release_all();
                            self.s.hex_tuning = i as u8;
                        }
                    });
                    ui.label(RichText::new(*what).size(13.0));
                    ui.add_space(3.0);
                }
                ui.separator();
                ui.label(RichText::new("TIPS").size(12.0).strong().color(text_dim()));
                ui.label(RichText::new("All 12: every note, none picked out. Scale only: just the scale's notes play (no wrong notes). Root and scale light the notes; − / + moves the octave; S M L is the button size.").size(13.0));
            });
        });
        if !open {
            self.hex_guide = false;
        }
    }

    /// Play an equal-steps tuning: each button is a pitch, and a press borrows a free key near
    /// it (one not still ringing, if there is one), tunes that key to the pitch, then plays it.
    fn hex_play_steps(&mut self, ui: &egui::Ui, zones: &[(Rect, i32)], pitch_of: &dyn Fn(i32) -> f32) -> Vec<i32> {
        let mut now: Vec<i32> = Vec::new();
        for f in self.fingers(ui) {
            if let Some((_, s)) = zones.iter().find(|(r, _)| r.contains(f)) {
                if !now.contains(s) {
                    now.push(*s);
                }
            }
        }
        let was = std::mem::take(&mut self.hex_down);
        for (s, k) in &was {
            if now.contains(s) {
                self.hex_down.push((*s, *k));
            } else {
                self.send_note(*k, false);
                self.hex_freed[*k as usize] = Some(std::time::Instant::now());
            }
        }
        for s in now.iter().filter(|s| !was.iter().any(|w| w.0 == **s)) {
            let p = pitch_of(*s);
            let near = p.round().clamp(0.0, 127.0) as i32;
            let busy = |k: i32| self.hex_down.iter().any(|h| h.1 as i32 == k);
            let ringing = |k: i32| self.hex_freed[k as usize].is_some_and(|t| t.elapsed().as_secs_f32() < 2.0);
            // nearest first, alternately below and above
            let order = (0..128).flat_map(|d| [near - d, near + d]).filter(|k| (0..128).contains(k));
            let pick = order.clone().find(|&k| !busy(k) && !ringing(k)).or_else(|| order.clone().find(|&k| !busy(k)));
            if let Some(k) = pick {
                let _ = self.tx.send(Cmd::KeyTuneOne { key: k as u8, semis: p - k as f32 });
                self.send_note(k as u8, true);
                self.hex_down.push((*s, k as u8));
            }
        }
        if !now.is_empty() {
            ui.ctx().request_repaint();
        }
        now
    }

    /// Each frame: Hex's tuning to the sound while Hex is on screen, plain equal temperament
    /// once it's gone (so the other keyboards, and a MIDI keyboard, play in tune).
    pub(super) fn hex_tune_tick(&mut self) {
        let showing = self.hex_seen.is_some_and(|t| t.elapsed().as_secs_f32() < 0.4);
        let ti = (self.s.hex_tuning as usize).min(HEX_TUNINGS.len() - 1);
        let root = ROOTS[self.s.scale_root.min(ROOTS.len() - 1)].1 % 12;
        let want = (showing && !matches!(HEX_TUNINGS[ti].1, Tun::Equal)).then_some((ti as u8, root));
        if want != self.hex_tune_sent {
            // (buttons held in an equal-steps tuning let go: their keys are about to be retuned)
            for (_, k) in std::mem::take(&mut self.hex_down) {
                self.send_note(k, false);
            }
            let table = want.and_then(|(t, r)| HEX_TUNINGS[t as usize].1.table(r));
            let _ = self.tx.send(Cmd::KeyTune(table));
            self.hex_tune_sent = want;
        }
    }

    fn hex_grid(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let li = (self.s.hex_layout as usize).min(HEX_LAYOUTS.len() - 1);
        let (_, up, ur, _) = HEX_LAYOUTS[li];
        let edo = match HEX_TUNINGS[(self.s.hex_tuning as usize).min(HEX_TUNINGS.len() - 1)].1 {
            Tun::Edo(n) => Some(n),
            _ => None,
        };
        let (up, ur) = match edo {
            Some(n) => edo_steps(n, up, ur),
            None => (up, ur),
        };
        let d = SIZES[(self.s.hex_size as usize).min(SIZES.len() - 1)].1;
        // staggered columns: dx across, dy up a column, odd columns half a step lower
        // cells tile the area exactly (each finger lands in one); the buttons sit inside them
        let dx = d * 0.92;
        let dy = d;
        let ncol = ((rect.width() - d) / dx).floor().max(0.0) as i32 + 1;
        let nrow = ((rect.height() - dy * 0.5 - d) / dy).floor().max(0.0) as i32 + 1;
        let left = rect.left() + (rect.width() - ((ncol - 1) as f32 * dx + d)) / 2.0;
        let bottom = rect.bottom() - (rect.height() - (nrow as f32 * dy + dy * 0.5 - (dy - d))) / 2.0;
        let ri = self.s.scale_root.min(ROOTS.len() - 1);
        let mask = theory::scale_mask(ROOTS[ri].1 % 12, &SCALES[self.s.scale_idx.min(SCALES.len() - 1)]);
        let root_pc = ROOTS[ri].1 % 12;
        let _names = super::pocket_ui::pc_names(root_pc, SCALES[self.s.scale_idx.min(SCALES.len() - 1)].steps);
        let lock = self.s.hex_lock == 1;
        // h counts half-steps up a column; a cell sits where h ≡ c (mod 2), so the bottom of an
        // odd column is half a step up. note(c, h) = base + c·ur + (h − c)/2 · up
        // (an equal-steps tuning numbers its keys in steps from the root at middle C)
        // (an equal-steps tuning counts its buttons in steps from the root by middle C)
        let base = match edo {
            Some(n) => ((self.s.hex_base as f32 - 60.0 - root_pc as f32) * n as f32 / 12.0).round() as i32,
            None => self.s.hex_base as i32,
        };
        // a step's pitch (semitones, MIDI numbering)
        let pitch_of = |s: i32| -> f32 {
            match edo {
                Some(n) => 60.0 + root_pc as f32 + s as f32 * 12.0 / n as f32,
                None => s as f32,
            }
        };
        // a button's place in the twelve: (nearest pitch class, cents off it)
        let place = |s: i32| -> (u8, f32) {
            match edo {
                Some(n) => {
                    let c = s.rem_euclid(n) as f32 * 1200.0 / n as f32;
                    let iv = (c / 100.0).round();
                    (((root_pc as i32 + iv as i32).rem_euclid(12)) as u8, c - iv * 100.0)
                }
                None => ((s % 12) as u8, 0.0),
            }
        };
        let mut cells: Vec<(Rect, i32, bool)> = Vec::new();
        for c in 0..ncol {
            for k in 0..nrow {
                let h = 2 * k + (c & 1);
                let n = base + c * ur + (h - c) / 2 * up;
                if !(0.0..=127.0).contains(&pitch_of(n)) {
                    continue;
                }
                let cx = left + d / 2.0 + c as f32 * dx;
                let cy = bottom - d / 2.0 - h as f32 * dy / 2.0;
                let r = Rect::from_center_size(Pos2::new(cx, cy), Vec2::new(dx, dy));
                if r.top() < rect.top() - 1.0 {
                    continue;
                }
                let (pc, off) = place(n);
                // (in an equal-steps tuning, the scale's notes are the ones close to its twelve)
                let inside = mask & (1 << pc) != 0 && off.abs() < 20.0;
                cells.push((r, n, inside));
            }
        }
        let live = |c: &&(Rect, i32, bool)| c.2 || !lock;
        let pressed: Vec<i32> = match edo {
            None => {
                let zones: Vec<(Rect, u8)> = cells.iter().filter(live).map(|(r, n, _)| (*r, *n as u8)).collect();
                self.touch_play(ui, "hex", &zones).into_iter().map(|k| k as i32).collect()
            }
            Some(_) => {
                let zones: Vec<(Rect, i32)> = cells.iter().filter(live).map(|(r, n, _)| (*r, *n)).collect();
                self.hex_play_steps(ui, &zones, &pitch_of)
            }
        };
        let p = ui.painter_at(rect);
        for (r, n, inside) in &cells {
            if lock && !inside {
                continue;
            }
            let on = pressed.contains(n) || (edo.is_none() && self.held.iter().any(|h| h[(*n as usize) & 127] > 0));
            let c = r.center();
            let rad = dx.min(dy) * 0.47;
            let (fill, ink, edge) = if on {
                (YOURS, Color32::BLACK, YOURS)
            } else if !inside {
                (Color32::TRANSPARENT, Color32::from_gray(80), Color32::from_gray(50))
            } else {
                // coloured by what the note does in the key: home, rest, away, tension
                let col = super::pocket_ui::degree_colour(((place(*n).0 as i32 - root_pc as i32).rem_euclid(12)) as u8).1;
                (col, Color32::BLACK, col)
            };
            p.circle_filled(c, rad, fill);
            p.circle_stroke(c, rad, Stroke::new(1.5_f32, edge));
            let name = match edo {
                // ups and downs: the nearest of the twelve, with an arrow a step either side
                Some(es) => {
                    let (pc, off) = place(*n);
                    let step = 1200.0 / es as f32;
                    let arrows = (off.abs() / step).round() as usize;
                    let mark = if off > 0.0 { "↑" } else { "↓" };
                    let oct = (pitch_of(*n) + 0.25).div_euclid(12.0) as i32 - 1;
                    format!("{}{}{}", self.key_name(60 + pc, false), mark.repeat(arrows.min(3)), if pc == root_pc && arrows == 0 { oct.to_string() } else { String::new() })
                }
                None => self.key_name(*n as u8, true),
            };
            p.text(c, Align2::CENTER_CENTER, name, FontId::proportional((d * 0.26).clamp(12.0, 22.0)), ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_steps_layouts_keep_their_intervals() {
        // harmonic table (up a fifth, up-right a major third)
        assert_eq!(edo_steps(31, 7, 4), (18, 10)); // 31 equal: 697¢ fifth, 387¢ third
        assert_eq!(edo_steps(19, 7, 4), (11, 6)); // 19 equal: 695¢, 379¢
        assert_eq!(edo_steps(53, 7, 4), (31, 18)); // 53 equal: along the fifths, the Pythagorean third (408¢)
        // Wicki-Hayden (up a whole tone, up-right a fifth)
        assert_eq!(edo_steps(31, 2, 7), (5, 18));
        // 24 equal's twelve-note shapes only reach half its notes: a fifth and a quarter tone
        assert_eq!(edo_steps(24, 7, 4), (14, 9));
        assert_eq!(edo_steps(24, 2, 7), (4, 15));
        assert_eq!(edo_steps(12, 7, 4), (7, 4));
    }

    #[test]
    fn tuning_tables() {
        // just intonation on D: F♯ (the major third) 13.7¢ flat, D itself untouched
        let t = HEX_TUNINGS[1].1.table(2).unwrap();
        assert!((t[62]).abs() < 1e-6);
        assert!((t[66] + 0.137).abs() < 1e-3);
        // equal steps: plain to start with (keys are tuned as they're lent)
        assert!(HEX_TUNINGS[7].1.table(0).unwrap().iter().all(|x| *x == 0.0));
        assert!(HEX_TUNINGS[0].1.table(0).is_none());
    }
}
