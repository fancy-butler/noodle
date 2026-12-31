// Noodle — Pocket: the phone-sized Noodle. Big tabs of things to play with your fingers —
// keyboard, chord pads, the arpeggiator, the accordion, the stylophone — and the recorder,
// with the sound, the note and the chord you're playing up top. Opens by itself on phones;
// "Full Noodle" goes to the whole thing (and back from Setup).
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;
use std::collections::HashMap;

/// The instruments (things your fingers play), by their tab number: (tab, name, what it is)
pub(super) const SURFACES: [(u8, &str, &str); 10] = [
    (0, "Keys", "Piano keys, one or two rows"),
    (1, "Pads", "One finger, one chord"),
    (2, "Arp", "Keys that arpeggiate what you hold"),
    (3, "Accordion", "Treble buttons and Stradella basses"),
    (4, "Stylophone", "The metal strip and stylus"),
    (6, "Hex", "Same shape in every key (Lumatone)"),
    (9, "Wave", "Slide, press, wiggle (Seaboard)"),
    (10, "Harpejji", "Strings in tones, frets in semitones"),
    (11, "Omnichord", "Chord buttons and a strumplate"),
    (12, "Tombola", "Notes bounce in a spinning shape"),
];
/// Everything else, on the right of the bar: (tab, name)
const PLACES: [(u8, &str); 6] = [(13, "Synth"), (14, "Tracker"), (15, "Cozy"), (5, "Record"), (7, "Tunes"), (8, "Ear")];

fn surface_name(tab: u8) -> &'static str {
    SURFACES.iter().find(|s| s.0 == tab).map(|s| s.1).unwrap_or("Keys")
}

/// A little picture of each instrument, for its gallery card and the bar's button.
pub(super) fn surface_icon(p: &egui::Painter, r: Rect, tab: u8, on: bool) {
    let ink = if on { Color32::BLACK } else { Color32::from_gray(225) };
    let dim = if on { Color32::from_black_alpha(140) } else { Color32::from_gray(120) };
    let accent = if on { Color32::BLACK } else { YOURS };
    let s = r.width().min(r.height());
    let c = r.center();
    let r = Rect::from_center_size(c, Vec2::new(r.width().min(s * 1.6), s));
    match tab {
        0 | 2 => {
            // piano keys (the arp: with a rising run of dots above)
            let keys = if tab == 2 { Rect::from_min_max(Pos2::new(r.left(), r.center().y), r.max) } else { r };
            let w = keys.width() / 7.0;
            for i in 0..7 {
                let k = Rect::from_min_size(Pos2::new(keys.left() + i as f32 * w, keys.top()), Vec2::new(w - 1.0, keys.height()));
                p.rect_filled(k, 1.5, ink);
            }
            for i in [0, 1, 3, 4, 5] {
                let k = Rect::from_min_size(Pos2::new(keys.left() + (i as f32 + 0.68) * w, keys.top()), Vec2::new(w * 0.62, keys.height() * 0.6));
                p.rect_filled(k, 1.0, if on { YOURS } else { Color32::from_gray(30) });
            }
            if tab == 2 {
                for i in 0..5 {
                    let x = r.left() + w * (0.8 + i as f32 * 1.35);
                    let y = r.center().y - 4.0 - i as f32 * (r.height() * 0.08);
                    p.circle_filled(Pos2::new(x, y), (s * 0.06).max(2.0), accent);
                }
            }
        }
        1 => {
            let (cols, rows) = (4, 2);
            let w = r.width() / cols as f32;
            let h = r.height() / rows as f32;
            let tints = [YOURS, Color32::from_rgb(0x4f, 0xc8, 0xff), Color32::from_rgb(0x9a, 0xe6, 0x6e), Color32::from_rgb(0xc7, 0x8b, 0xff)];
            for y in 0..rows {
                for x in 0..cols {
                    let k = Rect::from_min_size(Pos2::new(r.left() + x as f32 * w, r.top() + y as f32 * h), Vec2::new(w, h)).shrink(2.0);
                    p.rect_filled(k, 3.0, if on { ink } else { tints[(x + y) % 4] });
                }
            }
        }
        3 => {
            // staggered rows of buttons
            let d = r.height() / 4.0;
            for row in 0..4 {
                let off = if row % 2 == 1 { d * 0.5 } else { 0.0 };
                let mut x = r.left() + d * 0.5 + off;
                while x < r.right() - d * 0.4 {
                    p.circle_filled(Pos2::new(x, r.top() + d * (row as f32 + 0.5)), d * 0.4, if row == 1 { accent } else { ink });
                    x += d;
                }
            }
        }
        4 => {
            // the strip and the stylus
            let strip = Rect::from_center_size(Pos2::new(c.x, c.y + s * 0.18), Vec2::new(r.width(), s * 0.3));
            p.rect_filled(strip, 2.0, Color32::from_gray(if on { 40 } else { 170 }));
            let n = 10;
            for i in 1..n {
                let x = strip.left() + strip.width() * i as f32 / n as f32;
                p.line_segment([Pos2::new(x, strip.top()), Pos2::new(x, strip.bottom())], Stroke::new(1.0_f32, dim));
            }
            p.line_segment([Pos2::new(c.x + s * 0.05, strip.center().y), Pos2::new(c.x + s * 0.45, r.top())], Stroke::new((s * 0.07).max(2.0), accent));
        }
        6 => {
            let d = r.height() / 3.2;
            let mut col = 0;
            let mut x = r.left() + d * 0.5;
            while x < r.right() - d * 0.3 {
                let off = if col % 2 == 1 { d * 0.5 } else { 0.0 };
                let mut y = r.bottom() - d * 0.5 - off;
                while y > r.top() + d * 0.3 {
                    p.circle_filled(Pos2::new(x, y), d * 0.42, if (col + (y as i32 / 7)) % 5 == 0 { accent } else { ink });
                    y -= d;
                }
                x += d * 0.9;
                col += 1;
            }
        }
        9 => {
            // a ribbon of keys with a bending line through it
            p.rect_filled(r.shrink2(Vec2::new(0.0, s * 0.12)), 4.0, if on { Color32::from_black_alpha(60) } else { Color32::from_gray(55) });
            let pts: Vec<Pos2> = (0..=30).map(|i| {
                let t = i as f32 / 30.0;
                Pos2::new(r.left() + t * r.width(), c.y + (t * 12.0).sin() * s * 0.18 * (1.0 - t * 0.5))
            }).collect();
            p.add(egui::Shape::line(pts, Stroke::new((s * 0.07).max(2.0), accent)));
        }
        10 => {
            // wood, strings, piano-coloured markers on the diagonal
            p.rect_filled(r, 3.0, if on { Color32::from_rgb(0xe8, 0xc2, 0x8a) } else { Color32::from_rgb(0xc9, 0x9a, 0x5e) });
            let ns = 8;
            let w = r.width() / ns as f32;
            let nf = 5;
            let h = r.height() / nf as f32;
            for i in 0..ns {
                for f in 0..nf {
                    let pc = (2 * i + f) % 12;
                    let black = matches!(pc, 1 | 3 | 6 | 8 | 10);
                    let t = Rect::from_center_size(Pos2::new(r.left() + (i as f32 + 0.55) * w, r.bottom() - (f as f32 + 0.5) * h), Vec2::new(w * 0.4, h * 0.45));
                    p.rect_filled(t, 0.0, if black { Color32::from_gray(25) } else { Color32::from_gray(245) });
                }
                let x = r.left() + (i as f32 + 0.2) * w;
                p.line_segment([Pos2::new(x, r.top()), Pos2::new(x, r.bottom())], Stroke::new(1.2_f32, Color32::from_gray(90)));
            }
        }
        12 => {
            // a spinning hexagon with balls in it
            let rr = r.height().min(r.width()) * 0.5;
            let pts: Vec<Pos2> = (0..6).map(|i| {
                let a = 0.3 + i as f32 * std::f32::consts::TAU / 6.0;
                c + Vec2::new(a.cos(), a.sin()) * rr
            }).collect();
            let mut cl = pts.clone();
            cl.push(pts[0]);
            p.add(egui::Shape::line(cl, Stroke::new(2.0_f32, ink)));
            for (i, (dx, dy)) in [(-0.3f32, 0.35f32), (0.15, 0.4), (0.35, 0.05), (-0.1, -0.15)].iter().enumerate() {
                p.circle_filled(c + Vec2::new(*dx, *dy) * rr, rr * 0.13, if i == 1 { accent } else { [Color32::from_rgb(0x4f, 0xc8, 0xff), Color32::from_rgb(0x9a, 0xe6, 0x6e), Color32::from_rgb(0xc7, 0x8b, 0xff), YOURS][i] });
            }
        }
        11 => {
            // chord buttons in rows, and the strumplate down the side
            let plate = Rect::from_min_max(Pos2::new(r.right() - r.width() * 0.22, r.top()), r.max);
            let grid = Rect::from_min_max(r.min, Pos2::new(plate.left() - 3.0, r.bottom()));
            let cols = [Color32::from_rgb(0xf2, 0xc1, 0x4e), Color32::from_rgb(0x6c, 0xb8, 0xf0), Color32::from_rgb(0xe8, 0x7a, 0x5a)];
            let bw = grid.width() / 5.0;
            let bh = grid.height() / 3.0;
            for row in 0..3 {
                for c in 0..5 {
                    let b = Rect::from_min_size(Pos2::new(grid.left() + c as f32 * bw, grid.top() + row as f32 * bh), Vec2::new(bw, bh)).shrink(1.5);
                    p.rect_filled(b, 2.0, if c == 2 && row == 0 { accent } else { ink });
                    p.rect_filled(Rect::from_min_size(b.min, Vec2::new(b.width(), (b.height() * 0.25).max(1.5))), 1.0, cols[row]);
                }
            }
            p.rect_filled(plate, 3.0, if on { Color32::from_black_alpha(140) } else { Color32::from_gray(60) });
            for i in 1..6 {
                let y = plate.top() + plate.height() * i as f32 / 6.0;
                p.line_segment([Pos2::new(plate.left() + 2.0, y), Pos2::new(plate.right() - 2.0, y)], Stroke::new(1.0_f32, if on { ink } else { Color32::from_gray(120) }));
            }
        }
        _ => {}
    }
}
const WHITE: [u8; 8] = [0, 2, 4, 5, 7, 9, 11, 12];
const KEYS12: [&str; 12] = ["C", "D♭", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];

const SHARPS12: [&str; 12] = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];

/// Note names for a scale: sharps or flats, whichever gives a seven-note scale each letter once
/// (D Freygish: E♭ and B♭, not D♯ and A♯); otherwise sharps in the sharp keys.
pub(super) fn pc_names(root: u8, steps: &[u8]) -> [&'static str; 12] {
    let once = |tab: &[&str; 12]| {
        let mut l: Vec<char> = steps.iter().filter_map(|s| tab[((root + s) % 12) as usize].chars().next()).collect();
        l.sort();
        l.dedup();
        l.len() == steps.len()
    };
    if steps.len() == 7 && once(&KEYS12) && !once(&SHARPS12) {
        KEYS12
    } else if steps.len() == 7 && once(&SHARPS12) && !once(&KEYS12) {
        SHARPS12
    } else if matches!(root % 12, 2 | 4 | 6 | 7 | 9 | 11) {
        SHARPS12
    } else {
        KEYS12
    }
}

pub(super) const NAMINGS: [(&str, &str); 5] = [
    ("C D E", "Letter names"),
    ("Do Re Mi", "Fixed do: C is always Do"),
    ("1 2 3", "Numbers from the scale's root (♭3, ♯4… for notes outside it)"),
    ("Sa Re Ga", "Indian sargam from the root (komal, tivra marked)"),
    ("Off", "No names on the keys"),
];

impl App {
    /// A note's name on a key, as the person likes them named (letters, do-re-mi, numbers from
    /// the root, sargam), with its octave when asked (or always on C, where `oct_on_c`).
    pub(super) fn key_name(&self, k: u8, oct_on_c: bool) -> String {
        let ri = self.s.scale_root.min(ROOTS.len() - 1);
        let root = ROOTS[ri].1 % 12;
        let pc = (k % 12) as usize;
        let iv = (12 + pc - root as usize) % 12;
        let name: String = match self.s.note_names {
            1 => ["Do", "Do♯", "Re", "Mi♭", "Mi", "Fa", "Fa♯", "Sol", "La♭", "La", "Si♭", "Si"][pc].into(),
            2 => ["1", "♭2", "2", "♭3", "3", "4", "♯4", "5", "♭6", "6", "♭7", "7"][iv].into(),
            3 => ["Sa", "re", "Re", "ga", "Ga", "Ma", "MA", "Pa", "dha", "Dha", "ni", "Ni"][iv].into(),
            4 => return String::new(),
            _ => pc_names(root, SCALES[self.s.scale_idx.min(SCALES.len() - 1)].steps)[pc].into(),
        };
        if self.s.note_oct || (oct_on_c && pc == 0 && self.s.note_names == 0) {
            format!("{name}{}", k as i32 / 12 - 1)
        } else {
            name
        }
    }

    /// The naming picker: a small row of choices, and octave numbers.
    pub(super) fn naming_row(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Names").size(13.0).color(text_dim()));
        let cur = self.s.note_names.min(NAMINGS.len() as u8 - 1);
        egui::ComboBox::from_id_salt("note_names").selected_text(RichText::new(NAMINGS[cur as usize].0).size(14.0)).width(96.0).show_ui(ui, |ui| {
            for (i, (n, tip)) in NAMINGS.iter().enumerate() {
                ui.selectable_value(&mut self.s.note_names, i as u8, *n).on_hover_text(*tip);
            }
        });
        if cur != 4 {
            ui.checkbox(&mut self.s.note_oct, "Octaves").on_hover_text("An octave number on every key (C4, D4…), not just on C");
        }
    }
}

/// What a scale degree does, by how far it is above the root: home (the root), rest (the 3rd and
/// 6th: home's relatives), away (the 2nd and 4th, and a ♭2: they lead off), tension (the 5th, the
/// 7ths and a ♯4: they pull back home). (key fill, button fill)
pub(super) fn degree_colour(iv: u8) -> (Color32, Color32, &'static str) {
    match iv % 12 {
        0 => (Color32::from_rgb(0xff, 0xc8, 0x8a), Color32::from_rgb(0xff, 0x8c, 0x2a), "Home"),
        3 | 4 | 8 | 9 => (Color32::from_rgb(0xf6, 0xe7, 0x9a), Color32::from_rgb(0xd8, 0xb8, 0x30), "Rest"),
        1 | 2 | 5 => (Color32::from_rgb(0xb4, 0xd4, 0xf4), Color32::from_rgb(0x3c, 0x86, 0xd8), "Away"),
        _ => (Color32::from_rgb(0xf4, 0xb4, 0xb8), Color32::from_rgb(0xd8, 0x44, 0x50), "Tension"),
    }
}

#[derive(Default)]
pub(super) struct Pocket {
    /// what each touch area is holding down now (so a slide moves the note, a lift ends it)
    down: HashMap<&'static str, Vec<u8>>,
    /// chord areas held (by area)
    pub(super) zdown: HashMap<&'static str, Vec<usize>>,
    sustain: bool,
    acc_was: bool,
    /// the MIDI card (Bluetooth, MIDI out, the computer) is open
    pub(super) midi_open: bool,
    /// the Shape screen (the synth in plain words) is open
    pub(super) shape_open: bool,
    /// the instrument gallery is open
    pub(super) gallery: bool,
}

impl App {
    /// Is Pocket the screen right now? Auto: on a phone-sized screen (Android).
    pub(super) fn pocket_on(&self, ctx: &egui::Context) -> bool {
        if self.stage == 2 {
            return true;
        }
        match self.s.pocket {
            1 => true,
            2 => false,
            _ => {
                if !cfg!(target_os = "android") {
                    return false;
                }
                // the screen's real width in density points (the density-free size): phones
                // are well under 1000 across even lying down, tablets well over
                let (w, native) = ctx.input(|i| (i.content_rect().width() * i.pixels_per_point(), i.viewport().native_pixels_per_point.unwrap_or(1.0)));
                w / native.max(0.5) < 1000.0
            }
        }
    }

    /// Fingers on the screen right now (their positions), and whether this screen is touch.
    pub(super) fn fingers(&self, ui: &egui::Ui) -> Vec<Pos2> {
        if self.touch_seen {
            self.touches.values().copied().collect()
        } else {
            // a mouse (testing on the desktop): the pointer, while pressed
            ui.input(|i| if i.pointer.primary_down() { i.pointer.interact_pos().into_iter().collect() } else { Vec::new() })
        }
    }

    /// Play whatever the fingers are on: `zones` are (area, note), earlier ones win (black keys
    /// over white). Notes start and stop as fingers land, slide and lift.
    pub(super) fn touch_play(&mut self, ui: &egui::Ui, id: &'static str, zones: &[(Rect, u8)]) -> Vec<u8> {
        let mut now: Vec<u8> = Vec::new();
        for f in self.fingers(ui) {
            if let Some((_, k)) = zones.iter().find(|(r, _)| r.contains(f)) {
                if !now.contains(k) {
                    now.push(*k);
                }
            }
        }
        let was = self.pocket.down.remove(id).unwrap_or_default();
        for k in was.iter().filter(|k| !now.contains(k)) {
            self.send_note(*k, false);
        }
        for k in now.iter().filter(|k| !was.contains(k)) {
            self.send_note(*k, true);
        }
        if !now.is_empty() {
            ui.ctx().request_repaint();
        }
        self.pocket.down.insert(id, now.clone());
        now
    }

    /// Like `touch_play`, but each area plays several notes (a chord); returns the areas held.
    pub(super) fn touch_chords(&mut self, ui: &egui::Ui, id: &'static str, zones: &[(Rect, Vec<u8>)]) -> Vec<usize> {
        let mut now: Vec<usize> = Vec::new();
        for f in self.fingers(ui) {
            if let Some(i) = zones.iter().position(|(r, _)| r.contains(f)) {
                if !now.contains(&i) {
                    now.push(i);
                }
            }
        }
        let was = self.pocket.zdown.remove(id).unwrap_or_default();
        for i in was.iter().filter(|i| !now.contains(i)) {
            for k in &zones.get(*i).map(|z| z.1.clone()).unwrap_or_default() {
                self.send_note(*k, false);
            }
        }
        for i in now.iter().filter(|i| !was.contains(i)) {
            for k in &zones[*i].1 {
                self.send_note(*k, true);
            }
        }
        if !now.is_empty() {
            ui.ctx().request_repaint();
        }
        self.pocket.zdown.insert(id, now.clone());
        now
    }

    /// Let go of everything a touch area holds (when its tab closes).
    pub(super) fn pocket_release_all(&mut self) {
        self.p.punch.store(0, Relaxed);
        let all: Vec<u8> = self.pocket.down.drain().flat_map(|(_, v)| v).collect();
        for k in all {
            self.send_note(k, false);
        }
        // (and Hex's borrowed keys, in an equal-steps tuning)
        for (_, k) in std::mem::take(&mut self.hex_down) {
            self.send_note(k, false);
        }
        // chord areas: everything they could have been holding, off
        if !self.pocket.zdown.is_empty() {
            self.pocket.zdown.clear();
            for k in 0..128u8 {
                self.send_note(k, false);
            }
        }
    }

    pub(super) fn pocket(&mut self, ctx: &egui::Context) {
        self.dock = None;
        // the accordion, full screen: none of Noodle round it (its own bar has ⛶ to come back)
        let acc_full = self.s.acc_full && self.s.pocket_tab == 3 && !self.pocket.gallery;
        // ---- the top: sound, note, chord, sustain, MIDI, the way out --------------------------
        if !acc_full {
        egui::TopBottomPanel::top("pocket_top").frame(egui::Frame::new().fill(panel()).inner_margin(egui::Margin::symmetric(8, 6))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if self.stage == 2 {
                    // the phone layout, full screen on a computer: the way back
                    if ui.add(egui::Button::new(RichText::new("✕").size(16.0)).min_size(Vec2::new(40.0, 34.0))).on_hover_text("Out of full screen (F11 / Ctrl+F cycles: normal → just play → phone layout)").clicked() {
                        self.set_stage(0, ui.ctx());
                    }
                }
                ui.label(RichText::new("NOODLE").size(18.0).color(Color32::from_rgb(0xff, 0x8c, 0x2a)).strong());
                let name = self.preset_name(self.s.main);
                if ui.add(egui::Button::new(RichText::new(format!("{name}  ▾")).size(16.0)).min_size(Vec2::new(170.0, 34.0))).on_hover_text("Pick a sound").clicked() {
                    self.browser = Some(false);
                }
                let so = self.pocket.shape_open;
                if ui.add(egui::Button::new(RichText::new("◑ Shape").size(15.0)).selected(so).min_size(Vec2::new(0.0, 34.0))).on_hover_text("The sound in plain words: Character, Movement, Pedals, Save as mine").clicked() {
                    self.pocket.shape_open = !so;
                    self.pocket.midi_open = false;
                }
                ui.separator();
                // the last note and the chord you're holding
                let held: Vec<u8> = (0..128u8).filter(|k| self.held.iter().any(|h| h[*k as usize] > 0)).collect();
                let last = self.bars.iter().rev().find(|b| b.src == src::LIVE).map(|b| theory::note_name_oct(b.key)).unwrap_or_else(|| "—".into());
                ui.vertical(|ui| {
                    ui.label(RichText::new("NOTE").size(9.0).color(text_dim()));
                    ui.label(RichText::new(last).size(17.0).strong());
                });
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("CHORD").size(9.0).color(text_dim()));
                    let c = crate::chord_id::name(&held).unwrap_or_else(|| "—".into());
                    ui.label(RichText::new(c).size(17.0).strong().color(Color32::from_rgb(0xd0, 0x7c, 0xff)));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.battery_badge(ui);
                    if ui.add(egui::Button::new(RichText::new("⛶ Full Noodle").size(13.0)).min_size(Vec2::new(0.0, 34.0))).on_hover_text("The whole app (Setup → Pocket brings this back)").clicked() {
                        self.pocket_release_all();
                        if self.acc_mode {
                            self.exit_accordion();
                        }
                        if self.stage == 2 {
                            // (the phone layout full screen on a computer: back to the whole app, windowed)
                            self.set_stage(0, ui.ctx());
                        }
                        self.s.pocket = 2;
                    }
                    // MIDI: what's playing Noodle, and where Noodle's notes go — tap for the card
                    let devs = self.devices.lock().map(|d| d.clone()).unwrap_or_default();
                    let mut txt = if devs.is_empty() { "MIDI".to_string() } else { devs[0].clone() };
                    if txt.chars().count() > 14 {
                        txt = txt.chars().take(13).collect::<String>() + "…";
                    }
                    let out = if let Some(n) = self.s.midi_out_to.strip_prefix("dev:") {
                        format!(" → {}", n.chars().take(10).collect::<String>())
                    } else if let Some((_, n)) = crate::link::parse_net(&self.s.midi_out_to) {
                        format!(" → 💻 {}", n.chars().take(10).collect::<String>())
                    } else {
                        String::new()
                    };
                    let dot = if devs.is_empty() && out.is_empty() { text_dim() } else { GOOD };
                    let label = RichText::new(format!("● {txt}{out}  ▾")).size(13.0).color(if self.pocket.midi_open { Color32::BLACK } else { dot });
                    let b = egui::Button::new(label).min_size(Vec2::new(0.0, 34.0)).fill(if self.pocket.midi_open { Color32::from_rgb(0xff, 0x8c, 0x2a) } else { card_hi() });
                    if ui.add(b).on_hover_text("MIDI: Bluetooth pads and keyboards, and sending what you play to other gear or your computer").clicked() {
                        self.pocket.midi_open = !self.pocket.midi_open;
                    }
                    let on = self.pocket.sustain;
                    if big_toggle(ui, on, "Sustain", Color32::from_rgb(0xe8, 0xb4, 0x3c), Vec2::new(96.0, 34.0)).on_hover_text("Hold the notes after you let go").clicked() {
                        self.pocket.sustain = !on;
                        let _ = self.tx.send(Cmd::Midi([0xB0, 64, if self.pocket.sustain { 127 } else { 0 }]));
                    }
                });
            });
        });
        }
        if self.pocket.shape_open {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin::same(12))).show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("Shape the sound");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new(RichText::new("Done").size(15.0)).min_size(Vec2::new(90.0, 36.0))).on_hover_text("Finished").clicked() {
                                self.pocket.shape_open = false;
                            }
                        });
                    });
                    self.shape_page(ui);
                });
            });
            return;
        }
        if self.pocket.midi_open {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin::same(12))).show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("MIDI");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new(RichText::new("Done").size(15.0)).min_size(Vec2::new(90.0, 36.0))).on_hover_text("Finished").clicked() {
                                self.pocket.midi_open = false;
                            }
                        });
                    });
                    ui.add_space(6.0);
                    self.midi_link(ui);
                });
            });
            return;
        }
        // ---- the tabs ------------------------------------------------------------------------
        if self.pocket.gallery {
            self.pocket_gallery(ctx);
            return;
        }
        if !acc_full {
            self.pocket_bar(ctx);
        }
        // the tab's own state, kept right whichever way we got here
        let tab = self.s.pocket_tab;
        // the scale picked here is the arp's mode for Mode chord / Mode run too
        if self.s.pocket_scale > 0 || self.p.arp_notes.load(Relaxed) > 0 {
            let ri = self.s.scale_root.min(ROOTS.len() - 1);
            let m = theory::scale_mask(ROOTS[ri].1 % 12, &SCALES[self.s.scale_idx.min(SCALES.len() - 1)]);
            self.p.scale_mask.store(m, Relaxed);
        }
        self.s.pads_on = tab == 1;
        if tab == 1 && !self.can_chord(self.s.main) {
            // a one-note-at-a-time sound got onto the pads (a quick slot, Recent…): swap it
            let to = self.chord_fallback();
            let was = self.preset_name(self.s.main);
            self.set_preset(false, to);
            self.notice(format!("{was} plays one note at a time — the pads need a sound that plays chords"), YOURS, 4.0);
        }
        // the arpeggiator belongs to the Arp tab: on the other tabs your fingers play plain notes
        let arp_want = tab == 2 && self.s.pocket_arp;
        if self.p.arp_on.load(Relaxed) != arp_want {
            self.p.arp_on.store(arp_want, Relaxed);
        }
        if tab == 3 && !self.acc_mode {
            self.enter_accordion();
            self.pocket.acc_was = true;
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin::symmetric(6, 4))).show(ctx, |ui| match tab {
            1 => self.pocket_pads(ui),
            2 => {
                self.pocket_arp(ui);
                ui.add_space(4.0);
                let rect = ui.available_rect_before_wrap();
                if self.s.pocket_scale > 0 {
                    self.pocket_scale_keys(ui, rect, 1);
                } else {
                    self.pocket_keys(ui, rect, 1);
                }
            }
            3 => {
                let rect = ui.available_rect_before_wrap();
                ui.allocate_rect(rect, Sense::hover());
                self.acc_screen(ui, rect);
            }
            4 => {
                self.stylo_pocket(ui);
            }
            6 => self.pocket_hex(ui),
            10 => self.pocket_harpejji(ui),
            11 => self.pocket_omnichord(ui),
            12 => self.tombola_view(ui, true),
            13 => self.pocket_synth(ui),
            14 => {
                egui::ScrollArea::both().show(ui, |ui| self.tracker_body(ui, true));
            }
            15 => {
                egui::ScrollArea::vertical().show(ui, |ui| self.cozy_screen(ui));
            }
            8 => {
                egui::ScrollArea::vertical().show(ui, |ui| self.ear_page(ui));
            }
            9 => self.pocket_wave(ui),
            7 => {
                // tunes: the library, the loaded tune on a staff with its transport, reading
                // music off a page (or a photo of one)
                ui.horizontal_wrapped(|ui| {
                    let b = |s: &str| egui::Button::new(RichText::new(s).size(15.0)).min_size(Vec2::new(0.0, 36.0));
                    if crate::platform::HAS_CAMERA && ui.add(b("📸 Scan music")).on_hover_text("Scan a page of sheet music (staff notation or jianpu) with the camera: hold steady and it takes the page itself; Noodle reads it into a tune you can play, arrange and practise").clicked() {
                        self.s.tunes_lib = true;
                        self.tunes_prac = false;
                        self.tune_tab = 1;
                        crate::pick::camera();
                self.notice("Opening the camera…".into(), YOURS, 3.0);
                    }
                    if ui.add(b("📄 Read a page (photo, scan, PDF)")).on_hover_text("Sheet music in staff notation or jianpu, from a photo, a scan or a PDF").clicked() {
                        self.s.tunes_lib = true;
                        self.tunes_prac = false;
                        self.tune_tab = 1;
                        crate::pick::request(crate::pick::Kind::JianpuPage, "A page of jianpu", "Page", &["pdf", "png", "jpg", "jpeg", "gif"], false);
                    }
                });
                self.tunes_page(ui);
            }
            5 => {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.punch_card(ui);
                    ui.add_space(6.0);
                    self.deck_card(ui);
                    ui.add_space(6.0);
                    self.groove_card(ui);
                    ui.add_space(6.0);
                    self.loop_card(ui);
                });
            }
            _ => {
                ui.horizontal_wrapped(|ui| self.pocket_oct_row(ui));
                if self.s.pocket_scale > 0 {
                    ui.horizontal_wrapped(|ui| self.pocket_scale_row(ui, true));
                }
                let rect = ui.available_rect_before_wrap();
                if self.s.pocket_scale > 0 {
                    self.pocket_scale_keys(ui, rect, self.s.pocket_rows);
                } else {
                    self.pocket_keys(ui, rect, self.s.pocket_rows);
                }
            }
        });
        if tab == 7 {
            // the library is a window pinned over the tab's area (as on the Tunes page)
            self.tunes_window(ctx);
        }
    }

    /// The arpeggiator's controls, as rows of big buttons.
    fn pocket_arp(&mut self, ui: &mut egui::Ui) {
        let col = Color32::from_rgb(0x4f, 0xc8, 0xff);
        let p = self.p.clone();
        let pick = |ui: &mut egui::Ui, on: bool, l: &str| ui.add(egui::Button::new(RichText::new(l).size(14.0)).selected(on).min_size(Vec2::new(0.0, 32.0))).on_hover_text(format!("Arpeggiator: {l}")).clicked();
        ui.horizontal_wrapped(|ui| {
            let on = self.s.pocket_arp;
            if big_toggle(ui, on, if on { "ARP ON" } else { "ARP OFF" }, col, Vec2::new(100.0, 32.0)).on_hover_text("The arpeggiator plays here, on the Arp tab only; the other tabs play plain notes").clicked() {
                self.s.pocket_arp = !on;
                p.arp_on.store(!on, Relaxed);
            }
            let l = p.arp_latch.load(Relaxed);
            if pick(ui, l, "Latch") {
                p.arp_latch.store(!l, Relaxed);
            }
            ui.separator();
            let m = p.arp_mode.load(Relaxed);
            for (i, n) in ["Up", "Down", "Up-Down", "Random", "Chord"].iter().enumerate() {
                if pick(ui, m == i as u8, n) {
                    p.arp_mode.store(i as u8, Relaxed);
                }
            }
            ui.separator();
            let nn = p.arp_notes.load(Relaxed);
            for (i, n) in ["Keys held", "Mode chord", "Mode run"].iter().enumerate() {
                if pick(ui, nn == i as u8, n) {
                    p.arp_notes.store(i as u8, Relaxed);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            let r = p.arp_rate.load(Relaxed);
            for (i, (n, _)) in crate::engine::ARP_RATES.iter().enumerate() {
                if pick(ui, r == i as u8, n) {
                    p.arp_rate.store(i as u8, Relaxed);
                }
            }
            ui.separator();
            ui.label(RichText::new("Octaves").size(14.0).color(text_dim()));
            let o = p.arp_oct.load(Relaxed);
            for i in 1..=4u8 {
                if pick(ui, o == i, &i.to_string()) {
                    p.arp_oct.store(i, Relaxed);
                }
            }
            ui.separator();
            ui.label(RichText::new("Gate").size(14.0).color(text_dim()));
            let mut g = p.arp_gate.get();
            if ui.add(egui::Slider::new(&mut g, 0.05..=1.0).show_value(false)).on_hover_text("How loud").changed() {
                p.arp_gate.set(g);
            }
            ui.separator();
            ui.label(RichText::new(format!("{:.0} bpm", p.bpm.get())).size(14.0));
            if pick(ui, false, "−") {
                p.bpm.set((p.bpm.get() - 5.0).max(40.0));
            }
            if pick(ui, false, "+") {
                p.bpm.set((p.bpm.get() + 5.0).min(260.0));
            }
        });
        let tip = if p.arp_notes.load(Relaxed) > 0 {
            "The arp plays on this tab only. Mode chord / Mode run use the scale picked on Keys → Scale notes."
        } else {
            "The arp plays on this tab only; the other tabs play plain notes."
        };
        ui.label(RichText::new(tip).size(11.5).color(text_dim()));
    }

    /// The bar under the header: the instrument you're playing (tap: all the instruments), the
    /// ones you played lately, and Record, Tunes and Ear.
    fn pocket_bar(&mut self, ctx: &egui::Context) {
        let orange = Color32::from_rgb(0xff, 0x8c, 0x2a);
        let cur = self.s.pocket_tab;
        let playing = SURFACES.iter().any(|s| s.0 == cur);
        // the instrument the big button shows: this one, or the last one played
        let inst = if playing { cur } else { self.s.pocket_recent.first().copied().filter(|t| SURFACES.iter().any(|s| s.0 == *t)).unwrap_or(0) };
        egui::TopBottomPanel::top("pocket_tabs").frame(egui::Frame::new().fill(panel()).inner_margin(egui::Margin { left: 6, right: 6, top: 0, bottom: 4 })).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let h = 38.0;
                // the instrument: a picture, its name, and a chevron
                let (r, resp) = ui.allocate_exact_size(Vec2::new(190.0, h), Sense::click());
                let p = ui.painter();
                p.rect_filled(r, 6.0, if playing { orange } else { card_hi() });
                surface_icon(p, Rect::from_min_size(r.min + Vec2::new(8.0, 7.0), Vec2::new(36.0, h - 14.0)), inst, playing);
                let ink = if playing { Color32::BLACK } else { fg() };
                p.text(Pos2::new(r.left() + 54.0, r.center().y), Align2::LEFT_CENTER, surface_name(inst), FontId::proportional(16.0), ink);
                let cx = r.right() - 18.0;
                let cy = r.center().y;
                p.add(egui::Shape::convex_polygon(vec![Pos2::new(cx - 6.0, cy - 3.0), Pos2::new(cx + 6.0, cy - 3.0), Pos2::new(cx, cy + 4.0)], ink, Stroke::NONE));
                if resp.on_hover_text("Choose what to play: keys, pads, accordion, stylophone, hex, wave, harpejji…").clicked() {
                    if playing {
                        self.pocket.gallery = true;
                    } else {
                        self.pocket_tab(inst);
                    }
                }
                // the instruments played lately, a tap away
                let recent: Vec<u8> = self.s.pocket_recent.iter().copied().filter(|t| *t != inst && SURFACES.iter().any(|s| s.0 == *t)).take(3).collect();
                for t in recent {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(44.0, h), Sense::click());
                    let p = ui.painter();
                    p.rect_filled(r, 6.0, bg());
                    surface_icon(p, r.shrink2(Vec2::new(7.0, 9.0)), t, false);
                    if resp.on_hover_text(surface_name(t)).clicked() {
                        self.pocket_tab(t);
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (t, name) in PLACES.iter().rev() {
                        let on = cur == *t;
                        let b = egui::Button::new(RichText::new(*name).size(15.0).color(if on { Color32::BLACK } else { fg() }))
                            .fill(if on { orange } else { card_hi() })
                            .min_size(Vec2::new(92.0, h));
                        if ui.add(b).on_hover_text("Go to this part of Noodle").clicked() && !on {
                            self.pocket_tab(*t);
                        }
                    }
                });
            });
        });
    }

    /// All the instruments, as big cards with a picture: tap one to play it.
    fn pocket_gallery(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin::same(10))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("What do you want to play?");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("Close").size(15.0)).min_size(Vec2::new(90.0, 36.0))).on_hover_text("Close").clicked() {
                        self.pocket.gallery = false;
                    }
                });
            });
            ui.add_space(6.0);
            let area = ui.available_rect_before_wrap();
            let cols = if area.width() > area.height() * 1.4 { 4 } else { 2 };
            let rows = SURFACES.len().div_ceil(cols);
            let gap = 8.0;
            let cw = (area.width() - gap * (cols - 1) as f32) / cols as f32;
            let ch = ((area.height() - gap * (rows - 1) as f32) / rows as f32).min(cw * 0.9);
            let mut pick = None;
            for (i, (t, name, blurb)) in SURFACES.iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(area.left() + (i % cols) as f32 * (cw + gap), area.top() + (i / cols) as f32 * (ch + gap)), Vec2::new(cw, ch));
                let resp = ui.interact(r, ui.id().with(("surf", i)), Sense::click());
                let on = self.s.pocket_tab == *t;
                let p = ui.painter();
                p.rect_filled(r, 10.0, if resp.hovered() { card_hi() } else { panel() });
                if on {
                    p.rect_stroke(r, 10.0, Stroke::new(2.5_f32, YOURS), egui::StrokeKind::Inside);
                }
                let text_h = 42.0;
                let pic = Rect::from_min_max(r.min + Vec2::new(14.0, 12.0), Pos2::new(r.right() - 14.0, r.bottom() - text_h - 6.0));
                surface_icon(p, pic, *t, false);
                p.text(Pos2::new(r.left() + 12.0, r.bottom() - text_h + 4.0), Align2::LEFT_TOP, *name, FontId::proportional(16.0), if on { YOURS } else { fg() });
                let g = p.layout(blurb.to_string(), FontId::proportional(11.5), text_dim(), r.width() - 24.0);
                p.galley(Pos2::new(r.left() + 12.0, r.bottom() - text_h + 23.0), g, text_dim());
                if resp.clicked() {
                    pick = Some(*t);
                }
            }
            if let Some(t) = pick {
                self.pocket.gallery = false;
                self.pocket_tab(t);
            }
        });
    }

    /// Can this sound play a chord? Not the stylophone or the mono leads, not a solo wind or a
    /// solo string, not drums or sound effects.
    pub(super) fn can_chord(&self, bp: (i32, i32)) -> bool {
        let (bank, prog) = bp;
        match bank {
            sounds::MY_BANK => self.s.my_sounds.get(prog as usize).map(|m| m.base).filter(|b| b.0 != sounds::MY_BANK).map(|b| self.can_chord(b)).unwrap_or(true),
            b if (sounds::SYNTH_BANK..sounds::FM_BANK).contains(&b) => crate::analog::BANKS.get((b - sounds::SYNTH_BANK) as usize).and_then(|k| k.get(prog as usize)).map(|p| !p.mono).unwrap_or(true),
            sounds::SAMPLE_BANK => !crate::sampler::name_is_mono(&self.preset_name(bp)),
            sounds::CHIP_BANK | sounds::FM_BANK => true,
            128 => false,
            // General MIDI: solo violin to contrabass, the reeds and pipes, bagpipe, fiddle and
            // shanai, and the percussion and effects can't
            _ => !matches!(prog, 40..=43 | 64..=79 | 109..=111 | 112..=127),
        }
    }

    /// A chord sound for the pads when they have none: the newest you've played, or a piano.
    fn chord_fallback(&self) -> (i32, i32) {
        self.s.recent.iter().copied().find(|bp| self.can_chord(*bp) && self.presets.iter().any(|p| (p.bank, p.prog) == *bp)).unwrap_or((0, 0))
    }

    fn pocket_tab(&mut self, t: u8) {
        // each instrument keeps its own sound: remember the one you're leaving's, bring back the
        // new one's (the pads only take a sound that plays chords)
        let old = self.s.pocket_tab;
        if old != t {
            if old == 4 {
                self.stylo_leave();
            }
            // the stylophone has its own voice on its own channel: it neither keeps nor sets yours
            if SURFACES.iter().any(|s| s.0 == old) && old != 4 {
                let m = self.s.main;
                self.s.surf_sound.retain(|s| s.0 != old);
                self.s.surf_sound.push((old, m.0, m.1));
            }
            if SURFACES.iter().any(|s| s.0 == t) && t != 4 {
                let mine = self.s.surf_sound.iter().find(|s| s.0 == t).map(|s| (s.1, s.2));
                // the omnichord's first time: a bell-ish sound like its strumplate
                let mine = mine.filter(|bp| !stylo_ui::is_stylo_voice(*bp));
                let mine = mine.or_else(|| if t == 11 { self.presets.iter().find(|p| p.name == "Crystal bells").map(|p| (p.bank, p.prog)) } else { None });
                let want = match mine {
                    Some(bp) if t != 1 || self.can_chord(bp) => Some(bp),
                    _ if t == 1 && !self.can_chord(self.s.main) => Some(self.chord_fallback()),
                    _ => None,
                };
                if let Some(bp) = want.filter(|bp| *bp != self.s.main) {
                    self.set_preset(false, bp);
                }
            }
        }
        // the recent list: the one you're leaving, then the one you're going to (newest first)
        for k in [self.s.pocket_tab, t] {
            if SURFACES.iter().any(|s| s.0 == k) {
                self.s.pocket_recent.retain(|r| *r != k);
                self.s.pocket_recent.insert(0, k);
                self.s.pocket_recent.truncate(6);
            }
        }
        self.pocket_release_all();
        if self.s.pocket_tab == 3 && self.acc_mode {
            self.exit_accordion();
        }
        self.s.pocket_tab = t;
    }

    fn pocket_oct_row(&mut self, ui: &mut egui::Ui) {
        let b = |s: &str| egui::Button::new(RichText::new(s).size(18.0)).min_size(Vec2::new(46.0, 34.0));
        if ui.add(b("−")).on_hover_text("Down an octave").clicked() {
            self.s.pocket_base = self.s.pocket_base.saturating_sub(12).max(24);
        }
        ui.label(RichText::new(theory::note_name_oct(self.s.pocket_base)).size(18.0).strong());
        if ui.add(b("+")).on_hover_text("Up an octave").clicked() {
            self.s.pocket_base = (self.s.pocket_base + 12).min(96);
        }
        ui.separator();
        for (r, l) in [(1u8, "One row"), (2, "Two rows")] {
            if ui.add(egui::Button::new(RichText::new(l).size(14.0)).selected(self.s.pocket_rows == r).min_size(Vec2::new(0.0, 34.0))).on_hover_text("One row of keys, or two (two octaves at once)").clicked() {
                self.s.pocket_rows = r;
            }
        }
        ui.separator();
        // all the keys, or only the scale's notes (or the chords built on them) — accompaniment in any mode
        for (v, l) in [(0u8, "All keys"), (1, "Scale notes"), (2, "Scale chords")] {
            if ui.add(egui::Button::new(RichText::new(l).size(14.0)).selected(self.s.pocket_scale == v).min_size(Vec2::new(0.0, 34.0))).on_hover_text("Every key, only the scale's notes, or a chord on each note of the scale").clicked() && self.s.pocket_scale != v {
                self.pocket_release_all();
                self.s.pocket_scale = v;
            }
        }
        if self.s.pocket_scale == 0 {
            ui.separator();
            self.naming_row(ui);
        }
        if self.s.pocket_scale > 0 {
            ui.separator();
            for (v, l) in [(0u8, "🎹 Keys"), (1, "◯ Buttons")] {
                if ui.add(egui::Button::new(RichText::new(l).size(14.0)).selected(self.s.pocket_scale_look == v).min_size(Vec2::new(0.0, 34.0))).on_hover_text("Show the scale as piano keys or as round buttons").clicked() && self.s.pocket_scale_look != v {
                    self.pocket_release_all();
                    self.s.pocket_scale_look = v;
                }
            }
        }
    }

    pub(super) fn pocket_scale_row(&mut self, ui: &mut egui::Ui, notes: bool) {
        ui.label(RichText::new("Root").size(14.0).color(text_dim()));
        let ri = self.s.scale_root.min(ROOTS.len() - 1);
        egui::ComboBox::from_id_salt("pk_root").selected_text(RichText::new(ROOTS[ri].0).size(16.0)).width(60.0).show_ui(ui, |ui| {
            for (i, r) in ROOTS.iter().enumerate() {
                ui.selectable_value(&mut self.s.scale_root, i, RichText::new(r.0).size(16.0));
            }
        });
        let si = self.s.scale_idx.min(SCALES.len() - 1);
        egui::ComboBox::from_id_salt("pk_scale").selected_text(RichText::new(SCALES[si].name).size(16.0)).width(200.0).height(460.0).show_ui(ui, |ui| {
            let mut group = "";
            for (i, sc) in SCALES.iter().enumerate() {
                if sc.group != group {
                    group = sc.group;
                    ui.label(RichText::new(group).size(12.0).strong().color(text_dim()));
                }
                let label = if sc.aka.is_empty() { sc.name.to_string() } else { format!("{} · {}", sc.name, sc.aka.split(',').next().unwrap_or("").trim()) };
                ui.selectable_value(&mut self.s.scale_idx, i, RichText::new(label).size(15.0));
            }
        });
        let sc = &SCALES[si];
        let tab = pc_names(ROOTS[ri].1 % 12, sc.steps);
        let names: Vec<&str> = sc.steps.iter().map(|s| tab[((ROOTS[ri].1 + s) % 12) as usize]).collect();
        if notes {
            ui.label(RichText::new(names.join(" ")).size(13.0).color(text_dim()));
        }
        if self.s.pocket_scale > 0 && notes {
            ui.separator();
            for iv in [0u8, 4, 2, 7] {
                let (_, c, l) = degree_colour(iv);
                ui.label(RichText::new("●").color(c));
                ui.label(RichText::new(l).size(13.0).color(text_dim()));
            }
        }
        ui.separator();
        self.naming_row(ui);
    }

    /// Only the scale's notes, as big even keys — every key fits the mode, so anything you
    /// touch goes with the tune. "Scale chords": each key plays the chord the scale builds on
    /// that note (stacked thirds inside the scale: in D minor, D → Dm, E → E°, F → F…).
    fn pocket_scale_keys(&mut self, ui: &mut egui::Ui, rect: Rect, rows: u8) {
        ui.allocate_rect(rect, Sense::click_and_drag());
        let ri = self.s.scale_root.min(ROOTS.len() - 1);
        let sc = &SCALES[self.s.scale_idx.min(SCALES.len() - 1)];
        let root = ROOTS[ri].1 % 12;
        let steps: Vec<u8> = sc.steps.iter().map(|s| s % 12).collect();
        let n = steps.len().max(1);
        // the scale's notes upward from the root nearest the base note
        let start = (self.s.pocket_base / 12) * 12 + root;
        let note_at = |i: usize| -> u8 { (start as usize + 12 * (i / n) + steps[i % n] as usize).min(127) as u8 };
        let chords = self.s.pocket_scale == 2;
        let buttons = self.s.pocket_scale_look == 1;
        let rows = rows.clamp(1, 2) as usize;
        let gap = 6.0;
        let mut zones: Vec<(Rect, Vec<u8>)> = Vec::new();
        let mut info: Vec<(usize, u8)> = Vec::new();
        let mut rh = (rect.height() - gap * (rows as f32 - 1.0)) / rows as f32;
        if buttons {
            // round buttons, as big as fit: rows of them (staggered, like a button box), lowest
            // notes at the bottom left, going up along each row and then up a row
            let target = if chords { 104.0 } else { 88.0 };
            let nrows = ((rect.height() / target).floor() as usize).max(1);
            let d = (rect.height() / nrows as f32).min(rect.width() / 5.5);
            let per = (((rect.width() - d * 0.5) / d).floor() as usize).max(4);
            let spare = rect.width() - d * 0.5 - per as f32 * d;
            for row in 0..nrows {
                let top = rect.bottom() - (row + 1) as f32 * d;
                let off = spare / 2.0 + if row % 2 == 1 { d * 0.5 } else { 0.0 };
                for c in 0..per {
                    let i = row * per + c;
                    let k = note_at(i);
                    let r = Rect::from_min_size(Pos2::new(rect.left() + off + c as f32 * d, top), Vec2::splat(d)).shrink(d * 0.05);
                    let notes = if chords { vec![k, note_at(i + 2), note_at(i + 4)] } else { vec![k] };
                    zones.push((r, notes));
                    info.push((i % n, k));
                }
            }
            rh = d;
        } else {
            let per = ((rect.width() / if chords { 88.0 } else { 64.0 }).floor() as usize).clamp(5, 16);
            for row in 0..rows {
                let top = rect.top() + (rows - 1 - row) as f32 * (rh + gap);
                let w = rect.width() / per as f32;
                for c in 0..per {
                    let i = row * per + c;
                    let k = note_at(i);
                    let r = Rect::from_min_size(Pos2::new(rect.left() + c as f32 * w, top), Vec2::new(w - 3.0, rh));
                    let notes = if chords { vec![k, note_at(i + 2), note_at(i + 4)] } else { vec![k] };
                    zones.push((r, notes));
                    info.push((i % n, k));
                }
            }
        }
        let held = self.touch_chords(ui, "scale", &zones);
        let p = ui.painter_at(rect);
        const DEG: [&str; 12] = ["1", "♭2", "2", "♭3", "3", "4", "♯4", "5", "♭6", "6", "♭7", "7"];
        for (zi, ((r, notes), (deg, k))) in zones.iter().zip(&info).enumerate() {
            let on = held.contains(&zi);
            let is_root = *deg == 0;
            let orange = Color32::from_rgb(0xff, 0x8c, 0x2a);
            let ink = if buttons {
                // a round button: shadow, cap, sheen; the root in orange
                let c = r.center();
                let rad = r.width().min(r.height()) * 0.5;
                let iv = steps[*deg] % 12;
                let fill = if on { YOURS } else { degree_colour(iv).1 };
                p.circle_filled(c + Vec2::new(0.0, rad * 0.06), rad, Color32::from_black_alpha(110));
                p.circle_filled(c, rad, fill);
                p.circle_stroke(c, rad, Stroke::new(1.5_f32, Color32::from_black_alpha(90)));
                p.circle_filled(c - Vec2::new(rad * 0.3, rad * 0.35), rad * 0.22, Color32::from_white_alpha(30));
                Color32::BLACK
            } else {
                // a piano key: ivory, square at the top, rounded at the front; the root marked orange
                let iv = steps[*deg] % 12;
                let fill = if on { YOURS } else { degree_colour(iv).0 };
                p.rect_filled(*r, egui::CornerRadius { nw: 0, ne: 0, sw: 8, se: 8 }, fill);
                p.rect_stroke(*r, egui::CornerRadius { nw: 0, ne: 0, sw: 8, se: 8 }, Stroke::new(1.0_f32, Color32::from_gray(60)), egui::StrokeKind::Inside);
                if is_root && !on {
                    p.rect_filled(Rect::from_min_size(r.min, Vec2::new(r.width(), (rh * 0.06).max(6.0))), 0.0, orange);
                }
                Color32::from_rgb(0x20, 0x22, 0x28)
            };
            let big = if chords { crate::chord_id::name(notes).unwrap_or_else(|| KEYS12[(k % 12) as usize].into()) } else { KEYS12[(k % 12) as usize].to_string() };
            let fs = (rh * 0.22).min(r.width() * 0.4 * if big.chars().count() > 2 { 2.4 / big.chars().count() as f32 } else { 1.0 }).clamp(12.0, 34.0);
            p.text(r.center() - Vec2::new(0.0, rh * 0.06), Align2::CENTER_CENTER, big, FontId::proportional(fs), ink);
            let iv = (steps[*deg] as usize) % 12;
            let nm = self.key_name(*k, true);
            let txt = if self.s.note_names == 2 { nm } else if nm.is_empty() { DEG[iv].to_string() } else { format!("{}  ·  {}", DEG[iv], nm) };
            p.text(Pos2::new(r.center().x, r.bottom() - rh * 0.12), Align2::CENTER_CENTER, txt, FontId::proportional((rh * 0.09).clamp(10.0, 15.0)), ink.gamma_multiply(0.7));
        }
    }

    /// A keyboard to play with fingers: one row, or two (the top an octave up).
    pub(super) fn pocket_keys(&mut self, ui: &mut egui::Ui, rect: Rect, rows: u8) {
        ui.allocate_rect(rect, Sense::click_and_drag());
        let rows = rows.clamp(1, 2) as usize;
        let gap = 6.0;
        let rh = (rect.height() - gap * (rows as f32 - 1.0)) / rows as f32;
        // ~56 points a white key: a finger's width
        let nwhite = ((rect.width() / 56.0).floor() as usize).clamp(7, 22);
        let mut zones: Vec<(Rect, u8)> = Vec::new();
        let mut draws: Vec<(Rect, u8, bool)> = Vec::new();
        for row in 0..rows {
            // the bottom row is the base octave; the top one an octave higher
            let top = rect.top() + (rows - 1 - row) as f32 * (rh + gap);
            let r = Rect::from_min_size(Pos2::new(rect.left(), top), Vec2::new(rect.width(), rh));
            let base = self.s.pocket_base + 12 * row as u8;
            let ww = r.width() / nwhite as f32;
            let mut whites: Vec<(Rect, u8)> = Vec::new();
            let mut blacks: Vec<(Rect, u8)> = Vec::new();
            let mut k = base;
            for i in 0..nwhite {
                while is_black_key(k) {
                    k += 1;
                }
                let wr = Rect::from_min_size(Pos2::new(r.left() + i as f32 * ww, r.top()), Vec2::new(ww - 2.0, r.height()));
                whites.push((wr, k));
                if i + 1 < nwhite && k < 127 && is_black_key(k + 1) {
                    let bw = ww * 0.62;
                    blacks.push((Rect::from_min_size(Pos2::new(wr.right() - bw / 2.0 + 1.0, r.top()), Vec2::new(bw, r.height() * 0.6)), k + 1));
                }
                k += 1;
            }
            zones.extend(blacks.iter().copied());
            zones.extend(whites.iter().copied());
            draws.extend(whites.into_iter().map(|(r, k)| (r, k, false)));
            draws.extend(blacks.into_iter().map(|(r, k)| (r, k, true)));
        }
        let pressed = self.touch_play(ui, "keys", &zones);
        let p = ui.painter_at(rect);
        // the scale's notes (when one is on): a band along the bottom of each
        let mask = if self.scale_on { self.scale_mask() } else { 0 };
        for (r, k, black) in draws {
            let on = pressed.contains(&k) || self.held[0][k as usize] > 0 || self.held[1][k as usize] > 0 || self.held[2][k as usize] > 0;
            let (fill, ink) = match (black, on) {
                (false, false) => (Color32::from_rgb(0xf4, 0xf1, 0xea), Color32::from_gray(90)),
                (true, false) => (Color32::from_rgb(0x1a, 0x1a, 0x1e), Color32::from_gray(160)),
                (_, true) => (YOURS, Color32::BLACK),
            };
            p.rect_filled(r, 6.0, fill);
            if mask & (1 << (k % 12)) != 0 && !on {
                let band = Rect::from_min_max(Pos2::new(r.left() + 3.0, r.bottom() - (if black { 10.0 } else { 8.0 }) - 2.0), Pos2::new(r.right() - 3.0, r.bottom() - 3.0));
                let root = self.s.scale_root as u8 % 12 == k % 12;
                p.rect_filled(band, 3.0, if root { Color32::from_rgb(0xff, 0x8c, 0x2a) } else { Color32::from_rgb(0xe8, 0xb8, 0x6a) });
            }
            if !black {
                p.rect_stroke(r, 6.0, Stroke::new(1.0_f32, Color32::from_gray(60)), StrokeKind::Inside);
                if k % 12 == 0 || r.width() > 40.0 {
                    p.text(r.center_bottom() - Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, self.key_name(k, true), FontId::proportional(13.0), ink);
                }
            }
        }
    }

    /// Chord pads, big: the key's chords (or a genre's progression), held to sound, rolled
    /// up when "Broken chords" is on, arpeggiated when the arp is on.
    fn pocket_pads(&mut self, ui: &mut egui::Ui) {
        let purple = Color32::from_rgb(0xd0, 0x7c, 0xff);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Key").size(14.0).color(text_dim()));
            egui::ComboBox::from_id_salt("pk_key").selected_text(RichText::new(KEYS12[self.s.pads_key as usize % 12]).size(16.0)).width(60.0).show_ui(ui, |ui| {
                for (i, n) in KEYS12.iter().enumerate() {
                    ui.selectable_value(&mut self.s.pads_key, i as u8, RichText::new(*n).size(16.0));
                }
            });
            for (m, l) in [(false, "Major"), (true, "Minor")] {
                if ui.add(egui::Button::new(RichText::new(l).size(15.0)).selected(self.s.pads_src == 0 && self.s.pads_minor == m).min_size(Vec2::new(0.0, 34.0))).on_hover_text("Major or minor chords on the pads").clicked() {
                    self.s.pads_minor = m;
                    self.s.pads_src = 0;
                }
            }
            if ui.add(egui::Button::new(RichText::new("7ths").size(15.0)).selected(self.s.pads_sevenths).min_size(Vec2::new(0.0, 34.0))).on_hover_text("Add the 7th to each chord").clicked() {
                self.s.pads_sevenths = !self.s.pads_sevenths;
            }
            ui.separator();
            let broken = self.s.pads_strum > 0;
            if big_toggle(ui, broken, "Broken chords", purple, Vec2::new(130.0, 34.0)).on_hover_text("Roll each chord up, a note at a time, instead of all at once").clicked() {
                self.s.pads_strum = if broken { 0 } else { 45 };
            }
            ui.separator();
            ui.label(RichText::new("Octave").size(14.0).color(text_dim()));
            for (z, l) in [(36u8, "low"), (48, "mid"), (60, "high"), (pads_ui::PADS_NO_KEYS, "keys off")] {
                if ui.add(egui::Button::new(RichText::new(l).size(14.0)).selected(self.s.pads_zone == z).min_size(Vec2::new(0.0, 34.0))).on_hover_text("Which keys on a connected keyboard play the pads (keys off: every key plays its own note)").clicked() {
                    self.s.pads_zone = z;
                }
            }
        });
        self.p.pads_strum.store(self.s.pads_strum, Relaxed);
        ui.add_space(6.0);
        let pads = self.pad_chords();
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::click_and_drag());
        let gap = 8.0;
        let (cols, rows) = (4, 2);
        let pw = (rect.width() - gap * (cols as f32 - 1.0)) / cols as f32;
        let ph = (rect.height() - gap) / rows as f32;
        let zone = self.s.pads_zone;
        let zones: Vec<(Rect, u8)> = (0..8)
            .map(|i| {
                let (c, r) = (i % cols, i / cols);
                (Rect::from_min_size(Pos2::new(rect.left() + c as f32 * (pw + gap), rect.top() + r as f32 * (ph + gap)), Vec2::new(pw, ph)), zone + WHITE[i])
            })
            .collect();
        let pressed = self.touch_play(ui, "pads", &zones);
        let p = ui.painter_at(rect.expand(2.0));
        for (i, (r, k)) in zones.iter().enumerate() {
            let lit = pressed.contains(k) || self.cpads.lit[i];
            p.rect_filled(*r, 14.0, if lit { purple } else { Color32::from_rgb(0x3a, 0x2c, 0x44) });
            p.rect_stroke(*r, 14.0, Stroke::new(1.5_f32, purple.gamma_multiply(if lit { 1.0 } else { 0.5 })), StrokeKind::Inside);
            let ink = if lit { Color32::BLACK } else { Color32::from_rgb(0xf0, 0xe0, 0xf6) };
            if let Some((name, num, _)) = pads.get(i) {
                p.text(r.center() - Vec2::new(0.0, ph * 0.08), Align2::CENTER_CENTER, name, FontId::proportional((ph * 0.32).clamp(18.0, 44.0)), ink);
                p.text(Pos2::new(r.center().x, r.bottom() - ph * 0.16), Align2::CENTER_CENTER, num, FontId::proportional((ph * 0.15).clamp(11.0, 20.0)), ink.gamma_multiply(0.7));
            }
        }
    }
}

fn is_black_key(k: u8) -> bool {
    matches!(k % 12, 1 | 3 | 6 | 8 | 10)
}

/// The touch instruments the desktop's Touch view offers (Pocket's tab numbers).
const DESK_SURFACES: [u8; 6] = [6, 9, 10, 11, 12, 4];

impl App {
    /// The desktop's Touch view: Pocket's touch instruments (Hex, Wave, Harpejji, Omnichord,
    /// Tombola, Stylophone) filling the window, with their pictures to switch between them.
    pub(super) fn desk_touch(&mut self, ui: &mut egui::Ui) {
        let cur = if DESK_SURFACES.contains(&self.s.desk_surface) { self.s.desk_surface } else { 6 };
        // (just play: no picker row, all the room to the surface)
        if self.stage != 1 {
        ui.horizontal(|ui| {
            for t in DESK_SURFACES {
                let on = t == cur;
                let (r, resp) = ui.allocate_exact_size(Vec2::new(150.0, 40.0), Sense::click());
                let p = ui.painter();
                p.rect_filled(r, 6.0, if on { Color32::from_rgb(0xff, 0x8c, 0x2a) } else { card_hi() });
                surface_icon(p, Rect::from_min_size(r.min + Vec2::new(8.0, 7.0), Vec2::new(36.0, 26.0)), t, on);
                p.text(Pos2::new(r.left() + 52.0, r.center().y), Align2::LEFT_CENTER, surface_name(t), FontId::proportional(15.0), if on { Color32::BLACK } else { fg() });
                let tip = SURFACES.iter().find(|s| s.0 == t).map(|s| s.2).unwrap_or("");
                if resp.on_hover_text(tip).clicked() && !on {
                    self.pocket_release_all();
                    if cur == 4 {
                        self.stylo_leave();
                    }
                    self.s.desk_surface = t;
                }
            }
            if cfg!(windows) {
                ui.add_space(8.0);
                if ui.button(RichText::new("✋ Chords with 3+ fingers").size(13.0)).on_hover_text("Windows 11 takes three- and four-finger touches for itself (they switch or minimise windows), so chords can throw Noodle off the screen. This opens Settings › Bluetooth & devices › Touch: switch off \"Three- and four-finger touch gestures\" and every finger plays.").clicked() {
                    crate::platform::open_touch_settings();
                }
            }
        });
        ui.add_space(4.0);
        }
        match cur {
            9 => self.pocket_wave(ui),
            10 => self.pocket_harpejji(ui),
            11 => self.pocket_omnichord(ui),
            12 => self.tombola_view(ui, true),
            4 => self.stylo_pocket(ui),
            _ => self.pocket_hex(ui),
        }
    }

    /// Phone mode's Synth tab: the four knobs and the synth on top, then the devices you've put
    /// in (chips to add or take them out), one above the other, scrolling.
    pub(super) fn pocket_synth(&mut self, ui: &mut egui::Ui) {
        // a device opened on a page of its own (↗ on its faceplate)
        if self.s.pocket_solo != 255 {
            let id = self.s.pocket_solo;
            let mut back = false;
            ui.horizontal(|ui| {
                back = ui.add(egui::Button::new(RichText::new("← Rack").size(15.0)).min_size(Vec2::new(0.0, 36.0))).on_hover_text("Back to all the devices").clicked();
                let name = POP_NAMES.with(|n| n.borrow().get(&id).cloned()).unwrap_or_default();
                let title: String = name.split_whitespace().map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_string() + &c.as_str().to_lowercase()).unwrap_or_default() }).collect::<Vec<_>>().join(" ");
                ui.label(RichText::new(title).size(17.0).strong());
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let was = RACK.with(|r| r.replace(true));
                POP_IN_WINDOW.with(|w| w.set(true));
                let prev = POP_DEV.with(|d| d.replace(Some(id)));
                self.rack_device_draw(ui, id);
                POP_DEV.with(|d| d.set(prev));
                POP_IN_WINDOW.with(|w| w.set(false));
                RACK.with(|r| r.set(was));
            });
            if back {
                self.s.pocket_solo = 255;
            }
            return;
        }
        // which devices are in (the same switches as the desktop's Panels menu)
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Add:").size(13.0).color(text_dim()));
            let chips: [(&str, u8, &str); 14] = [
                ("Mixer", 20, "A fader for each part, and EQ on the whole mix"),
                ("Drums", 3, "A drum machine, with odds, repeats and pitch per step"),
                ("Bass", 12, "A bass line that follows your chords"),
                ("Arp", 4, "Arpeggiator"),
                ("Looper", 2, "Records what you play, round and round"),
                ("Grains", 14, "Granular clouds from your sound"),
                ("Orb", 15, "A spinning modulator"),
                ("Flex", 17, "Wire LFOs, the wheel, breath… to any knob"),
                ("Tombola", 18, "Notes bounce in a spinning shape"),
                ("Lo-fi tape", 8, "Wow, flutter and hiss"),
                ("XY pad", 6, "Two effects on one finger"),
                ("Tracker", 7, "Steps down the screen, like a tracker"),
                ("Groove", 11, "Tempo, transport and the punch-in pads"),
                ("Controller", 21, "Your controller drawn, lit as you use it"),
            ];
            for (name, id, tip) in chips {
                let flag = match id {
                    3 => &mut self.s.show_drums,
                    12 => &mut self.s.show_bass,
                    4 => &mut self.s.show_arp,
                    2 => &mut self.s.show_loop,
                    14 => &mut self.s.show_grain,
                    15 => &mut self.s.show_orb,
                    17 => &mut self.s.show_flex,
                    18 => &mut self.s.show_tombola,
                    8 => &mut self.s.show_tape,
                    6 => &mut self.s.show_xy,
                    7 => &mut self.s.show_tracker,
                    20 => &mut self.s.show_mixer,
                    21 => &mut self.s.show_ctl,
                    _ => &mut self.s.show_groove,
                };
                let on = *flag;
                if ui.add(egui::Button::new(RichText::new(name).size(13.0)).selected(on).min_size(Vec2::new(0.0, 30.0))).on_hover_text(tip).clicked() {
                    *flag = !on;
                }
            }
        });
        let ids: Vec<u8> = [
            (self.s.show_groove, 11u8),
            (self.s.show_drums, 3),
            (self.s.show_bass, 12),
            (self.s.show_arp, 4),
            (self.s.show_loop, 2),
            (true, 0),
            (self.s.show_grain, 14),
            (self.s.show_orb, 15),
            (self.s.show_flex, 17),
            (self.s.show_tombola, 18),
            (self.s.show_tape, 8),
            (self.s.show_xy, 6),
            (self.s.show_tracker, 7),
            (self.s.show_mixer, 20),
            (self.s.show_ctl, 21),
        ]
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, id)| *id)
        .collect();
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            RACK.with(|r| r.set(true));
            KNOB_SCALE.with(|c| c.set(1.0));
            CARD_FILL.with(|c| c.set((ui.available_width() - 22.0).max(0.0)));
            ui.spacing_mut().item_spacing.y = 6.0;
            self.four_strip(ui);
            self.rack_device(ui, 9);
            for id in ids {
                self.rack_device(ui, id);
            }
            CARD_FILL.with(|c| c.set(0.0));
            RACK.with(|r| r.set(false));
        });
    }
}
