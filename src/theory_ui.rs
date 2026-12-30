// Noodle — Learn › Theory › Basics: the music theory cheat sheet, drawn and playable.
// Note lengths (with their jianpu), intervals on a keyboard, the circle of fifths, time
// signatures, loud and soft, and the signs you'll meet on a page.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;

/// (name, beats, jianpu)
const LENGTHS: [(&str, f32, &str); 5] = [("Whole note", 4.0, "1 - - -"), ("Half note", 2.0, "1 -"), ("Quarter note", 1.0, "1"), ("Eighth note", 0.5, "1 (one line under)"), ("Sixteenth note", 0.25, "1 (two lines under)")];

/// (short name, name, semitones)
const INTERVALS: [(&str, &str, u8); 13] = [
    ("P1", "Unison", 0),
    ("m2", "Minor 2nd", 1),
    ("M2", "Major 2nd", 2),
    ("m3", "Minor 3rd", 3),
    ("M3", "Major 3rd", 4),
    ("P4", "Perfect 4th", 5),
    ("TT", "Tritone", 6),
    ("P5", "Perfect 5th", 7),
    ("m6", "Minor 6th", 8),
    ("M6", "Major 6th", 9),
    ("m7", "Minor 7th", 10),
    ("M7", "Major 7th", 11),
    ("P8", "Octave", 12),
];

/// The circle of fifths, from C clockwise: (major, minor, sharps(+) / flats(−)).
const CIRCLE: [(&str, &str, i8); 12] = [
    ("C", "Am", 0),
    ("G", "Em", 1),
    ("D", "Bm", 2),
    ("A", "F♯m", 3),
    ("E", "C♯m", 4),
    ("B", "G♯m", 5),
    ("F♯/G♭", "D♯m", 6),
    ("D♭", "B♭m", -5),
    ("A♭", "Fm", -4),
    ("E♭", "Cm", -3),
    ("B♭", "Gm", -2),
    ("F", "Dm", -1),
];

/// (signature, how it's counted, what it sounds like, beats as (strong?) per bar, beat length in ms at a moderate pace)
const METERS: [(&str, &str, &str, &[bool], u64); 6] = [
    ("2/4", "1 2", "polkas, marches", &[true, false], 420),
    ("3/4", "1 2 3", "waltzes, mazurkas", &[true, false, false], 420),
    ("4/4", "1 2 3 4", "reels, hornpipes, most pop", &[true, false, false, false], 420),
    ("6/8", "1 2 3 4 5 6", "jigs: two beats of three", &[true, false, false, true, false, false], 200),
    ("9/8", "1 2 3 4 5 6 7 8 9", "slip jigs: three beats of three", &[true, false, false, true, false, false, true, false, false], 200),
    ("12/8", "1 2 3 … 12", "slides, slow blues: four beats of three", &[true, false, false, true, false, false, true, false, false, true, false, false], 170),
];

/// (mark, name, meaning, velocity)
const DYNAMICS: [(&str, &str, &str, u8); 6] = [("pp", "pianissimo", "very soft", 22), ("p", "piano", "soft", 40), ("mp", "mezzo piano", "medium soft", 58), ("mf", "mezzo forte", "medium loud", 78), ("f", "forte", "loud", 100), ("ff", "fortissimo", "very loud", 124)];

const SIGNS: [(&str, &str); 14] = [
    ("|: … :|", "Repeat: play the bars between the signs twice"),
    ("1.  2.", "First and second endings: the first time take 1., the repeat skips to 2."),
    ("D.C.", "Da capo: go back to the beginning"),
    ("D.S.", "Dal segno: go back to the sign (an S with a slash and two dots)"),
    ("Fine", "The end, when you've been sent back"),
    ("Coda", "Jump to the coda (the tail) when told to"),
    ("fermata", "An arch with a dot over a note: hold it as long as you like"),
    ("♯  ♭  ♮", "Sharp: a half step up · flat: a half step down · natural: cancels them"),
    ("tie", "A curve joining two of the same note: hold it through"),
    ("slur", "A curve over different notes: play them smoothly, one breath or bow"),
    ("staccato  ·", "A dot over the note: short and detached"),
    ("accent  >", "Lean on that note"),
    ("grace note", "A tiny note just before the beat: a flick (a cut, in trad)"),
    ("crescendo  <", "Get louder; decrescendo (>) gets softer"),
];

impl App {
    /// Play a short sequence: each step is (notes, length in ms, velocity).
    fn tb_play(&self, seq: Vec<(Vec<u8>, u64, u8)>) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            for (keys, ms, vel) in seq {
                for k in &keys {
                    let _ = tx.send(Cmd::RawNote { key: *k, vel });
                }
                std::thread::sleep(std::time::Duration::from_millis(ms.saturating_sub(30)));
                for k in &keys {
                    let _ = tx.send(Cmd::RawNote { key: *k, vel: 0 });
                }
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
        });
    }

    pub(super) fn theory_basics(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.label(RichText::new("The basics you need to read, play and write music. Click anything to hear it.").size(13.0).color(text_dim()));
        ui.add_space(6.0);
        // two columns of cards (one on a narrow window), row by row so nothing runs off the side
        let two = ui.available_width() >= 900.0;
        // (each card has 12 px of margin a side, and 12 between them)
        let w = if two { (ui.available_width() - 12.0 - 48.0 - 8.0) / 2.0 } else { ui.available_width() - 32.0 };
        type Card = fn(&mut App, &mut egui::Ui);
        let cards: [(&str, Card); 6] = [
            ("HOW LONG A NOTE LASTS", |s, ui| s.tb_lengths(ui)),
            ("INTERVALS: THE DISTANCE BETWEEN TWO NOTES", |s, ui| s.tb_intervals(ui)),
            ("KEYS AND THE CIRCLE OF FIFTHS", |s, ui| s.tb_circle(ui)),
            ("TIME SIGNATURES", |s, ui| s.tb_meters(ui)),
            ("LOUD AND SOFT", |s, ui| s.tb_dynamics(ui)),
            ("SIGNS YOU'LL MEET", |_, ui| {
                egui::Grid::new("tb_signs").num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
                    for (m, d) in SIGNS {
                        ui.label(RichText::new(m).size(14.0).strong());
                        ui.add(egui::Label::new(RichText::new(d).size(12.5).color(text_dim())).wrap());
                        ui.end_row();
                    }
                });
            }),
        ];
        for pair in cards.chunks(if two { 2 } else { 1 }) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for (title, f) in pair {
                    self.tb_card(ui, title, w, *f);
                }
            });
            ui.add_space(10.0);
        }
    }

    fn tb_card(&mut self, ui: &mut egui::Ui, title: &str, w: f32, add: impl FnOnce(&mut Self, &mut egui::Ui)) {
        egui::Frame::new().fill(card_bg()).corner_radius(10.0).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.set_width(w);
            ui.vertical(|ui| {
                ui.label(RichText::new(title).size(12.0).strong().color(text_dim()));
                ui.add_space(4.0);
                add(self, ui);
            });
        });
    }

    fn tb_lengths(&mut self, ui: &mut egui::Ui) {
        let beat = 500u64; // 120 a minute
        for (i, (name, beats, jp)) in LENGTHS.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, 6.0, LIVE.gamma_multiply(0.1));
            }
            let p = ui.painter();
            draw_note(p, Pos2::new(r.left() + 26.0, r.center().y + 8.0), i, fg());
            p.text(Pos2::new(r.left() + 60.0, r.center().y), Align2::LEFT_CENTER, *name, FontId::proportional(15.0), fg());
            let b = if *beats >= 1.0 { format!("{} beat{}", *beats as u32, if *beats > 1.0 { "s" } else { "" }) } else { format!("{} beat", if *beats == 0.5 { "½" } else { "¼" }) };
            p.text(Pos2::new(r.left() + 220.0, r.center().y), Align2::LEFT_CENTER, b, FontId::proportional(14.0), text_dim());
            p.text(Pos2::new(r.right() - 4.0, r.center().y), Align2::RIGHT_CENTER, format!("jianpu {jp}"), FontId::proportional(12.0), text_dim());
            if resp.clicked() {
                // a bar of beats to count along with, then the note held for its length
                let mut seq: Vec<(Vec<u8>, u64, u8)> = (0..4).map(|_| (vec![84], beat, 50)).collect();
                seq.push((vec![72], (beat as f32 * beats) as u64, 96));
                self.tb_play(seq);
            }
        }
        ui.label(RichText::new("Each one is half the one above. A dot after a note adds half again: a dotted half lasts 3 beats, a dotted quarter 1½. Rests are silences of the same lengths.").size(12.0).color(text_dim()));
    }

    fn tb_intervals(&mut self, ui: &mut egui::Ui) {
        let hid = ui.id().with("tb_iv");
        let hov: Option<usize> = ui.ctx().data(|d| d.get_temp(hid));
        let mut now_hov = None;
        egui::Grid::new("tb_iv_grid").num_columns(3).spacing([10.0, 2.0]).show(ui, |ui| {
            for (i, (s, n, semis)) in INTERVALS.iter().enumerate() {
                let r = ui.selectable_label(hov == Some(i), RichText::new(*s).size(14.0).strong()).on_hover_text("Hear this interval from middle C");
                let r2 = ui.selectable_label(hov == Some(i), RichText::new(*n).size(13.5));
                ui.label(RichText::new(format!("{semis} half step{}", if *semis == 1 { "" } else { "s" })).size(12.5).color(text_dim()));
                ui.end_row();
                if r.hovered() || r2.hovered() {
                    now_hov = Some(i);
                }
                if r.clicked() || r2.clicked() {
                    let top = 60 + semis;
                    self.tb_play(vec![(vec![60], 450, 90), (vec![top], 450, 90), (vec![60, top], 900, 80)]);
                }
            }
        });
        ui.ctx().data_mut(|d| d.insert_temp(hid, now_hov.or(hov)));
        // the two notes on a keyboard
        let semis = INTERVALS[now_hov.or(hov).unwrap_or(7)].2;
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().min(420.0), 70.0), Sense::hover());
        draw_mini_keys(ui.painter(), r, &[60, 60 + semis]);
        ui.label(RichText::new("Hover one to see it on the keys from C; click to hear it up, then together.").size(12.0).color(text_dim()));
    }

    fn tb_circle(&mut self, ui: &mut egui::Ui) {
        let sel_id = ui.id().with("tb_key");
        let sel: usize = ui.ctx().data(|d| d.get_temp(sel_id)).unwrap_or(0);
        let size = ui.available_width().min(340.0);
        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), size), Sense::click());
        let c = Pos2::new(r.left() + size / 2.0, r.center().y);
        let (ro, rm, ri) = (size * 0.48, size * 0.33, size * 0.2);
        let p = ui.painter();
        let hov = resp.hover_pos().and_then(|q| {
            let v = q - c;
            let d = v.length();
            if d < ri || d > ro {
                return None;
            }
            // angle from the top, clockwise
            let a = v.x.atan2(-v.y).rem_euclid(std::f32::consts::TAU);
            Some(((a / std::f32::consts::TAU * 12.0 + 0.5) as usize) % 12)
        });
        for (i, (maj, min, n)) in CIRCLE.iter().enumerate() {
            let a0 = (i as f32 - 0.5) / 12.0 * std::f32::consts::TAU;
            let a1 = (i as f32 + 0.5) / 12.0 * std::f32::consts::TAU;
            let col = if i == sel {
                LIVE
            } else if hov == Some(i) {
                LIVE.gamma_multiply(0.4)
            } else if *n > 0 {
                Color32::from_rgb(0x2b, 0x3a, 0x55)
            } else if *n < 0 {
                Color32::from_rgb(0x4a, 0x2f, 0x3c)
            } else {
                Color32::from_rgb(0x3a, 0x3a, 0x3a)
            };
            let pt = |a: f32, rr: f32| c + Vec2::new(a.sin(), -a.cos()) * rr;
            let mut ring: Vec<Pos2> = (0..=8).map(|k| pt(a0 + (a1 - a0) * k as f32 / 8.0, ro)).collect();
            ring.extend((0..=8).rev().map(|k| pt(a0 + (a1 - a0) * k as f32 / 8.0, ri)));
            p.add(egui::Shape::Path(egui::epaint::PathShape { points: ring, closed: true, fill: col, stroke: egui::epaint::PathStroke::new(1.5_f32, bg()) }));
            let am = (a0 + a1) / 2.0;
            let ink = if i == sel { Color32::BLACK } else { fg() };
            p.text(pt(am, (ro + rm) / 2.0), Align2::CENTER_CENTER, *maj, FontId::proportional(size * 0.055), ink);
            p.text(pt(am, (rm + ri) / 2.0), Align2::CENTER_CENTER, *min, FontId::proportional(size * 0.04), if i == sel { Color32::BLACK } else { text_dim() });
        }
        p.circle_stroke(c, rm, Stroke::new(1.0_f32, bg()));
        p.text(c, Align2::CENTER_CENTER, "major\noutside\n\nminor\ninside", FontId::proportional(size * 0.033), text_dim());
        if resp.clicked() {
            if let Some(i) = hov {
                ui.ctx().data_mut(|d| d.insert_temp(sel_id, i));
                // I – IV – V – I in that key
                let root = 60 + ((i * 7) % 12) as u8;
                let root = if root > 66 { root - 12 } else { root };
                let triad = |r: u8| vec![r, r + 4, r + 7];
                self.tb_play(vec![(triad(root), 500, 80), (triad(root + 5), 500, 80), (triad(root + 7), 500, 80), (triad(root), 900, 80)]);
            }
        }
        // what the picked key has in its signature
        let (maj, min, n) = CIRCLE[sel];
        const SHARPS: [&str; 7] = ["F♯", "C♯", "G♯", "D♯", "A♯", "E♯", "B♯"];
        const FLATS: [&str; 7] = ["B♭", "E♭", "A♭", "D♭", "G♭", "C♭", "F♭"];
        let sig = match n {
            0 => "no sharps or flats".to_string(),
            n if n > 0 => format!("{n} sharp{}: {}", if n > 1 { "s" } else { "" }, SHARPS[..n as usize].join(" ")),
            n => format!("{} flat{}: {}", -n, if n < -1 { "s" } else { "" }, FLATS[..(-n) as usize].join(" ")),
        };
        let tx = Pos2::new(r.left() + size + 16.0, r.top() + 10.0);
        let g = ui.painter().layout(
            format!("{maj} major\n{sig}\n\nIts relative minor, {min}, has the same key signature.\n\nClockwise, each key is a 5th up and has one more sharp; anticlockwise, one more flat.\n\nClick a key to hear I – IV – V – I."),
            FontId::proportional(13.0),
            fg(),
            (r.right() - tx.x).max(120.0),
        );
        ui.painter().galley(tx, g, fg());
    }

    fn tb_meters(&mut self, ui: &mut egui::Ui) {
        for (sig, count, what, beats, ms) in METERS {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, 6.0, LIVE.gamma_multiply(0.1));
            }
            let p = ui.painter();
            p.text(Pos2::new(r.left() + 6.0, r.center().y), Align2::LEFT_CENTER, sig, FontId::proportional(20.0), fg());
            // the beats: big dots are the strong ones
            for (i, strong) in beats.iter().enumerate() {
                let x = r.left() + 64.0 + i as f32 * 14.0;
                p.circle_filled(Pos2::new(x, r.center().y - 6.0), if *strong { 5.0 } else { 3.0 }, if *strong { LIVE } else { text_dim() });
            }
            p.text(Pos2::new(r.left() + 64.0, r.center().y + 9.0), Align2::LEFT_CENTER, count, FontId::proportional(11.0), text_dim());
            p.text(Pos2::new(r.right() - 4.0, r.center().y), Align2::RIGHT_CENTER, what, FontId::proportional(13.0), text_dim());
            if resp.clicked() {
                let mut seq = Vec::new();
                for _ in 0..2 {
                    for strong in beats.iter() {
                        seq.push((vec![if *strong { 84 } else { 79 }], ms, if *strong { 110 } else { 55 }));
                    }
                }
                self.tb_play(seq);
            }
        }
        ui.label(RichText::new("The top number is how many beats in a bar; the bottom is which note gets the beat (4 = quarter, 8 = eighth). Click one to hear two bars of it.").size(12.0).color(text_dim()));
    }

    fn tb_dynamics(&mut self, ui: &mut egui::Ui) {
        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 120.0), Sense::click());
        let n = DYNAMICS.len();
        let cw = r.width() / n as f32;
        let p = ui.painter();
        for (i, (m, name, what, vel)) in DYNAMICS.iter().enumerate() {
            let cell = Rect::from_min_size(Pos2::new(r.left() + i as f32 * cw, r.top()), Vec2::new(cw - 6.0, r.height()));
            let hov = resp.hover_pos().map(|q| cell.contains(q)).unwrap_or(false);
            let h = 14.0 + (*vel as f32 / 127.0) * 50.0;
            let bar = Rect::from_min_max(Pos2::new(cell.left() + 6.0, cell.top() + 70.0 - h), Pos2::new(cell.right() - 6.0, cell.top() + 70.0));
            p.rect_filled(bar, 4.0, if hov { LIVE } else { LIVE.gamma_multiply(0.45) });
            p.text(Pos2::new(cell.center().x, cell.top() + 84.0), Align2::CENTER_CENTER, *m, FontId::proportional(18.0), fg());
            p.text(Pos2::new(cell.center().x, cell.top() + 102.0), Align2::CENTER_CENTER, *what, FontId::proportional(11.0), text_dim());
            if hov {
                resp.clone().on_hover_text(*name);
            }
            if resp.clicked() && hov {
                self.tb_play(vec![(vec![67], 700, *vel)]);
            }
        }
        ui.label(RichText::new("Click one to hear the same note at that loudness. A hairpin < means get louder (crescendo); > means get softer.").size(12.0).color(text_dim()));
    }
}

/// A note shape: 0 whole, 1 half, 2 quarter, 3 eighth, 4 sixteenth. `at` is the note head.
fn draw_note(p: &egui::Painter, at: Pos2, kind: usize, col: Color32) {
    let hw = 7.5;
    let hh = 5.2;
    if kind <= 1 {
        p.add(egui::Shape::ellipse_stroke(at, Vec2::new(hw, hh), Stroke::new(2.0_f32, col)));
    } else {
        p.add(egui::Shape::ellipse_filled(at, Vec2::new(hw, hh), col));
    }
    if kind >= 1 {
        let x = at.x + hw - 1.0;
        let top = at.y - 30.0;
        p.line_segment([Pos2::new(x, at.y), Pos2::new(x, top)], Stroke::new(1.8_f32, col));
        for f in 0..kind.saturating_sub(2) {
            let y = top + f as f32 * 7.0;
            p.add(egui::Shape::line(vec![Pos2::new(x, y), Pos2::new(x + 7.0, y + 6.0), Pos2::new(x + 8.0, y + 13.0)], Stroke::new(1.8_f32, col)));
        }
    }
}

/// One octave and a bit of keyboard from C4 with `lit` keys coloured.
fn draw_mini_keys(p: &egui::Painter, r: Rect, lit: &[u8]) {
    let whites: Vec<u8> = (60..=74u8).filter(|k| !matches!(k % 12, 1 | 3 | 6 | 8 | 10)).collect();
    let ww = r.width() / whites.len() as f32;
    for (i, k) in whites.iter().enumerate() {
        let kr = Rect::from_min_size(Pos2::new(r.left() + i as f32 * ww, r.top()), Vec2::new(ww - 1.5, r.height()));
        p.rect_filled(kr, 3.0, if lit.contains(k) { LIVE } else { Color32::from_gray(235) });
        if k % 12 == 0 {
            p.text(Pos2::new(kr.center().x, kr.bottom() - 8.0), Align2::CENTER_CENTER, format!("C{}", k / 12 - 1), FontId::proportional(10.0), Color32::from_gray(90));
        }
    }
    for k in 60..=74u8 {
        if matches!(k % 12, 1 | 3 | 6 | 8 | 10) {
            let wi = whites.iter().position(|w| *w > k).unwrap_or(whites.len()) as f32;
            let kr = Rect::from_center_size(Pos2::new(r.left() + wi * ww - 0.75, r.top() + r.height() * 0.3), Vec2::new(ww * 0.6, r.height() * 0.6));
            p.rect_filled(kr, 2.0, if lit.contains(&k) { LIVE } else { Color32::from_gray(25) });
        }
    }
}
