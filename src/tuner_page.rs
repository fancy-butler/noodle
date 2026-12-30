// Noodle — Learn › Tuner: a proper tuner on the microphone.
//
// Chromatic: the note, how far off in cents (to a tenth), Hz, a needle, and a trace of the last
// few seconds so you can see a held note drift. Instruments: written pitch for transposing
// instruments, and string instruments in standard and alternate tunings (it finds the string
// you're tuning and says which way to turn). Intonation check: play every note of an
// instrument in turn and see how sharp or flat each one sits — the whole instrument off by the
// same amount, or particular notes.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;
use std::collections::{BTreeMap, VecDeque};

/// Concert pitch → written pitch: written = sounding − offset.
pub(super) const TRANSPOSE: &[(&str, i32)] = &[
    ("Concert pitch (C instruments, piano, voice)", 0),
    ("B♭: clarinet, trumpet, soprano sax", -2),
    ("B♭ tenor sax, bass clarinet (treble clef)", -14),
    ("E♭ alto sax", -9),
    ("E♭ baritone sax", -21),
    ("E♭ clarinet", 3),
    ("A clarinet", -3),
    ("F: French horn, English horn", -7),
    ("G: alto flute, alto sopilka (read as C)", -5),
    ("D: D trumpet, D whistle (read as C)", 2),
    ("Piccolo (written an octave down)", 12),
    ("Guitar, bass (written an octave up)", -12),
];

/// (instrument, tuning, open strings low → high as you'd name them)
pub(super) const TUNINGS: &[(&str, &str, &[u8])] = &[
    ("Guitar", "Standard E A D G B E", &[40, 45, 50, 55, 59, 64]),
    ("Guitar", "Drop D (D A D G B E)", &[38, 45, 50, 55, 59, 64]),
    ("Guitar", "DADGAD", &[38, 45, 50, 55, 57, 62]),
    ("Guitar", "Open G (D G D G B D)", &[38, 43, 50, 55, 59, 62]),
    ("Guitar", "Open D (D A D F♯ A D)", &[38, 45, 50, 54, 57, 62]),
    ("Guitar", "Open E (E B E G♯ B E)", &[40, 47, 52, 56, 59, 64]),
    ("Guitar", "Half step down (E♭ A♭ D♭ G♭ B♭ E♭)", &[39, 44, 49, 54, 58, 63]),
    ("Guitar", "Whole step down (D G C F A D)", &[38, 43, 48, 53, 57, 62]),
    ("Guitar", "Drop C (C G C F A D)", &[36, 43, 48, 53, 57, 62]),
    ("Bass", "Standard E A D G", &[28, 33, 38, 43]),
    ("Bass", "5-string B E A D G", &[23, 28, 33, 38, 43]),
    ("Bass", "Drop D (D A D G)", &[26, 33, 38, 43]),
    ("Ukulele", "Standard G C E A (high G)", &[67, 60, 64, 69]),
    ("Ukulele", "Low G (G C E A)", &[55, 60, 64, 69]),
    ("Ukulele", "D tuning (A D F♯ B)", &[69, 62, 66, 71]),
    ("Ukulele", "Baritone D G B E", &[50, 55, 59, 64]),
    ("Mandolin", "G D A E", &[55, 62, 69, 76]),
    ("Irish bouzouki", "G D A D", &[43, 50, 57, 62]),
    ("Violin", "G D A E", &[55, 62, 69, 76]),
    ("Violin", "Cross-tuned A E A E", &[57, 64, 69, 76]),
    ("Viola", "C G D A", &[48, 55, 62, 69]),
    ("Cello", "C G D A", &[36, 43, 50, 57]),
    ("Banjo (5-string)", "Open G (g D G B D)", &[67, 50, 55, 59, 62]),
    ("Banjo (5-string)", "Double C (g C G C D)", &[67, 48, 55, 60, 62]),
    ("Banjo (5-string)", "Sawmill / mountain minor (g D G C D)", &[67, 50, 55, 60, 62]),
];

const IN_TUNE: f32 = 3.0;
const CLOSE: f32 = 10.0;

/// The tuner's state between frames.
#[derive(Default)]
pub(super) struct TunerState {
    /// (time, concert MIDI with cents as the fraction)
    pub hist: VecDeque<(f64, f32)>,
    /// intonation check: per concert note, cents readings of steady stretches
    pub inton: BTreeMap<u8, Vec<f32>>,
    /// the note being held, and since when (for "steady")
    pub held: Option<(u8, f64)>,
    pub recording: bool,
}

fn cents_col(c: f32) -> Color32 {
    if c.abs() <= IN_TUNE {
        GOOD
    } else if c.abs() <= CLOSE {
        YOURS
    } else {
        BAD
    }
}

impl App {
    /// One frame's worth of listening: history, and the intonation check.
    fn tuner_feed(&mut self) -> Option<f32> {
        let now = now_s(&self.t0);
        let r = self.reading(0)?;
        let m = r.written; // concert (no transposition here)
        let st = &mut self.tuner;
        if st.hist.back().map(|h| (h.1 - m).abs() > 1e-4 || now - h.0 > 0.02).unwrap_or(true) {
            st.hist.push_back((now, m));
        }
        while st.hist.front().map(|h| now - h.0 > 4.0).unwrap_or(false) {
            st.hist.pop_front();
        }
        let k = m.round().clamp(0.0, 127.0) as u8;
        match st.held {
            Some((hk, _)) if hk == k => {}
            _ => st.held = Some((k, now)),
        }
        // a steady note (0.4 s on the same one) goes into the intonation check
        if st.recording && st.held.map(|(_, t)| now - t > 0.4).unwrap_or(false) {
            st.inton.entry(k).or_default().push((m - k as f32) * 100.0);
        }
        Some(m)
    }

    pub(super) fn tuner_page(&mut self, ui: &mut egui::Ui) {
        // keep the history going when nothing is heard: gaps show as gaps
        let now = now_s(&self.t0);
        let heard = self.tuner_feed();
        if heard.is_none() {
            self.tuner.held = None;
            while self.tuner.hist.front().map(|h| now - h.0 > 4.0).unwrap_or(false) {
                self.tuner.hist.pop_front();
            }
        }
        ui.horizontal_wrapped(|ui| {
            for (i, (l, tip)) in [("🎯 Chromatic", "Any note: what it is and how far off"), ("🎸 Strings", "Tune a string instrument, standard or alternate tuning"), ("📊 Intonation check", "Play every note of an instrument and see which are sharp or flat")].iter().enumerate() {
                if ui.selectable_label(self.s.tuner_mode == i as u8, RichText::new(*l).size(15.0)).on_hover_text(*tip).clicked() {
                    self.s.tuner_mode = i as u8;
                }
            }
            ui.separator();
            for (on, l, tip) in [(false, "▭ Needle", "A straight scale of ±50 cents with the sweet spot marked"), (true, "◠ Dial", "The notes turn past a fixed pointer, like a strobe dial")] {
                if ui.selectable_label(self.s.tuner_dial == on, l).on_hover_text(tip).clicked() {
                    self.s.tuner_dial = on;
                }
            }
            ui.separator();
            self.mic_row(ui);
        });
        if self.s.tuner_mode != 1 {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Read as").color(text_dim()));
                let ti = self.s.tuner_trans.min(TRANSPOSE.len() - 1);
                egui::ComboBox::from_id_salt("tuner_trans").selected_text(TRANSPOSE[ti].0).width(320.0).show_ui(ui, |ui| {
                    for (i, t) in TRANSPOSE.iter().enumerate() {
                        ui.selectable_value(&mut self.s.tuner_trans, i, t.0);
                    }
                });
                ui.label(RichText::new("Notes show in your instrument's written pitch; Hz is what actually sounds.").size(11.5).color(text_dim()));
            });
        }
        if self.mic.is_none() && std::env::var("NOODLE_FAKE_HZ").is_err() {
            ui.add_space(30.0);
            ui.label(RichText::new("Turn on 🎤 Listen above (pick your audio interface or mic input) and play a note.").size(17.0).color(text_dim()));
            return;
        }
        match self.s.tuner_mode {
            1 => self.tuner_strings(ui, heard),
            2 => self.tuner_inton(ui, heard),
            _ => self.tuner_chromatic(ui, heard),
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
    }

    /// The big readout and needle, for `m` (written MIDI with cents), against `target` if given.
    fn tuner_readout(&self, ui: &mut egui::Ui, m: Option<f32>, target: Option<f32>, hz: Option<f32>) {
        if self.s.tuner_dial {
            return self.tuner_dial(ui, m, target, hz);
        }
        let w = ui.available_width().min(1100.0);
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 250.0), Sense::hover());
        let p = ui.painter_at(r);
        p.rect_filled(r, 14.0, card_hi());
        let Some(m) = m else {
            p.text(r.center(), Align2::CENTER_CENTER, "—  play a note", FontId::proportional(28.0), text_dim());
            return;
        };
        // smooth the number a little (the last ~150 ms)
        let tgt = target.unwrap_or(m.round());
        let cents = (m - tgt) * 100.0;
        let note = theory::note_name_oct(tgt.round().clamp(0.0, 127.0) as u8);
        let col = cents_col(cents);
        p.text(Pos2::new(r.left() + 40.0, r.top() + 70.0), Align2::LEFT_CENTER, &note, FontId::proportional(86.0), col);
        let sign = if cents > 0.05 { "+" } else if cents < -0.05 { "−" } else { "" };
        p.text(Pos2::new(r.right() - 40.0, r.top() + 50.0), Align2::RIGHT_CENTER, format!("{sign}{:.1} ¢", cents.abs()), FontId::proportional(48.0), col);
        let what = if cents.abs() <= IN_TUNE {
            "✓ in tune".to_string()
        } else if cents > 0.0 {
            format!("sharp by {:.1} cents — bring it down", cents)
        } else {
            format!("flat by {:.1} cents — bring it up", -cents)
        };
        p.text(Pos2::new(r.right() - 40.0, r.top() + 100.0), Align2::RIGHT_CENTER, what, FontId::proportional(18.0), col);
        if let Some(hz) = hz {
            p.text(Pos2::new(r.left() + 44.0, r.top() + 128.0), Align2::LEFT_CENTER, format!("{hz:.2} Hz"), FontId::proportional(15.0), text_dim());
        }
        // the needle: −50 … +50 cents, ticks every 5, the in-tune band green
        let bar = Rect::from_min_max(Pos2::new(r.left() + 40.0, r.top() + 160.0), Pos2::new(r.right() - 40.0, r.top() + 200.0));
        let x_of = |c: f32| bar.center().x + c.clamp(-50.0, 50.0) / 50.0 * bar.width() / 2.0;
        p.rect_filled(bar, 6.0, gray(36));
        p.rect_filled(Rect::from_x_y_ranges(x_of(-CLOSE)..=x_of(CLOSE), bar.y_range()), 0.0, YOURS.gamma_multiply(0.18));
        p.rect_filled(Rect::from_x_y_ranges(x_of(-IN_TUNE)..=x_of(IN_TUNE), bar.y_range()), 0.0, GOOD.gamma_multiply(0.45));
        for c in (-50..=50).step_by(5) {
            let x = x_of(c as f32);
            let big = c % 25 == 0;
            p.line_segment([Pos2::new(x, bar.bottom()), Pos2::new(x, bar.bottom() + if big { 9.0 } else { 4.0 })], Stroke::new(1.0_f32, text_dim()));
            if big {
                p.text(Pos2::new(x, bar.bottom() + 20.0), Align2::CENTER_CENTER, if c == 0 { "0".into() } else { format!("{c:+}") }, FontId::proportional(12.0), text_dim());
            }
        }
        p.text(Pos2::new(bar.left(), bar.top() - 10.0), Align2::LEFT_CENTER, "◀ flat", FontId::proportional(12.0), text_dim());
        p.text(Pos2::new(bar.right(), bar.top() - 10.0), Align2::RIGHT_CENTER, "sharp ▶", FontId::proportional(12.0), text_dim());
        let x = x_of(cents);
        p.rect_filled(Rect::from_center_size(Pos2::new(x, bar.center().y), Vec2::new(7.0, bar.height() + 14.0)), 2.0, col);
        if cents.abs() > 50.0 {
            p.text(Pos2::new(x, bar.top() - 10.0), Align2::CENTER_CENTER, "off the scale", FontId::proportional(11.0), col);
        }
    }

    /// The dial: note names on an arc turn under a fixed pointer; the pitch sits where the pointer points.
    fn tuner_dial(&self, ui: &mut egui::Ui, m: Option<f32>, target: Option<f32>, hz: Option<f32>) {
        let w = ui.available_width().min(1100.0);
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 420.0), Sense::hover());
        let p = ui.painter_at(r);
        p.rect_filled(r, 14.0, card_hi());
        // where the dial is turned to, eased so it swings rather than jumps
        let id = ui.id().with("tuner_dial");
        let last = ui.ctx().data(|d| d.get_temp::<f32>(id)).unwrap_or(m.unwrap_or(69.0));
        let pos = match m {
            Some(m) => ui.ctx().animate_value_with_time(id.with("a"), m, 0.09),
            None => last,
        };
        if let Some(m) = m {
            ui.ctx().data_mut(|d| d.insert_temp(id, m));
        }
        let lit = m.is_some();
        let tgt = target.unwrap_or(m.map(|m| m.round()).unwrap_or(pos.round()));
        let cents = m.map(|m| (m - tgt) * 100.0);
        let col = cents.map(cents_col).unwrap_or(text_dim());
        // the arc: a big circle whose top is near the top of the card
        let rad = (w * 0.95).clamp(520.0, 1050.0);
        let c = Pos2::new(r.center().x, r.top() + 62.0 + rad);
        let deg = 13.0f32; // degrees per semitone
        let at = |a: f32, rr: f32| Pos2::new(c.x + rr * a.sin(), c.y - rr * a.cos());
        let ink = if lit { Color32::from_rgb(78, 128, 168) } else { gray(90) };
        let first = (pos - 5.0).floor() as i32;
        for step in (first * 10)..=((pos + 5.0).ceil() as i32 * 10) {
            let semis = step as f32 / 10.0;
            let a = ((semis - pos) * deg).to_radians();
            if a.abs() > 70f32.to_radians() {
                continue;
            }
            let fade = (1.0 - (a.abs() / 70f32.to_radians()).powf(1.6)).clamp(0.0, 1.0);
            let on_note = step % 10 == 0;
            let half = step % 5 == 0;
            let (len, th) = if on_note { (44.0f32, 5.0f32) } else if half { (30.0, 2.5) } else { (22.0, 2.0) };
            p.line_segment([at(a, rad), at(a, rad - len)], Stroke::new(th, ink.gamma_multiply(fade)));
            if on_note && (0..=127).contains(&step.div_euclid(10)) {
                let k = step.div_euclid(10) as u8;
                let name: String = theory::note_name_oct(k).trim_end_matches(|ch: char| ch.is_ascii_digit() || ch == '-').to_string();
                let here = lit && (k as f32 - tgt).abs() < 0.5;
                let tc = if here { col } else { ink.gamma_multiply(fade) };
                let g = p.layout_no_wrap(name, FontId::proportional(80.0), tc);
                let mid = at(a, rad - 100.0);
                let (s, co) = a.sin_cos();
                let half_v = g.size() / 2.0;
                let off = Vec2::new(-half_v.x * co + half_v.y * s, -half_v.x * s - half_v.y * co);
                p.add(egui::epaint::TextShape::new(mid + off, g, tc).with_angle(a));
            }
        }
        // the fixed pointer, coloured by how close
        let tip = Pos2::new(c.x, r.top() + 62.0 + 6.0);
        p.add(egui::Shape::convex_polygon(vec![tip, Pos2::new(c.x - 36.0, tip.y - 54.0), Pos2::new(c.x + 36.0, tip.y - 54.0)], if lit { col } else { gray(70) }, Stroke::NONE));
        // the reading, under the dial
        let y = r.top() + 250.0;
        match m {
            None => {
                p.text(Pos2::new(c.x, y + 40.0), Align2::CENTER_CENTER, "—  play a note", FontId::proportional(26.0), text_dim());
            }
            Some(_) => {
                let cents = cents.unwrap_or(0.0);
                p.text(Pos2::new(c.x, y + 10.0), Align2::CENTER_CENTER, theory::note_name_oct(tgt.round().clamp(0.0, 127.0) as u8), FontId::proportional(64.0), col);
                if let Some(hz) = hz {
                    p.text(Pos2::new(c.x, y + 74.0), Align2::CENTER_CENTER, format!("{hz:.1} Hz"), FontId::proportional(40.0), ink);
                }
                let sign = if cents > 0.05 { "+" } else if cents < -0.05 { "−" } else { "" };
                let what = if cents.abs() <= IN_TUNE { "✓ in tune".to_string() } else if cents > 0.0 { format!("{sign}{:.1} ¢  sharp — bring it down", cents.abs()) } else { format!("{sign}{:.1} ¢  flat — bring it up", cents.abs()) };
                let what = if cents.abs() <= IN_TUNE { format!("{sign}{:.1} ¢  {what}", cents.abs()) } else { what };
                p.text(Pos2::new(c.x, y + 125.0), Align2::CENTER_CENTER, what, FontId::proportional(24.0), col);
            }
        }
        p.text(Pos2::new(c.x - 50.0, r.top() + 22.0), Align2::RIGHT_CENTER, "◀ flat", FontId::proportional(13.0), text_dim());
        p.text(Pos2::new(c.x + 50.0, r.top() + 22.0), Align2::LEFT_CENTER, "sharp ▶", FontId::proportional(13.0), text_dim());
    }

    /// The last 4 s: cents against the nearest note (or the target), to see a note drift.
    fn tuner_trace(&self, ui: &mut egui::Ui, target: Option<f32>) {
        let w = ui.available_width().min(1100.0);
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 120.0), Sense::hover());
        let p = ui.painter_at(r);
        p.rect_filled(r, 10.0, card_hi());
        let now = now_s(&self.t0);
        let y_of = |c: f32| r.center().y - c.clamp(-50.0, 50.0) / 50.0 * (r.height() / 2.0 - 8.0);
        for c in [-25.0f32, 0.0, 25.0] {
            p.line_segment([Pos2::new(r.left() + 30.0, y_of(c)), Pos2::new(r.right() - 6.0, y_of(c))], Stroke::new(if c == 0.0 { 1.2_f32 } else { 0.6 }, text_dim().gamma_multiply(0.6)));
            p.text(Pos2::new(r.left() + 6.0, y_of(c)), Align2::LEFT_CENTER, if c == 0.0 { "0".into() } else { format!("{c:+}") }, FontId::proportional(10.0), text_dim());
        }
        p.rect_filled(Rect::from_x_y_ranges(r.left() + 30.0..=r.right() - 6.0, y_of(IN_TUNE)..=y_of(-IN_TUNE)), 0.0, GOOD.gamma_multiply(0.15));
        let x_of = |t: f64| r.right() - 6.0 - ((now - t) / 4.0) as f32 * (r.width() - 36.0);
        let mut prev: Option<(Pos2, i32)> = None;
        let off = TRANSPOSE[self.s.tuner_trans.min(TRANSPOSE.len() - 1)].1 as f32;
        for &(t, m) in &self.tuner.hist {
            let m = m - off;
            let tgt = target.unwrap_or(m.round());
            let c = (m - tgt) * 100.0;
            let pt = Pos2::new(x_of(t), y_of(c));
            let k = m.round() as i32;
            if let Some((q, pk)) = prev {
                if pk == k && (pt.x - q.x) < 20.0 {
                    p.line_segment([q, pt], Stroke::new(2.0_f32, cents_col(c)));
                }
            }
            prev = Some((pt, k));
        }
        p.text(Pos2::new(r.right() - 10.0, r.top() + 10.0), Align2::RIGHT_CENTER, "last 4 seconds", FontId::proportional(10.5), text_dim());
    }

    fn tuner_chromatic(&mut self, ui: &mut egui::Ui, heard: Option<f32>) {
        let off = TRANSPOSE[self.s.tuner_trans.min(TRANSPOSE.len() - 1)].1 as f32;
        // the number: the median of the last ~150 ms, steadier than one reading
        let now = now_s(&self.t0);
        let mut recent: Vec<f32> = self.tuner.hist.iter().filter(|h| now - h.0 < 0.15).map(|h| h.1).collect();
        recent.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let m = heard.map(|h| recent.get(recent.len() / 2).copied().unwrap_or(h) - off);
        let hz = heard.map(|_| self.heard.hz()).filter(|h| *h > 0.0).or_else(|| m.map(|m| self.s.a4 * 2f32.powf((m + off - 69.0) / 12.0)));
        self.tuner_readout(ui, m, None, hz);
        ui.add_space(6.0);
        self.tuner_trace(ui, None);
        ui.label(RichText::new(format!("Green: within {IN_TUNE:.0} cents (as good as ears get). Amber: within {CLOSE:.0}. A cent is a hundredth of a semitone.")).size(12.0).color(text_dim()));
    }

    fn tuner_strings(&mut self, ui: &mut egui::Ui, heard: Option<f32>) {
        let ti = self.s.tuner_tuning.min(TUNINGS.len() - 1);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Tuning").color(text_dim()));
            let (inst, name, _) = TUNINGS[ti];
            egui::ComboBox::from_id_salt("tuner_tuning").selected_text(format!("{inst} — {name}")).width(380.0).show_ui(ui, |ui| {
                let mut last = "";
                for (i, (inst, name, _)) in TUNINGS.iter().enumerate() {
                    if *inst != last {
                        ui.label(RichText::new(*inst).strong().color(YOURS));
                        last = inst;
                    }
                    if ui.selectable_label(i == ti, format!("   {name}")).on_hover_text("Tune to this").clicked() {
                        self.s.tuner_tuning = i;
                        self.s.tuner_string = None;
                    }
                }
            });
        });
        let strings = TUNINGS[self.s.tuner_tuning.min(TUNINGS.len() - 1)].2;
        // the string being tuned: the one picked, else the nearest to what's heard
        let auto = heard.and_then(|m| strings.iter().enumerate().min_by(|a, b| (*a.1 as f32 - m).abs().partial_cmp(&(*b.1 as f32 - m).abs()).unwrap()).filter(|(_, s)| (**s as f32 - m).abs() < 3.5).map(|(i, _)| i));
        let cur = self.s.tuner_string.or(auto);
        let mut play: Option<u8> = None;
        ui.horizontal_wrapped(|ui| {
            for (i, &s) in strings.iter().enumerate() {
                let on = cur == Some(i);
                let in_tune = on && heard.map(|m| ((m - s as f32) * 100.0).abs() <= IN_TUNE).unwrap_or(false);
                let fill = if in_tune { GOOD } else if on { YOURS } else { card_bg() };
                let b = egui::Button::new(RichText::new(theory::note_name_oct(s)).size(22.0).color(if on { Color32::BLACK } else { fg() })).fill(fill).min_size(Vec2::new(86.0, 52.0)).corner_radius(8.0);
                let resp = ui.add(b).on_hover_text("Click: hear this string's note, and tune just this one (click again for automatic)");
                if resp.clicked() {
                    self.s.tuner_string = if self.s.tuner_string == Some(i) { None } else { Some(i) };
                    play = Some(s);
                }
            }
            ui.label(RichText::new(if self.s.tuner_string.is_some() { "locked on one string" } else { "finds the string you play" }).size(12.0).color(text_dim()));
        });
        if let Some(k) = play {
            let tx = self.tx.clone();
            let _ = tx.send(Cmd::RawNote { key: k, vel: 96 });
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                let _ = tx.send(Cmd::RawNote { key: k, vel: 0 });
            });
        }
        let target = cur.map(|i| strings[i] as f32);
        let hz = heard.map(|_| self.heard.hz()).filter(|h| *h > 0.0).or_else(|| heard.map(|m| self.s.a4 * 2f32.powf((m - 69.0) / 12.0)));
        // strings: always concert pitch
        let saved = self.s.tuner_trans;
        self.s.tuner_trans = 0;
        self.tuner_readout(ui, heard.filter(|_| target.is_some()), target, hz);
        if let (Some(m), Some(t)) = (heard, target) {
            let c = (m - t) * 100.0;
            if c.abs() > IN_TUNE {
                ui.label(RichText::new(if c < 0.0 { "▲ Tighten (tune up)" } else { "▼ Loosen (tune down)" }).size(22.0).color(cents_col(c)));
            }
        }
        ui.add_space(6.0);
        self.tuner_trace(ui, target);
        self.s.tuner_trans = saved;
    }

    fn tuner_inton(&mut self, ui: &mut egui::Ui, heard: Option<f32>) {
        let off = TRANSPOSE[self.s.tuner_trans.min(TRANSPOSE.len() - 1)].1;
        ui.horizontal_wrapped(|ui| {
            let rec = self.tuner.recording;
            if big_toggle(ui, rec, if rec { "■ STOP" } else { "● START" }, BAD, Vec2::new(120.0, 34.0)).on_hover_text("While it's on, every note you hold steady (½ s or more) is measured").clicked() {
                self.tuner.recording = !rec;
            }
            if ui.button("Clear").on_hover_text("Clear it").clicked() {
                self.tuner.inton.clear();
            }
            ui.label(RichText::new("Play each note of the instrument in turn, holding it steady for a second or two, as you'd normally play it. Then read the chart.").size(12.5).color(text_dim()));
        });
        // what's playing now, small
        let m = heard.map(|h| h - off as f32);
        let hz = heard.map(|_| self.heard.hz()).filter(|h| *h > 0.0);
        self.tuner_readout(ui, m, None, hz);
        // per note: the median of its steady readings
        let rows: Vec<(u8, f32, usize)> = self
            .tuner
            .inton
            .iter()
            .filter(|(_, v)| v.len() >= 4)
            .map(|(k, v)| {
                let mut s = v.clone();
                s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                (*k, s[s.len() / 2], v.len())
            })
            .collect();
        if rows.is_empty() {
            return;
        }
        ui.add_space(8.0);
        let w = ui.available_width().min(1100.0);
        let bw = ((w - 60.0) / rows.len() as f32).clamp(26.0, 70.0);
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 230.0), Sense::hover());
        let p = ui.painter_at(r);
        p.rect_filled(r, 10.0, card_hi());
        let mid = r.top() + 100.0;
        let y_of = |c: f32| mid - c.clamp(-50.0, 50.0) / 50.0 * 80.0;
        for c in [-50.0f32, -25.0, -10.0, 0.0, 10.0, 25.0, 50.0] {
            p.line_segment([Pos2::new(r.left() + 40.0, y_of(c)), Pos2::new(r.right() - 10.0, y_of(c))], Stroke::new(if c == 0.0 { 1.3_f32 } else { 0.5 }, text_dim().gamma_multiply(0.5)));
            p.text(Pos2::new(r.left() + 34.0, y_of(c)), Align2::RIGHT_CENTER, if c == 0.0 { "0".into() } else { format!("{c:+}") }, FontId::proportional(10.0), text_dim());
        }
        for (i, (k, c, _)) in rows.iter().enumerate() {
            let x = r.left() + 50.0 + bw * (i as f32 + 0.5);
            let col = cents_col(*c);
            p.rect_filled(Rect::from_x_y_ranges(x - bw * 0.32..=x + bw * 0.32, y_of(c.max(0.0))..=y_of(c.min(0.0))), 2.0, col);
            p.text(Pos2::new(x, mid + 98.0), Align2::CENTER_CENTER, theory::note_name_oct((*k as i32 - off).clamp(0, 127) as u8), FontId::proportional(12.0), fg());
            p.text(Pos2::new(x, mid + 114.0), Align2::CENTER_CENTER, format!("{:+.0}", c), FontId::proportional(11.0), col);
        }
        // the summary: everything off together, or some notes on their own
        // the middle of the pack sets the baseline, so one stray note can't drag it
        let mut sorted: Vec<f32> = rows.iter().map(|r| r.1).collect();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let base = sorted[sorted.len() / 2];
        let name = |k: u8| theory::note_name_oct((k as i32 - off).clamp(0, 127) as u8);
        let odd: Vec<String> = rows.iter().filter(|r| (r.1 - base).abs() > 8.0).map(|r| format!("{} {:+.0}", name(r.0), r.1 - base)).collect();
        let rest: Vec<f32> = rows.iter().filter(|r| (r.1 - base).abs() <= 8.0).map(|r| r.1).collect();
        let n = rest.len().max(1) as f32;
        let mean = rest.iter().sum::<f32>() / n;
        let spread = (rest.iter().map(|c| (c - mean).powi(2)).sum::<f32>() / n).sqrt();
        let most = if odd.is_empty() { "Every note".to_string() } else { format!("{} of {} notes", rest.len(), rows.len()) };
        let mut s = format!("{most}: on average {mean:+.1} cents, give or take {spread:.1}.");
        if mean.abs() > 5.0 && spread < 6.0 {
            s.push_str(if mean < 0.0 {
                " They're flat together — that's the length of the whole instrument, not the holes. A longer bore sounds lower, so a joint pulled out or a gap at a tenon flattens everything. Push the joint in a little (or shorten the gap) and check again."
            } else {
                " They're sharp together — the whole instrument is a touch short. Pull the joint out a little and check again."
            });
        } else if mean.abs() <= 5.0 && spread < 6.0 {
            s.push_str(" That's well in tune.");
        }
        if !odd.is_empty() {
            s.push_str(&format!(" Off on their own, against the rest: {}. A single stray note points at what's particular to it — its own hole (size, undercut, something stuck in it), or a leak just above it.", odd.join(", ")));
        }
        ui.set_max_width(r.width());
        ui.add(egui::Label::new(RichText::new(s).size(14.0)).wrap());
        ui.label(RichText::new("Your breath and the room move the pitch too: warm the instrument up first (a cold bore plays flat), blow as you normally would, and check a note twice if it looks odd.").size(12.0).color(text_dim()));
    }
}
