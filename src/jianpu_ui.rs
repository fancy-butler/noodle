// Noodle — the score as jianpu (简谱): the tune's melody in numbers, scrolling
// under the playhead like the staff does.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;
use crate::jianpu;

impl App {
    /// Where "1" is now: the pick in the view bar, else the tune's key (following any
    /// transposition), else the Scale picker, else C.
    pub(super) fn jp_do(&self) -> u8 {
        if (0..12).contains(&self.s.jianpu_do) {
            return self.s.jianpu_do as u8;
        }
        self.jp_do_auto()
    }

    /// A note on a fingering chart as typed jianpu ("#4", "5'", "6,"). With no tune or key
    /// picked, a xiao reads in its own key (1=G on a G xiao); the chart's range sets which
    /// octave is undotted.
    pub(super) fn jp_chart_text(&self, chart: &crate::fingering::Chart, tr: i32, key: u8) -> String {
        // Chinese flutes read in their own key, as on their charts: a G xiao is 1=G with G4
        // undotted, a D dizi 1=D with D5 undotted
        let own = if chart.name.starts_with("Xiao") { Some(67) } else if chart.name.starts_with("Dizi") { Some(74) } else { None };
        let base = match own {
            Some(b) if self.tune_info.is_none() && self.s.jianpu_do < 0 => b + tr,
            _ => {
                let d = self.jp_do();
                let keys: Vec<u8> = chart.fings.iter().map(|f| (f.midi as i32 + tr).clamp(0, 127) as u8).collect();
                jianpu::base_for(&keys, d)
            }
        };
        let (dg, acc, oct) = jianpu::degree(key, base);
        let mut s = String::new();
        s.push_str(match acc {
            1 => "#",
            -1 => "b",
            _ => "",
        });
        s.push_str(&dg.to_string());
        for _ in 0..oct.max(0) {
            s.push('\'');
        }
        for _ in 0..(-oct).max(0) {
            s.push(',');
        }
        s
    }

    /// The "1=" picker for the view bar.
    pub(super) fn jp_key_picker(&mut self, ui: &mut egui::Ui) {
        let auto = format!("1={} (auto)", jianpu::PC_NAMES[self.jp_do_auto() as usize]);
        let cur = if (0..12).contains(&self.s.jianpu_do) { format!("1={}", jianpu::PC_NAMES[self.s.jianpu_do as usize]) } else { auto.clone() };
        egui::ComboBox::from_id_salt("jp_do").selected_text(cur).width(92.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut self.s.jianpu_do, -1, auto).on_hover_text("From the tune's key: \"1\" is the major key that holds its mode (D dorian reads 1=C)");
            for (i, n) in jianpu::PC_NAMES.iter().enumerate() {
                ui.selectable_value(&mut self.s.jianpu_do, i as i8, format!("1={n}"));
            }
        });
    }

    fn jp_do_auto(&self) -> u8 {
        if let Some(i) = &self.tune_info {
            return ((jianpu::do_pc(i.tonic, i.scale) as i32 + self.song_key).rem_euclid(12)) as u8;
        }
        if self.scale_on {
            let sc = &SCALES[self.s.scale_idx.min(SCALES.len() - 1)];
            return jianpu::do_pc(ROOTS[self.s.scale_root].1, sc.name);
        }
        0
    }

    /// The melody in jianpu, scrolling with `pos`.
    pub(super) fn jianpu_strip(&self, ui: &mut egui::Ui, rect: Rect, song: Option<&Arc<Song>>, pos: f64) {
        let painter = ui.painter_at(rect);
        let dark = self.s.score_dark;
        painter.rect_filled(rect, 0.0, if dark { Color32::from_rgb(0x14, 0x17, 0x1c) } else { Color32::from_rgb(0xf3, 0xef, 0xe6) });
        let ink = if dark { Color32::from_rgb(0xd6, 0xdb, 0xe3) } else { Color32::from_rgb(0x1c, 0x1c, 0x22) };
        let hot = if dark { YOURS } else { Color32::from_rgb(0xb0, 0x5a, 0x00) };
        let fs = (rect.height() * 0.2).clamp(16.0, 34.0);
        let left = rect.left() + 12.0;
        let right = rect.right() - 10.0;
        let cy = rect.center().y + fs * 0.15;
        // header: 1=D  2/4
        let do_pc = self.jp_do();
        let meter = self.tune_info.as_ref().map(|i| i.meter.trim().to_string()).filter(|m| !m.is_empty() && m != "none");
        let head = format!("1={}{}", jianpu::PC_NAMES[do_pc as usize], meter.map(|m| format!("   {m}")).unwrap_or_default());
        let hr = painter.text(Pos2::new(left, rect.top() + 6.0), Align2::LEFT_TOP, head, FontId::proportional((fs * 0.62).max(13.0)), ink);
        let Some(song) = song else {
            painter.text(rect.center(), Align2::CENTER_CENTER, "Load a tune to read it in jianpu", FontId::proportional(15.0), ink.gamma_multiply(0.6));
            return;
        };
        let clip_left = left;
        let now_x = left + (right - left) * 0.3;
        let qs = 60.0 / song.qpm.max(1.0) as f64; // seconds per quarter
        let pxq = fs * 3.0; // pixels per quarter note
        let pxs = pxq as f64 / qs;
        let x_of = |t: f64| now_x + ((t - pos) * pxs) as f32;
        painter.line_segment([Pos2::new(now_x, rect.top() + hr.height() + 10.0), Pos2::new(now_x, rect.bottom() - 4.0)], Stroke::new(1.5_f32, LIVE.gamma_multiply(0.5)));
        // the melody: like the staff, a tune's own line (or your part when you've picked one)
        let song_user = self.song_user;
        let melody_only = self.tune_info.is_some();
        let mel: Vec<&crate::song::SongNote> = song
            .notes
            .iter()
            .filter(|n| n.ch != 9)
            .filter(|n| if song_user != 0 { song_user & (1 << n.ch) != 0 } else { !melody_only || n.ch == 0 })
            .collect();
        // one note at a time: the top of any chord
        let mut line: Vec<&crate::song::SongNote> = Vec::new();
        for n in mel {
            match line.last() {
                Some(l) if (n.start - l.start).abs() < 0.01 => {
                    if n.key > l.key {
                        *line.last_mut().unwrap() = n;
                    }
                }
                _ => line.push(n),
            }
        }
        let keys: Vec<u8> = line.iter().map(|n| n.key).collect();
        let base = jianpu::base_for(&keys, do_pc);
        // bar lines
        for b in song.bars.iter() {
            let x = x_of(*b) - fs * 0.12;
            if x > clip_left && x < right {
                painter.line_segment([Pos2::new(x, cy - fs * 0.85), Pos2::new(x, cy + fs * 0.85)], Stroke::new(1.3_f32, ink.gamma_multiply(0.8)));
            }
        }
        // chord names above
        if let Some(info) = &self.tune_info {
            for (t, name) in info.chords.iter() {
                let x = x_of(*t);
                if x > clip_left && x < right {
                    painter.text(Pos2::new(x - 2.0, cy - fs * 1.55), Align2::LEFT_BOTTOM, theory::transpose_chord(name, self.song_key, false), FontId::proportional((fs * 0.55).max(12.0)), ink.gamma_multiply(0.75));
                }
            }
        }
        let quant = |b: f64| (b * 4.0).round().max(1.0) / 4.0;
        // a beat is a quarter, or a dotted quarter in 6/8, 9/8, 12/8 (underlines join within it)
        let beat = if song.compound.unwrap_or(false) { 1.5 } else { 1.0 };
        let beat_of = |t: f64| -> (usize, i64) {
            let bi = song.bars.partition_point(|b| *b <= t + 1e-6);
            let b0 = if bi == 0 { 0.0 } else { song.bars[bi - 1] };
            (bi, ((t - b0) / qs / beat + 1e-3).floor() as i64)
        };
        let digit = |x: f32, txt: &str, col: Color32| {
            painter.text(Pos2::new(x, cy), Align2::LEFT_CENTER, txt, FontId::monospace(fs), col);
        };
        let cw = fs * 0.62; // a digit's width
        for (i, n) in line.iter().enumerate() {
            let next = line.get(i + 1).map(|m| m.start);
            // a breath before the next note isn't a rest; a real gap is
            // tunes play at 90% of the written length (a breath between notes): undo that
            let full = n.start + (n.end - n.start) / 0.9;
            let end = match next {
                Some(s) if (s - full) / qs < 0.3 => s,
                _ => full,
            };
            let x0 = x_of(n.start) + fs * 0.12;
            let x_end = x_of(end);
            if x_end < clip_left || x0 > right + 10.0 {
                continue;
            }
            let b = quant((end - n.start) / qs);
            let now = n.start <= pos && pos < end;
            let col = if now { hot } else { ink };
            let (dg, acc, oct) = jianpu::degree(n.key, base);
            if x0 >= clip_left {
                digit(x0, &dg.to_string(), col);
                if acc != 0 {
                    painter.text(Pos2::new(x0 - 1.0, cy - fs * 0.32), Align2::RIGHT_CENTER, if acc > 0 { "♯" } else { "♭" }, FontId::proportional(fs * 0.55), col);
                }
            }
            // underlines: one per halving below a beat
            let lines = if b >= 1.0 { 0 } else if b >= 0.5 { 1 } else if b >= 0.25 { 2 } else { 3 };
            let joined = next.map(|s| beat_of(s) == beat_of(n.start) && (s - end).abs() < 0.02).unwrap_or(false);
            let ux1 = if joined { x_of(next.unwrap()) } else { (x0 + (b as f32 * pxq).max(cw) - 3.0).max(x0 + cw) };
            for k in 0..lines {
                let y = cy + fs * 0.55 + k as f32 * fs * 0.17;
                painter.line_segment([Pos2::new(x0.max(clip_left), y), Pos2::new(ux1.min(right), y)], Stroke::new((fs * 0.07).max(1.4), col));
            }
            // octave dots: above, or below the underlines
            let dx = x0 + cw * 0.5;
            for k in 0..oct.max(0) {
                painter.circle_filled(Pos2::new(dx, cy - fs * 0.62 - k as f32 * fs * 0.22), fs * 0.075, col);
            }
            for k in 0..(-oct).max(0) {
                painter.circle_filled(Pos2::new(dx, cy + fs * 0.62 + lines as f32 * fs * 0.17 + k as f32 * fs * 0.22), fs * 0.075, col);
            }
            // held: a dash for each further beat; dotted: a dot after
            let whole = b.floor();
            let frac = b - whole;
            for k in 1..(whole as i32) {
                let x = x0 + k as f32 * pxq;
                if x > clip_left && x < right {
                    painter.line_segment([Pos2::new(x, cy), Pos2::new(x + cw, cy)], Stroke::new((fs * 0.08).max(1.6), col));
                }
            }
            let dotted = (b > 1.0 && (frac - 0.5).abs() < 0.01) || (b - 0.75).abs() < 0.01 || (b - 0.375).abs() < 0.07;
            if dotted {
                let x = if b >= 1.0 { x0 + (whole as f32 - 1.0) * pxq + cw * 1.5 } else { x0 + cw * 1.25 };
                painter.circle_filled(Pos2::new(x, cy + fs * 0.05), fs * 0.08, col);
            }
            // a rest in the gap before the next note
            if let Some(s) = next {
                let gap = quant((s - end) / qs);
                if (s - end) / qs >= 0.4 {
                    let rx = x_of(end);
                    if rx > clip_left && rx < right {
                        digit(rx, "0", ink.gamma_multiply(0.7));
                        let rl = if gap >= 1.0 { 0 } else if gap >= 0.5 { 1 } else { 2 };
                        for k in 0..rl {
                            let y = cy + fs * 0.55 + k as f32 * fs * 0.17;
                            painter.line_segment([Pos2::new(rx, y), Pos2::new(rx + cw, y)], Stroke::new((fs * 0.07).max(1.4), ink.gamma_multiply(0.7)));
                        }
                        for k in 1..(gap.floor() as i32) {
                            digit(rx + k as f32 * pxq, "0", ink.gamma_multiply(0.7));
                        }
                    }
                }
            }
        }
    }
}
