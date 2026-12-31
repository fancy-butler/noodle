// Noodle — the tracker's rack device: the pattern grid (type notes in from the computer keys
// or the keyboard), the order list, the four channels' sounds and mutes, play and stop.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;
use crate::tracker::{Cell, Kind, Msg as TMsg, Pattern, CHANS, MAX_CHANS, NO_VOL, OFF, SYSTEMS};

const NOTE_NAMES: [&str; 12] = ["C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-"];
/// tracker keys: the bottom row is one octave, the top row the next, the number row the black keys
const TKEYS: [(Key, u8); 24] = [
    (Key::Z, 0), (Key::S, 1), (Key::X, 2), (Key::D, 3), (Key::C, 4), (Key::V, 5), (Key::G, 6), (Key::B, 7), (Key::H, 8), (Key::N, 9), (Key::J, 10), (Key::M, 11),
    (Key::Q, 12), (Key::Num2, 13), (Key::W, 14), (Key::Num3, 15), (Key::E, 16), (Key::R, 17), (Key::Num5, 18), (Key::T, 19), (Key::Num6, 20), (Key::Y, 21), (Key::Num7, 22), (Key::U, 23),
];
const HEX: [(Key, u8); 16] = [
    (Key::Num0, 0), (Key::Num1, 1), (Key::Num2, 2), (Key::Num3, 3), (Key::Num4, 4), (Key::Num5, 5), (Key::Num6, 6), (Key::Num7, 7),
    (Key::Num8, 8), (Key::Num9, 9), (Key::A, 10), (Key::B, 11), (Key::C, 12), (Key::D, 13), (Key::E, 14), (Key::F, 15),
];

/// The tracker's parts (which of them a panel draws): the transport bar, the orders, the options
/// row, the generator, the macros, the scopes and pattern, the piano.
pub(super) const P_TOP: u8 = 1;
pub(super) const P_ORDERS: u8 = 2;
pub(super) const P_OPTS: u8 = 4;
pub(super) const P_GEN: u8 = 8;
pub(super) const P_MACROS: u8 = 16;
pub(super) const P_GRID: u8 = 32;
pub(super) const P_PIANO: u8 = 64;
/// the movable panels of the tracker's window: their parts, names, and where they start
/// (0 top, 1 left, 2 right, 3 bottom, 4 floating, 5 hidden)
const DOCK_PARTS: [u8; 4] = [P_ORDERS, P_MACROS, P_GEN, P_PIANO];
const DOCK_NAMES: [&str; 4] = ["Orders", "Macros", "Generate", "Piano"];
const DOCK_DEFAULT: [u8; 4] = [1, 2, 2, 3];

#[derive(Default)]
pub(super) struct TrkUi {
    /// the parts not being drawn now (none, but in the panels of the tracker's window)
    pub hide: u8,
    /// drawing the panels of the tracker's own window
    pub docked: bool,
    /// a panel being dragged to dock it elsewhere
    pub drag: Option<usize>,
    /// where a panel dropped to float goes
    float_at: [Option<Pos2>; 4],
    pub focus: bool,
    /// cursor: row, channel, column (0 note, 1 volume, 2 effect, 3 parameter)
    row: usize,
    ch: usize,
    col: usize,
    /// the pattern being edited, and where in the order list it is
    pat: usize,
    ord: usize,
    oct: u8,
    step: u8,
    sent: bool,
    hist: crate::history::History<crate::tracker::Song>,
    /// the Generate panel
    gen_open: bool,
    gen: crate::chipgen::Opts,
    /// 0 the style's own scale, else an XY pad scale + 1
    gen_scale: usize,
    /// leave the tempo alone (when jamming with the drums)
    gen_keep_tempo: bool,
    /// the Macros panel is open
    macro_open: bool,
}

const KEYS: [&str; 12] = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];

fn fresh_seed() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
    crate::chipgen::Rng::new(t ^ N.fetch_add(0x5851_F42D, Ordering::Relaxed)).next()
}

/// each channel's colour, through its scope, its notes and the playing row
const CH_COL: [Color32; MAX_CHANS] = [
    Color32::from_rgb(0xff, 0x4d, 0x6a), // red
    Color32::from_rgb(0x2e, 0xd5, 0x8a), // green
    Color32::from_rgb(0x4d, 0x9b, 0xff), // blue
    Color32::from_rgb(0xf5, 0xa5, 0x24), // amber
    Color32::from_rgb(0xc0, 0x6c, 0xff), // violet
    Color32::from_rgb(0x2c, 0xd3, 0xe1), // cyan
    Color32::from_rgb(0xff, 0x7a, 0xc8), // pink
    Color32::from_rgb(0xb8, 0xe0, 0x4a), // lime
    Color32::from_rgb(0xff, 0x9a, 0x6a), // coral
    Color32::from_rgb(0xa0, 0xa8, 0xff), // periwinkle
];

/// a channel's name in two letters, for the orders matrix (PULSE 1 → P1, TRIANGLE → TR)
fn abbr(name: &str) -> String {
    let first = name.chars().next().unwrap_or('?');
    match name.chars().last().filter(|c| c.is_ascii_digit()) {
        Some(d) => format!("{first}{d}"),
        None => name.chars().take(2).collect(),
    }
}

fn note_txt(c: &Cell) -> String {
    match c.note {
        0 => "---".into(),
        OFF => "===".into(),
        n => format!("{}{}", NOTE_NAMES[n as usize % 12], n as i32 / 12 - 1),
    }
}

impl App {
    fn trk_send(&mut self) {
        self.s.tracker.norm();
        let _ = self.tx.send(Cmd::Tracker(TMsg::Song(Arc::new(self.s.tracker.clone()))));
    }

    /// The cell under the cursor: in the pattern the cursor's channel plays at this place in
    /// the order (each channel can play its own).
    fn trk_cell(&mut self) -> &mut Cell {
        self.s.tracker.norm();
        let len = self.s.tracker.patterns[self.trk.pat].rows.len();
        let t = &mut self.trk;
        t.row = t.row.min(len - 1);
        let pi = self.s.tracker.pat_of(t.ord, t.ch).min(self.s.tracker.patterns.len() - 1);
        let pat = &mut self.s.tracker.patterns[pi];
        if pat.rows.len() <= t.row {
            pat.rows.resize(t.row + 1, [Cell::default(); MAX_CHANS]);
        }
        &mut pat.rows[t.row][t.ch]
    }

    fn trk_down(&mut self, n: usize) {
        let len = self.s.tracker.patterns[self.trk.pat].rows.len();
        self.trk.row = (self.trk.row + n) % len;
    }

    /// A note into the cell under the cursor (from the computer keys or a MIDI keyboard).
    pub(super) fn trk_put_note(&mut self, note: u8) {
        let ch = self.trk.ch;
        self.trk_cell().note = note;
        if note != OFF {
            let _ = self.tx.send(Cmd::Tracker(TMsg::Preview { ch, note }));
        }
        let st = self.trk.step as usize;
        self.trk_down(st);
        self.trk_send();
    }

    /// The computer keyboard while the tracker has focus: it types into the pattern instead of
    /// playing the keyboard.
    /// Undo (or redo) the last change to the song.
    pub(super) fn trk_undo(&mut self, redo: bool) {
        let cur = self.s.tracker.clone();
        let v = if redo { self.trk.hist.redo(&cur) } else { self.trk.hist.undo(&cur) };
        if let Some(v) = v {
            self.s.tracker = v;
            self.trk.pat = self.trk.pat.min(self.s.tracker.patterns.len() - 1);
            self.trk.ord = self.trk.ord.min(self.s.tracker.order.len() - 1);
            self.trk_send();
        }
    }

    /// Roll a new song (None), or just one channel's part, keeping the rest — and any edits
    /// to the other channels — where they are.
    fn trk_roll(&mut self, which: Option<usize>) {
        let g = &mut self.trk.gen;
        g.scale = match self.trk.gen_scale {
            0 => None,
            i => super::xy_ui::XY_SCALES.get(i - 1).map(|x| x.1.to_vec()),
        };
        match which {
            None => {
                g.seed = fresh_seed();
                for c in 0..CHANS {
                    g.ch_seed[c] = fresh_seed();
                }
            }
            Some(c) => g.ch_seed[c] = fresh_seed(),
        }
        let new = crate::chipgen::generate(g);
        let cur = &mut self.s.tracker;
        let same_shape = cur.patterns.len() == new.patterns.len() && cur.patterns.iter().zip(&new.patterns).all(|(a, b)| a.rows.len() == b.rows.len());
        match which {
            Some(c) if same_shape => {
                for (a, b) in cur.patterns.iter_mut().zip(&new.patterns) {
                    for (ra, rb) in a.rows.iter_mut().zip(&b.rows) {
                        ra[c] = rb[c];
                    }
                }
                // the new part plays in its own song's order
                cur.norm();
                if cur.chan_order.len() == new.order.len() {
                    for (row, &p) in cur.chan_order.iter_mut().zip(&new.order) {
                        row[c] = p;
                    }
                }
                self.trk_send();
            }
            _ => {
                *cur = new;
                self.trk.pat = 0;
                self.trk.ord = 0;
                if !self.trk.gen_keep_tempo {
                    self.p.bpm.set(crate::chipgen::tempo(&self.trk.gen));
                }
                self.trk_send();
                let _ = self.tx.send(Cmd::Tracker(TMsg::Play { order: 0, row: 0, one: false }));
            }
        }
    }

    pub(super) fn trk_gen_screenshot(&mut self, style: usize) {
        self.trk.gen_open = true;
        self.trk.gen.style = style.min(crate::chipgen::STYLES.len() - 1);
        self.trk.gen.seed = 5;
        self.trk.gen.ch_seed = [3, 4, 5, 6];
        self.s.tracker = crate::chipgen::generate(&self.trk.gen);
    }

    fn trk_gen_panel(&mut self, ui: &mut egui::Ui, k: f32) {
        use crate::chipgen::{FORMS, STYLES};
        egui::Frame::new().fill(card_hi()).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let g = &mut self.trk.gen;
                ui.label(RichText::new("Style").size(11.5).color(text_dim()));
                egui::ComboBox::from_id_salt("gen_style").selected_text(STYLES[g.style].name).show_ui(ui, |ui| {
                    for (i, st) in STYLES.iter().enumerate() {
                        ui.selectable_value(&mut g.style, i, st.name).on_hover_text(st.help);
                    }
                })
                .response
                .on_hover_text(STYLES[g.style].help);
                ui.label(RichText::new("Key").size(11.5).color(text_dim()));
                egui::ComboBox::from_id_salt("gen_key").width(48.0).selected_text(KEYS[g.key as usize % 12]).show_ui(ui, |ui| {
                    for (i, kn) in KEYS.iter().enumerate() {
                        ui.selectable_value(&mut g.key, i as u8, *kn);
                    }
                });
                ui.label(RichText::new("Scale").size(11.5).color(text_dim()));
                let sc = &mut self.trk.gen_scale;
                let cur = if *sc == 0 { "Style's own" } else { super::xy_ui::XY_SCALES[(*sc - 1).min(super::xy_ui::XY_SCALES.len() - 1)].0 };
                egui::ComboBox::from_id_salt("gen_scale").selected_text(cur).show_ui(ui, |ui| {
                    ui.selectable_value(sc, 0, "Style's own");
                    for (i, (n, _)) in super::xy_ui::XY_SCALES.iter().enumerate() {
                        ui.selectable_value(sc, i + 1, *n);
                    }
                })
                .response
                .on_hover_text("The tune's notes. The XY pad's scales are here too: Hijaz on a Game Boy");
                ui.label(RichText::new("Form").size(11.5).color(text_dim()));
                let g = &mut self.trk.gen;
                egui::ComboBox::from_id_salt("gen_form").selected_text(FORMS[g.form].0).show_ui(ui, |ui| {
                    for (i, (n, h)) in FORMS.iter().enumerate() {
                        ui.selectable_value(&mut g.form, i, *n).on_hover_text(*h);
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                let g = &mut self.trk.gen;
                ui.label(RichText::new("Chaos").size(11.5).color(text_dim()));
                ui.add(egui::Slider::new(&mut g.chaos, 0.0..=1.0).show_value(false)).on_hover_text("Left plays it safe; right leaps about and changes more the second time round");
                ui.label(RichText::new("Busy").size(11.5).color(text_dim()));
                ui.add(egui::Slider::new(&mut g.busy, 0.0..=1.0).show_value(false)).on_hover_text("How many notes: sparse on the left, everyone shredding on the right");
                ui.checkbox(&mut self.trk.gen_keep_tempo, RichText::new("Keep tempo").size(11.5)).on_hover_text("Leave the tempo where it is instead of using the style's");
            });
            ui.horizontal_wrapped(|ui| {
                if big_toggle(ui, false, "⚄ ROLL A NEW SONG", GOOD, Vec2::new(170.0 * k.max(1.0), 28.0)).on_hover_text("Write a whole new song in this style and play it (replaces the song; Undo brings yours back)").clicked() {
                    self.trk_roll(None);
                }
                ui.add_space(6.0);
                ui.label(RichText::new("Re-roll just").size(11.5).color(text_dim()));
                for (c, (label, tip)) in [("Lead", "A new tune on pulse 1"), ("Chords", "New arpeggios on pulse 2"), ("Bass", "A new bassline on the triangle"), ("Drums", "New beats and fills on the noise")].into_iter().enumerate() {
                    if ui.button(format!("↻ {label}")).on_hover_text(format!("{tip}; the other channels stay as they are")).clicked() {
                        self.trk_roll(Some(c));
                    }
                }
                ui.label(RichText::new(format!("seed {:04X}", self.trk.gen.seed & 0xFFFF)).monospace().size(10.5).color(text_dim()));
            });
        });
    }

    pub(super) fn tracker_keys(&mut self, ctx: &egui::Context) {
        let events = ctx.input(|i| i.events.clone());
        let mut changed = false;
        let nch = (self.s.tracker.chans as usize).clamp(1, MAX_CHANS);
        for ev in events {
            let egui::Event::Key { key, pressed: true, modifiers, .. } = ev else { continue };
            if modifiers.command && key == Key::Z {
                self.trk_undo(modifiers.shift);
                continue;
            }
            if modifiers.command && key == Key::Y {
                self.trk_undo(true);
                continue;
            }
            if modifiers.ctrl || modifiers.command || modifiers.alt {
                continue;
            }
            let len = self.s.tracker.patterns[self.trk.pat].rows.len();
            match key {
                Key::Escape => {
                    self.trk.focus = false;
                    return;
                }
                Key::ArrowUp => self.trk.row = (self.trk.row + len - 1) % len,
                Key::ArrowDown => self.trk_down(1),
                Key::PageUp => self.trk.row = self.trk.row.saturating_sub(8),
                Key::PageDown => self.trk.row = (self.trk.row + 8).min(len - 1),
                Key::Home => self.trk.row = 0,
                Key::End => self.trk.row = len - 1,
                Key::ArrowRight => {
                    self.trk.col += 1;
                    if self.trk.col > 3 {
                        self.trk.col = 0;
                        self.trk.ch = (self.trk.ch + 1) % nch;
                    }
                }
                Key::ArrowLeft => {
                    if self.trk.col == 0 {
                        self.trk.col = 3;
                        self.trk.ch = (self.trk.ch + nch - 1) % nch;
                    } else {
                        self.trk.col -= 1;
                    }
                }
                Key::Tab => {
                    self.trk.ch = if modifiers.shift { (self.trk.ch + nch - 1) % nch } else { (self.trk.ch + 1) % nch };
                    self.trk.col = 0;
                }
                Key::Space => self.trk_toggle(true),
                Key::Enter => self.trk_toggle(false),
                Key::Plus | Key::Equals => self.trk.oct = (self.trk.oct + 1).min(7),
                Key::Minus => self.trk.oct = self.trk.oct.saturating_sub(1).max(1),
                Key::Delete | Key::Backspace => {
                    let col = self.trk.col;
                    let c = self.trk_cell();
                    match col {
                        0 => *c = Cell::default(),
                        1 => c.vol = NO_VOL,
                        _ => {
                            c.fx = 0;
                            c.param = 0;
                        }
                    }
                    let st = self.trk.step as usize;
                    self.trk_down(st);
                    changed = true;
                }
                _ => match self.trk.col {
                    0 => {
                        if key == Key::Num1 || key == Key::A {
                            self.trk_put_note(OFF);
                        } else if let Some((_, o)) = TKEYS.iter().find(|(k, _)| *k == key) {
                            let note = ((self.trk.oct as i32 + 1) * 12 + *o as i32).clamp(1, 127) as u8;
                            self.trk_put_note(note);
                        }
                    }
                    col => {
                        if let Some((_, d)) = HEX.iter().find(|(k, _)| *k == key) {
                            let d = *d;
                            let c = self.trk_cell();
                            match col {
                                1 => c.vol = d,
                                2 => c.fx = d + 1,
                                _ => c.param = (c.param << 4) | d,
                            }
                            if col != 3 {
                                let st = self.trk.step as usize;
                                self.trk_down(st);
                            }
                            changed = true;
                        }
                    }
                },
            }
        }
        if changed {
            self.trk_send();
        }
    }

    /// Space: play this pattern on a loop (or stop); Enter: play the song from here (or stop).
    fn trk_toggle(&mut self, one: bool) {
        if self.p.trk_playing.load(Relaxed) {
            let _ = self.tx.send(Cmd::Tracker(TMsg::Stop));
        } else {
            self.trk_send();
            let order = if one { self.trk.ord } else { self.trk.ord };
            let _ = self.tx.send(Cmd::Tracker(TMsg::Play { order, row: 0, one }));
        }
    }

    pub(super) fn tracker_card(&mut self, ui: &mut egui::Ui) {
        if !self.trk.sent {
            self.trk.sent = true;
            self.trk.oct = 4;
            self.trk.step = 1;
            self.trk_send();
        }
        // every change to the song, however it was made, is a step to undo
        self.trk.hist.track(&self.s.tracker);
        if self.s.trk_window {
            card(ui, "TRACKER", 640.0, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("The tracker is in its own window.").color(text_dim()));
                    if ui.button("↙ Bring it back here").on_hover_text("Put the tracker back in the rack").clicked() {
                        self.s.trk_window = false;
                    }
                });
            });
            return;
        }
        card(ui, "TRACKER", 640.0, |ui| self.tracker_body(ui, false));
    }

    /// The cursor channel's macros: a volume shape and an arpeggio, as bars to draw on (drag
    /// across them), with their length, loop, and a few to start from.
    fn trk_macros(&mut self, ui: &mut egui::Ui, k: f32) {
        let c = self.trk.ch;
        let nch = (self.s.tracker.chans as usize).clamp(1, MAX_CHANS);
        if self.s.tracker.macros.len() < nch {
            self.s.tracker.macros.resize(nch, crate::tracker::Macro::default());
        }
        let name = self.s.tracker.chan_name(c);
        let col = CH_COL[c];
        let mut changed = false;
        egui::Frame::new().fill(Color32::from_rgb(0x0c, 0x10, 0x15)).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
            ui.label(RichText::new(format!("MACROS · {name}  (click a channel in the pattern or the matrix for another)")).size(11.0 * k).color(col));
            for which in 0..2 {
                let (label, lo, hi) = if which == 0 { ("Volume", 0i32, 15i32) } else { ("Arpeggio", -12, 12) };
                ui.horizontal(|ui| {
                    let m = &mut self.s.tracker.macros[c];
                    ui.add_sized(Vec2::new(70.0 * k, 18.0), egui::Label::new(RichText::new(label).size(12.0 * k).strong()));
                    let len = if which == 0 { m.vol.len() } else { m.arp.len() };
                    if ui.small_button("−").on_hover_text("One step shorter").clicked() && len > 0 {
                        if which == 0 {
                            m.vol.pop();
                        } else {
                            m.arp.pop();
                        }
                        changed = true;
                    }
                    ui.label(RichText::new(format!("{len}")).monospace().size(11.5));
                    if ui.small_button("+").on_hover_text("One step longer").clicked() && len < 64 {
                        if which == 0 {
                            let v = m.vol.last().copied().unwrap_or(15);
                            m.vol.push(v);
                        } else {
                            let v = m.arp.last().copied().unwrap_or(0);
                            m.arp.push(v);
                        }
                        changed = true;
                    }
                    let lp = if which == 0 { &mut m.vol_loop } else { &mut m.arp_loop };
                    changed |= ui.checkbox(lp, RichText::new("loop").size(11.5)).on_hover_text("Off: hold the last step to the end of the note. On: go round again").changed();
                    let presets: &[(&str, &[i8], bool)] = if which == 0 {
                        &[("Pluck", &[15, 12, 9, 7, 5, 4, 3, 2, 1, 0], false), ("Swell", &[2, 4, 6, 8, 10, 12, 14, 15], false), ("Tremolo", &[15, 9, 15, 9], true), ("Echo", &[15, 6, 2, 0, 9, 3, 1, 0, 4, 1, 0], false)]
                    } else {
                        &[("Major", &[0, 4, 7], true), ("Minor", &[0, 3, 7], true), ("Octave", &[0, 12], true), ("Power", &[0, 7], true), ("Trill", &[0, 2], true)]
                    };
                    for (n, v, l) in presets {
                        if ui.small_button(*n).on_hover_text("Use this pattern").clicked() {
                            if which == 0 {
                                m.vol = v.iter().map(|x| *x as u8).collect();
                                m.vol_loop = *l;
                            } else {
                                m.arp = v.to_vec();
                                m.arp_loop = *l;
                            }
                            changed = true;
                        }
                    }
                    if ui.small_button("Off").on_hover_text("Switch it off").clicked() {
                        if which == 0 {
                            m.vol.clear();
                        } else {
                            m.arp.clear();
                        }
                        changed = true;
                    }
                });
                // the bars: drag across them to draw
                let m = &self.s.tracker.macros[c];
                let vals: Vec<i32> = if which == 0 { m.vol.iter().map(|v| *v as i32).collect() } else { m.arp.iter().map(|v| *v as i32).collect() };
                let w = ui.available_width().min(720.0);
                let h = 64.0 * k;
                let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
                let pa = ui.painter_at(r);
                pa.rect_filled(r, 4.0, Color32::from_rgb(0x06, 0x09, 0x0d));
                let bw = r.width() / vals.len().max(16) as f32;
                let y_of = |v: i32| r.bottom() - (v - lo) as f32 / (hi - lo) as f32 * r.height();
                let zero = if which == 1 { y_of(0) } else { r.bottom() };
                if which == 1 {
                    pa.line_segment([Pos2::new(r.left(), zero), Pos2::new(r.right(), zero)], Stroke::new(1.0_f32, Color32::from_gray(50)));
                }
                for (i, v) in vals.iter().enumerate() {
                    let x0 = r.left() + i as f32 * bw + 1.0;
                    let y = y_of(*v);
                    let (top, bot) = (y.min(zero), y.max(zero));
                    let bar = Rect::from_x_y_ranges(x0..=x0 + bw - 2.0, top..=bot.max(top + 2.0));
                    pa.rect_filled(bar, 2.0, col.gamma_multiply(0.85));
                    if bw > 14.0 {
                        pa.text(Pos2::new(x0 + bw / 2.0 - 1.0, r.top() + 7.0), Align2::CENTER_CENTER, if which == 0 { format!("{v:X}") } else { format!("{v:+}") }, FontId::monospace(9.0), Color32::from_gray(150));
                    }
                }
                if vals.is_empty() {
                    pa.text(r.center(), Align2::CENTER_CENTER, "off: press + or a preset, then drag on the bars", FontId::proportional(12.0), Color32::from_gray(110));
                }
                if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
                    let i = ((pos.x - r.left()) / bw).floor() as i32;
                    if i >= 0 && (i as usize) < vals.len() {
                        let v = (lo as f32 + (r.bottom() - pos.y) / r.height() * (hi - lo) as f32).round().clamp(lo as f32, hi as f32) as i32;
                        let m = &mut self.s.tracker.macros[c];
                        if which == 0 {
                            m.vol[i as usize] = v as u8;
                        } else {
                            m.arp[i as usize] = v as i8;
                        }
                        changed = true;
                    }
                }
            }
        });
        if changed {
            self.trk_send();
        }
    }

    /// The orders matrix: down the side, the places in the song; across, each channel's pattern
    /// there (in its colour). Click a cell to go there; scroll on it, or − / +, to change it.
    fn trk_orders(&mut self, ui: &mut egui::Ui, k: f32, big: bool, playing: bool, pord: usize) {
        let n = self.s.tracker.order.len();
        let fs = 13.0 * k;
        let rh = fs * 1.5;
        let cw = fs * 2.6;
        let numw = fs * 2.4;
        let vis = if big { 10 } else { 5 }.min(n.max(1));
        ui.horizontal(|ui| {
            // the grid
            let nch = (self.s.tracker.chans as usize).clamp(1, MAX_CHANS);
            let w = numw + cw * nch as f32 + 4.0;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, rh * (vis as f32 + 1.0) + 4.0), Sense::click());
            let pa = ui.painter_at(rect);
            pa.rect_filled(rect, 4.0, Color32::from_rgb(0x0a, 0x0e, 0x12));
            let font = FontId::monospace(fs);
            pa.text(Pos2::new(rect.left() + 4.0, rect.top() + rh / 2.0), Align2::LEFT_CENTER, "ORD", FontId::monospace(fs * 0.8), text_dim());
            for c in 0..nch {
                let x = rect.left() + numw + c as f32 * cw + cw / 2.0;
                pa.text(Pos2::new(x, rect.top() + rh / 2.0), Align2::CENTER_CENTER, abbr(&self.s.tracker.chan_name(c)), FontId::monospace(fs * 0.8), CH_COL[c]);
            }
            let centre = if playing { pord } else { self.trk.ord };
            let first = centre.saturating_sub(vis / 2).min(n.saturating_sub(vis));
            let mut hover_cell = None;
            for i in 0..vis {
                let o = first + i;
                if o >= n {
                    break;
                }
                let y = rect.top() + rh * (i as f32 + 1.0) + 2.0;
                if playing && o == pord {
                    pa.rect_filled(Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(w, rh)), 0.0, Color32::from_rgb(0x1e, 0x3a, 0x28));
                }
                pa.text(Pos2::new(rect.left() + 4.0, y + rh / 2.0), Align2::LEFT_CENTER, format!("{o:02X}"), font.clone(), if o == self.trk.ord { Color32::from_rgb(0xf2, 0xca, 0x48) } else { Color32::from_gray(110) });
                for c in 0..nch {
                    let cell = Rect::from_min_size(Pos2::new(rect.left() + numw + c as f32 * cw + 2.0, y + 1.0), Vec2::new(cw - 4.0, rh - 2.0));
                    let sel = o == self.trk.ord && c == self.trk.ch;
                    if sel {
                        pa.rect_filled(cell, 3.0, CH_COL[c]);
                    } else if o == self.trk.ord {
                        pa.rect_filled(cell, 3.0, CH_COL[c].gamma_multiply(0.22));
                    }
                    let p = self.s.tracker.pat_of(o, c);
                    pa.text(cell.center(), Align2::CENTER_CENTER, format!("{p:02X}"), font.clone(), if sel { Color32::BLACK } else { CH_COL[c].lerp_to_gamma(Color32::WHITE, 0.3) });
                    if resp.hovered() && ui.input(|inp| inp.pointer.hover_pos()).is_some_and(|h| cell.contains(h)) {
                        hover_cell = Some((o, c));
                    }
                }
            }
            if resp.clicked() {
                if let Some((o, c)) = hover_cell {
                    self.trk.ord = o;
                    self.trk.ch = c;
                }
            }
            // scrolling on a cell changes its pattern
            if let Some((o, c)) = hover_cell {
                let d = ui.input(|inp| inp.raw_scroll_delta.y);
                if d.abs() > 0.5 {
                    self.trk.ord = o;
                    self.trk.ch = c;
                    self.trk_cell_pattern(if d > 0.0 { 1 } else { -1 });
                }
            }
            resp.on_hover_text("Each row is a place in the song, each column a channel: the pattern it plays there. Click to go there; scroll on a number (or − +) to change it.");
            // what you can do with it
            ui.vertical(|ui| {
                let o = self.trk.ord;
                let c = self.trk.ch;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} at {o:02X}:", self.s.tracker.chan_name(c))).size(11.5).color(CH_COL[c]));
                    if ui.small_button("−").on_hover_text("An earlier pattern for this channel here").clicked() {
                        self.trk_cell_pattern(-1);
                    }
                    if ui.small_button("+").on_hover_text("A later pattern (past the last makes a new, empty one)").clicked() {
                        self.trk_cell_pattern(1);
                    }
                    if ui.small_button("Clone").on_hover_text("Copy this channel's pattern to a new one here, to change without changing it elsewhere").clicked() && self.s.tracker.patterns.len() < 256 {
                        let src = self.s.tracker.pat_of(o, c);
                        let cp = self.s.tracker.patterns[src].clone();
                        self.s.tracker.patterns.push(cp);
                        self.s.tracker.chan_order[o][c] = (self.s.tracker.patterns.len() - 1) as u8;
                        self.trk_send();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Place:").size(11.5).color(text_dim()));
                    if ui.small_button("+ Row").on_hover_text("A new place after this one (a copy of it)").clicked() && n < 128 {
                        let row = self.s.tracker.chan_order[o];
                        self.s.tracker.chan_order.insert(o + 1, row);
                        self.s.tracker.order.insert(o + 1, row[0]);
                        self.trk.ord = o + 1;
                        self.trk_send();
                    }
                    if ui.small_button("− Row").on_hover_text("Take this place out").clicked() && n > 1 {
                        self.s.tracker.chan_order.remove(o);
                        self.s.tracker.order.remove(o);
                        self.trk.ord = o.min(n - 2);
                        self.trk_send();
                    }
                    if ui.small_button("↑").on_hover_text("Move this place earlier").clicked() && o > 0 {
                        self.s.tracker.chan_order.swap(o, o - 1);
                        self.s.tracker.order.swap(o, o - 1);
                        self.trk.ord = o - 1;
                        self.trk_send();
                    }
                    if ui.small_button("↓").on_hover_text("Move this place later").clicked() && o + 1 < n {
                        self.s.tracker.chan_order.swap(o, o + 1);
                        self.s.tracker.order.swap(o, o + 1);
                        self.trk.ord = o + 1;
                        self.trk_send();
                    }
                    if ui.small_button("Clone row").on_hover_text("A new place after this one with copies of all its patterns, to vary").clicked() && n < 128 && self.s.tracker.patterns.len() + MAX_CHANS <= 256 {
                        let mut row = self.s.tracker.chan_order[o];
                        for (cc, p) in row.iter_mut().enumerate() {
                            let cp = self.s.tracker.patterns[*p as usize].clone();
                            self.s.tracker.patterns.push(cp);
                            *p = (self.s.tracker.patterns.len() - 1) as u8;
                            let _ = cc;
                        }
                        self.s.tracker.chan_order.insert(o + 1, row);
                        self.s.tracker.order.insert(o + 1, row[0]);
                        self.trk.ord = o + 1;
                        self.trk_send();
                    }
                });
            });
        });
    }

    /// The cursor's channel plays an earlier (−1) or later (+1) pattern at this place; past the
    /// last makes a new, empty one as long as channel 1's.
    fn trk_cell_pattern(&mut self, d: i32) {
        self.s.tracker.norm();
        let (o, c) = (self.trk.ord.min(self.s.tracker.order.len() - 1), self.trk.ch);
        let cur = self.s.tracker.chan_order[o][c] as i32;
        let nx = (cur + d).max(0) as usize;
        if nx >= self.s.tracker.patterns.len() {
            if nx >= 256 {
                return;
            }
            let rows = self.s.tracker.patterns[self.s.tracker.pat_of(o, 0)].rows.len();
            self.s.tracker.patterns.push(Pattern::new(rows));
        }
        self.s.tracker.chan_order[o][c] = nx.min(self.s.tracker.patterns.len() - 1) as u8;
        self.trk_send();
    }

    /// The tracker in a window of its own (desktop): it can sit on another screen at any size.
    /// Closing the window puts it back in the rack.
    pub(super) fn tracker_window(&mut self, ctx: &egui::Context) {
        if !self.s.trk_window || self.pocket_now {
            return;
        }
        let id = egui::ViewportId::from_hash_of("noodle_tracker");
        let vb = egui::ViewportBuilder::default().with_title("Noodle — Tracker").with_inner_size([1180.0, 820.0]).with_min_inner_size([640.0, 420.0]);
        ctx.show_viewport_immediate(id, vb, |ctx, class| {
            if class != egui::ViewportClass::Embedded {
                self.tracker_docked(ctx);
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.s.trk_window = false;
                }
                if self.trk.focus {
                    self.tracker_keys(ctx);
                }
                return;
            }
            let mut body = |ui: &mut egui::Ui| {
                egui::ScrollArea::horizontal().show(ui, |ui| self.tracker_body(ui, true));
            };
            if class == egui::ViewportClass::Embedded {
                // (where there can't be a second window: a window inside this one)
                let mut open = true;
                egui::Window::new("Tracker").open(&mut open).default_size([900.0, 600.0]).show(ctx, |ui| body(ui));
                if !open {
                    self.s.trk_window = false;
                }
            } else {
                egui::CentralPanel::default().frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin::same(12))).show(ctx, |ui| body(ui));
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.s.trk_window = false;
                }
            }
            if self.trk.focus {
                self.tracker_keys(ctx);
            }
        });
    }

    /// The tracker's own window, in panels (as in Furnace): the transport bar along the top, the
    /// pattern in the middle, and the orders, macros, generator and piano each where you put
    /// them: left, right, along the bottom, floating, or hidden (▦ Layout).
    fn tracker_docked(&mut self, ctx: &egui::Context) {
        let fill = egui::Frame::new().fill(bg()).inner_margin(egui::Margin::same(8));
        let dock = self.s.trk_dock;
        let shown = |i: usize, s: &Self| match i {
            1 => s.trk.macro_open,
            2 => s.trk.gen_open,
            _ => true,
        };
        let at = |place: u8, s: &Self| -> Vec<usize> { (0..4).filter(|i| dock[*i] == place && shown(*i, s)).collect() };
        let all = P_TOP | P_ORDERS | P_OPTS | P_GEN | P_MACROS | P_GRID | P_PIANO;
        self.trk.docked = true;
        // along the top: the transport and the options
        egui::TopBottomPanel::top("trk_top").frame(fill).show(ctx, |ui| {
            self.trk.hide = all & !(P_TOP | P_OPTS);
            self.tracker_body(ui, true);
        });
        for (place, side) in [(1u8, egui::panel::Side::Left), (2, egui::panel::Side::Right)] {
            let here = at(place, self);
            if !here.is_empty() {
                egui::SidePanel::new(side, egui::Id::new(("trk_side", place))).resizable(true).default_width(if place == 1 { 330.0 } else { 380.0 }).frame(fill).show(ctx, |ui| {
                    egui::ScrollArea::both().auto_shrink([false, false]).scroll_source(egui::scroll_area::ScrollSource { drag: false, ..egui::scroll_area::ScrollSource::ALL }).show(ui, |ui| {
                        for i in here {
                            self.trk_panel(ui, i, all);
                        }
                    });
                });
            }
        }
        let here = at(3, self);
        if !here.is_empty() {
            egui::TopBottomPanel::bottom("trk_bottom").resizable(true).frame(fill).show(ctx, |ui| {
                egui::ScrollArea::both().auto_shrink([false, true]).scroll_source(egui::scroll_area::ScrollSource { drag: false, ..egui::scroll_area::ScrollSource::ALL }).show(ui, |ui| {
                    for i in here {
                        self.trk_panel(ui, i, all);
                    }
                });
            });
        }
        for i in at(4, self) {
            let mut w = egui::Window::new(DOCK_NAMES[i]).id(egui::Id::new(("trk_float", i))).default_width(420.0).title_bar(false);
            if let Some(p) = self.trk.float_at[i].take() {
                w = w.current_pos(p);
            }
            w.show(ctx, |ui| {
                self.trk_panel(ui, i, all);
            });
        }
        // the pattern, with anything put "top" above it
        let top_parts = at(0, self);
        egui::CentralPanel::default().frame(fill).show(ctx, |ui| {
            for i in top_parts {
                self.trk_panel(ui, i, all);
            }
            egui::ScrollArea::horizontal().show(ui, |ui| {
                self.trk.hide = all & !P_GRID;
                self.tracker_body(ui, true);
            });
        });
        self.trk.hide = 0;
        self.trk.docked = false;
        self.trk_drop_zones(ctx);
    }

    /// One movable panel: its title bar (drag it to dock it elsewhere; × hides it), then it.
    fn trk_panel(&mut self, ui: &mut egui::Ui, i: usize, all: u8) {
        ui.horizontal(|ui| {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width() - 24.0, 18.0), Sense::drag());
            let dragging = self.trk.drag == Some(i);
            ui.painter().rect_filled(r, 3.0, if dragging || resp.hovered() { LIVE.gamma_multiply(0.35) } else { Color32::from_white_alpha(10) });
            ui.painter().text(r.left_center() + Vec2::new(6.0, 0.0), Align2::LEFT_CENTER, format!("⠿ {}", DOCK_NAMES[i]), FontId::proportional(12.0), text_dim());
            let resp = resp.on_hover_text("Drag to move this panel: drop it on the left, right, top or bottom of the window, or anywhere else to float it");
            if resp.drag_started() || (resp.dragged() && self.trk.drag.is_none()) {
                self.trk.drag = Some(i);
            }
            if resp.hovered() || dragging {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            if ui.small_button("×").on_hover_text("Hide this panel (▦ Layout brings it back)").clicked() {
                match i {
                    1 => self.trk.macro_open = false,
                    2 => self.trk.gen_open = false,
                    _ => self.s.trk_dock[i] = 5,
                }
            }
        });
        self.trk.hide = all & !DOCK_PARTS[i];
        self.tracker_body(ui, true);
        ui.add_space(6.0);
    }

    /// While a panel's being dragged: where it can go, lit as the pointer's over it; let go to
    /// put it there.
    fn trk_drop_zones(&mut self, ctx: &egui::Context) {
        let Some(i) = self.trk.drag else { return };
        let screen = ctx.content_rect();
        let Some(pos) = ctx.pointer_latest_pos() else { return };
        let edge = (screen.width().min(screen.height()) * 0.18).clamp(70.0, 180.0);
        let zones = [
            (1u8, Rect::from_min_max(screen.min, Pos2::new(screen.left() + edge, screen.bottom())), "Left"),
            (2, Rect::from_min_max(Pos2::new(screen.right() - edge, screen.top()), screen.max), "Right"),
            (0, Rect::from_min_max(Pos2::new(screen.left() + edge, screen.top()), Pos2::new(screen.right() - edge, screen.top() + edge)), "Top"),
            (3, Rect::from_min_max(Pos2::new(screen.left() + edge, screen.bottom() - edge), Pos2::new(screen.right() - edge, screen.bottom())), "Bottom"),
        ];
        let over = zones.iter().find(|z| z.1.contains(pos)).map(|z| z.0);
        let pa = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("trk_drop")));
        for (pl, r, name) in zones {
            let on = over == Some(pl);
            pa.rect_filled(r.shrink(6.0), 8.0, LIVE.gamma_multiply(if on { 0.35 } else { 0.1 }));
            pa.text(r.center(), Align2::CENTER_CENTER, name, FontId::proportional(16.0), if on { Color32::WHITE } else { text_dim() });
        }
        pa.text(pos + Vec2::new(14.0, 14.0), Align2::LEFT_TOP, format!("{}{}", DOCK_NAMES[i], if over.is_none() { " (float)" } else { "" }), FontId::proportional(13.0), Color32::WHITE);
        if ctx.input(|inp| inp.pointer.any_released()) {
            self.s.trk_dock[i] = over.unwrap_or(4);
            if over.is_none() {
                // (the floating window where it was dropped)
                self.trk.float_at[i] = Some(pos - Vec2::new(20.0, 10.0));
            }
            self.trk.drag = None;
        }
        ctx.request_repaint();
    }

    /// ▦ Layout: where each panel of the tracker's window goes.
    fn trk_layout_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(RichText::new("▦ Layout").size(12.0), |ui| {
            ui.label(RichText::new("Where each panel goes").size(12.0).color(text_dim()));
            egui::Grid::new("trk_layout").num_columns(7).spacing([6.0, 4.0]).show(ui, |ui| {
                for i in 0..4 {
                    ui.label(DOCK_NAMES[i]);
                    for (pl, n, tip) in [
                        (0u8, "Top", "Above the pattern"),
                        (1, "Left", "Down the left side (drag its edge to size it)"),
                        (2, "Right", "Down the right side (drag its edge to size it)"),
                        (3, "Bottom", "Along the bottom (drag its edge to size it)"),
                        (4, "Float", "In a little window of its own: drag it anywhere"),
                        (5, "Hide", "Out of sight"),
                    ] {
                        if ui.selectable_label(self.s.trk_dock[i] == pl, n).on_hover_text(tip).clicked() {
                            self.s.trk_dock[i] = pl;
                        }
                    }
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                if ui.button("Like Furnace").on_hover_text("Orders and piano along the top and bottom, macros and generator on the right").clicked() {
                    self.s.trk_dock = [0, 2, 2, 3];
                }
                if ui.button("Sides").on_hover_text("Orders on the left, macros and generator on the right, piano at the bottom").clicked() {
                    self.s.trk_dock = DOCK_DEFAULT;
                }
                if ui.button("Just the pattern").on_hover_text("Everything but the pattern hidden (▦ Layout brings them back)").clicked() {
                    self.s.trk_dock = [5, 5, 5, 5];
                }
            });
        })
        .response
        .on_hover_text("Move the tracker's panels: orders, macros, generator and piano, each left, right, top, bottom, floating or hidden");
    }

    /// The tracker itself: in its rack card, or (`big`) filling its own window or the phone's
    /// Tracker tab, with as many rows as fit.
    pub(super) fn tracker_body(&mut self, ui: &mut egui::Ui, big: bool) {
        if !self.trk.sent {
            self.trk.sent = true;
            self.trk.oct = 4;
            self.trk.step = 1;
            self.trk_send();
        }
        self.trk.hist.track(&self.s.tracker);
        let p = self.p.clone();
        let k = knob_k().powf(0.8);
        {
            let playing = p.trk_playing.load(Relaxed);
            let pos = p.trk_pos.load(Relaxed);
            let (pord, prow) = ((pos >> 16) as usize, (pos & 0xFFFF) as usize);
            let np = self.s.tracker.patterns.len();
            self.trk.ord = self.trk.ord.min(self.s.tracker.order.len().saturating_sub(1));
            self.trk.pat = self.trk.pat.min(np - 1);
            // follow the song while it plays
            self.s.tracker.norm();
            if playing && pord < self.s.tracker.order.len() && self.s.trk_follow_ord {
                self.trk.ord = pord;
            }
            // (the place's length is channel 1's pattern's)
            self.trk.pat = self.s.tracker.pat_of(self.trk.ord, 0).min(np - 1);
if self.trk.hide & P_TOP == 0 {
            ui.horizontal_wrapped(|ui| {
                if big_toggle(ui, playing, if playing { "■ STOP" } else { "▶ SONG" }, GOOD, Vec2::new(78.0, 26.0)).on_hover_text("Play the song from this place in the order (Enter)").clicked() {
                    self.trk_toggle(false);
                }
                if !playing && big_toggle(ui, false, "↻ PATTERN", GOOD, Vec2::new(92.0, 26.0)).on_hover_text("Loop this pattern (Space)").clicked() {
                    self.trk_toggle(true);
                }
                ui.add_space(6.0);
                // which machine the song is for: its channels and their sounds
                let si = (self.s.tracker.system as usize).min(SYSTEMS.len() - 1);
                let mut pick = None;
                egui::ComboBox::from_id_salt("trk_system").selected_text(RichText::new(SYSTEMS[si].name).size(12.5)).width(130.0).show_ui(ui, |ui| {
                    for (i, s) in SYSTEMS.iter().enumerate() {
                        if ui.selectable_label(i == si, format!("{} · {} ch", s.name, s.chans.len())).on_hover_text(s.about).clicked() {
                            pick = Some(i);
                        }
                    }
                })
                .response
                .on_hover_text(format!("The system the song is for: {}", SYSTEMS[si].about));
                if let Some(i) = pick {
                    self.s.tracker.set_system(i);
                    self.trk_send();
                }
                ui.label(RichText::new("Speed").size(11.5).color(text_dim()));
                let mut sp = self.s.tracker.speed as i32;
                if ui.add(egui::DragValue::new(&mut sp).range(1..=31)).on_hover_text("Ticks per row: effects step this often. 6 is standard; a row is a 16th of the tempo").changed() {
                    self.s.tracker.speed = sp as u8;
                    self.trk_send();
                }
                ui.label(RichText::new("Octave").size(11.5).color(text_dim()));
                let mut o = self.trk.oct as i32;
                if ui.add(egui::DragValue::new(&mut o).range(1..=7)).on_hover_text("For typing notes in (+ and − change it)").changed() {
                    self.trk.oct = o as u8;
                }
                ui.label(RichText::new("Step").size(11.5).color(text_dim()));
                let mut st = self.trk.step as i32;
                if ui.add(egui::DragValue::new(&mut st).range(0..=16)).on_hover_text("How far the cursor moves after you type").changed() {
                    self.trk.step = st as u8;
                }
                if ui.add_enabled(self.trk.hist.can_undo(), egui::Button::new("↶ Undo")).on_hover_text("Ctrl+Z").clicked() {
                    self.trk_undo(false);
                }
                if ui.add_enabled(self.trk.hist.can_redo(), egui::Button::new("↷ Redo")).on_hover_text("Ctrl+Shift+Z or Ctrl+Y").clicked() {
                    self.trk_undo(true);
                }
                let mut v = p.trk_vol.get();
                ui.label(RichText::new("Level").size(11.5).color(text_dim()));
                if ui.add(egui::Slider::new(&mut v, 0.0..=1.0).show_value(false)).on_hover_text("How loud").changed() {
                    p.trk_vol.set(v);
                }
            });
}
                        // the orders matrix: a row per place in the song, a pattern number per channel
            if self.trk.hide & P_ORDERS == 0 {
                self.trk_orders(ui, k, big, playing, pord);
            }
if self.trk.hide & P_OPTS == 0 {
            ui.horizontal_wrapped(|ui| {
                let rows = self.s.tracker.patterns[self.trk.pat].rows.len();
                ui.label(RichText::new("Rows").size(11.5).color(text_dim()));
                // a row is a 16th: 14 rows make a bar of 7/8, 18 of 9/8, 22 of 11/8
                for (n, label) in [(16usize, "16"), (32, "32"), (64, "64"), (14, "7/8"), (18, "9/8"), (22, "11/8")] {
                    if ui.selectable_label(rows == n, RichText::new(label).size(11.5)).on_hover_text(format!("{n} rows")).clicked() {
                        self.s.tracker.patterns[self.trk.pat].rows.resize(n, [Cell::default(); MAX_CHANS]);
                        self.trk_send();
                    }
                }
                if ui.small_button("Clear").on_hover_text("Empty this pattern").clicked() {
                    let n = self.s.tracker.patterns[self.trk.pat].rows.len();
                    self.s.tracker.patterns[self.trk.pat] = Pattern::new(n);
                    self.trk_send();
                }
                if ui.small_button("Demo").on_hover_text("Put the demo song back (replaces yours)").clicked() {
                    self.s.tracker = crate::tracker::demo();
                    self.trk.pat = 0;
                    self.trk.ord = 0;
                    self.trk_send();
                }
                ui.separator();
                ui.label(RichText::new("Follow").size(11.5).color(text_dim()));
                if ui.selectable_label(self.s.trk_follow_ord, RichText::new("orders").size(12.0)).on_hover_text("While it plays, go to the place in the song it's at (off: stay where you're editing)").clicked() {
                    self.s.trk_follow_ord = !self.s.trk_follow_ord;
                }
                if ui.selectable_label(self.s.trk_follow_pat, RichText::new("pattern").size(12.0)).on_hover_text("While it plays, keep the playing row in view (off: the pattern stays where you scrolled it)").clicked() {
                    self.s.trk_follow_pat = !self.s.trk_follow_pat;
                }
                ui.separator();
                if ui.selectable_label(self.trk.macro_open, RichText::new("∿ Macros").size(12.0)).on_hover_text("The channel's macros: a volume shape and an arpeggio, drawn as bars, played on every note (as in Furnace)").clicked() {
                    self.trk.macro_open = !self.trk.macro_open;
                }
                if ui.selectable_label(self.trk.gen_open, RichText::new("⚄ Generate").size(12.0)).on_hover_text("Roll a chiptune song: pick a style and let the dice write it").clicked() {
                    self.trk.gen_open = !self.trk.gen_open;
                }
                if self.trk.docked {
                    self.trk_layout_menu(ui);
                }
                if !big && !self.pocket_now && ui.button(RichText::new("↗ Own window").size(12.0)).on_hover_text("Take the tracker out of the rack into a window of its own (put it on another screen, make it big)").clicked() {
                    self.s.trk_window = true;
                }
            });
}
                        if self.trk.gen_open && self.trk.hide & P_GEN == 0 {
                self.trk_gen_panel(ui, k);
            }

            if self.trk.macro_open && self.trk.hide & P_MACROS == 0 {
                self.trk_macros(ui, k);
            }
            // the grid
            // a wide rack: the text grows a little and the channels spread across the row
            // the width from the last frame (the first frame, before the rack has settled,
            // starts narrow), so a scrollbar turning up can't push the grid past the rack
            let aid = egui::Id::new(("trk_avail", self.trk.hide));
            let now_w = ui.available_width();
            let avail = ui.ctx().data(|d| d.get_temp::<f32>(aid)).unwrap_or(0.0).min(now_w);
            if ui.ctx().data(|d| d.get_temp::<f32>(aid)) != Some(now_w) {
                ui.ctx().data_mut(|d| d.insert_temp(aid, now_w));
                ui.ctx().request_repaint();
            }
            let fs = (avail * 0.6 / 30.7).clamp(13.0 * k, 17.0 * k);
            let chw = fs * 0.62;
            let rh = fs * 1.35;
            let numw = chw * 3.5;
            // (room kept for a scrollbar that may turn up next frame)
            let nch = (self.s.tracker.chans as usize).clamp(1, MAX_CHANS);
            self.trk.ch = self.trk.ch.min(nch - 1);
            let chan_w = ((avail - numw - 60.0) / nch as f32).clamp(chw * 10.5, chw * 38.0);
            let w = numw + chan_w * nch as f32;
            // in its own window: as many rows as fit (less the line of help under it)
            let vis = if big { (((ui.available_height() - 22.0 * k - 40.0) / rh).floor() as usize).clamp(8, 64) } else { 20usize };
            let pat_len = self.s.tracker.patterns[self.trk.pat].rows.len();
if self.trk.hide & P_GRID == 0 {
            // a scope for each channel, in its colour, with the note it's playing
            {
                let sh = if big { 78.0 } else { 46.0 } * k;
                let (sr, _) = ui.allocate_exact_size(Vec2::new(w, sh), Sense::hover());
                let pa = ui.painter_at(sr);
                for c in 0..nch {
                    let col = CH_COL[c];
                    let muted = self.s.tracker.mute[c];
                    let r = Rect::from_min_size(Pos2::new(sr.left() + numw + c as f32 * chan_w, sr.top()), Vec2::new(chan_w - 8.0, sh)).shrink(1.0);
                    pa.rect_filled(r, 6.0, Color32::from_rgb(0x0c, 0x10, 0x15));
                    pa.rect_stroke(r, 6.0, Stroke::new(1.0_f32, col.gamma_multiply(0.35)), StrokeKind::Inside);
                    let mid = r.center().y;
                    let amp = r.height() * 0.36;
                    let pts: Vec<Pos2> = p.trk_scope[c]
                        .iter()
                        .enumerate()
                        .map(|(i, v)| Pos2::new(r.left() + 4.0 + (r.width() - 8.0) * i as f32 / (crate::tracker::SCOPE_PTS - 1) as f32, mid - v.get().clamp(-1.2, 1.2) * amp))
                        .collect();
                    let line = if muted { col.gamma_multiply(0.25) } else { col };
                    pa.add(egui::Shape::line(pts, Stroke::new(if big { 2.0_f32 } else { 1.6 }, line)));
                    let n = p.trk_note[c].load(Relaxed);
                    if n > 0 && !muted {
                        let txt = note_txt(&Cell { note: n, ..Cell::default() });
                        let g = pa.layout_no_wrap(txt, FontId::monospace(fs * 0.95), Color32::WHITE);
                        let badge = Rect::from_min_size(r.left_top() + Vec2::new(5.0, 5.0), g.size() + Vec2::new(10.0, 4.0));
                        pa.rect_filled(badge, 5.0, col);
                        pa.galley(badge.min + Vec2::new(5.0, 2.0), g, Color32::WHITE);
                    }
                }
                if playing {
                    ui.ctx().request_repaint();
                }
            }
            // channel headers: name, sound, mute
            ui.horizontal(|ui| {
                ui.add_space(numw);
                ui.spacing_mut().item_spacing.x = 0.0;
                let gm: Vec<(i32, String)> = self.presets.iter().filter(|p| p.bank == 0 && p.prog < 128).map(|p| (p.prog, p.name.clone())).collect();
                for c in 0..nch {
                    ui.allocate_ui_with_layout(Vec2::new(chan_w, 22.0 * k), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_width(chan_w);
                        let m = self.s.tracker.mute[c];
                        if ui.add(egui::Button::new(RichText::new(if m { "M" } else { "●" }).monospace().size(10.0 * k).color(if m { BAD } else { GOOD })).frame(false)).on_hover_text("Mute this channel").clicked() {
                            self.s.tracker.mute[c] = !m;
                            self.trk_send();
                        }
                        let (kind, cur) = (self.s.tracker.kind[c], self.s.tracker.inst[c]);
                        let pname = match kind {
                            Kind::Chip => crate::chip::PATCHES[cur.min(crate::chip::PATCHES.len() - 1)].name.to_string(),
                            Kind::Sample => gm.iter().find(|g| g.0 as usize == cur).map(|g| g.1.clone()).unwrap_or_else(|| format!("GM {cur}")),
                            Kind::Kit => "Drum kit".to_string(),
                        };
                        let name = self.s.tracker.chan_name(c);
                        let mut pick: Option<(Kind, usize)> = None;
                        egui::ComboBox::from_id_salt(("trk_inst", c)).selected_text(RichText::new(&name).monospace().size(10.5 * k).color(CH_COL[c])).width(chan_w - 26.0 * k).height(420.0).show_ui(ui, |ui| {
                            ui.label(RichText::new(&pname).size(11.0).color(text_dim()));
                            ui.label(RichText::new("CHIP SOUNDS").size(10.0).strong().color(text_dim()));
                            for (i, pt) in crate::chip::PATCHES.iter().enumerate() {
                                if ui.selectable_label(kind == Kind::Chip && i == cur, pt.name).on_hover_text("This channel plays this chip sound").clicked() {
                                    pick = Some((Kind::Chip, i));
                                }
                            }
                            ui.label(RichText::new("SAMPLES (your sound bank, through the system's character)").size(10.0).strong().color(text_dim()));
                            if ui.selectable_label(kind == Kind::Kit, "Drum kit").on_hover_text("This channel plays drums").clicked() {
                                pick = Some((Kind::Kit, 0));
                            }
                            for (prog, n) in &gm {
                                if ui.selectable_label(kind == Kind::Sample && *prog as usize == cur, n).on_hover_text("This channel plays this sample").clicked() {
                                    pick = Some((Kind::Sample, *prog as usize));
                                }
                            }
                        })
                        .response
                        .on_hover_text(format!("{name} plays: {pname}"));
                        if let Some((kd, i)) = pick {
                            self.s.tracker.kind[c] = kd;
                            self.s.tracker.inst[c] = i;
                            self.trk_send();
                        }
                    });
                }
            });
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, rh * vis as f32 + 6.0), Sense::click());
            let pa = ui.painter_at(rect);
            pa.rect_filled(rect, 4.0, Color32::from_rgb(0x0a, 0x0e, 0x12));
            if self.trk.focus {
                pa.rect_stroke(rect, 4.0, Stroke::new(1.5_f32, Color32::from_rgb(0x6c, 0xff, 0x8c).gamma_multiply(0.7)), StrokeKind::Inside);
            }
            let show_play = playing && pord == self.trk.ord;
            // keep the line that matters (the playhead, or the cursor) in the middle
            let centre = if show_play && self.s.trk_follow_pat { prow } else { self.trk.row };
            let first = centre.saturating_sub(vis / 2).min(pat_len.saturating_sub(vis));
            let font = FontId::monospace(fs);
            let song = &self.s.tracker;
            let chan_pat: [usize; MAX_CHANS] = std::array::from_fn(|c| song.pat_of(self.trk.ord, c).min(song.patterns.len() - 1));
            for i in 0..vis.min(pat_len) {
                let r = first + i;
                let y = rect.top() + 3.0 + i as f32 * rh;
                let row_rect = Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(w, rh));
                if r % 4 == 0 {
                    pa.rect_filled(row_rect, 0.0, Color32::from_rgb(0x14, 0x1a, 0x20));
                }
                if show_play && r == prow {
                    // the playing row, each channel's part in its colour
                    pa.rect_filled(Rect::from_min_size(row_rect.min, Vec2::new(numw - 6.0, rh)), 0.0, Color32::from_gray(60));
                    for c in 0..nch {
                        let x0 = rect.left() + numw + c as f32 * chan_w - 4.0;
                        pa.rect_filled(Rect::from_min_size(Pos2::new(x0, y), Vec2::new(chan_w, rh)), 0.0, CH_COL[c].gamma_multiply(if self.s.tracker.mute[c] { 0.15 } else { 0.42 }));
                    }
                }
                if r == self.trk.row && self.trk.focus {
                    pa.rect_filled(row_rect, 0.0, Color32::from_rgba_unmultiplied(0x40, 0x60, 0xa0, 60));
                }
                pa.text(Pos2::new(rect.left() + 6.0, y + rh / 2.0), Align2::LEFT_CENTER, format!("{r:02X}"), font.clone(), if r % 4 == 0 { Color32::from_rgb(0xf2, 0xca, 0x48) } else { Color32::from_gray(110) });
                for c in 0..nch {
                    let x0 = rect.left() + numw + c as f32 * chan_w;
                    pa.line_segment([Pos2::new(x0 - 4.0, y), Pos2::new(x0 - 4.0, y + rh)], Stroke::new(1.0_f32, Color32::from_gray(40)));
                    let cell = song.patterns[chan_pat[c]].rows.get(r).map(|x| x[c]).unwrap_or_default();
                    let muted = self.s.tracker.mute[c];
                    let parts = [
                        (note_txt(&cell), 0.0, if cell.note == 0 { Color32::from_gray(70) } else if cell.note == crate::tracker::OFF { Color32::from_gray(150) } else { CH_COL[c].lerp_to_gamma(Color32::WHITE, 0.25) }),
                        (if cell.vol == NO_VOL { ".".into() } else { format!("{:X}", cell.vol) }, 4.0, Color32::from_rgb(0x6c, 0xff, 0x8c)),
                        (if cell.fx == 0 { ".".into() } else { format!("{:X}", cell.fx - 1) }, 6.0, Color32::from_rgb(0xff, 0x8c, 0x5a)),
                        (if cell.fx == 0 { "..".into() } else { format!("{:02X}", cell.param) }, 7.0, Color32::from_rgb(0xff, 0xc8, 0x8a)),
                    ];
                    for (col, (t, at, colr)) in parts.into_iter().enumerate() {
                        let x = x0 + at * chw;
                        if self.trk.focus && r == self.trk.row && c == self.trk.ch && col == self.trk.col {
                            let wch = [3.0, 1.0, 1.0, 2.0][col];
                            pa.rect_filled(Rect::from_min_size(Pos2::new(x - 1.0, y + 1.0), Vec2::new(wch * chw + 2.0, rh - 2.0)), 2.0, Color32::from_rgb(0x3a, 0x7a, 0xff));
                        }
                        let colr = if t.starts_with('.') || t == "---" { Color32::from_gray(60) } else { colr };
                        pa.text(Pos2::new(x, y + rh / 2.0), Align2::LEFT_CENTER, t, font.clone(), if muted { colr.gamma_multiply(0.35) } else { colr });
                    }
                }
            }
            // clicking puts the cursor there and gives the tracker the keyboard
            if resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    self.trk.focus = true;
                    let r = first + ((pos.y - rect.top() - 3.0) / rh).floor().max(0.0) as usize;
                    self.trk.row = r.min(pat_len - 1);
                    let cx = pos.x - rect.left() - numw;
                    if cx >= 0.0 {
                        self.trk.ch = ((cx / chan_w) as usize).min(nch - 1);
                        let within = (cx - self.trk.ch as f32 * chan_w) / chw;
                        self.trk.col = if within < 3.5 { 0 } else if within < 5.5 { 1 } else if within < 6.8 { 2 } else { 3 };
                    }
                }
            } else if ui.input(|i| i.pointer.any_click()) && !resp.hovered() {
                self.trk.focus = false;
            }
            // what an effect or a volume under the pointer does
            if let Some(pos) = resp.hover_pos() {
                let r = first + ((pos.y - rect.top() - 3.0) / rh).floor().max(0.0) as usize;
                let cx = pos.x - rect.left() - numw;
                if cx >= 0.0 && r < pat_len {
                    let c = ((cx / chan_w) as usize).min(nch - 1);
                    let within = (cx - c as f32 * chan_w) / chw;
                    let song = &self.s.tracker;
                    let cell = song.patterns[song.pat_of(self.trk.ord, c).min(song.patterns.len() - 1)].rows.get(r).map(|x| x[c]).unwrap_or_default();
                    let tip = if within >= 5.5 && cell.fx != 0 {
                        let (x, y) = (cell.param >> 4, cell.param & 15);
                        Some(match cell.fx - 1 {
                            0 => format!("0{:02X}: arpeggio: the note, then +{x} and +{y} semitones, a tick each (a chord on one channel)", cell.param),
                            1 => format!("1{:02X}: slide up, {}/16 of a semitone a tick", cell.param, cell.param),
                            2 => format!("2{:02X}: slide down, {}/16 of a semitone a tick", cell.param, cell.param),
                            4 => format!("4{:02X}: vibrato, speed {x}, depth {y}/8 of a semitone", cell.param),
                            0xF => format!("F{:02X}: speed, {} ticks a row from here", cell.param, cell.param.clamp(1, 31)),
                            n => format!("{n:X}{:02X}: not an effect Noodle plays (0 arpeggio · 1 up · 2 down · 4 vibrato · F speed)", cell.param),
                        })
                    } else if (3.5..5.5).contains(&within) && cell.vol != NO_VOL {
                        Some(format!("Volume {:X} of F", cell.vol))
                    } else {
                        None
                    };
                    if let Some(tip) = tip {
                        resp.clone().on_hover_text_at_pointer(tip);
                    }
                }
            }
}
                        // the keys each channel is playing, on a piano under the pattern (numbered by channel)
if self.trk.hide & P_PIANO == 0 {
            {
                let ph = if big { 64.0 } else { 44.0 } * k;
                let (pr, _) = ui.allocate_exact_size(Vec2::new(w, ph), Sense::hover());
                let pa = ui.painter_at(pr);
                let (lo, hi) = (24u8, 108u8);
                let whites: Vec<u8> = (lo..=hi).filter(|n| !matches!(n % 12, 1 | 3 | 6 | 8 | 10)).collect();
                let ww = pr.width() / whites.len() as f32;
                let playing_on: Vec<(usize, u8)> = (0..nch)
                    .filter_map(|c| {
                        let n = p.trk_note[c].load(Relaxed);
                        (n > 0 && !self.s.tracker.mute[c]).then_some((c, n))
                    })
                    .collect();
                for (i, wn) in whites.iter().enumerate() {
                    let r = Rect::from_min_size(Pos2::new(pr.left() + i as f32 * ww, pr.top()), Vec2::new(ww - 1.0, ph));
                    let on = playing_on.iter().find(|x| x.1 == *wn);
                    pa.rect_filled(r, 2.0, on.map(|x| CH_COL[x.0]).unwrap_or(Color32::from_gray(225)));
                    if let Some((c, _)) = on {
                        pa.text(Pos2::new(r.center().x, r.bottom() - 9.0), Align2::CENTER_CENTER, format!("{}", c + 1), FontId::monospace(10.0 * k), Color32::BLACK);
                    } else if wn % 12 == 0 {
                        pa.text(Pos2::new(r.center().x, r.bottom() - 9.0), Align2::CENTER_CENTER, format!("C{}", wn / 12 - 1), FontId::monospace(8.0 * k), Color32::from_gray(90));
                    }
                }
                for n in lo..=hi {
                    if !matches!(n % 12, 1 | 3 | 6 | 8 | 10) {
                        continue;
                    }
                    // a black key sits on the line between the white keys either side of it
                    let wi = whites.iter().position(|w| *w > n).unwrap_or(whites.len() - 1);
                    let x = pr.left() + wi as f32 * ww;
                    let r = Rect::from_min_size(Pos2::new(x - ww * 0.32, pr.top()), Vec2::new(ww * 0.64, ph * 0.6));
                    let on = playing_on.iter().find(|x| x.1 == n);
                    pa.rect_filled(r, 1.5, on.map(|x| CH_COL[x.0]).unwrap_or(Color32::from_gray(30)));
                    if let Some((c, _)) = on {
                        pa.text(Pos2::new(r.center().x, r.bottom() - 7.0), Align2::CENTER_CENTER, format!("{}", c + 1), FontId::monospace(9.0 * k), Color32::BLACK);
                    }
                }
            }
}
                        if playing || self.trk.focus {
                ui.ctx().request_repaint();
            }
if self.trk.hide & P_GRID == 0 {
            ui.label(
                RichText::new(if self.trk.focus {
                    "Typing into the pattern: Z–M and Q–U play notes (2 3 5 6 7 the black keys), 1 = note off, Del clears, arrows move, Tab next channel, + − octave, Space loops the pattern, Enter plays the song, Esc lets go. A MIDI keyboard types notes in too."
                } else {
                    "Click the pattern to type into it. Effects: 0xy arpeggio · 1xx slide up · 2xx slide down · 4xy vibrato · Fxx speed. Volume 0–F."
                })
                .size(11.0 * k)
                .color(text_dim()),
            );
}
                    }
    }
}
