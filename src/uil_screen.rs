// Noodle — Uilleann mode: the window becomes a full set of uilleann pipes. A drawing of the set
// (bellows, bag, chanter, three drones, three regulators) that lights up as each part sounds,
// next to everything that sets it up: recorded or modelled per part, levels, which drones,
// the set's pitch, regulator keys you can press, ornaments, and the fingering of the note.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`, so it can use App's fields and the ui helpers.

use super::*;
use crate::fingering::{lookup, parse, CHARTS};

/// Sets by the pitch of their chanter's bottom note: (name, pitch class).
const SET_PITCHES: [(&str, u8); 5] = [("D (concert)", 2), ("C♯", 1), ("C", 0), ("B", 11), ("B♭", 10)];

impl App {
    fn uil_chart(&self) -> usize {
        CHARTS.iter().position(|c| c.name.starts_with("Uilleann")).unwrap_or(0)
    }

    pub(super) fn enter_uilleann(&mut self) {
        if self.uil_mode {
            return;
        }
        self.uil_prev = Some((self.s.drone_mode, self.s.pipe_idx, self.s.kb_octave, self.s.fing_idx, self.s.scale_root));
        self.uil_mode = true;
        // the chanter you had last in Bagpipes (the uilleann set the first time)
        let pipe = self.s.bag_pipe.min(crate::pipes::PIPES.len() - 1);
        // the pipes' own chanter: a sound that got stuck to them elsewhere (a piano left on as
        // you came over) goes
        self.s.pipe_sounds.retain(|x| x.0 != pipe);
        self.select_pipe(pipe);
        self.set_drone_mode(1);
        self.s.fing_tr = 0;
        // computer key A on the chanter's bottom D's octave (C4)
        self.s.kb_octave = 4;
    }

    /// Bagpipes mode's chanter picker, across the top.
    pub(super) fn bag_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Chanter").color(text_dim()));
            for (i, pp) in crate::pipes::PIPES.iter().enumerate() {
                let on = self.s.pipe_idx == i;
                let b = egui::Button::new(RichText::new(pp.name).size(13.5).color(if on { Color32::BLACK } else { fg() })).fill(if on { LIVE } else { card_bg() }).corner_radius(6.0);
                if ui.add(b).on_hover_text("Play this chanter").clicked() && !on {
                    self.s.bag_pipe = i;
                    self.s.pipe_sounds.retain(|x| x.0 != i);
                    self.select_pipe(i);
                    self.set_drone_mode(1);
                }
            }
        });
    }

    /// Bagpipes mode for every chanter but the uilleann: its picture, the note's fingering big
    /// (where Noodle has a chart for it), and the pipes' controls beside.
    pub(super) fn bag_screen(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let pipe = self.s.pipe_idx.min(crate::pipes::PIPES.len() - 1);
        let pp = &crate::pipes::PIPES[pipe];
        let side_w = (rect.width() * 0.36).clamp(320.0, 460.0);
        let pic_r = Rect::from_min_max(rect.min, Pos2::new(rect.right() - side_w - 10.0, rect.bottom()));
        let side = Rect::from_min_max(Pos2::new(rect.right() - side_w, rect.top()), rect.max);
        let p = ui.painter_at(pic_r);
        p.rect_filled(pic_r, 16.0, card_bg());
        p.text(Pos2::new(pic_r.left() + 18.0, pic_r.top() + 12.0), Align2::LEFT_TOP, pp.name, FontId::proportional(22.0), fg());
        let held = (0..128u8).rev().find(|k| self.held[0][*k as usize] > 0);
        let now_key = held.or_else(|| self.song_playing_note());
        let chart = crate::fingering::chart_for_pipe(pipe);
        // the picture on the left, the fingering big on the right
        let body = Rect::from_min_max(Pos2::new(pic_r.left() + 14.0, pic_r.top() + 50.0), Pos2::new(pic_r.right() - 14.0, pic_r.bottom() - 14.0));
        let split = if chart.is_some() { body.left() + body.width() * 0.5 } else { body.right() };
        let art = Rect::from_min_max(body.min, Pos2::new(split - 10.0, body.bottom()));
        crate::pipe_art::draw(&p, art.shrink(10.0), pipe);
        if let Some(c) = chart {
            let fr = Rect::from_min_max(Pos2::new(split + 10.0, body.top() + 30.0), Pos2::new(body.right(), body.bottom() - 20.0));
            let ch = &CHARTS[c];
            let hit = now_key.and_then(|k| lookup(ch, k, true, 0));
            match hit {
                Some((e, exact)) => {
                    let st = parse(e.states);
                    let label = format!("{}{}", theory::note_name_oct(e.midi), if exact { "" } else { " (8va)" });
                    let fw = (fr.height() * 0.42).min(fr.width());
                    let cell = Rect::from_center_size(fr.center(), Vec2::new(fw, fr.height()));
                    crate::pipe_art::draw_fingering(&p, cell, ch, Some(&st), &label, false, YOURS);
                }
                None => {
                    p.text(fr.center(), Align2::CENTER_CENTER, "Play a note:\nits fingering shows here", FontId::proportional(16.0), text_dim());
                }
            }
            p.text(Pos2::new(fr.center().x, body.top() + 8.0), Align2::CENTER_TOP, format!("Fingering · {}", ch.name), FontId::proportional(13.0), text_dim());
        } else {
            p.text(Pos2::new(pic_r.center().x, pic_r.bottom() - 30.0), Align2::CENTER_CENTER, "No fingering chart for this chanter yet — send one and it goes in.", FontId::proportional(12.5), text_dim());
        }
        let mut c = ui.new_child(UiBuilder::new().max_rect(side));
        egui::ScrollArea::vertical().id_salt("bag_side").show(&mut c, |ui| self.drone_card(ui));
    }

    pub(super) fn exit_uilleann(&mut self) {
        if !self.uil_mode {
            return;
        }
        self.uil_mode = false;
        self.uil_reg_mouse = None;
        for r in 0..3 {
            self.p.reg_keys[r].store(0, Relaxed);
        }
        if let Some((mode, pipe, oct, fing, root)) = self.uil_prev.take() {
            self.s.kb_octave = oct;
            self.s.fing_idx = fing;
            self.s.pipe_idx = pipe;
            self.set_drone_mode(mode);
            self.s.scale_root = root;
            self.rebuild_walk();
        }
    }

    pub(super) fn uil_screen(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ink = fg();
        let side_w = (rect.width() * 0.36).clamp(300.0, 430.0);
        let pic_r = Rect::from_min_max(rect.min, Pos2::new(rect.right() - side_w - 10.0, rect.bottom()));
        let side = Rect::from_min_max(Pos2::new(rect.right() - side_w, rect.top()), rect.max);
        let p = ui.painter_at(rect);
        p.rect_filled(pic_r, 16.0, card_bg());

        // ---- what's sounding ----
        let held = (0..128u8).rev().find(|k| self.held[0][*k as usize] > 0);
        let now_key = held.or_else(|| self.song_playing_note());
        let chanter_on = now_key.is_some() || (self.s.pipe_cont && self.drone_running);
        let drones_run = self.drone_running;
        let dr_on: [bool; 3] = std::array::from_fn(|i| drones_run && self.s.pipe_drones.get(i).copied().unwrap_or(false));
        let reg_bits: [u8; 3] = std::array::from_fn(|r| self.p.reg_keys[r].load(Relaxed));

        // ---- the picture ----
        let title_h = 34.0;
        p.text(Pos2::new(pic_r.left() + 18.0, pic_r.top() + 12.0), Align2::LEFT_TOP, "Uilleann pipes", FontId::proportional(22.0), ink);
        let tonic = self.p.pipe_tonic.load(Relaxed);
        let set_name = SET_PITCHES.iter().find(|s| s.1 == tonic % 12).map(|s| s.0).unwrap_or("D");
        p.text(Pos2::new(pic_r.right() - 18.0, pic_r.top() + 16.0), Align2::RIGHT_TOP, format!("full set in {set_name}  ·  click a regulator key to sound it"), FontId::proportional(12.5), text_dim());
        let art = Rect::from_min_max(Pos2::new(pic_r.left() + 14.0, pic_r.top() + title_h + 10.0), Pos2::new(pic_r.right() - 14.0, pic_r.bottom() - 14.0));
        let fing = now_key.and_then(|k| lookup(&CHARTS[self.uil_chart()], k, true, 0)).map(|(e, _)| parse(e.states));
        let (keys, drone_hits) = draw_set(&p, art, chanter_on, now_key.is_some(), dr_on, reg_bits, ink, fing.as_deref());

        // regulator keys: press and hold with the mouse
        let resp = ui.interact(art, ui.id().with("uil_regs"), Sense::click_and_drag());
        // click a drone to switch it (the recording holds all three: one off makes them modelled)
        if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if let Some((i, _)) = drone_hits.iter().find(|d| d.1.contains(pos)) {
                    if self.s.pipe_drones.len() < 3 {
                        self.s.pipe_drones.resize(3, true);
                    }
                    self.s.pipe_drones[*i] = !self.s.pipe_drones[*i];
                    if !self.drone_running && self.s.pipe_drones[*i] {
                        self.drone_running = true;
                    }
                }
            }
        }
        let down = resp.is_pointer_button_down_on();
        let hit = resp.interact_pointer_pos().and_then(|pos| keys.iter().find(|k| k.2.contains(pos)).map(|k| (k.0, k.1)));
        match (down, hit, self.uil_reg_mouse) {
            (true, Some(h), cur) if cur != Some(h) => {
                if let Some((r, b)) = cur {
                    self.p.reg_keys[r].fetch_and(!(1u8 << b), Relaxed);
                }
                self.s.regs_on = true;
                self.p.reg_keys[h.0].fetch_or(1u8 << h.1, Relaxed);
                self.uil_reg_mouse = Some(h);
            }
            (false, _, Some((r, b))) | (true, None, Some((r, b))) => {
                self.p.reg_keys[r].fetch_and(!(1u8 << b), Relaxed);
                self.uil_reg_mouse = None;
            }
            _ => {}
        }
        if keys.iter().any(|k| resp.hover_pos().map(|h| k.2.contains(h)).unwrap_or(false)) || drone_hits.iter().any(|d| resp.hover_pos().map(|h| d.1.contains(h)).unwrap_or(false)) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        // ---- the controls ----
        let mut side_ui = ui.new_child(egui::UiBuilder::new().max_rect(side).layout(egui::Layout::top_down(egui::Align::Min)));
        egui::ScrollArea::vertical().id_salt("uil_side").auto_shrink([false, false]).show(&mut side_ui, |ui| {
            self.uil_controls(ui, now_key);
        });
    }

    /// The note a playing tune is on (for the picture), if any.
    fn song_playing_note(&self) -> Option<u8> {
        self.last_live.filter(|_| self.song.is_some() && self.p.song_playing.load(Relaxed))
    }

    fn uil_controls(&mut self, ui: &mut egui::Ui, now_key: Option<u8>) {
        let section = |ui: &mut egui::Ui, t: &str| {
            ui.add_space(6.0);
            ui.label(RichText::new(t).size(12.0).strong().color(text_dim()));
        };
        // effects left on from elsewhere (drive, a closed filter) muddy the pipes: say so, and clear them
        let fx = self.fx_now();
        if fx[6] > 0.02 || fx[4] < 0.97 || fx[5] > 0.3 {
            ui.horizontal(|ui| {
                ui.label(RichText::new("⚠ Effects are on (filter or drive)").color(YOURS));
                if ui.button("↺ Clean").on_hover_text("Filter open, no drive, no delay, a little reverb").clicked() {
                    self.fx_set(Self::FX_CLEAN);
                }
            });
        }
        // set pitch
        section(ui, "SET");
        ui.horizontal_wrapped(|ui| {
            let tonic_pc = self.p.pipe_tonic.load(Relaxed) % 12;
            for (n, pc) in SET_PITCHES {
                if ui.selectable_label(tonic_pc == pc, n).on_hover_text("Pipers' sets are named by the chanter's bottom note: concert D, or a flat set in C♯, C, B or B♭ (mellower, lower)").clicked() {
                    if let Some(i) = ROOTS.iter().position(|r| r.1 == pc) {
                        self.s.scale_root = i;
                        self.rebuild_walk();
                    }
                }
            }
        });

        // chanter
        section(ui, "CHANTER");
        ui.horizontal(|ui| {
            if let Some(pk) = Self::rec_pack(3) {
                let have = crate::packs::installed(&pk);
                let busy = matches!(self.dl.status(pk.name), Some(crate::packs::Status::Working(..)));
                let picked = self.s.pipe_sounds.iter().any(|x| x.0 == 3);
                let rec = self.rec_wanted(3) && have && !picked;
                let lab = if busy { "⬇ Recorded…" } else if have { "Recorded" } else { "⬇ Recorded" };
                if ui.selectable_label(rec, lab).on_hover_text(pk.credit).clicked() {
                    self.set_rec_wanted(3, true);
                    self.s.pipe_sounds.retain(|x| x.0 != 3);
                    if !have && !busy {
                        self.dl.start(pk, ui.ctx().clone());
                    }
                }
                if ui.selectable_label(!rec && !picked, "Modelled").on_hover_text("Synthesised from measurements of real chanters").clicked() {
                    self.set_rec_wanted(3, false);
                    self.s.pipe_sounds.retain(|x| x.0 != 3);
                }
            }
        });
        ui.add(egui::Slider::new(&mut self.s.chanter_level, 0.0..=1.0).show_value(false).text("Level"));
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.s.pipe_just, "Just tuning").on_hover_text("Notes tuned pure against the drones, as a piper reeds and tunes a chanter");
            ui.checkbox(&mut self.s.pipe_cont, "Never stops").on_hover_text("The chanter sounds with no fingers down, like the real thing: it only stops on the knee (STOP / Esc)");
            ui.checkbox(&mut self.s.pipe_orn, "Irish ornaments").on_hover_text("Tunes played on the pipes get cuts, taps, rolls and crans");
        });

        // drones
        section(ui, "DRONES");
        ui.horizontal(|ui| {
            let run = self.drone_running;
            if ui.add(egui::Button::new(RichText::new(if run { "■ Stop drones" } else { "▶ Start drones" }).strong().color(if run { Color32::BLACK } else { fg() })).fill(if run { GOOD } else { card_hi() })).on_hover_text("Turn the drones on and off with the switch on the stock").clicked() {
                self.drone_running = !run;
            }
            if let Some((pk, n)) = Self::drone_pack(3) {
                let have = crate::packs::installed(&pk);
                let busy = matches!(self.dl.status(pk.name), Some(crate::packs::Status::Working(..)));
                let rec = self.drones_rec_wanted(3) && have;
                let lab = if busy { "⬇ Recorded…" } else if have { "Recorded" } else { "⬇ Recorded" };
                if ui.selectable_label(rec, lab).on_hover_text(format!("{} — one recording of all {n} drones", pk.credit)).clicked() {
                    self.set_drones_rec_wanted(3, true);
                    if !have && !busy {
                        self.dl.start(pk, ui.ctx().clone());
                    }
                }
                if ui.selectable_label(!rec, "Modelled").on_hover_text("Synthesised drones: each one on and off by itself").clicked() {
                    self.set_drones_rec_wanted(3, false);
                }
            }
        });
        ui.add(egui::Slider::new(&mut self.s.drone_level, 0.0..=1.0).show_value(false).text("Level"));
        if self.drones_rec_wanted(3) {
            ui.add(egui::Slider::new(&mut self.s.drone_bass, 0.0..=1.0).show_value(false).text("Baritone & bass"))
                .on_hover_text("The recording was made with the tenor nearest the mic: this lifts the lower two under it");
            ui.checkbox(&mut self.s.drone_strike, "Strike in").on_hover_text("Drones start a touch flat and come up to pitch over half a second, as the bag fills — the way they do when a piper strikes them in");
        }
        ui.horizontal(|ui| {
            if self.s.pipe_drones.len() < 3 {
                self.s.pipe_drones.resize(3, true);
            }
            for (i, n) in ["Tenor", "Baritone", "Bass"].iter().enumerate() {
                ui.toggle_value(&mut self.s.pipe_drones[i], *n);
            }
        });
        if self.drones_rec_wanted(3) && !self.s.pipe_drones.iter().take(3).all(|x| *x) {
            ui.label(RichText::new("The recording holds all three: with one off, these are modelled").size(11.0).color(text_dim()));
        }

        // regulators
        section(ui, "REGULATORS");
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.s.regs_on, "On");
            let pk = Self::regs_pack();
            let have = crate::packs::installed(&pk);
            let busy = matches!(self.dl.status(pk.name), Some(crate::packs::Status::Working(..)));
            let rec = self.s.uil_regs_rec && have;
            let lab = if busy { "⬇ Recorded…" } else if have { "Recorded" } else { "⬇ Recorded" };
            if ui.selectable_label(rec, lab).on_hover_text(pk.credit).clicked() {
                self.s.uil_regs_rec = true;
                if !have && !busy {
                    self.dl.start(pk, ui.ctx().clone());
                }
            }
            if ui.selectable_label(!rec, "Modelled").on_hover_text("Noodle's modelled chanter (no download needed)").clicked() {
                self.s.uil_regs_rec = false;
            }
        });
        ui.add(egui::Slider::new(&mut self.s.reg_level, 0.0..=1.0).show_value(false).text("Level"));
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.s.regs_low_keys, "Low keys play them").on_hover_text("The keys below the chanter strike regulator chords, as a piper's wrist does");
            ui.label(RichText::new("Drum pads 1–5 (MiniLab: notes 36–40) strike the rows too: C, G chord, D chord, G/D, F♯.").size(11.0).color(text_dim()));
            if ui.add(egui::Button::new(RichText::new("🎛 Regulators").strong()).selected(self.regs_open)).on_hover_text("The regulators window: every key and chord, struck with the wrist").clicked() {
                self.regs_open = !self.regs_open;
            }
        });

        // fingering of the note
        section(ui, "FINGERING");
        let ci = self.uil_chart();
        let chart = &CHARTS[ci];
        let (h, w) = (230.0, ui.available_width().min(260.0));
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        ui.painter().rect_filled(r, 10.0, card_hi());
        match now_key {
            Some(k) => {
                let found = lookup(chart, k, true, 0);
                let label = match found {
                    Some((_, exact)) => format!("{}{}", theory::note_name_oct(k), if exact { "" } else { " (8va)" }),
                    None => format!("{} — not on the chanter", theory::note_name_oct(k)),
                };
                let st = found.map(|(e, _)| parse(e.states));
                crate::pipe_art::draw_fingering(ui.painter(), r.shrink(8.0), chart, st.as_deref(), &label, false, fg());
            }
            None => crate::pipe_art::draw_fingering(ui.painter(), r.shrink(8.0), chart, None, "play a note", false, fg()),
        }
        ui.label(RichText::new(format!("Fingerings: {}", chart.source)).size(10.5).color(text_dim()));
    }
}

/// Draw the set across `r`, laid flat the way makers photograph them: the bag in its velvet
/// cover on the right, the stock coming out of its neck with the drones and regulators lying
/// together along it (the bass drone's brass loop at the far end), the chanter below, the
/// bellows at the bottom left. Returns the regulator keys: (regulator, key bit, rect).
/// Also returns each drone's clickable area, and draws the chanter's holes as the fingering
/// `fing` (the chart's states: thumb, then the seven front holes from the top; 1 = covered, 2 = half).
fn draw_set(p: &egui::Painter, r: Rect, chanter_on: bool, fingered: bool, drones: [bool; 3], regs: [u8; 3], _ink: Color32, fing: Option<&[u8]>) -> (Vec<(usize, u8, Rect)>, Vec<(usize, Rect)>) {
    // a 100 × 60 drawing, tilted a little, centred in r
    let s = (r.width() / 118.0).min(r.height() / 66.0);
    let (sa, ca) = (-0.10f32).sin_cos();
    let c = r.center();
    let t = |x: f32, y: f32| -> Pos2 {
        let (dx, dy) = ((x - 46.0) * s, (y - 30.0) * s);
        c + Vec2::new(dx * ca - dy * sa, dx * sa + dy * ca)
    };
    let black = Color32::from_rgb(0x17, 0x13, 0x14);
    let black_lit = Color32::from_rgb(0x4a, 0x2c, 0x1c);
    let cream = Color32::from_rgb(0xe9, 0xdd, 0xc2);
    let cream_dk = Color32::from_rgb(0xb8, 0xa8, 0x88);
    let brass = Color32::from_rgb(0xd2, 0xab, 0x52);
    let brass_dk = Color32::from_rgb(0x8c, 0x6a, 0x2a);
    let nickel = Color32::from_rgb(0xcf, 0xd3, 0xd8);
    let warm = |a: u8| Color32::from_rgba_unmultiplied(0xff, 0xc4, 0x5a, a);
    let quad = |x0: f32, x1: f32, y: f32, th: f32, fill: Color32| {
        p.add(egui::Shape::convex_polygon(vec![t(x0, y - th / 2.0), t(x1, y - th / 2.0), t(x1, y + th / 2.0), t(x0, y + th / 2.0)], fill, Stroke::NONE));
    };
    // a wooden tube with a shine along it; lit = sounding
    let tube = |x0: f32, x1: f32, y: f32, th: f32, lit: bool| {
        if lit {
            quad(x0 - 0.6, x1, y, th + 1.6, warm(45));
        }
        quad(x0, x1, y, th, if lit { black_lit } else { black });
        p.line_segment([t(x0 + 0.5, y - th * 0.28), t(x1 - 0.5, y - th * 0.28)], Stroke::new((th * s * 0.14).max(1.0), Color32::from_white_alpha(if lit { 60 } else { 28 })));
    };
    // a turned mount (ivory-coloured) or a metal ferrule round a tube
    let ring = |x: f32, w: f32, y: f32, th: f32, col: Color32| {
        quad(x, x + w, y, th, col);
        p.line_segment([t(x + w * 0.5, y - th / 2.0), t(x + w * 0.5, y + th / 2.0)], Stroke::new(1.0_f32, Color32::from_black_alpha(50)));
    };
    let label = |x: f32, y: f32, txt: &str, on: bool, right: bool| {
        p.text(t(x, y), if right { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER }, txt, FontId::proportional(11.0), if on { YOURS } else { text_dim() });
    };

    // ---- bag (top right): a velvet paddle — a big round body, a long neck tapering down-left
    // to the chanter's top; piped edge, a gold cord along the top ----
    let bag_col = Color32::from_rgb(0x1d, 0x4a, 0x36);
    let bag_dk = Color32::from_rgb(0x0f, 0x2a, 0x1e);
    let (bx, by, brx, bry) = (80.0, 21.0, 15.0, 12.5);
    let body: Vec<Pos2> = (0..60).map(|k| {
        let a = k as f32 / 60.0 * std::f32::consts::TAU;
        t(bx + brx * a.cos(), by + bry * a.sin())
    }).collect();
    // the neck: from the lower left of the body down to the chanter's stock at (54, 47)
    let neck = vec![t(67.0, 14.5), t(72.0, 30.0), t(57.0, 44.5), t(53.0, 48.6), t(51.0, 45.6)];
    p.add(egui::Shape::convex_polygon(neck.clone(), bag_col, Stroke::NONE));
    p.add(egui::Shape::convex_polygon(body.clone(), bag_col, Stroke::NONE));
    // velvet folds
    for (x0, y0, x1, y1) in [(70.0, 16.0, 88.0, 28.0), (74.0, 12.0, 92.0, 22.0), (62.0, 34.0, 72.0, 26.0)] {
        p.line_segment([t(x0, y0), t(x1, y1)], Stroke::new(3.0 * s * 0.4, Color32::from_rgba_unmultiplied(0x50, 0x90, 0x70, 30)));
    }
    // piped edge round body and neck
    let mut outline: Vec<Pos2> = Vec::new();
    for k in 0..=44 {
        let a = (-2.2f32) + k as f32 / 44.0 * (2.2 + 2.25);
        outline.push(t(bx + brx * a.cos(), by + bry * a.sin()));
    }
    outline.extend([t(57.0, 44.5), t(53.0, 48.6), t(51.0, 45.6), t(67.0, 14.5)]);
    outline.push(outline[0]);
    p.add(egui::Shape::line(outline, Stroke::new(1.6_f32, bag_dk)));
    // the gold cord along its top
    let cord: Vec<Pos2> = (0..=20).map(|k| { let a = -2.6 + k as f32 / 20.0 * 1.9; t(bx + (brx - 0.8) * a.cos(), by + (bry - 0.8) * a.sin()) }).collect();
    p.add(egui::Shape::line(cord, Stroke::new(1.4_f32, Color32::from_rgb(0xc8, 0xa8, 0x5a))));
    p.text(t(bx + 6.0, by + 14.5), Align2::CENTER_TOP, "bag", FontId::proportional(11.0), text_dim());

    // ---- bellows (bottom right): two wooden boards in a rounded triangle, a black leather
    // gusset studded with brass, the strap, the intake valve, and the blowpipe to the bag ----
    {
        let (cx, cy) = (82.0, 49.0);
        let shape = |grow: f32, dx: f32, dy: f32| -> Vec<Pos2> {
            (0..48).map(|k| {
                let a = k as f32 / 48.0 * std::f32::consts::TAU;
                let rx = 12.0 + grow;
                let ry = (6.6 + grow) * (0.55 + 0.45 * ((1.0 + a.cos()) / 2.0));
                t(cx + dx + rx * a.cos(), cy + dy + ry * a.sin())
            }).collect()
        };
        p.line_segment([t(cx - 12.5, cy - 1.0), t(72.0, 31.0)], Stroke::new(1.2 * s, Color32::from_rgb(0x22, 0x1a, 0x16)));
        p.circle_filled(t(cx - 12.6, cy - 1.0), 0.8 * s, brass);
        p.add(egui::Shape::convex_polygon(shape(0.6, 0.8, 1.2), Color32::from_rgb(0x5a, 0x30, 0x18), Stroke::NONE));
        p.add(egui::Shape::convex_polygon(shape(0.3, 0.4, 0.6), Color32::from_rgb(0x14, 0x12, 0x12), Stroke::NONE));
        p.add(egui::Shape::convex_polygon(shape(0.0, 0.0, 0.0), Color32::from_rgb(0x8a, 0x44, 0x22), Stroke::new(1.0_f32, Color32::from_rgb(0x3a, 0x1c, 0x0c))));
        let cover = vec![t(cx - 11.0, cy - 0.3), t(cx + 3.0, cy - 5.6), t(cx + 9.5, cy - 4.2), t(cx + 9.5, cy + 4.2), t(cx + 3.0, cy + 5.6)];
        p.add(egui::Shape::convex_polygon(cover.clone(), Color32::from_rgb(0x1a, 0x18, 0x18), Stroke::NONE));
        for w in cover.windows(2) {
            for j in 1..6 {
                let q = w[0] + (w[1] - w[0]) * (j as f32 / 6.0);
                p.circle_filled(q, 0.22 * s, brass);
            }
        }
        p.circle_filled(t(cx - 3.0, cy + 0.5), 1.3 * s, brass_dk);
        p.circle_filled(t(cx - 3.0, cy + 0.5), 0.8 * s, brass);
        p.line_segment([t(cx + 6.0, cy - 9.5), t(cx + 4.0, cy + 9.5)], Stroke::new(1.6 * s, Color32::from_rgb(0xb8, 0x7a, 0x3a)));
        p.add(egui::Shape::rect_stroke(Rect::from_center_size(t(cx + 5.6, cy - 6.5), Vec2::splat(2.0 * s)), 1.0, Stroke::new(1.5_f32, brass), egui::StrokeKind::Middle));
        p.text(t(cx, cy + 9.0), Align2::CENTER_TOP, "bellows", FontId::proportional(11.0), text_dim());
    }

    // ---- the stock, out of the bag's neck ----
    tube(56.0, 69.0, 22.0, 16.0, false);
    for x in [56.0, 61.5, 67.0] {
        ring(x, 1.4, 22.0, 16.6, brass);
    }

    // ---- drones and regulators, lying together along the stock ----
    // (y, left end, thickness): tenor drone, baritone drone, three regulators, bass drone
    let tenor_d = (14.6, 24.0, 1.5);
    let bari_d = (17.0, 12.0, 1.7);
    let bass_d = (30.0, 4.0, 2.1);
    let mut drone_hits = Vec::new();
    for (i, (y, x0, th)) in [tenor_d, bari_d, bass_d].iter().enumerate() {
        tube(*x0, 56.0, *y, *th, drones[i]);
        // the clickable part: the drone's outer half, clear of the regulators
        drone_hits.push((i, Rect::from_two_pos(t(*x0 - 4.0, y - th * 1.2), t((x0 + 56.0) / 2.0, y + th * 1.2))));
        // mounts along it, an end cap with its tuning pin and ball
        for x in [x0 + 0.0, (x0 + 56.0) / 2.0, 52.0] {
            ring(x, 1.6, *y, th * 1.7, cream);
        }
        if i < 2 {
            p.line_segment([t(x0 - 0.2, *y), t(x0 - 3.0, *y)], Stroke::new(0.5 * s, nickel));
            p.circle_filled(t(x0 - 3.4, *y), th * 0.55 * s, cream);
            p.circle_stroke(t(x0 - 3.4, *y), th * 0.55 * s, Stroke::new(1.0_f32, cream_dk));
        }
        if drones[i] {
            p.circle_filled(t(x0 - 2.0, *y), 2.4 * s, warm(30));
        }
    }
    // the bass drone doubles back through its brass loop
    {
        let (y, x0, th) = bass_d;
        let r0 = 2.4;
        let cx = x0;
        let cy = y + r0;
        let n = 12;
        let arc: Vec<Pos2> = (0..=n).map(|k| {
            let a = std::f32::consts::FRAC_PI_2 + k as f32 / n as f32 * std::f32::consts::PI;
            t(cx + r0 * a.cos(), cy - r0 * a.sin())
        }).collect();
        let w = th * s * 0.8;
        if drones[2] {
            p.add(egui::Shape::line(arc.clone(), Stroke::new(w * 2.4, warm(45))));
        }
        p.add(egui::Shape::line(arc, Stroke::new(w, brass)));
        let yb = y + 2.0 * r0;
        p.line_segment([t(cx, yb), t(cx + 14.0, yb)], Stroke::new(w, brass));
        ring(cx + 14.0, 2.2, yb, th * 1.6, cream);
        p.circle_filled(t(cx + 17.0, yb), th * 0.75 * s, cream);
        p.circle_filled(t(cx + 17.0, yb), th * 0.3 * s, black);
    }
    label(tenor_d.1 - 5.0, tenor_d.0 - 0.5, "tenor drone", drones[0], false);
    label(bari_d.1 - 5.0, bari_d.0 + 0.5, "baritone drone", drones[1], false);
    label(bass_d.1 - 3.0, bass_d.0 + 2.4, "bass drone", drones[2], false);

    // regulators: thicker, keys on their upper side (polished teardrop keys on pins)
    let mut keys = Vec::new();
    let regs_def = [(20.2, 32.0, 2.4, 5usize, "tenor reg."), (23.4, 26.0, 2.6, 4, "baritone reg."), (26.8, 20.0, 2.8, 4, "bass reg.")];
    for (i, (y, x0, th, nk, nm)) in regs_def.iter().enumerate() {
        let lit = regs[i] != 0;
        tube(*x0, 56.0, *y, *th, lit);
        ring(*x0 - 1.4, 1.6, *y, th * 1.5, cream);
        p.circle_filled(t(x0 - 1.8, *y), th * 0.62 * s, cream);
        ring(52.0, 1.6, *y, th * 1.5, cream);
        for k in 0..*nk {
            let kx = x0 + 3.0 + (49.0 - x0 - 3.0) * (k as f32 + 0.5) / *nk as f32;
            let on = regs[i] & (1 << k) != 0;
            let col = if on { YOURS } else { nickel };
            // the key: a lever along the tube ending in a cup
            p.line_segment([t(kx - 2.4, y - th * 0.35), t(kx + 0.6, y - th * 0.35)], Stroke::new((0.55 * s).max(1.0), col));
            let cup = t(kx - 2.6, y - th * 0.35);
            p.add(egui::Shape::ellipse_filled(cup, Vec2::new(1.05 * s, 0.7 * s), col));
            p.circle_filled(t(kx + 0.8, y - th * 0.35), 0.35 * s, brass);
            if on {
                p.circle_filled(cup, 1.8 * s, warm(60));
            }
            let hit = Rect::from_center_size(t(kx - 1.0, *y - th * 0.3), Vec2::new(3.6 * s, 2.2 * s));
            keys.push((i, k as u8, hit));
        }
        label(x0 - 4.6, *y, nm, lit, false);
    }
    // drone switch on the stock
    p.circle_filled(t(58.8, 13.4), 0.9 * s, nickel);

    // ---- chanter, below: blackwood, seven holes and the thumb hole, a brass key, the bell ----
    {
        let (x0, x1, y, th) = (8.0, 53.0, 47.5, 2.4);
        tube(x0, x1, y, th, chanter_on);
        ring(x1 - 2.0, 2.4, y, th * 1.6, cream);
        ring(x0 + 9.0, 1.6, y, th * 1.5, cream);
        // the bell: flared, with its ivory ring
        quad(x0 - 2.5, x0 + 0.5, y, th * 1.9, black);
        ring(x0 - 4.0, 1.8, y, th * 2.4, cream);
        // the holes: top of the chanter (by the bag, right) down to the bell (left); fingered
        // holes are covered (a fingertip, gold when sounding), open ones dark
        for k in 0..7 {
            let hx = x1 - 9.0 - k as f32 * 4.6;
            let c = t(hx, y - th * 0.15);
            match fing.and_then(|f| f.get(1 + k)).copied() {
                Some(1) => {
                    p.circle_filled(c, 1.05 * s, if chanter_on { YOURS } else { cream });
                    p.circle_stroke(c, 1.05 * s, Stroke::new(1.0_f32, cream_dk));
                }
                Some(2) => {
                    p.circle_filled(c, 0.55 * s, Color32::from_rgb(0x05, 0x03, 0x02));
                    p.add(egui::Shape::convex_polygon((0..=12).map(|j| { let a = std::f32::consts::PI * j as f32 / 12.0; c + Vec2::new(a.cos(), -a.sin()) * 1.05 * s }).collect(), YOURS, Stroke::NONE));
                }
                _ => {
                    p.circle_filled(c, 0.55 * s, Color32::from_rgb(0x05, 0x03, 0x02));
                }
            }
        }
        // the thumb hole, behind: shown as a ring under the chanter at the top
        if let Some(th_state) = fing.and_then(|f| f.first()).copied() {
            let c = t(x1 - 6.0, y + th * 1.3);
            p.circle_stroke(c, 0.9 * s, Stroke::new(1.2_f32, if th_state == 1 { YOURS } else { cream_dk }));
            if th_state == 1 {
                p.circle_filled(c, 0.6 * s, YOURS);
            }
            p.text(c + Vec2::new(1.4 * s, 0.0), Align2::LEFT_CENTER, "thumb", FontId::proportional(9.5), text_dim());
        }
        p.line_segment([t(x0 + 16.0, y - th * 0.7), t(x0 + 24.0, y - th * 0.7)], Stroke::new((0.5 * s).max(1.0), brass));
        p.add(egui::Shape::ellipse_filled(t(x0 + 15.5, y - th * 0.7), Vec2::new(0.9 * s, 0.6 * s), brass));
        if chanter_on {
            p.circle_filled(t(x0 - 3.2, y), 3.2 * s, warm(40));
        }
        p.text(t((x0 + x1) / 2.0, y + 2.6), Align2::CENTER_TOP, if fingered { "chanter" } else if chanter_on { "chanter (open)" } else { "chanter (on the knee)" }, FontId::proportional(11.0), if chanter_on { YOURS } else { text_dim() });
    }
    (keys, drone_hits)
}
