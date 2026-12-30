// Noodle — Tombola (the OP-1's sequencer toy): notes are balls in a spinning shape. Play a note
// (or tap inside) and a ball drops in carrying it; every time it hits a wall, it plays. Spin,
// gravity and bounce decide whether you get a lullaby or a riot.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;

pub(super) struct Ball {
    p: Vec2,
    v: Vec2,
    note: u8,
    /// when it last sounded (so a ball resting on a wall doesn't buzz)
    hit: f64,
    born: f64,
}

#[derive(Default)]
pub(super) struct Tombola {
    pub balls: Vec<Ball>,
    pub angle: f32,
    /// notes sounding and when they stop
    pub offs: Vec<(f64, u8)>,
    /// notes the tombola sent itself, so they don't drop more balls when they come back round
    pub echo: Vec<u8>,
    pub last: f64,
    pub seen: f64,
}

const R_BALL: f32 = 0.075; // in units of the shape's radius
const MAX_BALLS: usize = 24;

fn shape_pts(c: Pos2, rad: f32, sides: usize, angle: f32) -> Vec<Pos2> {
    (0..sides).map(|i| {
        let a = angle + i as f32 * std::f32::consts::TAU / sides as f32 - std::f32::consts::FRAC_PI_2;
        c + Vec2::new(a.cos(), a.sin()) * rad
    }).collect()
}

impl App {
    /// A note was played (keyboard, screen, MIDI): it drops in as a ball, unless the tombola
    /// sent it itself.
    pub(super) fn tombola_note(&mut self, key: u8) {
        let t = &mut self.tomb;
        t.echo.resize(128, 0);
        if t.echo[key as usize] > 0 {
            t.echo[key as usize] -= 1;
            return;
        }
        if t.seen < self.tomb_now() - 0.3 {
            return; // not on screen
        }
        self.tombola_drop(key, None);
    }

    fn tomb_now(&self) -> f64 {
        now_s(&self.t0)
    }

    fn tombola_drop(&mut self, key: u8, at: Option<Vec2>) {
        let now = self.tomb_now();
        let t = &mut self.tomb;
        if t.balls.len() >= MAX_BALLS {
            t.balls.remove(0);
        }
        // in from the top, a little to the side so they don't stack
        let x = at.map(|a| a.x).unwrap_or(((key as f32 * 0.37).sin()) * 0.4);
        let y = at.map(|a| a.y).unwrap_or(-0.55);
        t.balls.push(Ball { p: Vec2::new(x, y), v: Vec2::new(((key as f32) * 1.3).cos() * 0.3, 0.0), note: key, hit: 0.0, born: now });
    }

    /// Notes whose time is up stop (called every frame, drawn or not).
    pub(super) fn tombola_tick(&mut self) {
        let now = self.tomb_now();
        if self.tomb.offs.is_empty() {
            return;
        }
        let due: Vec<u8> = self.tomb.offs.iter().filter(|o| o.0 <= now || now - self.tomb.seen > 0.3).map(|o| o.1).collect();
        self.tomb.offs.retain(|o| o.0 > now && now - self.tomb.seen <= 0.3);
        for k in due {
            let _ = self.tx.send(Cmd::Midi([0x80, k, 0]));
        }
    }

    fn tombola_hit(&mut self, key: u8, speed: f32) {
        let now = self.tomb_now();
        let vel = (40.0 + speed * 60.0).clamp(30.0, 127.0) as u8;
        // the same note still sounding: restart it
        if let Some(i) = self.tomb.offs.iter().position(|o| o.1 == key) {
            self.tomb.offs.remove(i);
            let _ = self.tx.send(Cmd::Midi([0x80, key, 0]));
        }
        self.tomb.echo.resize(128, 0);
        self.tomb.echo[key as usize] = self.tomb.echo[key as usize].saturating_add(1);
        let _ = self.tx.send(Cmd::Midi([0x90, key, vel]));
        self.tomb.offs.push((now + 0.25, key));
    }

    /// The controls row and the spinning shape, in `rect` (Pocket's tab or the rack card).
    pub(super) fn tombola_view(&mut self, ui: &mut egui::Ui, big: bool) {
        let sz = if big { 15.0 } else { 13.0 };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Sides").size(sz).color(text_dim()));
            for n in [3u8, 4, 5, 6, 8] {
                if ui.add(egui::Button::new(RichText::new(n.to_string()).size(sz)).selected(self.s.tomb_sides == n).min_size(Vec2::new(30.0, if big { 34.0 } else { 0.0 }))).on_hover_text("How many sides the shape has (more sides, more notes)").clicked() {
                    self.s.tomb_sides = n;
                }
            }
            ui.separator();
            for (label, v, lo, hi, tip) in [("Spin", 0usize, -2.0f32, 2.0f32, "How fast the shape turns (and which way)"), ("Gravity", 1, 0.0, 3.0, "How hard the balls fall"), ("Bounce", 2, 0.3, 1.02, "How lively they bounce: low settles, over 1 gains energy")] {
                ui.label(RichText::new(label).size(sz).color(text_dim()));
                let x = match v {
                    0 => &mut self.s.tomb_spin,
                    1 => &mut self.s.tomb_grav,
                    _ => &mut self.s.tomb_bounce,
                };
                ui.add_sized(Vec2::new(if big { 110.0 } else { 80.0 }, 20.0), egui::Slider::new(x, lo..=hi).show_value(false)).on_hover_text(tip);
            }
            ui.separator();
            if ui.add(egui::Button::new(RichText::new("Clear").size(sz)).min_size(Vec2::new(0.0, if big { 34.0 } else { 0.0 }))).on_hover_text("Take all the balls out").clicked() {
                self.tomb.balls.clear();
            }
            ui.label(RichText::new(format!("{} balls", self.tomb.balls.len())).size(sz - 1.0).color(text_dim()));
        });
        ui.label(RichText::new("Play notes (or tap inside) to drop them in as balls: each one plays when it hits a wall.").size(11.5).color(text_dim()));
        let rect = ui.available_rect_before_wrap();
        let rect = if big { rect } else { Rect::from_min_size(rect.min, Vec2::new(rect.width(), rect.height().clamp(220.0, 360.0))) };
        let resp = ui.allocate_rect(rect, Sense::click());
        self.tombola_sim(ui, rect, resp);
    }

    fn tombola_sim(&mut self, ui: &mut egui::Ui, rect: Rect, resp: egui::Response) {
        let now = self.tomb_now();
        let dt = if self.tomb.last > 0.0 { (now - self.tomb.last).clamp(0.0, 0.05) as f32 } else { 0.0 };
        self.tomb.last = now;
        self.tomb.seen = now;
        let rad = (rect.width().min(rect.height()) * 0.46).max(40.0);
        let c = rect.center();
        let sides = self.s.tomb_sides.clamp(3, 12) as usize;
        let spin = self.s.tomb_spin;
        let grav = self.s.tomb_grav;
        let bounce = self.s.tomb_bounce;
        // a tap inside drops a scale note: higher across to the right
        if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let rel = (pos - c) / rad;
                if rel.length() < 0.9 {
                    let ri = self.s.scale_root.min(ROOTS.len() - 1);
                    let sc = &SCALES[self.s.scale_idx.min(SCALES.len() - 1)];
                    let deg = ((rel.x + 0.9) / 1.8 * 14.0).floor().clamp(0.0, 13.0) as usize;
                    let st = sc.steps;
                    let n = 60 + ROOTS[ri].1 as i32 % 12 + 12 * (deg / st.len()) as i32 + st[deg % st.len()] as i32;
                    self.tombola_drop(n.clamp(24, 108) as u8, Some(rel));
                }
            }
        }
        // ---- the physics, in steps (the shape's radius = 1, centre = 0) ----
        let mut hits: Vec<(u8, f32)> = Vec::new();
        let steps = 4;
        let h = dt / steps as f32;
        for _ in 0..steps {
            self.tomb.angle += spin * h;
            let ang = self.tomb.angle;
            let verts: Vec<Vec2> = (0..sides).map(|i| {
                let a = ang + i as f32 * std::f32::consts::TAU / sides as f32 - std::f32::consts::FRAC_PI_2;
                Vec2::new(a.cos(), a.sin())
            }).collect();
            for b in self.tomb.balls.iter_mut() {
                b.v.y += grav * 2.2 * h;
                b.p += b.v * h;
                for i in 0..sides {
                    let a = verts[i];
                    let e = verts[(i + 1) % sides] - a;
                    // the inward normal (the shape is counter-clockwise in screen terms)
                    let mut nrm = Vec2::new(-e.y, e.x).normalized();
                    if nrm.dot(-a) < 0.0 {
                        nrm = -nrm;
                    }
                    let d = (b.p - a).dot(nrm);
                    if d < R_BALL {
                        // the wall moves with the spin: its velocity where the ball touches
                        let contact = b.p - nrm * d;
                        let wall_v = Vec2::new(-contact.y, contact.x) * spin;
                        let rel = b.v - wall_v;
                        let vn = rel.dot(nrm);
                        b.p += nrm * (R_BALL - d);
                        if vn < 0.0 {
                            let vt = rel - nrm * vn;
                            b.v = wall_v + vt * 0.98 - nrm * vn * bounce;
                            if -vn > 0.25 && now - b.hit > 0.06 {
                                b.hit = now;
                                hits.push((b.note, -vn));
                            }
                        }
                    }
                }
                // anything that slips out (a fast spin) comes back in
                if b.p.length() > 1.2 {
                    b.p = b.p.normalized() * 0.5;
                    b.v = Vec2::ZERO;
                }
            }
        }
        for (k, s) in hits {
            self.tombola_hit(k, s);
        }
        // ---- drawing ----
        let p = ui.painter_at(rect);
        let pts = shape_pts(c, rad, sides, self.tomb.angle);
        p.add(egui::Shape::convex_polygon(pts.clone(), Color32::from_rgb(0x15, 0x17, 0x1c), Stroke::NONE));
        let mut closed = pts.clone();
        closed.push(pts[0]);
        p.add(egui::Shape::line(closed, Stroke::new(3.0_f32, Color32::from_gray(200))));
        let ri = self.s.scale_root.min(ROOTS.len() - 1);
        let root_pc = ROOTS[ri].1 % 12;
        for b in &self.tomb.balls {
            let at = c + b.p * rad;
            let lit = (now - b.hit) < 0.15;
            let col = super::pocket_ui::degree_colour(((b.note as i32 - root_pc as i32).rem_euclid(12)) as u8).1;
            let grow = ((now - b.born) / 0.2).min(1.0) as f32;
            let r = R_BALL * rad * grow * if lit { 1.25 } else { 1.0 };
            if lit {
                p.circle_filled(at, r * 1.8, col.gamma_multiply(0.3));
            }
            p.circle_filled(at, r, if lit { Color32::WHITE } else { col });
            if r > 9.0 {
                p.text(at, Align2::CENTER_CENTER, self.key_name(b.note, true), FontId::proportional((r * 0.75).min(13.0)), Color32::BLACK);
            }
        }
        if self.tomb.balls.is_empty() {
            p.text(c, Align2::CENTER_CENTER, "play a note", FontId::proportional(16.0), Color32::from_gray(110));
        }
        ui.ctx().request_repaint();
    }
}
