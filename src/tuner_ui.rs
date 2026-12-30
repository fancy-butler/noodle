// Noodle — the tuner on screen: Learn › Fingering charts listens through your mic. Pick a note
// on the chart and you get its fingering big, the note on a staff, and a needle for what you're
// actually playing — in your instrument's written pitch (a B♭ clarinet's written C reads C).
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::orn_help::{draw_example, Step};
use super::*;

/// How close counts as in tune, and for how long it has to stay there.
const IN_TUNE_CENTS: f32 = 12.0;
const HOLD_S: f64 = 0.4;

/// What the tuner makes of the moment: the written note heard (MIDI, with cents as fraction).
pub(super) struct Reading {
    pub written: f32,
    pub hz: f32,
}

/// How late the mic hears a note, on top of when it was played (window + analysis), seconds.
const MIC_LAG_NOTE: f64 = 0.06;
const MIC_LAG_CHORD: f64 = 0.10;

impl App {
    /// The game, played through the mic: a single note due → the pitch tracker (a press when
    /// the note changes or is struck again); a chord due → each of its notes checked in the
    /// sound, pressed as it appears.
    pub(super) fn mic_game(&mut self) {
        if self.mic.is_none() {
            return;
        }
        let now = now_s(&self.t0);
        let pos = self.p.song_pos.get();
        let speed = self.p.song_speed.get().max(0.05) as f64;
        self.heard.a4.store(self.s.a4.to_bits(), Relaxed);
        let Some(g) = self.game.as_mut() else {
            if let Ok(mut t) = self.heard.targets.lock() {
                t.clear();
            }
            return;
        };
        if !self.p.song_playing.load(Relaxed) || g.finished {
            return;
        }
        // what's due now: the pending notes of yours within the window
        let w = crate::game::WIN_GOOD * speed;
        let mut due: Vec<(f64, u8)> = Vec::new();
        for i in g.first_pending..g.chart.notes.len() {
            let n = &g.chart.notes[i];
            if n.start > pos + w {
                break;
            }
            if g.state[i] == crate::game::J_PENDING && g.mine(i) && n.start >= pos - w - 0.2 {
                due.push((n.start, n.key));
            }
        }
        let first = due.first().map(|d| d.0);
        let chord: Vec<u8> = due.iter().filter(|d| Some(d.0) == first).map(|d| d.1).collect();
        if chord.len() >= 2 {
            if let Ok(mut t) = self.heard.targets.lock() {
                *t = chord.clone();
            }
            let present = self.heard.present.lock().map(|p| p.clone()).unwrap_or_default();
            for (k, strength) in present {
                if strength >= 1.0 && chord.contains(&k) {
                    g.press(k, pos - MIC_LAG_CHORD * speed, speed, now);
                }
            }
            self.mic_last = None;
            return;
        }
        if let Ok(mut t) = self.heard.targets.lock() {
            t.clear();
        }
        // one note at a time
        let level = self.heard.level();
        let hz = self.heard.hz();
        if hz <= 0.0 {
            self.mic_last = None;
            self.mic_floor = level;
            return;
        }
        let m = crate::tuner::midi_of(hz, self.s.a4);
        if (m - m.round()).abs() > 0.4 {
            return;
        }
        let k = m.round().clamp(0.0, 127.0) as u8;
        // struck again: the level jumps well above where it had sunk to
        let again = self.mic_last == Some(k) && level > self.mic_floor * 2.5 && level > 0.01;
        if self.mic_last != Some(k) || again {
            g.press(k, pos - MIC_LAG_NOTE * speed, speed, now);
            self.mic_last = Some(k);
            self.mic_floor = level;
        } else {
            self.mic_floor = self.mic_floor.min(level);
        }
    }

    /// Open or close the mic.
    pub(super) fn set_listening(&mut self, on: bool) {
        if !on {
            self.mic = None;
            self.heard.running.store(false, Relaxed);
            return;
        }
        if !crate::platform::mic_allowed() {
            self.notice("Allow Noodle to use the microphone, then turn it on again.".into(), YOURS, 8.0);
            return;
        }
        let ctx = self.egui_ctx.clone();
        let repaint = move || ctx.request_repaint();
        match crate::tuner::listen(self.s.mic_name.as_deref(), self.heard.clone(), repaint) {
            Ok(l) => self.mic = Some(l),
            Err(e) => {
                self.mic = None;
                if let Ok(mut s) = self.heard.status.lock() {
                    *s = e.clone();
                }
                self.notice(e, BAD, 8.0);
            }
        }
    }

    /// The note being played right now, in written pitch for a transposition of `trans`
    /// semitones (sounding = written + trans), if one is clear.
    pub(super) fn reading(&self, trans: i32) -> Option<Reading> {
        if let Some(hz) = fake_hz() {
            return Some(Reading { written: crate::tuner::midi_of(hz, self.s.a4) - trans as f32, hz });
        }
        if self.mic.is_none() {
            return None;
        }
        let hz = self.heard.hz();
        if hz <= 0.0 {
            return None;
        }
        Some(Reading { written: crate::tuner::midi_of(hz, self.s.a4) - trans as f32, hz })
    }

    /// Mic controls: listen switch, which input, A4.
    pub(super) fn mic_row(&mut self, ui: &mut egui::Ui) {
        let mut on = self.mic.is_some();
        if ui.toggle_value(&mut on, RichText::new("🎤 Listen").size(14.0)).on_hover_text("Hear your instrument through the microphone: a tuner, and the chart lights up the note you're playing").changed() {
            self.set_listening(on);
        }
        let cur = self.s.mic_name.clone().unwrap_or_else(|| "System default".into());
        let mut pick: Option<Option<String>> = None;
        egui::ComboBox::from_id_salt("mic_pick").selected_text(RichText::new(cur).size(12.0)).width(200.0).show_ui(ui, |ui| {
            if ui.selectable_label(self.s.mic_name.is_none(), "System default").on_hover_text("Use the system's default microphone").clicked() {
                pick = Some(None);
            }
            for n in crate::tuner::input_names() {
                if ui.selectable_label(self.s.mic_name.as_deref() == Some(n.as_str()), &n).on_hover_text("Listen with this microphone").clicked() {
                    pick = Some(Some(n));
                }
            }
        });
        if let Some(p) = pick {
            self.s.mic_name = p;
            if self.mic.is_some() {
                self.set_listening(true);
            }
        }
        ui.label(RichText::new("A4 =").size(12.0).color(text_dim()));
        ui.add(egui::DragValue::new(&mut self.s.a4).range(415.0..=466.0).speed(0.2).fixed_decimals(0).suffix(" Hz")).on_hover_text("The pitch you tune to: 440 almost everywhere, 442 for many orchestras, 415 for baroque");
    }

    /// The big panel: the target note's fingering, the note on a staff, and the needle.
    pub(super) fn tuner_panel(&mut self, ui: &mut egui::Ui, chart: &'static crate::fingering::Chart, trans: i32) {
        let now = now_s(&self.t0);
        let reading = self.reading(trans);
        let heard = reading.as_ref().map(|r| r.written.round() as i32);
        let target = self.tune_target.map(|t| t as i32).or(heard);
        let cents = reading.as_ref().map(|r| (r.written - target.unwrap_or(r.written.round() as i32) as f32) * 100.0);
        // in tune: the right note within the window, held a moment
        let on_note = matches!((heard, target), (Some(h), Some(t)) if h == t) && cents.map(|c| c.abs() <= IN_TUNE_CENTS).unwrap_or(false);
        if on_note {
            if self.tune_since.is_none() {
                self.tune_since = Some(now);
            }
        } else {
            self.tune_since = None;
        }
        let got_it = self.tune_since.map(|t| now - t >= HOLD_S).unwrap_or(false);
        let h = 250.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().min(1100.0), h), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 10.0, card_hi());
        // 1. the fingering for the target (or for what you're playing)
        let fr = Rect::from_min_size(rect.min + Vec2::new(10.0, 10.0), Vec2::new(150.0, h - 20.0));
        if let Some(t) = target {
            if let Some(e) = chart.fings.iter().find(|f| f.midi as i32 == t) {
                let st = crate::fingering::parse(e.states);
                let col = if got_it { GOOD } else { fg() };
                crate::pipe_art::draw_fingering(&p, fr, chart, Some(&st), &theory::note_name_oct(e.midi), false, col);
            } else {
                p.text(fr.center(), Align2::CENTER_CENTER, format!("{}\nisn't on\nthis chart", theory::note_name_oct(t.clamp(0, 127) as u8)), FontId::proportional(14.0), text_dim());
            }
        } else {
            p.text(fr.center(), Align2::CENTER_CENTER, "Pick a note\non the chart,\nor just play", FontId::proportional(14.0), text_dim());
        }
        // 2. the note on a staff (written pitch)
        let sr = Rect::from_min_size(Pos2::new(fr.right() + 12.0, rect.top() + 30.0), Vec2::new(150.0, 124.0));
        if let Some(t) = target {
            let k = t.clamp(0, 127) as u8;
            let steps = [Step { key: Some(k), ms: 1, main: true, bend: 0.0 }];
            draw_example(&p, sr, &steps, &theory::Speller::default_sharps(), fg(), false, if got_it { 0 } else { -1 }, self.s.score_dark, self.music_font);
            p.text(Pos2::new(sr.center().x, sr.bottom() + 16.0), Align2::CENTER_CENTER, format!("target {}", theory::note_name_oct(k)), FontId::proportional(14.0), fg());
            if self.tune_target.is_some() {
                p.text(Pos2::new(sr.center().x, sr.bottom() + 36.0), Align2::CENTER_CENTER, "click it again to clear", FontId::proportional(11.0), text_dim());
            }
        }
        // 3. the needle
        let nx = sr.right() + 24.0;
        let nr = Rect::from_min_max(Pos2::new(nx, rect.top() + 14.0), Pos2::new(rect.right() - 16.0, rect.bottom() - 14.0));
        let mid = nr.center().x;
        if self.mic.is_none() && fake_hz().is_none() {
            p.text(nr.center(), Align2::CENTER_CENTER, "Turn on 🎤 Listen to hear yourself", FontId::proportional(16.0), text_dim());
            return;
        }
        // what you're playing, big
        let (big, col) = match (&reading, heard) {
            (Some(_), Some(hk)) => (theory::note_name_oct(hk.clamp(0, 127) as u8), if got_it { GOOD } else if Some(hk) == target { YOURS } else { fg() }),
            _ => ("—".into(), text_dim()),
        };
        p.text(Pos2::new(mid, nr.top() + 30.0), Align2::CENTER_CENTER, &big, FontId::proportional(44.0), col);
        // the scale: −50 … +50 cents, green in tune
        let bar = Rect::from_center_size(Pos2::new(mid, nr.top() + 96.0), Vec2::new(nr.width().min(520.0), 34.0));
        let x_of = |c: f32| bar.center().x + c.clamp(-50.0, 50.0) / 50.0 * bar.width() / 2.0;
        p.rect_filled(bar, 6.0, gray(40));
        p.rect_filled(Rect::from_x_y_ranges(x_of(-IN_TUNE_CENTS)..=x_of(IN_TUNE_CENTS), bar.y_range()), 0.0, GOOD.gamma_multiply(0.35));
        for c in [-50, -25, 0, 25, 50] {
            let x = x_of(c as f32);
            p.line_segment([Pos2::new(x, bar.bottom()), Pos2::new(x, bar.bottom() + 6.0)], Stroke::new(1.0_f32, text_dim()));
            p.text(Pos2::new(x, bar.bottom() + 16.0), Align2::CENTER_CENTER, if c == 0 { "0".to_string() } else { format!("{c:+}") }, FontId::proportional(11.0), text_dim());
        }
        p.text(Pos2::new(bar.left(), bar.top() - 10.0), Align2::LEFT_CENTER, "flat", FontId::proportional(12.0), text_dim());
        p.text(Pos2::new(bar.right(), bar.top() - 10.0), Align2::RIGHT_CENTER, "sharp", FontId::proportional(12.0), text_dim());
        if let Some(c) = cents {
            let near = c.abs() <= 50.0;
            let x = x_of(c);
            let nc = if got_it { GOOD } else if c.abs() <= IN_TUNE_CENTS { YOURS } else { BAD };
            if near {
                p.rect_filled(Rect::from_center_size(Pos2::new(x, bar.center().y), Vec2::new(6.0, bar.height() + 10.0)), 2.0, nc);
            }
            let msg = match (heard, target) {
                (Some(hk), Some(t)) if hk != t => {
                    let d = hk - t;
                    let how = match d.abs() {
                        12 => "an octave".to_string(),
                        19 => "a twelfth (an octave and a fifth)".to_string(),
                        24 => "two octaves".to_string(),
                        1 => "a semitone".to_string(),
                        n => format!("{n} semitones"),
                    };
                    format!("That's {} — {how} too {}", theory::note_name_oct(hk.clamp(0, 127) as u8), if d > 0 { "high" } else { "low" })
                }
                _ if got_it => "✓ In tune".into(),
                _ => format!("{:+.0} cents {}", c, if c > IN_TUNE_CENTS { "— sharp" } else if c < -IN_TUNE_CENTS { "— flat" } else { "" }),
            };
            p.text(Pos2::new(mid, bar.bottom() + 44.0), Align2::CENTER_CENTER, msg, FontId::proportional(18.0), nc);
        }
        // the level, and Hz, small
        let lv = (self.heard.level() * 8.0).clamp(0.0, 1.0);
        let lr = Rect::from_min_size(Pos2::new(nr.left(), nr.bottom() - 8.0), Vec2::new(120.0, 6.0));
        p.rect_filled(lr, 2.0, gray(45));
        p.rect_filled(Rect::from_min_size(lr.min, Vec2::new(lr.width() * lv, lr.height())), 2.0, if lv > 0.95 { BAD } else { GOOD });
        p.text(Pos2::new(lr.right() + 8.0, lr.center().y), Align2::LEFT_CENTER, "mic", FontId::proportional(11.0), text_dim());
        if let Some(r) = &reading {
            let tr = if trans != 0 { format!("  ·  sounding {}", theory::note_name_oct((r.written + trans as f32).round().clamp(0.0, 127.0) as u8)) } else { String::new() };
            p.text(Pos2::new(nr.right(), nr.bottom() - 5.0), Align2::RIGHT_CENTER, format!("{:.1} Hz{tr}", r.hz), FontId::proportional(11.0), text_dim());
        }
    }
}

/// Screenshots without a microphone: NOODLE_FAKE_HZ pretends the mic hears this pitch.
fn fake_hz() -> Option<f32> {
    static F: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *F.get_or_init(|| std::env::var("NOODLE_FAKE_HZ").ok().and_then(|v| v.parse().ok()))
}
