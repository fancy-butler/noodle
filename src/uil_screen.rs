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
        self.s.pipe_idx = 3;
        self.set_drone_mode(1);
        self.s.fing_idx = self.uil_chart();
        self.s.fing_tr = 0;
        // computer key A on the chanter's bottom D's octave (C4)
        self.s.kb_octave = 4;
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
        let keys = draw_set(&p, art, chanter_on, now_key.is_some(), dr_on, reg_bits, ink);

        // regulator keys: press and hold with the mouse
        let resp = ui.interact(art, ui.id().with("uil_regs"), Sense::click_and_drag());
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
        if keys.iter().any(|k| resp.hover_pos().map(|h| k.2.contains(h)).unwrap_or(false)) {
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
            if ui.selectable_label(!rec, "Modelled").clicked() {
                self.s.uil_regs_rec = false;
            }
        });
        ui.add(egui::Slider::new(&mut self.s.reg_level, 0.0..=1.0).show_value(false).text("Level"));
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.s.regs_low_keys, "Low keys play them").on_hover_text("The keys below the chanter strike regulator chords, as a piper's wrist does");
            if ui.button("Keys window…").clicked() {
                self.regs_open = true;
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
fn draw_set(p: &egui::Painter, r: Rect, chanter_on: bool, fingered: bool, drones: [bool; 3], regs: [u8; 3], _ink: Color32) -> Vec<(usize, u8, Rect)> {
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
        p.line_segment([t(x + w * 0.5, y - th / 2.0), t(x + w * 0.5, y + th / 2.0)], Stroke::new(1.0, Color32::from_black_alpha(50)));
    };
    let label = |x: f32, y: f32, txt: &str, on: bool, right: bool| {
        p.text(t(x, y), if right { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER }, txt, FontId::proportional(11.0), if on { YOURS } else { text_dim() });
    };

    // ---- bellows (bottom left): a pear-shaped board, leather gusset, strap and buckle ----
    {
        let bc = (6.0, 50.0);
        let pts = |rx: f32, ry: f32| -> Vec<Pos2> {
            (0..28)
                .map(|k| {
                    let a = k as f32 / 28.0 * std::f32::consts::TAU;
                    // narrower at the top (the nozzle end)
                    let w = rx * (1.0 - 0.32 * (0.5 - 0.5 * a.sin()).powf(1.6));
                    t(bc.0 + w * a.cos(), bc.1 + ry * a.sin())
                })
                .collect()
        };
        p.add(egui::Shape::convex_polygon(pts(9.0, 8.2), Color32::from_rgb(0x2a, 0x22, 0x20), Stroke::NONE));
        p.add(egui::Shape::convex_polygon(pts(7.9, 7.2), Color32::from_rgb(0x7a, 0x48, 0x26), Stroke::new(1.0, Color32::from_rgb(0x4a, 0x2a, 0x16))));
        // strap with a buckle, and the brass intake valve
        quad(bc.0 - 7.8, bc.0 + 7.8, bc.1 - 1.0, 1.8, Color32::from_rgb(0x5a, 0x32, 0x1a));
        p.add(egui::Shape::rect_stroke(Rect::from_center_size(t(bc.0 - 2.0, bc.1 - 1.0), Vec2::splat(2.6 * s)), 1.0, Stroke::new(1.5, nickel), egui::StrokeKind::Middle));
        p.circle_filled(t(bc.0 + 4.0, bc.1 + 3.0), 1.4 * s, brass_dk);
        p.circle_filled(t(bc.0 + 4.0, bc.1 + 3.0), 0.8 * s, brass);
        p.text(t(bc.0, bc.1 + 9.5), Align2::CENTER_TOP, "bellows", FontId::proportional(11.0), text_dim());
    }

    // ---- bag in its velvet cover (right), fringe round the edge ----
    {
        let mut pts = Vec::new();
        for k in 0..90 {
            let a = k as f32 / 90.0 * std::f32::consts::TAU;
            // a teardrop: round at the right, drawn in to the neck at the left
            let x = 82.0 + 16.0 * a.cos();
            let squeeze = 1.0 - 0.55 * ((1.0 - a.cos()) / 2.0).powf(2.0);
            let y = 22.0 + 13.0 * a.sin() * squeeze;
            pts.push(t(x, y));
        }
        p.add(egui::Shape::convex_polygon(pts.clone(), Color32::from_rgb(0x1c, 0x4a, 0x34), Stroke::new(1.5, Color32::from_rgb(0x10, 0x2c, 0x20))));
        // velvet sheen
        p.add(egui::Shape::convex_polygon(pts.iter().map(|q| *q + (t(84.0, 18.0) - *q) * 0.45).collect(), Color32::from_rgba_unmultiplied(0x40, 0x80, 0x60, 40), Stroke::NONE));
        // gold fringe
        for (k, q) in pts.iter().enumerate() {
            let out = (*q - t(82.0, 22.0)).normalized();
            // the fringe hangs along the lower edge
            if (*q - t(82.0, 22.0)).y > 0.0 || k % 3 == 0 {
                p.line_segment([*q, *q + out * 0.9 * s], Stroke::new(1.2, Color32::from_rgb(0xc8, 0xa8, 0x5a)));
            }
        }
        p.text(t(88.0, 37.5), Align2::CENTER_TOP, "bag", FontId::proportional(11.0), text_dim());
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
    for (i, (y, x0, th)) in [tenor_d, bari_d, bass_d].iter().enumerate() {
        tube(*x0, 56.0, *y, *th, drones[i]);
        // mounts along it, an end cap with its tuning pin and ball
        for x in [x0 + 0.0, (x0 + 56.0) / 2.0, 52.0] {
            ring(x, 1.6, *y, th * 1.7, cream);
        }
        if i < 2 {
            p.line_segment([t(x0 - 0.2, *y), t(x0 - 3.0, *y)], Stroke::new(0.5 * s, nickel));
            p.circle_filled(t(x0 - 3.4, *y), th * 0.55 * s, cream);
            p.circle_stroke(t(x0 - 3.4, *y), th * 0.55 * s, Stroke::new(1.0, cream_dk));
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
        let (x0, x1, y, th) = (28.0, 80.0, 47.0, 2.4);
        tube(x0, x1, y, th, chanter_on);
        ring(x1 - 2.0, 2.4, y, th * 1.6, cream);
        ring(x0 + 9.0, 1.6, y, th * 1.5, cream);
        // the bell: flared, with its ivory ring
        quad(x0 - 2.5, x0 + 0.5, y, th * 1.9, black);
        ring(x0 - 4.0, 1.8, y, th * 2.4, cream);
        for k in 0..7 {
            let hx = x0 + 14.0 + k as f32 * 6.2;
            p.circle_filled(t(hx, y - th * 0.15), 0.55 * s, Color32::from_rgb(0x05, 0x03, 0x02));
        }
        p.line_segment([t(x0 + 16.0, y - th * 0.7), t(x0 + 24.0, y - th * 0.7)], Stroke::new((0.5 * s).max(1.0), brass));
        p.add(egui::Shape::ellipse_filled(t(x0 + 15.5, y - th * 0.7), Vec2::new(0.9 * s, 0.6 * s), brass));
        if chanter_on {
            p.circle_filled(t(x0 - 3.2, y), 3.2 * s, warm(40));
        }
        p.text(t(x1 + 2.0, y), Align2::LEFT_CENTER, if fingered { "chanter" } else if chanter_on { "chanter (open)" } else { "chanter (on the knee)" }, FontId::proportional(11.0), if chanter_on { YOURS } else { text_dim() });
    }
    keys
}
