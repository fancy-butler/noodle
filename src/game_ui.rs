// Noodle — the Game: falling notes, scoring, the bar of buttons above it.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

impl App {
    /// Reopen the sound card with a new buffer size. The watchdog keeps the engine
    /// alive during the switch.
    pub(super) fn game_key(&self) -> String {
        let sc = &SCALES[self.s.scale_idx.min(SCALES.len() - 1)];
        if self.s.g_pattern == 6 {
            format!("Rhythm · {} · {} bpm", game::RHYTHMS[self.s.g_rhythm], self.s.g_bpm as i32)
        } else {
            format!("{} {} · {} · {} · {} oct · {} bpm", ROOTS[self.s.scale_root].0, sc.name, game::PATTERNS[self.s.g_pattern], game::RHYTHMS[self.s.g_rhythm], self.s.g_octaves, self.s.g_bpm as i32)
        }
    }

    pub(super) fn start_game(&mut self, from_song: bool) {
        self.show_results = false;
        if self.s.g_mic && self.mic.is_none() {
            self.set_listening(true);
        }
        let (chart, mask, name) = if from_song {
            let Some(song) = self.song.clone() else { return };
            if self.song_user == 0 {
                self.song_err = Some("Pick the part you play first (Play along — mute: …)".into());
                return;
            }
            let name = format!("{} · song", song.name);
            (song, self.song_user, name)
        } else {
            let sc = &SCALES[self.s.scale_idx.min(SCALES.len() - 1)];
            let cfg = game::DrillCfg {
                root_pc: ROOTS[self.s.scale_root].1,
                pattern: self.s.g_pattern,
                rhythm: self.s.g_rhythm,
                bpm: self.s.g_bpm,
                octaves: self.s.g_octaves,
                bars: self.s.g_bars,
                bank: self.s.main.0,
                program: self.s.main.1,
            };
            let name = self.game_key();
            let chart = Arc::new(game::make_drill(&cfg, sc, &name));
            // make the drill visible on small keyboards
            if let (Some(lo), Some(hi)) = (chart.notes.iter().map(|n| n.key).min(), chart.notes.iter().map(|n| n.key).max()) {
                if self.s.kb_size < 88 && (lo < self.range().0 || hi > self.range().1) {
                    let span = hi - lo;
                    if span < self.s.kb_size {
                        self.s.kb_lo = (lo / 12) * 12;
                    }
                }
            }
            self.set_song(Some(chart.clone()), if self.s.g_hear && !self.s.g_mic { 0 } else { 1 });
            (chart, 1u16, name)
        };
        self.p.song_wait.store(false, Relaxed);
        self.song_wait = false;
        if from_song {
            let _ = self.tx.send(Cmd::SongSeek(0.0));
        }
        self.game = Some(Game::new(chart, mask, self.s.g_any_octave, name));
        let _ = self.tx.send(Cmd::SongPlay(true));
    }

    /// Start the game on a chart made here (the chord drill): visible on small keyboards,
    /// heard or not per "Hear the targets", from the top.
    pub(super) fn start_game_chart(&mut self, chart: Arc<crate::song::Song>, name: String) {
        self.show_results = false;
        if self.s.g_mic && self.mic.is_none() {
            self.set_listening(true);
        }
        if let (Some(lo), Some(hi)) = (chart.notes.iter().map(|n| n.key).min(), chart.notes.iter().map(|n| n.key).max()) {
            if self.s.kb_size < 88 && (lo < self.range().0 || hi > self.range().1) && hi - lo < self.s.kb_size {
                self.s.kb_lo = (lo / 12) * 12;
            }
        }
        self.set_song(Some(chart.clone()), if self.s.g_hear && !self.s.g_mic { 0 } else { 1 });
        self.p.song_wait.store(false, Relaxed);
        self.song_wait = false;
        self.game = Some(Game::new(chart, 1, self.s.g_any_octave, name));
        let _ = self.tx.send(Cmd::SongPlay(true));
    }

    pub(super) fn game_tick(&mut self) {
        self.mic_game();
        let now = now_s(&self.t0);
        let pos = self.p.song_pos.get();
        let speed = self.p.song_speed.get() as f64;
        let Some(g) = self.game.as_mut() else { return };
        let was = g.finished;
        g.tick(pos, speed, now);
        if g.finished && !was {
            let acc = g.accuracy();
            let grade = g.grade().to_string();
            let key = g.name.clone();
            let better = self.s.g_best.get(&key).map(|b| acc > b.0).unwrap_or(true);
            if better && g.judged() > 0 {
                self.s.g_best.insert(key, (acc, grade));
            }
            self.show_results = true;
        }
    }

    #[allow(dead_code)]
    pub(super) fn game_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("🎮 GAME").strong().color(YOURS));
            let sidx = self.s.scale_idx.min(SCALES.len() - 1);
            if self.s.g_pattern != 6 {
                ui.label(RichText::new(format!("{} {}", ROOTS[self.s.scale_root].0, SCALES[sidx].name)).color(text_dim())).on_hover_text("Change root and scale with the Scale controls above");
            }
            egui::ComboBox::from_id_salt("g_pat").selected_text(game::PATTERNS[self.s.g_pattern]).width(140.0).show_ui(ui, |ui| {
                for (i, n) in game::PATTERNS.iter().enumerate() {
                    ui.selectable_value(&mut self.s.g_pattern, i, *n);
                }
            });
            egui::ComboBox::from_id_salt("g_rhy").selected_text(game::RHYTHMS[self.s.g_rhythm]).width(96.0).show_ui(ui, |ui| {
                for (i, n) in game::RHYTHMS.iter().enumerate() {
                    ui.selectable_value(&mut self.s.g_rhythm, i, *n);
                }
            });
            ui.add(egui::DragValue::new(&mut self.s.g_bpm).range(30.0..=240.0).speed(0.5).fixed_decimals(0).suffix(" bpm"));
            if self.s.g_pattern >= 4 {
                ui.add(egui::DragValue::new(&mut self.s.g_bars).range(1..=32).suffix(" bars"));
            }
            if self.s.g_pattern < 6 {
                for o in 1..=2u8 {
                    if ui.selectable_label(self.s.g_octaves == o, format!("{o} oct")).on_hover_text("How many octaves of keys the game uses").clicked() {
                        self.s.g_octaves = o;
                    }
                }
            }
            ui.toggle_value(&mut self.s.g_any_octave, "Any octave").on_hover_text("Right note in any octave counts — handy on a 25-key keyboard");
            ui.toggle_value(&mut self.s.g_hear, "Hear targets").on_hover_text("Play the target notes too (practice). Off = only you.");
            if big_toggle(ui, false, "▶ START", GOOD, Vec2::new(86.0, 24.0)).on_hover_text("One bar of count-in clicks, then go").clicked() {
                self.start_game(false);
            }
            if self.song.is_some() && self.song_user != 0 && self.song.as_ref().map(|s| s.name != "Scale" && !s.name.contains('·')).unwrap_or(false) {
                if ui.button("▶ Play song as game").on_hover_text("Play the loaded tune as the falling-notes game").clicked() {
                    self.start_game(true);
                }
            }
            if self.game.is_some() && ui.button("■ Stop").on_hover_text("Stop the game").clicked() {
                let _ = self.tx.send(Cmd::SongPlay(false));
                self.game = None;
            }
            if let Some(b) = self.s.g_best.get(&self.game_key()) {
                ui.label(RichText::new(format!("best {} · {:.1}%", b.1, b.0 * 100.0)).color(YOURS));
            }
        });
    }

    pub(super) fn judge(&mut self, key: u8, now: f64) {
        if !self.scale_on {
            return;
        }
        if self.walk && !self.walk_seq.is_empty() {
            let target = self.walk_seq[self.walk_pos];
            if key == target {
                self.right[key as usize] = now;
                self.walk_pos += 1;
                if self.walk_pos >= self.walk_seq.len() {
                    self.walk_pos = 0;
                    self.walk_laps += 1;
                }
            } else {
                self.wrong[key as usize] = now;
            }
        } else {
            let m = self.scale_mask();
            if m & (1 << (key % 12)) == 0 {
                self.wrong[key as usize] = now;
            } else {
                self.right[key as usize] = now;
            }
        }
    }
}
