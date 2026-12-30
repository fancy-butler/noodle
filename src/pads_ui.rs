// Noodle — CHORD PADS: eight big pads, each a whole chord, from a key (its diatonic chords) or
// from a genre's progression on the Chords page. Play them with the mouse or from eight white
// keys on your keyboard (C to C, an octave you choose); every other key plays as usual. With
// the arpeggiator on, a pad's chord is what it arpeggiates.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;
use crate::progressions::{chord_name, chords, parse_numeral, voicing, GENRES};

const KEYS: [&str; 12] = ["C", "D♭", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];
pub(super) const WHITE: [u8; 8] = [0, 2, 4, 5, 7, 9, 11, 12];
/// "Keys: none": the pads sit past the top of any keyboard (C8 is 108), so every key plays its
/// note and the pads play from the screen and the 1–8 keys
pub(super) const PADS_NO_KEYS: u8 = 113;
/// the computer keys that play pads 1–8
pub(super) const PAD_KEYS: [Key; 8] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8];
const MAJOR: [&str; 8] = ["I", "ii", "iii", "IV", "V", "vi", "vii°", "♭VII"];
const MINOR: [&str; 8] = ["i", "ii°", "♭III", "iv", "v", "♭VI", "♭VII", "V7"];
const MAJOR7: [&str; 8] = ["Imaj7", "ii7", "iii7", "IVmaj7", "V7", "vi7", "viiø7", "♭VII7"];
const MINOR7: [&str; 8] = ["i7", "iiø7", "♭IIImaj7", "iv7", "v7", "♭VImaj7", "♭VII7", "V7"];

#[derive(Default)]
pub(super) struct PadState {
    /// pads sounding (from the engine)
    pub lit: [bool; 8],
    /// the pad the mouse is holding
    mouse: Option<usize>,
}

/// The eight pads for a set of numerals: the progression's chords (each once, in order), then
/// the key's other diatonic chords to fill the row. (name, numeral, notes)
fn pads_from(key: u8, first: &[&str], fill: &[&str]) -> Vec<(String, String, Vec<u8>)> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for n in first.iter().chain(fill.iter()) {
        if out.len() == 8 {
            break;
        }
        let Some(c) = parse_numeral(n) else { continue };
        // the same chord twice (V and V7 count as different)
        if seen.contains(&c.numeral) {
            continue;
        }
        seen.push(c.numeral.clone());
        let mut v = voicing(key, &c);
        v.truncate(4);
        out.push((chord_name(key, &c), c.numeral.clone(), v));
    }
    out
}

impl App {
    /// The eight pads as the settings have them.
    pub(super) fn pad_chords(&self) -> Vec<(String, String, Vec<u8>)> {
        let s = &self.s;
        if s.pads_src == 1 {
            let g = &GENRES[s.pads_genre.min(GENRES.len() - 1)];
            let pr = &g.progs[s.pads_prog.min(g.progs.len() - 1)];
            let cs = chords(pr.numerals);
            let first: Vec<String> = cs.iter().map(|c| c.numeral.clone()).collect();
            let minor = cs.first().map(|c| c.tones.get(1) == Some(&3) && c.root == 0).unwrap_or(false);
            let fill = if minor { &MINOR } else { &MAJOR };
            let fr: Vec<&str> = first.iter().map(|x| x.as_str()).collect();
            return pads_from(g.key, &fr, fill);
        }
        let set = match (s.pads_minor, s.pads_sevenths) {
            (false, false) => &MAJOR,
            (true, false) => &MINOR,
            (false, true) => &MAJOR7,
            (true, true) => &MINOR7,
        };
        pads_from(s.pads_key % 12, set, &[])
    }

    /// The pads → engine (each frame, with the rest of the groove).
    pub(super) fn pads_push(&self) {
        let p = &self.p;
        // the pads turn keys into chords only where you can see them: the phone's Pads tab, or
        // the Chord Pads panel on screen (a hidden panel left on made some keys chords, unseen)
        p.pads_on.store(self.s.pads_on && self.pads_shown(), Relaxed);
        p.pads_zone.store(self.s.pads_zone, Relaxed);
        let pads = self.pad_chords();
        for i in 0..8 {
            for j in 0..4 {
                let n = pads.get(i).and_then(|x| x.2.get(j)).copied().unwrap_or(255);
                p.pad_notes[i][j].store(n, Relaxed);
            }
        }
    }

    /// The pads are on screen: the phone's Pads tab, or the Chord Pads panel.
    pub(super) fn pads_shown(&self) -> bool {
        if self.pocket_now { self.s.pocket_tab == 1 } else { self.pads_seen.is_some_and(|t| t.elapsed().as_secs_f32() < 0.5) }
    }

    /// The piano keys the pads are on now, with each one's chord (for the keyboard to show).
    pub(super) fn pad_keys_now(&self) -> Vec<(u8, String)> {
        if !self.p.pads_on.load(Relaxed) || self.s.pads_zone >= PADS_NO_KEYS {
            return Vec::new();
        }
        self.pad_chords().into_iter().enumerate().map(|(i, c)| (self.s.pads_zone + WHITE[i], c.0)).collect()
    }

    /// The 1–8 keys: a pad, pressed or let go (true if the key was a pad's).
    pub(super) fn pad_key(&mut self, key: Key, pressed: bool, repeat: bool) -> bool {
        let Some(i) = PAD_KEYS.iter().position(|k| *k == key) else { return false };
        if pressed {
            if repeat || !self.pads_shown() {
                return repeat;
            }
            if !self.s.pads_on {
                self.s.pads_on = true;
                self.pads_push();
            }
            let note = self.s.pads_zone + WHITE[i];
            self.keys_down.insert(key, note);
            self.send_note(note, true);
            true
        } else if let Some(n) = self.keys_down.remove(&key) {
            self.send_note(n, false);
            true
        } else {
            false
        }
    }

    pub(super) fn pads_card(&mut self, ui: &mut egui::Ui) {
        let purple = Color32::from_rgb(0xd0, 0x7c, 0xff);
        self.pads_seen = Some(std::time::Instant::now());
        card_h(ui, "CHORD PADS", 900.0, 200.0, |ui| {
            let k = knob_k().powf(0.8);
            ui.horizontal_wrapped(|ui| {
                let on = self.s.pads_on;
                if big_toggle(ui, on, if on { "PADS ON" } else { "PADS OFF" }, purple, Vec2::new(96.0, 28.0) * k)
                    .on_hover_text("While on, the 1–8 keys on your computer play the pads, and so do eight white keys on your keyboard (C to C, lit purple on the keyboard; or none, under Keys); the rest play as usual")
                    .clicked()
                {
                    self.s.pads_on = !on;
                }
                ui.separator();
                for (i, l) in ["From a key", "From a genre"].iter().enumerate() {
                    if ui.selectable_label(self.s.pads_src == i as u8, *l).on_hover_text("Where the pads' chords come from").clicked() {
                        self.s.pads_src = i as u8;
                    }
                }
                ui.separator();
                if self.s.pads_src == 0 {
                    egui::ComboBox::from_id_salt("pads_key").selected_text(KEYS[self.s.pads_key as usize % 12]).width(52.0).show_ui(ui, |ui| {
                        for (i, n) in KEYS.iter().enumerate() {
                            ui.selectable_value(&mut self.s.pads_key, i as u8, *n);
                        }
                    });
                    for (m, l) in [(false, "Major"), (true, "Minor")] {
                        if ui.selectable_label(self.s.pads_minor == m, l).on_hover_text("Major or minor key for the pads' chords").clicked() {
                            self.s.pads_minor = m;
                        }
                    }
                    ui.checkbox(&mut self.s.pads_sevenths, "7ths");
                } else {
                    let gi = self.s.pads_genre.min(GENRES.len() - 1);
                    egui::ComboBox::from_id_salt("pads_genre").selected_text(GENRES[gi].name).width(140.0).show_ui(ui, |ui| {
                        for (i, g) in GENRES.iter().enumerate() {
                            if ui.selectable_label(gi == i, g.name).on_hover_text(g.blurb).clicked() {
                                self.s.pads_genre = i;
                                self.s.pads_prog = 0;
                            }
                        }
                    });
                    let g = &GENRES[gi];
                    let pi = self.s.pads_prog.min(g.progs.len() - 1);
                    egui::ComboBox::from_id_salt("pads_prog").selected_text(g.progs[pi].numerals).width(170.0).show_ui(ui, |ui| {
                        for (i, pr) in g.progs.iter().enumerate() {
                            if ui.selectable_label(pi == i, pr.numerals).on_hover_text(pr.feel).clicked() {
                                self.s.pads_prog = i;
                            }
                        }
                    });
                    ui.label(RichText::new(format!("in {} · {}", KEYS[g.key as usize % 12], g.progs[pi].feel)).size(11.5).color(text_dim()));
                    if ui.button("Use its tempo").on_hover_text(format!("{} bpm", g.progs[pi].bpm)).clicked() {
                        self.p.bpm.set(g.progs[pi].bpm as f32);
                    }
                }
                ui.separator();
                ui.label(RichText::new("Keys").color(text_dim()));
                for (z, l) in [(36u8, "C2–C3"), (48, "C3–C4"), (60, "C4–C5"), (PADS_NO_KEYS, "None")] {
                    let tip = if z == PADS_NO_KEYS { "No piano keys play the pads: every key plays its own note, and the pads play from the screen and the 1–8 keys" } else { "The eight white keys that play the pads (lit purple on the keyboard while the pads are on)" };
                    if ui.selectable_label(self.s.pads_zone == z, l).on_hover_text(tip).clicked() {
                        self.s.pads_zone = z;
                    }
                }
            });
            ui.add_space(4.0);
            self.pads_row(ui, k, purple);
            ui.label(
                RichText::new(match (self.p.arp_on.load(Relaxed), self.s.pads_zone < PADS_NO_KEYS) {
                    (true, _) => "ARP is on: a pad's chord is what it arpeggiates. Play pads with the 1–8 keys too.".to_string(),
                    (false, true) => format!("Hold a pad for its chord — or press 1–8, or the purple keys {}–{} on your keyboard (they play chords while the pads are on; Keys: None gives them back). Turn the ARP on and the pads become arpeggios.", theory::note_name_oct(self.s.pads_zone), theory::note_name_oct(self.s.pads_zone + 12)),
                    (false, false) => "Hold a pad for its chord, or press 1–8. Every piano key plays its own note. Turn the ARP on and the pads become arpeggios.".to_string(),
                })
                    .size(11.0)
                    .color(text_dim()),
            );
        });
    }

    fn pads_row(&mut self, ui: &mut egui::Ui, k: f32, purple: Color32) {
        let pads = self.pad_chords();
        let w = ui.available_width();
        let gap = 8.0 * k;
        let pw = ((w - gap * 7.0) / 8.0).max(60.0);
        let ph = (pw * 0.55).clamp(64.0, 120.0 * k);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, ph), Sense::click_and_drag());
        let pa = ui.painter_at(rect.expand(2.0));
        let pressed = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on()).map(|p| (((p.x - rect.left()) / (pw + gap)).floor() as i32).clamp(0, 7) as usize);
        for i in 0..8 {
            let r = Rect::from_min_size(Pos2::new(rect.left() + i as f32 * (pw + gap), rect.top()), Vec2::new(pw, ph));
            let lit = self.cpads.lit[i] || pressed == Some(i);
            pa.rect_filled(r.translate(Vec2::new(0.0, 2.0)), 10.0, Color32::from_black_alpha(120));
            pa.rect_filled(r, 10.0, if lit { purple } else { Color32::from_rgb(0x45, 0x34, 0x50) });
            pa.rect_stroke(r, 10.0, Stroke::new(1.0_f32, purple.gamma_multiply(if lit { 1.0 } else { 0.45 })), StrokeKind::Inside);
            let ink = if lit { Color32::BLACK } else { Color32::from_rgb(0xf0, 0xe0, 0xf6) };
            if let Some((name, num, _)) = pads.get(i) {
                pa.text(r.center() - Vec2::new(0.0, ph * 0.1), Align2::CENTER_CENTER, name, FontId::proportional((pw * 0.2).clamp(15.0, 34.0)), ink);
                pa.text(Pos2::new(r.center().x, r.bottom() - ph * 0.14), Align2::CENTER_CENTER, num, FontId::proportional((pw * 0.11).clamp(10.0, 16.0)), ink.gamma_multiply(0.75));
            }
            // what plays it: the computer key, and the piano key (if any)
            pa.text(r.right_top() + Vec2::new(-8.0, 6.0), Align2::RIGHT_TOP, format!("{}", i + 1), FontId::monospace(12.0 * k), ink.gamma_multiply(0.8));
            if self.s.pads_zone < PADS_NO_KEYS {
                let key = theory::note_name_oct(self.s.pads_zone + WHITE[i]);
                pa.text(r.left_top() + Vec2::new(8.0, 6.0), Align2::LEFT_TOP, key, FontId::monospace(10.0 * k), ink.gamma_multiply(0.6));
            }
        }
        // the mouse plays a pad by sending its key (so it goes the same way a keyboard would)
        if pressed != self.cpads.mouse {
            if let Some(old) = self.cpads.mouse.take() {
                self.send_note(self.s.pads_zone + WHITE[old], false);
            }
            if let Some(i) = pressed {
                if !self.s.pads_on {
                    self.s.pads_on = true;
                    self.pads_push();
                }
                self.send_note(self.s.pads_zone + WHITE[i], true);
                self.cpads.mouse = Some(i);
            }
        }
        if self.cpads.lit.iter().any(|x| *x) || pressed.is_some() {
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eight_pads_from_a_progression() {
        let p = pads_from(0, &["I", "V", "vi", "IV"], &MAJOR);
        assert_eq!(p.len(), 8);
        let names: Vec<&str> = p.iter().map(|x| x.0.as_str()).collect();
        assert_eq!(&names[..4], &["C", "G", "Am", "F"]);
        // filled from the key without repeats
        assert_eq!(p.iter().filter(|x| x.1 == "I").count(), 1);
        assert!(p.iter().all(|x| !x.2.is_empty() && x.2.len() <= 4));
    }
}
