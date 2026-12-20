// Noodle — a stylus keyboard, after the 1960s pocket stylophones: twenty metal pads, A to E,
// laid out like a piano (the naturals along the bottom row, the sharps along the top) and
// numbered the way stylophone songbooks write tunes (A = 1, the sharp above 8 = 8.5). Touch
// with a pen; one note at a time, on or off like a switch; slide along the bottom row for a
// glissando on the naturals. A vibrato switch. Its own buzzy voice; yours comes back with one click.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

/// The stylophone's voices: (name, what it is, the Synthwave bank's plain patch; its vibrato
/// twin is the next one).
const VOICES: [(&str, &str, i32); 9] = [
    ("Original", "The 1960s stylophone's buzz", 12),
    ("S1 bass", "The 2007 S1's low, round voice", 14),
    ("S1 treble", "The 2007 S1's thin, bright voice", 16),
    ("350S woodwind", "The 1970s 350S's soft organ-stop voice", 18),
    ("350S brass", "The 350S's brassy voice", 20),
    ("350S strings", "The 350S's string voice", 22),
    ("350S waa-waa", "The 350S's waa-waa, wobbling by itself (its photo cell left to swing)", 24),
    ("350S long decay", "The 350S with long decay: notes ring on after the pen lifts", 26),
    ("Gen X-1", "The Gen X-1: filtered, with a sub-octave and its delay", 28),
];
/// Twenty tabs, A to E.
const TABS: u8 = 20;
const NAMES: [&str; 12] = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];

#[derive(Default)]
pub(super) struct StyloState {
    /// the tab the pen is on
    note: Option<u8>,
    /// the sound you had before the pen first touched
    pub(super) prev: Option<(i32, i32)>,
}

/// One of the stylophone's own voices?
pub(super) fn is_stylo_voice(bp: (i32, i32)) -> bool {
    bp.0 == sounds::SYNTH_BANK && (12..30).contains(&bp.1)
}

impl App {
    /// Off the stylophone: its voice belongs to it, so put back the sound you had before it took
    /// over (or the newest other sound you've played, or a piano).
    pub(super) fn stylo_leave(&mut self) {
        self.stylo_off();
        if self.stylo_on() {
            let ok = |a: &App, p: (i32, i32)| !is_stylo_voice(p) && a.presets.iter().any(|q| (q.bank, q.prog) == p);
            let back = self.stylo.prev.filter(|p| ok(self, *p)).or_else(|| self.s.recent.iter().copied().find(|p| ok(self, *p))).unwrap_or((0, 0));
            self.set_preset(false, back);
        }
        self.stylo.prev = None;
    }

    pub(super) fn stylo_voice(&self) -> (i32, i32) {
        let p = VOICES[(self.s.stylo_voice as usize).min(VOICES.len() - 1)].2;
        (sounds::SYNTH_BANK, p + self.s.stylo_vib as i32)
    }

    fn stylo_on(&self) -> bool {
        is_stylo_voice(self.s.main)
    }

    /// Onto the stylophone: its own voice on the pen, the sound you had waiting to come back.
    pub(super) fn stylo_enter(&mut self) {
        if !self.stylo_on() {
            if self.stylo.prev.is_none() {
                self.stylo.prev = Some(self.s.main);
            }
            let to = self.stylo_voice();
            self.set_preset(false, to);
        } else if self.s.main != self.stylo_voice() {
            // keep the vibrato switch and the voice picker in step with what's playing
            let p = self.s.main.1;
            self.s.stylo_vib = p % 2 == 1;
            if let Some(i) = VOICES.iter().position(|v| v.2 == p - p % 2) {
                self.s.stylo_voice = i as u8;
            }
        }
    }

    /// The lowest tab: A2, A3 or A4.
    fn stylo_base(&self) -> u8 {
        45 + 12 * self.s.stylo_oct.min(2)
    }

    pub(super) fn stylo_card(&mut self, ui: &mut egui::Ui) {
        card_h(ui, "STYLOPHONE", 560.0, 176.0, |ui| {
            let k = knob_k();
            self.stylo_controls(ui, k, false);
            ui.add_space(4.0);
            self.stylo_tabs(ui, k, None);
        });
    }

    /// Pocket: the controls on a line, and the pads filling the rest of the screen.
    pub(super) fn stylo_pocket(&mut self, ui: &mut egui::Ui) {
        // the stylophone always plays in a stylophone voice
        if self.stylo.note.is_none() {
            self.stylo_enter();
        }
        self.stylo_controls(ui, 1.0, true);
        ui.add_space(4.0);
        let size = ui.available_size();
        self.stylo_tabs(ui, 1.0, Some(size));
    }

    fn stylo_controls(&mut self, ui: &mut egui::Ui, k: f32, pocket: bool) {
            ui.horizontal_wrapped(|ui| {
                // its voices
                let cur = (self.s.stylo_voice as usize).min(VOICES.len() - 1);
                let mut pick = None;
                egui::ComboBox::from_id_salt("stylo_voice").selected_text(format!("Voice: {}", VOICES[cur].0)).show_ui(ui, |ui| {
                    for (i, v) in VOICES.iter().enumerate() {
                        if ui.selectable_label(i == cur && self.stylo_on(), v.0).on_hover_text(v.1).clicked() {
                            pick = Some(i);
                        }
                    }
                });
                if let Some(i) = pick {
                    self.stylo_off();
                    self.s.stylo_voice = i as u8;
                    let to = self.stylo_voice();
                    if !self.stylo_on() && self.stylo.prev.is_none() {
                        self.stylo.prev = Some(self.s.main);
                    }
                    self.set_preset(false, to);
                }
                ui.separator();
                ui.label(RichText::new("Octave").color(text_dim()));
                for (i, l) in ["Low", "Mid", "High"].iter().enumerate() {
                    if ui.selectable_label(self.s.stylo_oct == i as u8, *l).on_hover_text("Where the twenty tabs sit: A2, A3 or A4 up to the E a fifth past the next A").clicked() {
                        self.stylo_off();
                        self.s.stylo_oct = i as u8;
                    }
                }
                ui.separator();
                let v = self.s.stylo_vib;
                if big_toggle(ui, v, "VIBRATO", Color32::from_rgb(0xe8, 0xc0, 0x50), Vec2::new(90.0, 24.0) * k.powf(0.8)).on_hover_text("The wobble switch").clicked() {
                    self.s.stylo_vib = !v;
                    if self.stylo_on() {
                        let to = self.stylo_voice();
                        self.set_preset(false, to);
                    }
                }
                if ui.checkbox(&mut self.s.stylo_arp, "Through the arp").on_hover_text("Off (like a real stylophone): the pen plays plain notes even with the arpeggiator or chords on. On: the pen goes through them like a key.").changed() {
                    self.stylo_off();
                }
                // on the desktop's panel the pen shares the keyboard's sound: a way back to yours
                if !pocket && self.stylo_on() {
                    if let Some(p) = self.stylo.prev {
                        let name = self.preset_name(p);
                        if ui.button(format!("↩ Keys back to {name}")).on_hover_text("Put your keyboard's sound back (the pen takes the stylophone's voice again when you touch it)").clicked() {
                            self.stylo_off();
                            self.stylo.prev = None;
                            self.set_preset(false, p);
                        }
                    }
                }
            });
    }

    fn stylo_off(&mut self) {
        if let Some(n) = self.stylo.note.take() {
            self.stylo_note(n, false);
        }
    }

    /// A pen note: straight to the sound (a stylophone doesn't arpeggiate or chord), unless
    /// "Through the arp" is on, when it goes the way a key does.
    fn stylo_note(&self, n: u8, on: bool) {
        if self.s.stylo_arp {
            self.send_note(n, on);
        } else {
            let _ = self.tx.send(Cmd::RawNote { key: n, vel: if on { 100 } else { 0 } });
        }
    }

    fn stylo_tabs(&mut self, ui: &mut egui::Ui, k: f32, fill: Option<Vec2>) {
        let (w, h) = match fill {
            Some(s) => (s.x.max(300.0), s.y.max(120.0)),
            None => {
                let w = ui.available_width().max(300.0);
                (w, (w * 0.3).clamp(120.0, 260.0 * k))
            }
        };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
        let pa = ui.painter_at(rect.expand(2.0));
        pa.rect_filled(rect, 10.0, Color32::from_rgb(0x1c, 0x1c, 0x20));
        let plate = rect.shrink2(Vec2::new(14.0, 10.0) * k.min(1.4));
        pa.rect_filled(plate, 3.0, Color32::from_rgb(0x08, 0x08, 0x0a));
        let base = self.stylo_base();
        let pads = stylo_pads(plate);
        // which pad is the pen on? (between pads = no contact, no sound)
        let pen = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on());
        let at = pen.and_then(|p| pads.iter().find(|(_, r, _)| r.expand(1.0).contains(p)).map(|(i, _, _)| *i));
        let fs = |r: &Rect| (r.width() * 0.42).clamp(9.0, 22.0 * k.min(1.5));
        for (i, r, sharp) in &pads {
            let note = base + i;
            let sounding = self.held.iter().any(|h| h[note as usize] > 0) || self.stylo.note == Some(note);
            let (hi, lo) = if sounding { (Color32::from_rgb(0xff, 0xe0, 0x90), Color32::from_rgb(0xd8, 0xa8, 0x40)) } else { (Color32::from_rgb(0xd8, 0xdc, 0xe2), Color32::from_rgb(0xa0, 0xa6, 0xb0)) };
            pa.rect_filled(*r, 2.0, lo);
            pa.rect_filled(Rect::from_min_max(r.min, Pos2::new(r.right(), r.top() + r.height() * 0.55)), 2.0, hi);
            // the songbook number on the pad, the note name under it
            let ink = Color32::from_rgb(0x20, 0x22, 0x28);
            pa.text(Pos2::new(r.center().x, r.top() + r.height() * 0.38), Align2::CENTER_CENTER, stylo_number(*i), FontId::proportional(fs(r)), ink);
            if !sharp || r.height() > 40.0 {
                let pc = (note % 12) as usize;
                pa.text(Pos2::new(r.center().x, r.bottom() - fs(r) * 0.6), Align2::CENTER_CENTER, NAMES[pc], FontId::proportional(fs(r) * 0.62), Color32::from_rgb(0x50, 0x54, 0x5c));
            }
        }
        // the pen and its cord, while you're over the pads
        let hover = resp.hover_pos().or(pen);
        if let Some(p) = hover {
            let tip = p;
            let back = tip + Vec2::new(34.0, -46.0) * k.min(1.4);
            let cord_end = Pos2::new(rect.right() - 6.0, rect.top() + 4.0);
            let mid = Pos2::new((back.x + cord_end.x) / 2.0, rect.top() - 10.0);
            pa.add(egui::epaint::QuadraticBezierShape::from_points_stroke([back, mid, cord_end], false, Color32::TRANSPARENT, Stroke::new(1.5_f32, Color32::from_rgb(0x40, 0x40, 0x48))));
            pa.line_segment([tip, back], Stroke::new(7.0 * k.min(1.4), Color32::from_rgb(0x30, 0x30, 0x36)));
            pa.line_segment([tip, tip + (back - tip) * 0.18], Stroke::new(3.0_f32, Color32::from_rgb(0xc8, 0xcc, 0xd2)));
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        }
        // playing: touch to sound, slide for the next pad, lift (or slip off between pads) to stop
        match at {
            Some(i) => {
                let n = base + i;
                if self.stylo.note != Some(n) {
                    if self.stylo.note.is_none() && !self.stylo_on() {
                        // the pen always plays the stylophone's own voice (yours waits behind ↩)
                        self.stylo_enter();
                    }
                    self.stylo_note(n, true);
                    if let Some(o) = self.stylo.note {
                        self.stylo_note(o, false);
                    }
                    self.stylo.note = Some(n);
                }
            }
            None => self.stylo_off(),
        }
        if resp.hovered() || self.stylo.note.is_some() {
            ui.ctx().request_repaint();
        }
    }
}

/// The twenty pads in `plate`: (semitones above the bottom A, rect, sharp?). Naturals fill the
/// bottom row; each sharp sits in the top row over the line between its two naturals.
fn stylo_pads(plate: Rect) -> Vec<(u8, Rect, bool)> {
    let nat_w = plate.width() / 12.0;
    let gap = (nat_w * 0.1).clamp(2.0, 6.0);
    let split = plate.top() + plate.height() * 0.42;
    let mut out = Vec::new();
    let mut n = 0; // naturals so far
    for i in 0..TABS {
        let pc = (9 + i as usize) % 12; // A = 9
        let sharp = matches!(pc, 1 | 3 | 6 | 8 | 10);
        if sharp {
            let cx = plate.left() + n as f32 * nat_w;
            out.push((i, Rect::from_min_max(Pos2::new(cx - nat_w * 0.4, plate.top() + gap), Pos2::new(cx + nat_w * 0.4, split - gap / 2.0)), true));
        } else {
            let x0 = plate.left() + n as f32 * nat_w;
            out.push((i, Rect::from_min_max(Pos2::new(x0 + gap / 2.0, split + gap / 2.0), Pos2::new(x0 + nat_w - gap / 2.0, plate.bottom() - gap)), false));
            n += 1;
        }
    }
    out
}

/// The songbook number: naturals count up from A = 1; a sharp is the natural below it and a half.
fn stylo_number(i: u8) -> String {
    let mut nat = 0;
    for j in 0..=i {
        let pc = (9 + j as usize) % 12;
        if !matches!(pc, 1 | 3 | 6 | 8 | 10) {
            nat += 1;
        }
    }
    let pc = (9 + i as usize) % 12;
    if matches!(pc, 1 | 3 | 6 | 8 | 10) {
        format!("{nat}.5")
    } else {
        nat.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_match_the_songbooks() {
        // Happy Birthday in a stylophone booklet: 3 3 4 3 6 5 = C C D C F E; 8.5 = B♭
        let num = |s: &str| (0..TABS).find(|&i| stylo_number(i) == s).unwrap();
        let names: Vec<&str> = ["3", "3", "4", "3", "6", "5", "8.5", "8"].iter().map(|s| NAMES[(9 + num(s) as usize) % 12]).collect();
        assert_eq!(names, ["C", "C", "D", "C", "F", "E", "A♯", "A"]);
        assert_eq!(stylo_number(0), "1");
        assert_eq!(stylo_number(19), "12");
        let pads = stylo_pads(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 120.0)));
        assert_eq!(pads.len(), 20);
        assert_eq!(pads.iter().filter(|p| p.2).count(), 8);
    }
}
