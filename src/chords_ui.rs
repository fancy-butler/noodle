// Noodle — Learn › Chords: progressions by genre (city pop's royal road, the 12-bar blues,
// the Andalusian walk down…) in any key — written as numerals and chord names, drawn on a
// staff, heard on your sound, or drilled in the game. Also the game menu's chord drill.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;
use crate::progressions::{chord_name, chords, voicing, GENRES};

/// Play ids for the shared example player (scales use 10 000+).
const PLAY_ID: i32 = 20_000;

impl App {
    fn chords_key(&self) -> u8 {
        let g = &GENRES[self.s.chords_genre.min(GENRES.len() - 1)];
        self.s.chords_key.unwrap_or(g.key)
    }

    pub(super) fn chords_page(&mut self, ui: &mut egui::Ui) {
        let gi = self.s.chords_genre.min(GENRES.len() - 1);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Style").color(text_dim()));
            for (i, g) in GENRES.iter().enumerate() {
                if ui.selectable_label(gi == i, g.name).on_hover_text(g.blurb).clicked() {
                    self.s.chords_genre = i;
                }
            }
        });
        let g = &GENRES[self.s.chords_genre.min(GENRES.len() - 1)];
        let key = self.chords_key();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Key").color(text_dim()));
            if ui.selectable_label(self.s.chords_key.is_none(), format!("{}'s usual ({})", g.name, ROOTS.iter().find(|r| r.1 == g.key).map(|r| r.0).unwrap_or("C"))).on_hover_text("Show the chords in the key this kind of tune is usually played in").clicked() {
                self.s.chords_key = None;
            }
            for r in ROOTS.iter() {
                if ui.selectable_label(self.s.chords_key == Some(r.1), r.0).on_hover_text("Show the chords in this key").clicked() {
                    self.s.chords_key = Some(r.1);
                }
            }
            ui.separator();
            ui.label(RichText::new("Speed").color(text_dim()));
            for (v, l) in [(1.0f32, "100%"), (0.75, "75%"), (0.5, "50%")] {
                if ui.selectable_label((self.orn_help_speed - v).abs() < 0.01, l).on_hover_text("How fast the examples play").clicked() {
                    self.orn_help_speed = v;
                }
            }
            ui.toggle_value(&mut self.orn_help_loop, "🔁 Loop");
            if ui.button("■").on_hover_text("Stop").clicked() {
                self.orn_play.gen.fetch_add(1, Relaxed);
                self.orn_play.ex.store(-1, Relaxed);
            }
            ui.separator();
            ui.label(RichText::new("Shapes for").color(text_dim()));
            let cur = self.s.chords_shapes.and_then(|i| crate::fretboard::INSTRUMENTS.get(i)).map(|i| i.name.split(" (").next().unwrap_or(i.name).to_string()).unwrap_or_else(|| "—".into());
            egui::ComboBox::from_id_salt("chord_shapes_for").selected_text(cur).width(170.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.s.chords_shapes, None, "— (just the staff)");
                for (i, ins) in crate::fretboard::INSTRUMENTS.iter().enumerate().filter(|(_, i)| i.chords) {
                    ui.selectable_value(&mut self.s.chords_shapes, Some(i), ins.name);
                }
            });
        });
        ui.add(egui::Label::new(RichText::new(format!("{} — {}  Numerals work in any key: I is the key's own chord, upper case major, lower case minor; ♭VII is a whole step below the root.", g.name, g.blurb)).size(12.5).color(text_dim())).wrap());
        ui.add_space(4.0);
        let playing = self.orn_play.ex.load(Relaxed);
        let at = self.orn_play.step.load(Relaxed);
        let mut play: Option<(i32, usize)> = None;
        let mut drill: Option<usize> = None;
        let gi = self.s.chords_genre.min(GENRES.len() - 1);
        egui::ScrollArea::vertical().id_salt(("chords_page", gi)).auto_shrink([false, false]).show(ui, |ui| {
            let avail = ui.available_width();
            let cols = ((avail / 700.0).floor() as usize).max(1);
            let card_w = avail / cols as f32 - 48.0;
            let idx: Vec<usize> = (0..g.progs.len()).collect();
            for row in idx.chunks(cols) {
            ui.horizontal_top(|ui| {
                for &pi in row {
                    let pr = &g.progs[pi];
                    let id = PLAY_ID + (gi * 100 + pi) as i32;
                    let cs = chords(pr.numerals);
                    egui::Frame::new().fill(card_hi()).corner_radius(8.0).inner_margin(10.0).show(ui, |ui| {
                        ui.set_width(card_w);
                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                let on = playing == id;
                                if ui.button(if on { "■ Stop" } else { "▶ Hear it" }).on_hover_text("Hear the chord progression").clicked() {
                                    if on {
                                        self.orn_play.gen.fetch_add(1, Relaxed);
                                        self.orn_play.ex.store(-1, Relaxed);
                                    } else {
                                        play = Some((id, pi));
                                    }
                                }
                                if ui.button("🎮 Drill it").on_hover_text("Play these chords in the game: every note of each chord, on the beat").clicked() {
                                    drill = Some(pi);
                                }
                                ui.label(RichText::new(format!("{} bpm · {} beat{} a chord", pr.bpm, pr.beats, if pr.beats == 1 { "" } else { "s" })).size(11.5).color(text_dim()));
                            });
                            ui.label(RichText::new(pr.numerals.replace(' ', " – ")).size(15.0).strong().color(YOURS));
                            ui.add(egui::Label::new(RichText::new(pr.feel).size(13.0)).wrap());
                            let h = 150.0;
                            let (r, _) = ui.allocate_exact_size(Vec2::new(card_w.min(120.0 + cs.len() as f32 * 92.0).max(300.0), h), Sense::hover());
                            let staff: Vec<(String, Vec<u8>)> = cs.iter().map(|c| (chord_name(key, c), voicing(key, c))).collect();
                            let lit = if playing == id { at } else { -1 };
                            draw_chords(ui.painter(), r, &staff, key, lit, self.s.score_dark, self.music_font);
                            // the first shape of each chord on the picked instrument
                            if let Some(si) = self.s.chords_shapes.filter(|i| *i < crate::fretboard::INSTRUMENTS.len()) {
                                ui.horizontal_wrapped(|ui| {
                                    for (ci, c) in cs.iter().enumerate() {
                                        let root = (key as i32 + c.root).rem_euclid(12) as u8;
                                        let shapes = super::strings_ui::shapes_for(self.strung_inst(si), root, &c.sym, 1);
                                        let (br, _) = ui.allocate_exact_size(Vec2::new(104.0, 140.0), Sense::hover());
                                        match shapes.first() {
                                            Some(sh) => super::strings_ui::draw_box(ui.painter(), br, sh, &staff[ci].0, lit == ci as i32, self.s.score_dark),
                                            None => {
                                                ui.painter().text(br.center(), Align2::CENTER_CENTER, format!("{}\n(too many notes)", staff[ci].0), FontId::proportional(11.0), text_dim());
                                            }
                                        }
                                    }
                                });
                            }
                        });
                    });
                }
            });
            ui.add_space(6.0);
            }
        });
        if let Some((id, pi)) = play {
            self.chords_play(id, gi, pi, ui.ctx().clone());
        }
        if let Some(pi) = drill {
            self.start_chord_drill(gi, pi);
        }
    }

    /// Play a progression on your sound (chords held for their beats), lighting each chord.
    fn chords_play(&mut self, id: i32, gi: usize, pi: usize, ctx: egui::Context) {
        let g = &GENRES[gi];
        let pr = &g.progs[pi];
        let key = self.chords_key();
        let vs: Vec<Vec<u8>> = chords(pr.numerals).iter().map(|c| voicing(key, c)).collect();
        let play = self.orn_play.clone();
        let gen = play.gen.fetch_add(1, Relaxed) + 1;
        play.ex.store(id, Relaxed);
        let tx = self.tx.clone();
        let spb = 60.0 / (pr.bpm as f32 * self.orn_help_speed.max(0.1)) as f64;
        let dur = std::time::Duration::from_secs_f64(spb * pr.beats as f64);
        let looping = self.orn_help_loop;
        std::thread::spawn(move || {
            'outer: loop {
                for (i, v) in vs.iter().enumerate() {
                    if play.gen.load(Relaxed) != gen {
                        break 'outer;
                    }
                    play.step.store(i as i32, Relaxed);
                    ctx.request_repaint();
                    for &k in v {
                        let _ = tx.send(Cmd::RawNote { key: k, vel: 84 });
                    }
                    std::thread::sleep(dur.mul_f64(0.94));
                    for &k in v {
                        let _ = tx.send(Cmd::RawNote { key: k, vel: 0 });
                    }
                    std::thread::sleep(dur.mul_f64(0.06));
                }
                if !looping || play.gen.load(Relaxed) != gen {
                    break;
                }
            }
            if play.gen.load(Relaxed) == gen {
                play.ex.store(-1, Relaxed);
            }
            ctx.request_repaint();
        });
    }

    /// Start the game on a progression: its chords twice through, at its tempo.
    pub(super) fn start_chord_drill(&mut self, gi: usize, pi: usize) {
        let g = &GENRES[gi.min(GENRES.len() - 1)];
        let pr = &g.progs[pi.min(g.progs.len() - 1)];
        let key = self.chords_key();
        let vs: Vec<Vec<u8>> = chords(pr.numerals).iter().map(|c| voicing(key, c)).collect();
        let kname = ROOTS.iter().find(|r| r.1 == key).map(|r| r.0).unwrap_or("C");
        let name = format!("{} chords · {} · in {kname} · {} bpm", g.name, pr.numerals, (pr.bpm as f32 * self.s.chords_speed) as i32);
        let bpm = pr.bpm as f32 * self.s.chords_speed.clamp(0.25, 1.5);
        let chart = Arc::new(game::make_chords(&vs, pr.beats as f64, bpm, self.s.chords_times.max(1) as usize, self.s.main.0, self.s.main.1, &name));
        self.orn_play.gen.fetch_add(1, Relaxed);
        self.orn_play.ex.store(-1, Relaxed);
        // the staff and the keys read in the progression's key (major: numerals are from it)
        if let Some(ri) = ROOTS.iter().position(|r| r.1 == key) {
            self.s.scale_root = ri;
            self.s.scale_idx = 0;
            self.rebuild_walk();
        }
        self.s.learn_tab = 0;
        if !self.game_mode {
            self.set_mode(2);
        }
        self.start_game_chart(chart, name);
    }

    /// The game menu's chord drill card.
    pub(super) fn menu_chords(&mut self, ui: &mut egui::Ui) {
        let gi = self.s.chords_genre.min(GENRES.len() - 1);
        egui::ComboBox::from_id_salt("gm_genre").selected_text(RichText::new(GENRES[gi].name).size(16.0)).width(140.0).show_ui(ui, |ui| {
            for (i, g) in GENRES.iter().enumerate() {
                ui.selectable_value(&mut self.s.chords_genre, i, g.name).on_hover_text(g.blurb);
            }
        });
        let g = &GENRES[self.s.chords_genre.min(GENRES.len() - 1)];
        let pi = self.s.chords_prog.min(g.progs.len() - 1);
        egui::ComboBox::from_id_salt("gm_prog").selected_text(RichText::new(g.progs[pi].numerals).size(14.0)).width(300.0).show_ui(ui, |ui| {
            for (i, pr) in g.progs.iter().enumerate() {
                ui.selectable_value(&mut self.s.chords_prog, i, pr.numerals).on_hover_text(pr.feel);
            }
        });
        let key = self.chords_key();
        let names: Vec<String> = chords(g.progs[pi].numerals).iter().map(|c| chord_name(key, c)).collect();
        ui.label(RichText::new(names.join("  ")).size(15.0).color(YOURS));
        ui.horizontal(|ui| {
            ui.label(RichText::new("Key").color(text_dim()));
            let cur = self.s.chords_key.and_then(|k| ROOTS.iter().find(|r| r.1 == k)).map(|r| r.0.to_string()).unwrap_or_else(|| format!("usual ({})", ROOTS.iter().find(|r| r.1 == g.key).map(|r| r.0).unwrap_or("C")));
            egui::ComboBox::from_id_salt("gm_ckey").selected_text(cur).width(90.0).show_ui(ui, |ui| {
                if ui.selectable_label(self.s.chords_key.is_none(), "usual").on_hover_text("The key these tunes are usually in").clicked() {
                    self.s.chords_key = None;
                }
                for r in ROOTS.iter() {
                    if ui.selectable_label(self.s.chords_key == Some(r.1), r.0).on_hover_text("Show the chords in this key").clicked() {
                        self.s.chords_key = Some(r.1);
                    }
                }
            });
            ui.label(RichText::new("Speed").color(text_dim()));
            ui.add(egui::Slider::new(&mut self.s.chords_speed, 0.25..=1.5).step_by(0.05).show_value(false));
            ui.label(format!("{:.0} bpm", g.progs[pi].bpm as f32 * self.s.chords_speed));
            ui.label(RichText::new("Times").color(text_dim()));
            ui.add(egui::DragValue::new(&mut self.s.chords_times).range(1..=8));
        });
        ui.add_space(6.0);
        if big_toggle(ui, true, "▶  START", GOOD, Vec2::new(150.0, 40.0)).on_hover_text("A bar of clicks, then the chords fall: play every note of each one, together").clicked() {
            let gi = self.s.chords_genre;
            let pi = self.s.chords_prog;
            self.start_chord_drill(gi, pi);
        }
    }
}

/// Chords on a treble staff: each one stacked at its own x with its name above; the one
/// sounding glows.
fn draw_chords(p: &egui::Painter, r: Rect, chords: &[(String, Vec<u8>)], key_pc: u8, lit: i32, dark: bool, music_font: bool) {
    let p = p.with_clip_rect(r);
    let bg = if dark { Color32::from_rgb(0x16, 0x18, 0x1d) } else { Color32::from_rgb(0xf6, 0xf2, 0xe8) };
    let ink = if dark { Color32::from_rgb(0xe6, 0xe6, 0xea) } else { Color32::from_rgb(0x1c, 0x1c, 0x22) };
    p.rect_filled(r, 6.0, bg);
    let ri = ROOTS.iter().position(|x| x.1 == key_pc % 12).unwrap_or(0);
    let speller = theory::Speller::for_scale(ri, &SCALES[0]);
    let sp = 8.0f32;
    let half = sp / 2.0;
    // treble staff low in the box (the chords sit round middle C, under the staff)
    let cy = r.top() + 62.0;
    let mid = 6; // B4
    let y_of = |st: i32| cy - (st - mid) as f32 * half;
    let left = r.left() + 10.0;
    for l in [2, 4, 6, 8, 10] {
        p.line_segment([Pos2::new(left, y_of(l)), Pos2::new(r.right() - 8.0, y_of(l))], Stroke::new(1.0_f32, ink.gamma_multiply(0.5)));
    }
    if music_font {
        let font = FontId::new(sp * 4.0, FontFamily::Name("music".into()));
        let g = p.layout_no_wrap('\u{E050}'.to_string(), font, ink);
        let base = g.rows.first().map(|r| r.pos.y + r.row.glyphs.first().map(|g| g.pos.y).unwrap_or(0.0)).unwrap_or(0.0);
        p.galley(Pos2::new(left + 2.0, y_of(4) - base), g, ink);
    } else {
        p.text(Pos2::new(left + 2.0, y_of(6)), Align2::LEFT_CENTER, "G", FontId::proportional(sp * 3.0), ink);
    }
    let x0 = left + sp * 6.0;
    let slot = ((r.right() - 16.0 - x0) / chords.len().max(1) as f32).min(92.0);
    for (i, (name, keys)) in chords.iter().enumerate() {
        let x = x0 + slot * (i as f32 + 0.5);
        let on = lit == i as i32;
        let c = if on { YOURS } else { ink };
        p.text(Pos2::new(x, r.top() + 8.0), Align2::CENTER_TOP, name, FontId::proportional(14.0), c);
        let steps: Vec<(i32, i8)> = keys.iter().map(|k| theory::staff_step(&speller, *k)).collect();
        let lo = steps.iter().map(|s| s.0).min().unwrap_or(0);
        // ledger lines below the staff down to the lowest note (middle C = step 0)
        let mut l = 0;
        while l >= lo {
            p.line_segment([Pos2::new(x - sp * 1.4, y_of(l)), Pos2::new(x + sp * 1.4, y_of(l))], Stroke::new(1.0_f32, ink.gamma_multiply(0.6)));
            l -= 2;
        }
        if on {
            p.circle_filled(Pos2::new(x, y_of((lo + steps.iter().map(|s| s.0).max().unwrap_or(0)) / 2)), sp * 3.0, Color32::from_rgba_unmultiplied(0xff, 0xc4, 0x5a, 40));
        }
        // a second (two notes a step apart) puts the upper one to the right
        let mut prev: Option<i32> = None;
        let mut sorted = steps.clone();
        sorted.sort();
        for (st, acc) in sorted {
            let shift = if prev.map(|q| st - q == 1).unwrap_or(false) { sp * 1.1 } else { 0.0 };
            prev = if shift > 0.0 { None } else { Some(st) };
            let y = y_of(st);
            p.add(egui::Shape::ellipse_filled(Pos2::new(x + shift, y), Vec2::new(sp * 0.62, sp * 0.44), c));
            if acc != 0 {
                p.text(Pos2::new(x - sp * 1.3, y), Align2::RIGHT_CENTER, theory::acc_str(acc), FontId::proportional(sp * 1.6), c);
            }
        }
    }
}
