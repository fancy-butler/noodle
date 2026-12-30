// Noodle — the score: staff, waterfall, the on-screen piano.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

impl App {
    // ---------- visualisations ----------
    pub(super) fn chord_label(&self, painter: &egui::Painter, rect: Rect) {
        let mut keys: Vec<u8> = (0..128u8).filter(|k| self.held[0][*k as usize] > 0).collect();
        if keys.is_empty() {
            keys = (0..128u8).filter(|k| self.held[2][*k as usize] > 0).collect();
        }
        if let Some((big, small)) = theory::name_chord(&keys, &self.speller()) {
            painter.text(rect.left_top() + Vec2::new(14.0, 8.0), Align2::LEFT_TOP, big, FontId::proportional(34.0), fg());
            painter.text(rect.left_top() + Vec2::new(16.0, 50.0), Align2::LEFT_TOP, small, FontId::proportional(14.0), text_dim());
        }
    }

    pub(super) fn waterfall(&self, ui: &mut egui::Ui, rect: Rect) {
        let (lo, hi) = self.range();
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, deep());
        let now = now_s(&self.t0);
        let mask = self.scale_mask();
        // lanes
        for k in lo..=hi {
            let (x, w, black) = key_x(rect, k, lo, hi);
            if k % 12 == 0 {
                painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.0_f32, gray(34)));
            }
            if mask != 0 && mask & (1 << (k % 12)) != 0 {
                let lane = Rect::from_min_max(Pos2::new(x, rect.top()), Pos2::new(x + w, rect.bottom()));
                let c = if k % 12 == ROOTS[self.s.scale_root].1 { GOOD.gamma_multiply(0.13) } else { GOOD.gamma_multiply(if black { 0.06 } else { 0.05 }) };
                painter.rect_filled(lane, 0.0, c);
            }
        }
        if let Some(song) = &self.song {
            // Synthesia style: song notes fall onto the keys
            let pos = self.view_pos();
            let speed = 160.0f64;
            let horizon = rect.height() as f64 / speed;
            let gstate = self.game.as_ref().filter(|g| Arc::ptr_eq(&g.chart, song));
            let now = now_s(&self.t0);
            for (i, n) in song.notes.iter().enumerate() {
                if n.start > pos + horizon {
                    break;
                }
                if n.end < pos - 0.6 || n.key < lo || n.key > hi || n.ch == 9 {
                    continue;
                }
                let (x, w, black) = key_x(rect, n.key, lo, hi);
                let yours = self.song_user & (1 << n.ch) != 0 || gstate.map(|g| g.mask & (1 << n.ch) != 0).unwrap_or(false);
                let judged = gstate.map(|g| g.state[i]).unwrap_or(game::J_PENDING);
                if judged != game::J_PENDING && judged != game::J_MISS {
                    // hit: burst at the hit line, then gone
                    let age = (now - gstate.unwrap().hit_at[i]) as f32;
                    if age < 0.35 {
                        let c = match judged {
                            game::J_PERFECT => YOURS,
                            game::J_GREAT => GOOD,
                            _ => ARP,
                        };
                        let grow = 1.0 + age * 3.0;
                        let r = Rect::from_center_size(Pos2::new(x + w / 2.0, rect.bottom() - 6.0), Vec2::new(w * grow, 18.0 * grow));
                        painter.rect_filled(r, 6.0, c.gamma_multiply(1.0 - age / 0.35));
                    }
                    continue;
                }
                if n.end < pos {
                    continue;
                }
                let yb = rect.bottom() - ((n.start - pos) * speed) as f32;
                let yt = rect.bottom() - ((n.end - pos) * speed) as f32;
                let base = if judged == game::J_MISS { BAD } else if yours { YOURS } else { SONG };
                let col = if black { base.gamma_multiply(0.75) } else { base };
                let r = Rect::from_min_max(Pos2::new(x + 1.0, yt.max(rect.top())), Pos2::new(x + w - 1.0, yb.min(rect.bottom() + 40.0)));
                painter.rect_filled(r, 3.0, if yours { col } else { col.gamma_multiply(0.6) });
                if yours && judged == game::J_PENDING {
                    painter.rect_stroke(r, 3.0, Stroke::new(1.0_f32, fg().gamma_multiply(0.5)), StrokeKind::Inside);
                }
            }
            // hit line (glows in Game mode)
            if self.game.is_some() {
                for i in 0..12 {
                    let h = 3.0 * i as f32;
                    let band = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - h - 3.0), Pos2::new(rect.right(), rect.bottom() - h));
                    painter.rect_filled(band, 0.0, YOURS.gamma_multiply(0.10 * (1.0 - i as f32 / 12.0)));
                }
            }
            painter.line_segment([Pos2::new(rect.left(), rect.bottom() - 1.0), Pos2::new(rect.right(), rect.bottom() - 1.0)], Stroke::new(2.0_f32, YOURS.gamma_multiply(0.5)));
            if let Some(g) = self.game.as_ref() {
                let now = now_s(&self.t0);
                // judgement pop-ups float up from the hit line
                for pp in &g.popups {
                    if pp.key < lo || pp.key > hi {
                        continue;
                    }
                    let (x, w, _) = key_x(rect, pp.key, lo, hi);
                    let age = (now - pp.t) as f32;
                    let c = match pp.kind {
                        game::J_PERFECT => YOURS,
                        game::J_GREAT => GOOD,
                        game::J_GOOD => ARP,
                        _ => BAD,
                    };
                    painter.text(Pos2::new(x + w / 2.0, rect.bottom() - 34.0 - age * 70.0), Align2::CENTER_CENTER, pp.text, FontId::proportional(17.0), c.gamma_multiply((1.0 - age / 0.8).max(0.0)));
                }
                // combo + score
                if g.combo >= 3 {
                    let pulse = if g.combo % 25 == 0 { 1.25 } else { 1.0 };
                    painter.text(rect.center_top() + Vec2::new(0.0, 46.0), Align2::CENTER_CENTER, format!("{}", g.combo), FontId::proportional(54.0 * pulse), YOURS.gamma_multiply(0.9));
                    painter.text(rect.center_top() + Vec2::new(0.0, 84.0), Align2::CENTER_CENTER, "COMBO", FontId::proportional(14.0), text_dim());
                }
                // streak glow
                if g.combo >= 25 {
                    painter.rect_stroke(rect.shrink(1.0), 0.0, Stroke::new(3.0_f32, YOURS.gamma_multiply(0.35)), StrokeKind::Inside);
                }
            }
            // your notes still glow at the bottom
            for b in self.bars.iter().filter(|b| b.end.is_none() && b.key >= lo && b.key <= hi) {
                let (x, w, _) = key_x(rect, b.key, lo, hi);
                let r = Rect::from_min_max(Pos2::new(x, rect.bottom() - 16.0), Pos2::new(x + w, rect.bottom()));
                painter.rect_filled(r, 2.0, SRC_COL[(b.src as usize).min(2)]);
            }
            if self.p.song_waiting.load(Relaxed) {
                painter.text(rect.right_top() + Vec2::new(-14.0, 10.0), Align2::RIGHT_TOP, "⏳ your turn — play the yellow notes", FontId::proportional(18.0), YOURS);
            }
        } else {
            // free play: what you play rises from the keys
            let speed = 110.0f64;
            for b in &self.bars {
                if b.key < lo || b.key > hi {
                    continue;
                }
                let end = b.end.unwrap_or(now);
                let yb = rect.bottom() - ((now - end) * speed) as f32;
                let yt = rect.bottom() - ((now - b.start) * speed) as f32;
                if yb < rect.top() {
                    continue;
                }
                let (x, w, black) = key_x(rect, b.key, lo, hi);
                let mut col = SRC_COL[(b.src as usize).min(2)];
                if mask != 0 && b.src == src::LIVE && mask & (1 << (b.key % 12)) == 0 {
                    col = BAD;
                }
                let a = 0.45 + 0.55 * (b.vel as f32 / 127.0);
                let col = if black { col.gamma_multiply(0.8 * a) } else { col.gamma_multiply(a) };
                let r = Rect::from_min_max(Pos2::new(x + 1.5, yt.max(rect.top())), Pos2::new(x + w - 1.5, yb));
                painter.rect_filled(r, 3.0, col);
            }
        }
        self.chord_label(&painter, rect);
        if self.bars.is_empty() && self.song.is_none() {
            painter.text(rect.center(), Align2::CENTER_CENTER, "Just play.", FontId::proportional(40.0), gray(60));
            painter.text(rect.center() + Vec2::new(0.0, 36.0), Align2::CENTER_CENTER, "No keyboard? Your computer keys A W S E D F T G Y H U J K play notes · Z / X shift octave", FontId::proportional(14.0), gray(80));
        }
    }

    /// Draw a SMuFL glyph (Bravura) with its baseline at `y`. `space` = staff space in px.
    pub(super) fn glyph(&self, painter: &egui::Painter, ch: char, x: f32, y: f32, space: f32, col: Color32) -> f32 {
        let font = FontId::new(space * 4.0, FontFamily::Name("music".into()));
        let galley = painter.layout_no_wrap(ch.to_string(), font, col);
        let base = galley.rows.first().map(|r| r.pos.y + r.row.glyphs.first().map(|g| g.pos.y).unwrap_or(0.0)).unwrap_or(0.0);
        let w = galley.size().x;
        painter.galley(Pos2::new(x, y - base), galley, col);
        w
    }

    /// (treble staff only, written an octave up on a "treble 8" clef), from the Staff setting:
    /// Auto puts a single melody (a tune) on one treble staff, songs with a bass on the grand staff.
    pub(super) fn staff_kind(&self) -> (bool, bool) {
        self.staff_kind_of(self.song.as_ref(), false)
    }

    /// The staff for `song` (`part`: one part of an arrangement — always a melody staff).
    pub(super) fn staff_kind_of(&self, song: Option<&Arc<Song>>, part: bool) -> (bool, bool) {
        let lowest = song.and_then(|s| {
            let ch = if s.channels & 1 != 0 { 0 } else { s.channels.trailing_zeros() as u8 };
            s.notes.iter().filter(|n| n.ch == ch).map(|n| n.key).min()
        });
        match self.s.staff_mode {
            1 => (true, false),
            2 => (true, true),
            3 => (false, false),
            _ => {
                let melody = part || self.tune_info.is_some() || song.map(|s| s.channels.count_ones() == 1).unwrap_or(false);
                match (melody, lowest) {
                    // a low melody (low whistle, cello tunes): written an octave up, as they're printed
                    (true, Some(l)) if l < 50 => (true, true),
                    (true, _) => (true, false),
                    // nothing loaded: what you play goes on the grand staff
                    _ => (false, false),
                }
            }
        }
    }

    pub(super) fn score(&self, ui: &mut egui::Ui, rect: Rect) {
        if self.s.jianpu {
            let song = self.song.clone();
            self.jianpu_strip(ui, rect, song.as_ref(), self.view_pos());
            return;
        }
        // an arrangement: a staff for each part that plays notes (not the drones), top to bottom
        if let (Some(a), true) = (&self.arr, self.arr_loaded) {
            let staves: Vec<(&'static str, Arc<Song>, u8)> = a.parts.iter().filter(|p| p.role != "Drones").filter_map(|p| a.staves.get(&p.ch).cloned().map(|s| (p.role, s, p.ch))).collect();
            if !staves.is_empty() {
                let pos = self.p.song_pos.get();
                let h = rect.height() / staves.len() as f32;
                for (i, (role, st, ch)) in staves.iter().enumerate() {
                    let r = Rect::from_min_size(Pos2::new(rect.left(), rect.top() + i as f32 * h), Vec2::new(rect.width(), h));
                    let mk: &[(f64, f64, u8, crate::ornament::Mark)] = a.marks.get(&ch).map(|v| v.as_slice()).unwrap_or(&[]);
                    self.score_staff(ui, r, Some(st), pos, i == 0, Some(role), mk, None);
                    if i > 0 {
                        ui.painter().line_segment([r.left_top(), r.right_top()], Stroke::new(1.0_f32, text_dim().gamma_multiply(0.4)));
                    }
                }
                return;
            }
        }
        let song = self.song.clone();
        self.score_staff(ui, rect, song.as_ref(), self.view_pos(), true, None, &self.orn_marks, None);
    }

    /// One staff (or grand staff) of `song`, scrolling with `pos`. `primary`: the tune's own
    /// staff, with its ornaments, chord names and your part; a part of an arrangement otherwise.
    /// `window`: a printed line of the page, (from, to) in seconds — whole bars laid out across
    /// the line, nothing scrolling, nothing you play drawn over it; with a tab line under it when
    /// the Page view has an instrument for one.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn score_staff(&self, ui: &mut egui::Ui, rect: Rect, song_in: Option<&Arc<Song>>, pos_in: f64, primary: bool, title: Option<&str>, marks: &[(f64, f64, u8, crate::ornament::Mark)], window: Option<(f64, f64)>) {
        let song_opt: Option<Arc<Song>> = song_in.cloned();
        let song_user = if primary && title.is_none() { self.song_user } else { 0 };
        let painter = ui.painter_at(rect);
        let dark = self.s.score_dark;
        painter.rect_filled(rect, 0.0, if dark { Color32::from_rgb(0x14, 0x17, 0x1c) } else { Color32::from_rgb(0xf3, 0xef, 0xe6) });
        // the tab line, under the staff
        let tab = window.and(self.tab_strings());
        let (rect, tab_rect) = match &tab {
            Some((s, _)) => {
                let th = (s.len() as f32 * 13.0 + 18.0).min(rect.height() * 0.45);
                (Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.bottom() - th)), Some(Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - th), rect.max)))
            }
            None => (rect, None),
        };
        let ink = if dark { Color32::from_rgb(0xd6, 0xdb, 0xe3) } else { Color32::from_rgb(0x1c, 0x1c, 0x22) };
        if let Some(t) = title {
            painter.text(rect.left_top() + Vec2::new(16.0, 4.0), Align2::LEFT_TOP, t, FontId::proportional(12.5), ink.gamma_multiply(0.8));
        }
        // which staff: a tune's melody on one treble staff (ledger lines below), a low one on the
        // tenor-style treble an octave down, or the full grand staff for songs with a bass part
        let (treble_only, oct8) = match title {
            // a harp reads a grand staff
            Some("Harp") => (false, false),
            Some(_) => self.staff_kind_of(song_opt.as_ref(), true),
            None => self.staff_kind(),
        };
        // pipe music: every melody stem points down, the gracenotes' up
        let pipe_stems = title.is_none() && !self.orn_marks.is_empty() && (self.s.tune_orn == 2 || (self.s.tune_orn == 0 && self.s.drone_mode == 1 && matches!(Self::orn_style(self.s.pipe_idx), Some(crate::ornament::Style::Highland))));
        let sp = (rect.height() / if treble_only { 15.0 } else { 19.0 }).clamp(6.0, if treble_only { 14.0 } else { 16.0 }); // staff space
        let half = sp / 2.0;
        let cy = rect.center().y + sp * 0.5 + if treble_only { 6.0 * half } else { 0.0 };
        let y_of = |step: i32| cy - step as f32 * half;
        let left = rect.left() + 14.0;
        let right = rect.right() - 10.0;
        let lines: &[i32] = if treble_only { &[2, 4, 6, 8, 10] } else { &[2, 4, 6, 8, 10, -2, -4, -6, -8, -10] };
        let bottom_line = if treble_only { 2 } else { -10 };
        for &s in lines {
            painter.line_segment([Pos2::new(left, y_of(s)), Pos2::new(right, y_of(s))], Stroke::new(1.0_f32, ink.gamma_multiply(0.7)));
        }
        // brace-ish system line
        painter.line_segment([Pos2::new(left, y_of(10)), Pos2::new(left, y_of(bottom_line))], Stroke::new(2.0_f32, ink));
        let clef_x = left + 6.0;
        if self.music_font {
            self.glyph(&painter, if oct8 { '\u{E052}' } else { '\u{E050}' }, clef_x, y_of(4), sp, ink); // G clef on G4 line
            if !treble_only {
                self.glyph(&painter, '\u{E062}', clef_x, y_of(-4), sp, ink); // F clef on F3 line
            }
        } else {
            painter.text(Pos2::new(clef_x, y_of(6)), Align2::LEFT_CENTER, "G", FontId::proportional(sp * 3.0), ink);
            if oct8 {
                painter.text(Pos2::new(clef_x + sp * 0.8, y_of(-1)), Align2::CENTER_CENTER, "8", FontId::proportional(sp * 1.2), ink);
            }
            if !treble_only {
                painter.text(Pos2::new(clef_x, y_of(-6)), Align2::LEFT_CENTER, "F", FontId::proportional(sp * 3.0), ink);
            }
        }
        // a band's parts are each at their own instrument's written pitch (set when the staff was
        // made), not transposed for the instrument you read for
        let woff = if title.is_some() { 0 } else { WRITTEN[(self.s.written as usize).min(WRITTEN.len() - 1)].1 } + if oct8 { 12 } else { 0 };
        let speller = if self.scale_on {
            let pc = ((ROOTS[self.s.scale_root].1 as i32 + woff).rem_euclid(12)) as u8;
            let ri = ROOTS.iter().position(|r| r.1 == pc).unwrap_or(0);
            Speller::for_scale(ri, &SCALES[self.s.scale_idx.min(SCALES.len() - 1)])
        } else {
            Speller::default_sharps()
        };
        let wk = |k: u8| (k as i32 + woff).clamp(0, 127) as u8;
        // key signature from the scale (letters 0 = C … 6 = B); a mixed scale (freygish, harmonic
        // minor) keeps the majority direction and its odd note gets an accidental
        let mut sig = [0i8; 7];
        if self.scale_on {
            for pc in 0..12usize {
                if speller.in_key & (1 << pc) != 0 {
                    let sp_ = speller.table[pc];
                    if sp_.acc != 0 {
                        sig[sp_.letter as usize] = sp_.acc;
                    }
                }
            }
            let sh = sig.iter().filter(|a| **a > 0).count();
            let fl = sig.iter().filter(|a| **a < 0).count();
            if sh > 0 && fl > 0 {
                let keep_sharps = sh > fl;
                for a in sig.iter_mut() {
                    if (*a > 0) != keep_sharps {
                        *a = 0;
                    }
                }
            }
        }
        let n_sig = sig.iter().filter(|a| **a != 0).count();
        {
            const SHARP_ORDER: [(usize, i32); 7] = [(3, 10), (0, 7), (4, 11), (1, 8), (5, 5), (2, 9), (6, 6)];
            const FLAT_ORDER: [(usize, i32); 7] = [(6, 6), (2, 9), (5, 5), (1, 8), (4, 4), (0, 7), (3, 3)];
            let sharps = sig.iter().any(|a| *a > 0);
            let order = if sharps { SHARP_ORDER } else { FLAT_ORDER };
            let mut i = 0;
            for (letter, step) in order {
                if sig[letter] == 0 {
                    continue;
                }
                let x = left + sp * 3.6 + i as f32 * sp * 1.0;
                for st in if treble_only { vec![step] } else { vec![step, step - 14] } {
                    if self.music_font {
                        self.glyph(&painter, if sharps { '\u{E262}' } else { '\u{E260}' }, x, y_of(st), sp, ink);
                    } else {
                        painter.text(Pos2::new(x + sp * 0.4, y_of(st)), Align2::CENTER_CENTER, if sharps { "♯" } else { "♭" }, FontId::proportional(sp * 1.6), ink);
                    }
                }
                i += 1;
            }
        }
        // time signature (from the tune's M: line), after the key signature
        let meter = self.tune_info.as_ref().map(|i| i.meter.trim().to_string()).filter(|m| !m.is_empty() && m != "none").filter(|_| window.is_none_or(|w| w.0 < 1e-3));
        let ts_w = if meter.is_some() { sp * 2.4 } else { 0.0 };
        if let Some(m) = &meter {
            let x = left + sp * 4.0 + n_sig as f32 * sp * 1.0 + if n_sig > 0 { sp * 0.6 } else { 0.0 } + sp * 0.9;
            let staves: Vec<i32> = if treble_only { vec![6] } else { vec![6, -6] };
            for mid in staves {
                if let Some((a, b)) = m.split_once('/') {
                    let f = FontId::proportional(sp * 2.7);
                    painter.text(Pos2::new(x, y_of(mid + 2)), Align2::CENTER_CENTER, a.trim(), f.clone(), ink);
                    painter.text(Pos2::new(x, y_of(mid - 2)), Align2::CENTER_CENTER, b.trim(), f, ink);
                } else {
                    // C = common time, C| = cut time
                    let t = if m.starts_with("C|") { "¢" } else { "C" };
                    painter.text(Pos2::new(x, y_of(mid)), Align2::CENTER_CENTER, t, FontId::proportional(sp * 3.0), ink);
                }
            }
        }
        let has_song = song_opt.is_some();
        let mut now_x = if has_song { left + (right - left) * 0.3 } else { right - 60.0 };
        // room by the beat, not the second: a quarter note gets ~6 staff spaces at any tempo
        let beat_qpm = song_opt.as_ref().map(|s| s.qpm).unwrap_or_else(|| self.p.bpm.get()).clamp(30.0, 300.0);
        let mut px_per_s = ((sp * 6.0 * beat_qpm / 60.0) as f64).max(90.0);
        let clip_left = left + sp * 4.0 + n_sig as f32 * sp * 1.0 + if n_sig > 0 { sp * 0.8 } else { 0.0 } + ts_w;
        let pos_in = if let Some((t0, t1)) = window {
            // the line's bars from its start to its end
            now_x = clip_left + sp * 1.6;
            px_per_s = ((right - sp * 0.2 - now_x) as f64 / (t1 - t0).max(0.1)).max(1.0);
            // the end of the line is a bar line
            painter.line_segment([Pos2::new(right, y_of(10)), Pos2::new(right, y_of(bottom_line))], Stroke::new(1.2_f32, ink.gamma_multiply(0.75)));
            t0
        } else {
            painter.line_segment([Pos2::new(now_x, y_of(14)), Pos2::new(now_x, y_of(-14))], Stroke::new(1.5_f32, LIVE.gamma_multiply(0.5)));
            pos_in
        };
        let in_window = |t: f64| window.is_none_or(|(a, b)| t >= a - 1e-4 && t < b - 1e-4);

        // note values: how many quarter notes a duration is, to the nearest written value
        // (whole, dotted half, half, dotted quarter, quarter, dotted eighth, eighth, sixteenth)
        let value_of = |beats: f32| -> (u8, u8, bool) {
            // (head: 0 whole 1 half 2 black, flags, dotted)
            const V: [(f32, u8, u8, bool); 8] = [(4.0, 0, 0, false), (3.0, 1, 0, true), (2.0, 1, 0, false), (1.5, 2, 0, true), (1.0, 2, 0, false), (0.75, 2, 1, true), (0.5, 2, 1, false), (0.25, 2, 2, false)];
            let b = beats.clamp(0.2, 8.0);
            let best = V.iter().min_by(|a, c| (b / a.0).ln().abs().partial_cmp(&(b / c.0).ln().abs()).unwrap()).unwrap();
            (best.1, best.2, best.3)
        };
        // beam: Some((stem up, stem tip y, flags)) = part of a beamed group or a chord: its stem goes
        // to that tip; flags only on the one note that draws them (a chord's), none in a beam
        let draw_note = |key: u8, x: f32, x_end: f32, col: Color32, tail: bool, beats: Option<f32>, beam: Option<(bool, f32, bool)>| {
            if x < clip_left - 4.0 || x > right {
                return;
            }
            let key = wk(key);
            let (step, spelled) = theory::staff_step(&speller, key);
            // only what the key signature doesn't already say; 9 = natural sign
            let acc = if spelled == sig[step.rem_euclid(7) as usize] { 0 } else if spelled == 0 { 9 } else { spelled };
            let treble = treble_only || key >= 60;
            let y = y_of(step);
            // ledger lines
            let mut ledgers: Vec<i32> = vec![];
            if treble {
                if step <= 0 {
                    let mut s = 0;
                    while s >= step {
                        ledgers.push(s);
                        s -= 2;
                    }
                }
                let mut s = 12;
                while s <= step {
                    ledgers.push(s);
                    s += 2;
                }
            } else {
                if step >= 0 {
                    ledgers.push(0);
                }
                let mut s = -12;
                while s >= step {
                    ledgers.push(s);
                    s -= 2;
                }
            }
            for l in ledgers {
                painter.line_segment([Pos2::new(x - sp * 0.95, y_of(l)), Pos2::new(x + sp * 0.95, y_of(l))], Stroke::new(1.2_f32, ink));
            }
            if tail && x_end > x + sp {
                painter.line_segment([Pos2::new(x, y), Pos2::new(x_end.min(right), y)], Stroke::new(sp * 0.45, col.gamma_multiply(0.35)));
            }
            let (head, flags, dot) = beats.map(value_of).unwrap_or((2, 0, false));
            // stems: up below the middle line of each staff, down from it
            let up = beam.map(|b| b.0).unwrap_or(!pipe_stems && if treble { step < 6 } else { step < -6 });
            let has_stem = beats.is_some() && head != 0;
            let hx0 = x - sp * 0.59;
            let hw = if head == 0 { sp * 1.69 } else { sp * 1.18 };
            if has_stem {
                let (sx, mut y1) = if up { (hx0 + hw - 0.6, y - sp * 3.5) } else { (hx0 + 0.6, y + sp * 3.5) };
                if let Some((_, tip, _)) = beam {
                    y1 = tip;
                }
                painter.line_segment([Pos2::new(sx, y), Pos2::new(sx, y1)], Stroke::new((sp * 0.12).max(1.2), col));
                if flags > 0 && beam.map(|b| b.2).unwrap_or(true) {
                    if self.music_font {
                        let g = match (flags, up) {
                            (1, true) => '\u{E240}',
                            (1, false) => '\u{E241}',
                            (_, true) => '\u{E242}',
                            (_, false) => '\u{E243}',
                        };
                        self.glyph(&painter, g, sx - 0.6, y1, sp, col);
                    } else {
                        for f in 0..flags {
                            let fy = if up { y1 + f as f32 * sp * 0.8 } else { y1 - f as f32 * sp * 0.8 };
                            painter.line_segment([Pos2::new(sx, fy), Pos2::new(sx + sp, fy + if up { sp } else { -sp })], Stroke::new(1.5_f32, col));
                        }
                    }
                }
            }
            if dot {
                // on a line the dot sits in the space above
                let dy = if step % 2 == 0 { y_of(step + 1) } else { y };
                painter.circle_filled(Pos2::new(hx0 + hw + sp * 0.45, dy), sp * 0.17, col);
            }
            if self.music_font {
                let g = match head {
                    0 => '\u{E0A2}',
                    1 => '\u{E0A3}',
                    _ => '\u{E0A4}',
                };
                self.glyph(&painter, g, hx0, y, sp, col);
                if acc != 0 {
                    let g = match acc {
                        -2 => '\u{E264}',
                        -1 => '\u{E260}',
                        1 => '\u{E262}',
                        9 => '\u{E261}',
                        _ => '\u{E263}',
                    };
                    self.glyph(&painter, g, x - sp * 1.9, y, sp, col);
                }
            } else {
                if head == 2 {
                    painter.circle_filled(Pos2::new(x, y), half * 1.1, col);
                } else {
                    painter.circle_stroke(Pos2::new(x, y), half * 1.0, Stroke::new(1.6_f32, col));
                }
                if acc != 0 {
                    painter.text(Pos2::new(x - sp * 1.4, y), Align2::CENTER_CENTER, if acc == 9 { "♮".to_string() } else { theory::acc_str(acc).to_string() }, FontId::proportional(sp * 1.6), col);
                }
            }
        };
        // a beamed group (two or more eighths or shorter): one stem direction by the group's
        // average height (pipe music: always down), the main beam, a second for sixteenths
        let draw_beamed = |grp: &[(f64, u8, f32, f32, Color32, f32)], tails: bool| {
            // one stem direction for the group: by its average height (pipe music: always down)
            let steps: Vec<i32> = grp.iter().map(|v| theory::staff_step(&speller, wk(v.1)).0).collect();
            let mid = if treble_only || grp[0].1 >= 60 { 6 } else { -6 };
            let avg = steps.iter().sum::<i32>() as f32 / steps.len() as f32;
            let up = !pipe_stems && avg < mid as f32;
            let tip = if up { steps.iter().map(|s| y_of(*s)).fold(f32::MAX, f32::min) - sp * 3.0 } else { steps.iter().map(|s| y_of(*s)).fold(f32::MIN, f32::max) + sp * 3.0 };
            let mut stems = Vec::new();
            for v in grp {
                draw_note(v.1, v.2, v.3, v.4, tails, Some(v.5), Some((up, tip, false)));
                let hx0 = v.2 - sp * 0.59;
                stems.push((if up { hx0 + sp * 1.18 - 0.6 } else { hx0 + 0.6 }, value_of(v.5).1, v.4));
            }
            let bw = (sp * 0.45).max(2.5);
            let dir = if up { 1.0 } else { -1.0 };
            // the main beam, then a second for runs of sixteenths (a stub for a lone one)
            painter.line_segment([Pos2::new(stems[0].0, tip), Pos2::new(stems[stems.len() - 1].0, tip)], Stroke::new(bw, stems[0].2));
            let y2 = tip + dir * sp * 0.75;
            let mut k = 0;
            while k < stems.len() {
                if stems[k].1 >= 2 {
                    let mut e = k;
                    while e + 1 < stems.len() && stems[e + 1].1 >= 2 {
                        e += 1;
                    }
                    let (x0, x1) = if e > k { (stems[k].0, stems[e].0) } else if k + 1 < stems.len() { (stems[k].0, stems[k].0 + sp * 1.1) } else { (stems[k].0 - sp * 1.1, stems[k].0) };
                    painter.line_segment([Pos2::new(x0, y2), Pos2::new(x1, y2)], Stroke::new(bw, stems[k].2));
                    k = e + 1;
                } else {
                    k += 1;
                }
            }
        };

        let now = now_s(&self.t0);
        if let Some(song) = &song_opt {
            let pos = pos_in;
            let back = ((now_x - clip_left) as f64) / px_per_s;
            let ahead = ((right - now_x) as f64) / px_per_s;
            for b in song.bars.iter() {
                let x = now_x + ((*b - pos) * px_per_s) as f32;
                if x > clip_left && x < right && window.is_none_or(|(a, _)| *b > a + 1e-3) {
                    painter.line_segment([Pos2::new(x - sp * 0.9, y_of(10)), Pos2::new(x - sp * 0.9, y_of(bottom_line))], Stroke::new(1.2_f32, ink.gamma_multiply(0.75)));
                }
            }
            if let Some(info) = self.tune_info.as_ref().filter(|_| primary) {
                let shift = self.song_key + woff;
                for (t, name) in info.chords.iter() {
                    let x = now_x + ((*t - pos) * px_per_s) as f32;
                    if x > clip_left && x < right && in_window(*t) {
                        painter.text(Pos2::new(x - sp * 0.6, y_of(16)), Align2::LEFT_BOTTOM, theory::transpose_chord(name, shift, speller.table[10].acc < 0), FontId::proportional((sp * 1.5).clamp(12.0, 20.0)), ink.gamma_multiply(0.85));
                    }
                }
            }
            // a tune's chord backing is shown as names, not a pile of notes (unless it's your part)
            let melody_only = self.tune_info.is_some() && title.is_none();
            let mut vis: Vec<(f64, u8, f32, f32, Color32, f32)> = Vec::new();
            for n in song.notes.iter() {
                if n.start > pos + ahead {
                    break;
                }
                if n.end < pos - back || n.ch == 9 {
                    continue;
                }
                if melody_only && n.ch != 0 && song_user & (1 << n.ch) == 0 {
                    continue;
                }
                if !in_window(n.start) {
                    continue;
                }
                let yours = song_user & (1 << n.ch) != 0;
                if song_user != 0 && !yours {
                    continue; // only show your part when you've picked one
                }
                let x = now_x + ((n.start - pos) * px_per_s) as f32;
                let xe = now_x + ((n.end - pos) * px_per_s) as f32;
                let col = if yours { if dark { YOURS } else { Color32::from_rgb(0xb0, 0x7a, 0x00) } } else { ink };
                vis.push((n.start, n.key, x, xe, col, ((n.end - n.start) as f32 * song.qpm / 60.0).max(0.01)));
            }
            // the tab: each melody note's fret, on its string
            if let (Some(tr), Some((strings, shift))) = (tab_rect, &tab) {
                let n = strings.len();
                let gap = ((tr.height() - 14.0) / n as f32).min(13.0);
                let y_s = |i: usize| tr.top() + 8.0 + gap * (n - 1 - i) as f32;
                for i in 0..n {
                    painter.line_segment([Pos2::new(left, y_s(i)), Pos2::new(right, y_s(i))], Stroke::new(1.0_f32, ink.gamma_multiply(0.55)));
                }
                painter.line_segment([Pos2::new(left, y_s(n - 1)), Pos2::new(left, y_s(0))], Stroke::new(2.0_f32, ink));
                painter.line_segment([Pos2::new(right, y_s(n - 1)), Pos2::new(right, y_s(0))], Stroke::new(1.2_f32, ink.gamma_multiply(0.75)));
                let mid = (y_s(n - 1) + y_s(0)) / 2.0;
                painter.text(Pos2::new(left + 6.0, mid), Align2::LEFT_CENTER, "TAB", FontId::monospace((gap * 1.05).clamp(9.0, 13.0)), ink.gamma_multiply(0.8));
                if self.s.tab_capo > 0 {
                    painter.text(Pos2::new(left + 4.0, y_s(n - 1) - 3.0), Align2::LEFT_BOTTOM, format!("Capo {}", self.s.tab_capo), FontId::proportional((gap * 1.0).clamp(9.0, 12.0)), ink.gamma_multiply(0.8));
                }
                for b in song.bars.iter() {
                    let x = now_x + ((*b - pos) * px_per_s) as f32;
                    if x > clip_left && x < right && window.is_none_or(|(a, _)| *b > a + 1e-3) {
                        painter.line_segment([Pos2::new(x - sp * 0.9, y_s(n - 1)), Pos2::new(x - sp * 0.9, y_s(0))], Stroke::new(1.0_f32, ink.gamma_multiply(0.6)));
                    }
                }
                let keys: Vec<u8> = vis.iter().map(|v| v.1).collect();
                let bg = if dark { Color32::from_rgb(0x14, 0x17, 0x1c) } else { Color32::from_rgb(0xf3, 0xef, 0xe6) };
                for (v, (si, fret)) in vis.iter().zip(crate::fretboard::tab_frets(&keys, strings, *shift)) {
                    let (x, y) = (v.2, y_s(si));
                    let f = FontId::proportional((gap * 1.05).clamp(10.0, 14.0));
                    let g = painter.layout_no_wrap(fret.to_string(), f, ink);
                    painter.rect_filled(Rect::from_center_size(Pos2::new(x, y), g.size() + Vec2::new(3.0, 0.0)), 2.0, bg);
                    painter.galley(Pos2::new(x - g.size().x / 2.0, y - g.size().y / 2.0), g, ink);
                }
            }
            // beam eighths and shorter together a beat at a time (a dotted crotchet in 6/8, 9/8, 12/8),
            // as printed music does; a tune's melody needs no duration bars on top of that
            // — and in four-beat bars (reels, hornpipes) half a bar at a time, four eighths to a beam
            let compound = song.compound.unwrap_or(false);
            let beat = 60.0 / song.qpm.max(1.0) as f64;
            let bar_beats = {
                let mut d: Vec<f64> = song.bars.windows(2).map(|w| (w[1] - w[0]) / beat).collect();
                d.sort_by(f64::total_cmp);
                d.get(d.len() / 2).copied().unwrap_or(0.0)
            };
            let unit = beat * if compound { 1.5 } else if (bar_beats - 4.0).abs() < 0.1 { 2.0 } else { 1.0 };
            let group_of = |t: f64| -> (usize, i64) {
                // a note a hair early (played with feel) still belongs to the beat it's on
                let t = t + beat * 0.06;
                let bi = song.bars.partition_point(|b| *b <= t + 1e-6);
                let b0 = if bi == 0 { 0.0 } else { song.bars[bi - 1] };
                (bi, ((t - b0) / unit).floor() as i64)
            };
            let tails = !melody_only;
            let mut i = 0;
            while i < vis.len() {
                let g = group_of(vis[i].0);
                let mut j = i;
                while j < vis.len() && group_of(vis[j].0) == g && value_of(vis[j].5).1 > 0 && (j == i || (vis[j].0 - vis[j - 1].0) > 0.01) {
                    j += 1;
                }
                if j - i >= 2 {
                    draw_beamed(&vis[i..j], tails);
                    i = j;
                } else {
                    let v = vis[i];
                    draw_note(v.1, v.2, v.3, v.4, tails, Some(v.5), None);
                    i += 1;
                }
            }
        }
        // ornaments: small grace notes before the written note, ~ over rolls, ʼ over pops
        if let (Some(_), false) = (&song_opt, marks.is_empty()) {
            let pos = pos_in;
            let mut seen: Vec<&'static str> = Vec::new();
            let highland = self.s.tune_orn == 2 || (self.s.tune_orn == 0 && self.s.drone_mode == 1 && matches!(Self::orn_style(self.s.pipe_idx), Some(crate::ornament::Style::Highland)));
            for (t, t_end, key, mk) in marks.iter() {
                let x = now_x + ((*t - pos) * px_per_s) as f32;
                let x_end = now_x + ((*t_end - pos) * px_per_s) as f32;
                if x < clip_left + sp * 3.0 || x > right {
                    continue;
                }
                let col = if self.s.orn_colour { orn_colour(mk.name, dark) } else { ink.gamma_multiply(0.75) };
                if !seen.contains(&mk.name) {
                    seen.push(mk.name);
                }
                let gs = sp * 0.62; // grace notehead size
                let n = mk.graces.len();
                for (j, g) in mk.graces.iter().enumerate() {
                    let gx = x - sp * 1.5 - (n - 1 - j) as f32 * gs * 1.5;
                    let (step, _) = theory::staff_step(&speller, wk(*g));
                    let gy = y_of(step);
                    if *g >= 60 && step >= 12 {
                        let mut l = 12;
                        while l <= step {
                            painter.line_segment([Pos2::new(gx - gs * 0.9, y_of(l)), Pos2::new(gx + gs * 0.9, y_of(l))], Stroke::new(1.0_f32, ink.gamma_multiply(0.8)));
                            l += 2;
                        }
                    }
                    painter.add(egui::Shape::ellipse_filled(Pos2::new(gx, gy), Vec2::new(gs * 0.55, gs * 0.4), col));
                    let sx = gx + gs * 0.5;
                    let top = y_of(step + 5);
                    painter.line_segment([Pos2::new(sx, gy), Pos2::new(sx, top)], Stroke::new(1.1_f32, col));
                    if n == 1 {
                        if highland {
                            // pipe music: a single gracenote carries three flags, no slash
                            for f in 0..3 {
                                let fy = top + f as f32 * gs * 0.55;
                                painter.line_segment([Pos2::new(sx, fy), Pos2::new(sx + gs * 0.7, fy + gs * 0.8)], Stroke::new(1.1_f32, col));
                            }
                        } else {
                            // a single grace: flag and slash (an acciaccatura)
                            painter.line_segment([Pos2::new(sx, top), Pos2::new(sx + gs * 0.7, top + gs * 0.9)], Stroke::new(1.1_f32, col));
                            painter.line_segment([Pos2::new(sx - gs * 0.6, top + gs * 1.6), Pos2::new(sx + gs * 0.7, top + gs * 0.5)], Stroke::new(1.0_f32, col));
                        }
                    }
                }
                if n > 1 {
                    // several: one beam across their stems
                    let x0 = x - sp * 1.5 - (n - 1) as f32 * gs * 1.5 + gs * 0.5;
                    let x1 = x - sp * 1.5 + gs * 0.5;
                    let top = mk.graces.iter().map(|g| theory::staff_step(&speller, wk(*g)).0 + 5).max().unwrap_or(14);
                    let yb = y_of(top);
                    // two beams; pipe music beams its gracenotes three deep
                    for b in 0..if highland { 3 } else { 2 } {
                        let by = yb + b as f32 * gs * 0.55;
                        painter.line_segment([Pos2::new(x0, by), Pos2::new(x1, by)], Stroke::new(2.0_f32, col));
                    }
                }
                // graces inside the note, where they fall along it: a roll's cut and tap, a cran's
                // cuts — so "dum-dum-DAH-dum" shows as the pulses it is
                for (g, f) in mk.inside.iter() {
                    let gx = x + (x_end - x) * f;
                    let (step, _) = theory::staff_step(&speller, wk(*g));
                    let gy = y_of(step);
                    if *g >= 60 && step >= 12 {
                        let mut l = 12;
                        while l <= step {
                            painter.line_segment([Pos2::new(gx - gs * 0.9, y_of(l)), Pos2::new(gx + gs * 0.9, y_of(l))], Stroke::new(1.0_f32, ink.gamma_multiply(0.8)));
                            l += 2;
                        }
                    }
                    painter.add(egui::Shape::ellipse_filled(Pos2::new(gx, gy), Vec2::new(gs * 0.55, gs * 0.4), col));
                    let sx = gx + gs * 0.5;
                    let top = y_of(step + 5);
                    painter.line_segment([Pos2::new(sx, gy), Pos2::new(sx, top)], Stroke::new(1.1_f32, col));
                    painter.line_segment([Pos2::new(sx, top), Pos2::new(sx + gs * 0.7, top + gs * 0.9)], Stroke::new(1.1_f32, col));
                }
                if let Some(sign) = mk.sign {
                    let (step, _) = theory::staff_step(&speller, wk(*key));
                    painter.text(Pos2::new(x, y_of(step.max(10) + 4)), Align2::CENTER_BOTTOM, sign, FontId::proportional(sp * 2.2), col);
                }
            }
            if self.s.orn_colour && !seen.is_empty() {
                let mut lx = right - 6.0;
                let ly = rect.bottom() - 8.0;
                for nm in seen.iter().rev() {
                    let g = painter.layout_no_wrap(nm.to_string(), FontId::proportional(11.5), orn_colour(nm, dark));
                    lx -= g.size().x;
                    painter.galley(Pos2::new(lx, ly - g.size().y), g, ink);
                    lx -= 12.0;
                }
            }
        }
        if let Some((a, b)) = window {
            self.page_map.borrow_mut().push((rect, now_x, px_per_s, a, y_of(12)));
            // the loop, tinted
            if let Some((la, lb)) = self.page_loop {
                let (x0, x1) = (now_x + ((la.max(a) - a) * px_per_s) as f32, now_x + ((lb.min(b) - a) * px_per_s) as f32);
                if lb > a && la < b && x1 > x0 {
                    painter.rect_filled(Rect::from_x_y_ranges(x0 - sp..=x1 - sp * 0.5, y_of(13)..=y_of(-1)), 4.0, YOURS.gamma_multiply(0.14));
                }
            }
            // on the page: where the tune is, a line through the bar it's playing
            let at = self.p.song_pos.get() as f64;
            if self.p.song_playing.load(Relaxed) && at >= a && at < b {
                let x = now_x + ((at - a) * px_per_s) as f32;
                painter.line_segment([Pos2::new(x, y_of(12)), Pos2::new(x, y_of(0))], Stroke::new(2.5_f32, LIVE.gamma_multiply(0.7)));
            }
            return;
        }
        // what you play: notes pressed together (within 80 ms, same source) are one chord — one
        // x, one stem, one note value — not a row of separate notes
        let qpm = self.p.bpm.get().max(30.0);
        let mut order: Vec<usize> = (0..self.bars.len()).collect();
        order.sort_by(|&a, &b| (self.bars[a].src, self.bars[a].start).partial_cmp(&(self.bars[b].src, self.bars[b].start)).unwrap_or(std::cmp::Ordering::Equal));
        let mut groups: Vec<Vec<&Bar>> = Vec::new();
        let mut i = 0;
        while i < order.len() {
            let first = &self.bars[order[i]];
            let mut j = i + 1;
            while j < order.len() && self.bars[order[j]].src == first.src && self.bars[order[j]].start - first.start < 0.08 {
                j += 1;
            }
            groups.push(order[i..j].iter().map(|&k| &self.bars[k]).collect());
            i = j;
        }
        // short notes played close together are beamed, the way they were played: each within about
        // a beat of the last, no real rest between, the run no longer than half a bar of 4/4
        let beat_s = 60.0 / qpm as f64;
        let short = |g: &Vec<&Bar>| -> Option<f32> {
            let b = g[0];
            let e = b.end?;
            let beats = ((e - b.start) as f32 * qpm / 60.0).max(0.01);
            (g.len() == 1 && value_of(beats).1 > 0).then_some(beats)
        };
        let mut beamed = vec![false; groups.len()];
        let mut gi = 0;
        while gi < groups.len() {
            let Some(_) = short(&groups[gi]) else {
                gi += 1;
                continue;
            };
            let (s0, src0) = (groups[gi][0].start, groups[gi][0].src);
            let mut gj = gi + 1;
            while gj < groups.len() && short(&groups[gj]).is_some() {
                let (prev, next) = (groups[gj - 1][0], groups[gj][0]);
                let close = next.src == src0 && next.start - prev.start <= beat_s * 1.05 && next.start - prev.end.unwrap_or(next.start) < beat_s * 0.35 && next.start - s0 < beat_s * 1.95;
                if !close {
                    break;
                }
                gj += 1;
            }
            if gj - gi >= 2 {
                let run: Vec<(f64, u8, f32, f32, Color32, f32)> = groups[gi..gj]
                    .iter()
                    .map(|g| {
                        let b = g[0];
                        let col = if self.scale_on && b.src == src::LIVE && self.scale_mask() & (1 << (b.key % 12)) == 0 {
                            if dark { BAD } else { Color32::from_rgb(0xd0, 0x20, 0x30) }
                        } else {
                            match (b.src, dark) {
                                (src::LIVE, false) => Color32::from_rgb(0xd9, 0x5f, 0x0e),
                                (src::ARP, false) => Color32::from_rgb(0x0a, 0x8c, 0xb0),
                                (_, false) => Color32::from_rgb(0x6c, 0x45, 0xc8),
                                (src::LIVE, true) => LIVE,
                                (src::ARP, true) => ARP,
                                (_, true) => LOOPC,
                            }
                        };
                        let e = b.end.unwrap_or(now);
                        (b.start, b.key, now_x - ((now - b.start) * px_per_s) as f32, now_x - ((now - e) * px_per_s) as f32, col, short(g).unwrap_or(0.5))
                    })
                    .collect();
                if run.iter().any(|v| v.3 >= clip_left) {
                    draw_beamed(&run, false);
                }
                for b in beamed.iter_mut().take(gj).skip(gi) {
                    *b = true;
                }
            }
            gi = gj;
        }
        for (gi, group) in groups.into_iter().enumerate() {
            if beamed[gi] {
                continue;
            }
            let first = group[0];
            let start = first.start;
            let end = group.iter().map(|b| b.end.unwrap_or(now)).fold(start, f64::max);
            let x = now_x - ((now - start) * px_per_s) as f32;
            let xe = now_x - ((now - end) * px_per_s) as f32;
            if xe < clip_left {
                continue;
            }
            let base_col = match (first.src, dark) {
                (src::LIVE, false) => Color32::from_rgb(0xd9, 0x5f, 0x0e),
                (src::ARP, false) => Color32::from_rgb(0x0a, 0x8c, 0xb0),
                (_, false) => Color32::from_rgb(0x6c, 0x45, 0xc8),
                (src::LIVE, true) => LIVE,
                (src::ARP, true) => ARP,
                (_, true) => LOOPC,
            };
            // measured against the tempo (a held note grows as you hold it)
            let beats = Some(((end - start) as f32 * qpm / 60.0).max(0.01));
            let col_of = |b: &Bar| {
                if self.scale_on && b.src == src::LIVE && self.scale_mask() & (1 << (b.key % 12)) == 0 {
                    if dark { BAD } else { Color32::from_rgb(0xd0, 0x20, 0x30) }
                } else {
                    base_col
                }
            };
            // the growing bar only while it's held; after that the note value says how long
            let held = group.iter().any(|b| b.end.is_none());
            if group.len() == 1 {
                draw_note(first.key, x, xe, col_of(first), held, beats, None);
                continue;
            }
            // a chord: the stem runs from the far note past the near one; the far end's note
            // draws the flags (treble/bass by the chord's middle, like a single note)
            let steps: Vec<i32> = group.iter().map(|b| theory::staff_step(&speller, wk(b.key)).0).collect();
            let (lo, hi) = (*steps.iter().min().unwrap(), *steps.iter().max().unwrap());
            let mid_key = wk(group.iter().map(|b| b.key as u32).sum::<u32>() as u8 / group.len().max(1) as u8);
            let treble = treble_only || mid_key >= 60;
            let middle = if treble { 6 } else { -6 };
            let up = !pipe_stems && (lo + hi) / 2 < middle;
            let tip = if up { y_of(hi) - sp * 3.5 } else { y_of(lo) + sp * 3.5 };
            let flag_step = if up { hi } else { lo };
            let mut flagged = false;
            for (b, st) in group.iter().zip(&steps) {
                let flags = !flagged && *st == flag_step;
                flagged |= flags;
                draw_note(b.key, x, xe, col_of(b), held, beats, Some((up, tip, flags)));
            }
        }
        if self.scale_on && self.walk && !self.walk_seq.is_empty() {
            let k = self.walk_seq[self.walk_pos];
            let pulse = ((now * 5.0).sin() * 0.5 + 0.5) as f32;
            draw_note(k, now_x + 36.0, now_x + 36.0, (if dark { GOOD } else { Color32::from_rgb(0x2e, 0x9e, 0x4f) }).gamma_multiply(0.55 + 0.45 * pulse), false, None, None);
            painter.text(Pos2::new(now_x + 36.0, y_of(15)), Align2::CENTER_CENTER, format!("next: {}", speller.name(wk(k) % 12)), FontId::proportional(13.0), Color32::from_rgb(0x2e, 0x9e, 0x4f));
        }
        // chord name in ink
        let mut keys: Vec<u8> = (0..128u8).filter(|k| self.held[0][*k as usize] > 0).collect();
        if keys.is_empty() {
            keys = (0..128u8).filter(|k| self.held[2][*k as usize] > 0).collect();
        }
        let keys: Vec<u8> = keys.into_iter().map(wk).collect();
        if woff != 0 {
            painter.text(Pos2::new(right - 8.0, rect.top() + 6.0), Align2::RIGHT_TOP, format!("written for {}", WRITTEN[(self.s.written as usize).min(WRITTEN.len() - 1)].0), FontId::proportional(11.0), ink.gamma_multiply(0.6));
        }
        if let Some((big, small)) = theory::name_chord(&keys, &speller) {
            painter.text(Pos2::new(left + sp * 5.0, rect.top() + 4.0), Align2::LEFT_TOP, big, FontId::proportional(26.0), ink);
            painter.text(Pos2::new(left + sp * 5.0, rect.top() + 34.0), Align2::LEFT_TOP, small, FontId::proportional(12.0), ink.gamma_multiply(0.6));
        }
    }

    /// The Page view's tab instrument, as (open strings, octave to write the melody at): none
    /// unless one's chosen. Instruments pitched an octave below the tune (tenor banjo in GDAE,
    /// bouzouki, guitar, octave mandolin) play it an octave down, as their tab is written.
    pub(super) fn tab_strings(&self) -> Option<(Vec<u8>, i32)> {
        let ii = self.s.tab_inst as usize;
        if ii >= crate::fretboard::INSTRUMENTS.len() {
            return None;
        }
        let tunings = crate::fretboard::tunings(ii);
        let s: Vec<u8> = tunings.get(self.s.tab_tuning as usize).map(|t| t.1).unwrap_or(crate::fretboard::INSTRUMENTS[ii].strings).to_vec();
        // (a 5-string banjo's short g string isn't fretted: tab its four long ones)
        let s: Vec<u8> = if ii == 12 { s[1..].to_vec() } else { s };
        let low = *s.iter().min()?;
        // a capo raises every string: the frets are written from it
        let capo = self.s.tab_capo.min(12);
        Some((s.iter().map(|o| o + capo).collect(), if low < 55 { -12 } else { 0 }))
    }

    /// 📄 Page: the tune as printed music — whole lines of bars, its chords over them, a tab line
    /// under each for the instrument you pick; the line playing marked, and kept in view.
    pub(super) fn page_view(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let Some(song) = self.song.clone() else {
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Load a tune (Tunes › Library) to see it here as a page", FontId::proportional(16.0), text_dim());
            return;
        };
        // the bar starts, and where the music ends
        let end = song.notes.iter().filter(|n| n.ch != 9).map(|n| n.end).fold(0.0f64, f64::max);
        let mut starts: Vec<f64> = std::iter::once(0.0).chain(song.bars.iter().copied().filter(|b| *b > 0.05 && *b < end - 0.05)).collect();
        starts.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        let per = if rect.width() > 900.0 { 4 } else if rect.width() > 520.0 { 3 } else { 2 };
        // (a pickup bar shares the first line with the bars after it)
        let pickup = starts.len() > 1 && song.bars.first().is_some_and(|b| *b > 0.05) && {
            let full = starts.get(2).map(|s| s - starts[1]).unwrap_or(1.0);
            starts[1] - starts[0] < full * 0.75
        };
        let mut lines: Vec<(f64, f64)> = Vec::new();
        let mut i = 0;
        while i < starts.len() {
            let n = if i == 0 && pickup { per + 1 } else { per };
            let j = (i + n).min(starts.len());
            lines.push((starts[i], if j < starts.len() { starts[j] } else { end }));
            i = j;
        }
        let tab = self.tab_strings().is_some();
        let line_h = if tab { 190.0 } else { 128.0 };
        let at = self.p.song_pos.get() as f64;
        let playing = self.p.song_playing.load(Relaxed);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        let bg = if self.s.score_dark { Color32::from_rgb(0x14, 0x17, 0x1c) } else { Color32::from_rgb(0xf3, 0xef, 0xe6) };
        child.painter().rect_filled(rect, 0.0, bg);
        let mut sa = egui::ScrollArea::vertical().id_salt("page_view").auto_shrink([false, false]);
        if let Some(sh) = &self.page_shot {
            sa = sa.vertical_scroll_offset(sh.offset);
        }
        let out = sa.show(&mut child, |ui| {
            let ink = if self.s.score_dark { Color32::from_rgb(0xd6, 0xdb, 0xe3) } else { Color32::from_rgb(0x1c, 0x1c, 0x22) };
            ui.add_space(10.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(&song.name).size(22.0).color(ink).strong());
                if let Some(info) = &self.tune_info {
                    let sub = [info.rhythm.as_str(), info.key_label.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ");
                    if !sub.is_empty() {
                        ui.label(RichText::new(sub).size(13.0).color(ink.gamma_multiply(0.7)));
                    }
                }
            });
            ui.add_space(4.0);
            let w = ui.available_width();
            self.page_map.borrow_mut().clear();
            // the melody's notes, to tap
            let starts: Vec<(f64, f64)> = song.notes.iter().filter(|n| n.ch == 0).map(|n| (n.start, n.end)).collect();
            for (k, (a, b)) in lines.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(w, line_h), egui::Sense::click_and_drag());
                if ui.is_rect_visible(r) {
                    let marks = self.orn_marks.clone();
                    self.score_staff(ui, r, Some(&song), *a, true, None, &marks, Some((*a, *b)));
                }
                // tap a note: play from it; hold one (or right-click): loop to the end of it
                let note_at = |x: f32| -> Option<(f64, f64)> {
                    let m = self.page_map.borrow().iter().find(|m| m.0.min == r.min).copied()?;
                    let t = m.3 + ((x - m.1) as f64 / m.2);
                    starts.iter().filter(|(s, _)| *s >= *a - 1e-4 && *s < *b - 1e-4).min_by(|p, q| (p.0 - t).abs().total_cmp(&(q.0 - t).abs())).copied()
                };
                let held = resp.long_touched() || resp.secondary_clicked();
                if let Some(pp) = resp.interact_pointer_pos() {
                    if held {
                        if let Some((_, e)) = note_at(pp.x) {
                            if e > self.page_from {
                                self.page_loop = Some((self.page_from, e));
                                let _ = self.tx.send(Cmd::SongSeek(self.page_from));
                                let _ = self.tx.send(Cmd::SongPlay(true));
                            }
                        }
                    } else if resp.clicked() && self.page_map.borrow().iter().find(|m| m.0.min == r.min).is_some_and(|m| pp.y < m.4) {
                        // over the staff: a chord to write (on the beat nearest)
                        let m = *self.page_map.borrow().iter().find(|m| m.0.min == r.min).unwrap();
                        let t = m.3 + ((pp.x - m.1) as f64 / m.2);
                        let unit = if song.compound.unwrap_or(false) { 1.5 } else { 1.0 } * 60.0 / song.qpm.max(1.0) as f64;
                        let b0 = song.bars.iter().copied().filter(|x| *x <= t + 1e-6).fold(0.0f64, f64::max);
                        let snapped = (b0 + ((t - b0) / unit).round() * unit).clamp(*a, *b - unit * 0.5);
                        let shift = self.song_key + WRITTEN[(self.s.written as usize).min(WRITTEN.len() - 1)].1;
                        // an existing chord there (within half a beat) is the one edited
                        let have = self.tune_info.as_ref().and_then(|i| i.chords.iter().find(|(ct, _)| (ct - t).abs() < unit * 0.5).cloned());
                        let (at, text) = match have {
                            Some((ct, n)) => (ct, theory::transpose_chord(&n, shift, false)),
                            None => (snapped, String::new()),
                        };
                        self.page_edit = Some((at, text, pp));
                    } else if resp.clicked() {
                        if let Some((s, _)) = note_at(pp.x) {
                            self.page_from = s;
                            if self.page_loop.is_some_and(|(_, e)| s >= e) {
                                self.page_loop = None;
                            }
                            let _ = self.tx.send(Cmd::SongSeek(s));
                            let _ = self.tx.send(Cmd::SongPlay(true));
                        }
                    }
                }
                if playing && at >= *a && at < *b && self.page_line != Some(k) {
                    self.page_line = Some(k);
                    ui.scroll_to_rect(r, Some(egui::Align::Center));
                }
            }
            ui.add_space(20.0);
        });
        self.page_shot_step(ui.ctx(), out.content_size.y, out.inner_rect);
        self.page_chord_box(ui);
        // the loop: past its end, back to its start
        if let Some((la, lb)) = self.page_loop {
            if playing && at >= lb {
                let _ = self.tx.send(Cmd::SongSeek(la));
            }
        }
        if playing {
            ui.ctx().request_repaint();
        }
    }

    /// 💾 Save page: start capturing the page (on paper colours, from the top).
    pub(super) fn page_save_start(&mut self) {
        let Some(song) = &self.song else { return };
        let _ = self.tx.send(Cmd::SongPlay(false));
        self.page_shot = Some(super::page_export::PageShot::new(&song.name, self.s.score_dark));
        self.s.score_dark = false;
        self.page_saved = Some("Saving the page…".into());
    }

    /// A frame of the capture: scroll, let the page draw, ask for a screenshot, keep its rows.
    fn page_shot_step(&mut self, ctx: &egui::Context, content_h: f32, view: Rect) {
        let Some(sh) = &mut self.page_shot else { return };
        sh.content_h = content_h;
        sh.view = view;
        let shot = ctx.input(|i| i.raw.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
        if let Some(img) = shot {
            if !sh.pending {
                return;
            }
            sh.pending = false;
            if sh.take(&img, ctx.pixels_per_point()) {
                let sh = self.page_shot.take().unwrap();
                self.s.score_dark = sh.was_dark;
                self.page_saved = Some(self.page_write(&sh));
            }
        } else if !sh.pending {
            sh.settle += 1;
            if sh.settle >= 3 {
                sh.pending = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
        }
        ctx.request_repaint();
    }

    /// The captured page written out: a PNG and an A4 PDF (on Android, handed to the share sheet).
    fn page_write(&self, sh: &super::page_export::PageShot) -> String {
        let img = sh.image();
        if img.height() == 0 {
            return "✗ Couldn't capture the page".into();
        }
        let pdf = super::page_export::pdf(&img);
        #[cfg(target_os = "android")]
        {
            let dir = crate::platform::base_dir().cloned().unwrap_or_else(std::env::temp_dir).join("pages");
            let _ = std::fs::create_dir_all(&dir);
            let safe: String = sh.name.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
            let p = dir.join(format!("{safe}.pdf"));
            if std::fs::write(&p, &pdf).is_err() || !crate::platform::share_file(&p.to_string_lossy()) {
                return "✗ Couldn't save the page".into();
            }
            return "✓ The page as a PDF: pick where it goes".into();
        }
        #[allow(unreachable_code)]
        {
            let pp = crate::export::file_for(&sh.name, "pdf");
            let pi = pp.with_extension("png");
            match (std::fs::write(&pp, &pdf), img.save(&pi)) {
                (Ok(_), Ok(_)) => format!("✓ Saved {} (and .png) in Music › Noodle", pp.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()),
                _ => "✗ Couldn't save the page".into(),
            }
        }
    }

    /// The chord being written on the page: type it, or pick one of the chords in the key.
    fn page_chord_box(&mut self, ui: &mut egui::Ui) {
        let Some((at, mut text, pos)) = self.page_edit.clone() else { return };
        let mut done: Option<Option<String>> = None;
        let mut close = false;
        egui::Area::new(egui::Id::new("page_chord_box")).order(egui::Order::Foreground).fixed_pos(pos + Vec2::new(-20.0, 8.0)).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(320.0);
                ui.label(RichText::new("Chord here").strong());
                let r = ui.add(egui::TextEdit::singleline(&mut text).hint_text("e.g. D, Bm, A7, G/B").desired_width(140.0));
                r.request_focus();
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    done = Some(Some(text.clone()));
                }
                // the chords that belong to the key: one on each note of its scale
                if let Some(info) = &self.tune_info {
                    let steps = theory::SCALES[theory::scale_index(info.scale)].steps;
                    let shift = self.song_key + WRITTEN[(self.s.written as usize).min(WRITTEN.len() - 1)].1;
                    let tonic = (info.tonic as i32 + shift).rem_euclid(12) as usize;
                    let flats = [5, 10, 3, 8, 1].contains(&tonic);
                    const SH: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
                    const FL: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];
                    if steps.len() == 7 {
                        ui.horizontal_wrapped(|ui| {
                            for d in 0..7 {
                                let root = steps[d] as i32;
                                let third = (steps[(d + 2) % 7] as i32 - root).rem_euclid(12);
                                let fifth = (steps[(d + 4) % 7] as i32 - root).rem_euclid(12);
                                let q = match (third, fifth) {
                                    (4, 7) => "",
                                    (3, 7) => "m",
                                    (3, 6) => "dim",
                                    _ => continue,
                                };
                                let pc = (tonic as i32 + root).rem_euclid(12) as usize;
                                let name = format!("{}{q}", if flats { FL[pc] } else { SH[pc] });
                                if ui.button(&name).on_hover_text("Put this chord here").clicked() {
                                    done = Some(Some(name.clone()));
                                }
                            }
                        });
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button("✓ Set").on_hover_text("Put the chord you typed here").clicked() {
                        done = Some(Some(text.clone()));
                    }
                    if ui.button("✕ No chord here").on_hover_text("Take the chord off this spot").clicked() {
                        done = Some(None);
                    }
                    if ui.button("Cancel").on_hover_text("Leave it as it was (Esc)").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        close = true;
                    }
                });
            });
        });
        if close {
            self.page_edit = None;
        } else if let Some(d) = done {
            self.page_edit = None;
            self.set_page_chord(at, d.filter(|s| !s.trim().is_empty()));
        } else {
            self.page_edit = Some((at, text, pos));
        }
    }

    /// The tune's name, as its own chords are kept under.
    pub(super) fn abc_key(text: &str) -> Option<String> {
        let t = text.lines().find_map(|l| l.trim().strip_prefix("T:"))?.trim().to_lowercase();
        (!t.is_empty()).then_some(t)
    }

    fn arrangements_path() -> std::path::PathBuf {
        crate::sounds::user_dir().join("my_chords.json")
    }

    /// Your own chords, by tune: beats from the start, and the chord.
    pub(super) fn arrangements() -> std::collections::HashMap<String, Vec<(f64, String)>> {
        std::fs::read(Self::arrangements_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub(super) fn save_arrangements_pub(a: &std::collections::HashMap<String, Vec<(f64, String)>>) {
        Self::save_arrangements(a)
    }

    fn save_arrangements(a: &std::collections::HashMap<String, Vec<(f64, String)>>) {
        if let Ok(b) = serde_json::to_vec_pretty(a) {
            let tmp = Self::arrangements_path().with_extension("part");
            if std::fs::write(&tmp, b).is_ok() {
                let _ = std::fs::rename(tmp, Self::arrangements_path());
            }
        }
    }

    /// The tune's chords as beats, in its own key (as they're kept).
    fn chords_in_beats(&self) -> Vec<(f64, String)> {
        let qpm = self.song.as_ref().map(|s| s.qpm as f64).unwrap_or(120.0);
        self.tune_info.as_ref().map(|i| i.chords.iter().map(|(t, c)| ((t * qpm / 60.0 * 100.0).round() / 100.0, c.clone())).collect()).unwrap_or_default()
    }

    /// Write (or take away) a chord at a time on the page: the tune's chords become yours, kept,
    /// and the backing plays them from now on.
    fn set_page_chord(&mut self, at: f64, chord: Option<String>) {
        let Some(text) = self.last_abc.clone() else { return };
        let Some(key) = Self::abc_key(&text) else { return };
        let qpm = self.song.as_ref().map(|s| s.qpm as f64).unwrap_or(120.0);
        let beat = (at * qpm / 60.0 * 100.0).round() / 100.0;
        let shift = self.song_key + WRITTEN[(self.s.written as usize).min(WRITTEN.len() - 1)].1;
        let mut v = self.chords_in_beats();
        v.retain(|(b, _)| (b - beat).abs() > 0.05);
        if let Some(c) = chord {
            // (typed in the key you see; kept in the tune's own)
            v.push((beat, theory::transpose_chord(c.trim(), -shift, false)));
        }
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut all = Self::arrangements();
        all.insert(key, v);
        Self::save_arrangements(&all);
        self.reload_keeping_place(&text);
    }

    /// The tune again (new chords in it), at the same key and place, playing if it was.
    pub(super) fn reload_keeping_place(&mut self, text: &str) {
        let (k, at, playing) = (self.song_key, self.p.song_pos.get() as f64, self.p.song_playing.load(Relaxed));
        self.load_abc(text);
        if k != 0 {
            self.set_song_key(k);
        }
        let _ = self.tx.send(Cmd::SongSeek(at));
        if playing {
            let _ = self.tx.send(Cmd::SongPlay(true));
        }
    }

    pub(super) fn piano(&mut self, ui: &mut egui::Ui) {
        let (lo, hi) = self.range();
        let mut rect = ui.available_rect_before_wrap();
        if self.s.kb_size < 88 {
            // mini 88-key overview: where the visible keys sit on a full piano
            let strip = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 12.0));
            rect.min.y += 16.0;
            let p = ui.painter();
            for k in 21..=108u8 {
                let (x, w, b) = key_x(strip, k, 21, 108);
                let r = Rect::from_min_size(Pos2::new(x, strip.top()), Vec2::new(w, if b { 7.0 } else { 12.0 }));
                let inside = k >= lo && k <= hi;
                let base = if b { gray(30) } else { Color32::from_gray(if inside { 200 } else { 95 }) };
                let col = if self.held.iter().any(|h| h[k as usize] > 0) { LIVE } else { base };
                p.rect_filled(if b { r } else { r.shrink2(Vec2::new(0.4, 0.0)) }, 1.0, col);
            }
            let (x0, _, _) = key_x(strip, lo, 21, 108);
            let (x1, w1, _) = key_x(strip, hi, 21, 108);
            p.rect_stroke(Rect::from_min_max(Pos2::new(x0 - 1.0, strip.top() - 1.0), Pos2::new(x1 + w1 + 1.0, strip.bottom() + 1.0)), 2.0, Stroke::new(1.5_f32, LIVE), StrokeKind::Outside);
        }
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        let now = now_s(&self.t0);
        let mask = self.scale_mask();
        let big = self.s.kb_size <= 37;
        let root_pc = ROOTS[self.s.scale_root].1;
        let sc_steps = SCALES[self.s.scale_idx.min(SCALES.len() - 1)].steps;
        let sc_char = theory::character(sc_steps).altered;
        let speller = self.speller();
        let walk_target = if self.scale_on && self.walk { self.walk_seq.get(self.walk_pos).copied() } else { None };
        let song_now: Vec<(u8, bool)> = match &self.song {
            Some(s) => {
                let pos = self.view_pos();
                s.notes.iter().take_while(|n| n.start <= pos + 0.02).filter(|n| n.end > pos && n.ch != 9).map(|n| (n.key, self.song_user & (1 << n.ch) != 0)).collect()
            }
            None => vec![],
        };
        let state_col = |k: u8| -> Option<Color32> {
            for s in 0..3 {
                if self.held[s][k as usize] > 0 {
                    return Some(SRC_COL[s]);
                }
            }
            if let Some((_, yours)) = song_now.iter().find(|(kk, _)| *kk == k) {
                return Some(if *yours { YOURS } else { SONG });
            }
            None
        };
        let bh = rect.height() * 0.62;
        let oc = self.inst_range;
        // the white keys that play chord pads right now: purple, with their chord
        let pad_keys = self.pad_keys_now();
        for black in [false, true] {
            for k in lo..=hi {
                let (x, w, b) = key_x(rect, k, lo, hi);
                if b != black {
                    continue;
                }
                let r = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(w, if b { bh } else { rect.height() }));
                let base = if b { Color32::from_rgb(0x18, 0x19, 0x1c) } else { Color32::from_rgb(0xf4, 0xf1, 0xea) };
                let in_scale = mask != 0 && mask & (1 << (k % 12)) != 0;
                let iv = (k as i32 - root_pc as i32).rem_euclid(12) as u8;
                let role = if !in_scale {
                    None
                } else if iv == 0 {
                    Some(SC_ROOT)
                } else if sc_char & (1 << iv) != 0 {
                    Some(SC_CHAR)
                } else {
                    Some(if b { SC_BLACK } else { SC_WHITE })
                };
                let keys_style = self.s.scale_style == 0 && mask != 0;
                let mut fill = base;
                if keys_style {
                    fill = match role {
                        Some(c) => c,
                        None if !b => SC_OFF_WHITE,
                        None => Color32::from_rgb(0x0e, 0x0e, 0x10),
                    };
                }
                let held = state_col(k);
                if let Some(c) = held {
                    fill = c;
                }
                let wr = (now - self.wrong[k as usize]) as f32;
                if wr < 0.45 {
                    fill = BAD.gamma_multiply(1.0 - wr / 0.45 * 0.5);
                }
                let shrink = if b { 1.0 } else { 0.7 };
                let kr = r.shrink2(Vec2::new(shrink, 0.0));
                painter.rect_filled(kr, if b { 3.0 } else { 4.0 }, fill);
                if !b {
                    painter.rect_stroke(kr, 4.0, Stroke::new(1.0_f32, gray(90)), StrokeKind::Inside);
                }
                if let Some((olo, ohi)) = oc {
                    if k < olo || k > ohi {
                        // the ocarina can't play this one
                        painter.rect_filled(kr, if b { 3.0 } else { 4.0 }, Color32::from_black_alpha(170));
                    } else if k == olo {
                        let pill = Rect::from_center_size(Pos2::new(r.center().x, r.top() + if b { bh * 0.45 } else { rect.height() * 0.7 }), Vec2::new(r.width() - 2.0, 30.0));
                        painter.rect_filled(pill, 6.0, Color32::from_black_alpha(215));
                        painter.text(pill.center(), Align2::CENTER_CENTER, "lowest\nnote", FontId::proportional(9.5), Color32::WHITE);
                    }
                }
                if let Some((_, name)) = pad_keys.iter().find(|p| p.0 == k) {
                    let purple = Color32::from_rgb(0xd0, 0x7c, 0xff);
                    // under the black keys, where a white key shows its full width
                    let top = rect.top() + bh + 3.0;
                    let tag = Rect::from_min_max(Pos2::new(kr.left() + 1.5, top), Pos2::new(kr.right() - 1.5, (top + 18.0).min(kr.bottom() - 16.0)));
                    painter.rect_filled(tag, 3.0, purple);
                    painter.text(tag.center(), Align2::CENTER_CENTER, name, FontId::proportional((kr.width() * 0.36).clamp(8.0, 13.0)), Color32::BLACK);
                }
                if keys_style && in_scale {
                    // while a key is held its role still shows as a band at the bottom
                    if held.is_some() {
                        let band = Rect::from_min_max(Pos2::new(kr.left() + 2.0, kr.bottom() - 9.0), Pos2::new(kr.right() - 2.0, kr.bottom() - 3.0));
                        painter.rect_filled(band, 2.0, role.unwrap_or(GOOD));
                    }
                    let strong = matches!(role, Some(c) if c == SC_ROOT || c == SC_CHAR) || b;
                    let ink = if strong { Color32::WHITE } else { Color32::from_rgb(0x14, 0x40, 0x22) };
                    let deg = theory::degree_name(sc_steps, iv);
                    if b {
                        painter.text(Pos2::new(r.center().x, r.bottom() - 12.0), Align2::CENTER_CENTER, deg, FontId::proportional(if big { 13.0 } else { 10.0 }), ink);
                    } else {
                        painter.text(Pos2::new(r.center().x, r.bottom() - 30.0), Align2::CENTER_CENTER, deg, FontId::proportional(if big { 15.0 } else { 12.0 }), ink);
                        painter.text(Pos2::new(r.center().x, r.bottom() - 14.0), Align2::CENTER_CENTER, speller.name(k % 12), FontId::proportional(if big { 13.0 } else { 10.5 }), ink.gamma_multiply(0.85));
                    }
                } else if in_scale {
                    // classic dots
                    let is_root = iv == 0;
                    let cy = if b { r.bottom() - 10.0 } else { r.bottom() - 26.0 };
                    let c = Pos2::new(r.center().x, cy);
                    let dot = if is_root { SC_ROOT } else if sc_char & (1 << iv) != 0 { SC_CHAR } else { GOOD };
                    painter.circle_filled(c, if is_root { 6.0 } else { 4.5 }, dot);
                    if !b {
                        painter.text(Pos2::new(r.center().x, r.bottom() - 12.0), Align2::CENTER_CENTER, speller.name(k % 12), FontId::proportional(10.5), Color32::from_rgb(0x1f, 0x7d, 0x3c));
                    }
                } else if !b && k % 12 == 0 {
                    let t = if self.s.note_names == 0 { format!("C{}", k / 12 - 1) } else { self.key_name(k, true) };
                    painter.text(Pos2::new(r.center().x, r.bottom() - 10.0), Align2::CENTER_CENTER, t, FontId::proportional(if big { 13.0 } else { 10.0 }), gray(110));
                } else if !b && (big || self.s.note_names != 0) {
                    let t = if self.s.note_names == 0 { theory::NOTE_SHARP[(k % 12) as usize].to_string() } else { self.key_name(k, false) };
                    painter.text(Pos2::new(r.center().x, r.bottom() - 10.0), Align2::CENTER_CENTER, t, FontId::proportional(if big { 12.0 } else { 9.5 }), gray(150));
                }
                if Some(k) == walk_target {
                    let pulse = ((now * 5.0).sin() * 0.5 + 0.5) as f32;
                    painter.rect_stroke(r.shrink(1.5), 4.0, Stroke::new(3.0_f32, YOURS.gamma_multiply(0.5 + 0.5 * pulse)), StrokeKind::Inside);
                }
                let rt = (now - self.right[k as usize]) as f32;
                if rt < 0.35 && self.walk {
                    painter.rect_stroke(r.shrink(1.0), 4.0, Stroke::new(3.0_f32, GOOD.gamma_multiply(1.0 - rt / 0.35)), StrokeKind::Inside);
                }
            }
        }
        // mouse playing (with glissando)
        let pointer_key = |pos: Pos2| -> Option<u8> {
            if !rect.contains(pos) {
                return None;
            }
            if pos.y < rect.top() + bh {
                for k in lo..=hi {
                    let (x, w, b) = key_x(rect, k, lo, hi);
                    if b && pos.x >= x && pos.x < x + w {
                        return Some(k);
                    }
                }
            }
            (lo..=hi).find(|&k| {
                let (x, w, b) = key_x(rect, k, lo, hi);
                !b && pos.x >= x && pos.x < x + w
            })
        };
        // fingers on a touch screen: each one plays its own key (chords), and slides like the mouse
        let touches: Vec<(u64, egui::TouchPhase, Pos2)> = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Touch { id, phase, pos, .. } => Some((id.0, *phase, *pos)),
                    _ => None,
                })
                .collect()
        });
        for (id, phase, pos) in touches {
            self.touch_seen = true;
            let now_key = match phase {
                egui::TouchPhase::Start | egui::TouchPhase::Move => {
                    // a finger that started off the keyboard doesn't play when it slides on
                    if phase == egui::TouchPhase::Move && !self.touch_keys.contains_key(&id) {
                        continue;
                    }
                    pointer_key(pos)
                }
                _ => None,
            };
            let was = self.touch_keys.get(&id).copied().flatten();
            if now_key != was {
                if let Some(k) = was {
                    self.send_note(k, false);
                }
                if let Some(k) = now_key {
                    self.send_note(k, true);
                }
            }
            match phase {
                egui::TouchPhase::End | egui::TouchPhase::Cancel => {
                    self.touch_keys.remove(&id);
                }
                _ => {
                    if phase == egui::TouchPhase::Start && now_key.is_none() {
                        continue;
                    }
                    self.touch_keys.insert(id, now_key);
                }
            }
        }
        // (on a touch screen the first finger also moves "the mouse": the touches above have it)
        let down = !self.touch_seen && (resp.is_pointer_button_down_on() || resp.dragged());
        let target = if down { resp.interact_pointer_pos().and_then(pointer_key) } else { None };
        if target != self.mouse_note {
            if let Some(k) = self.mouse_note {
                self.send_note(k, false);
            }
            if let Some(k) = target {
                self.send_note(k, true);
            }
            self.mouse_note = target;
        }
    }
}
