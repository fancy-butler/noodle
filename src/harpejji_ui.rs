// Noodle — Harpejji: the Marcodi harpejji's layout. Strings run away from you, each a whole tone
// above the one to its left; along a string every fret is a semitone. So a string's fret 2 is the
// next string's open note, every shape (a chord, a scale, a run) is the same in every key, and
// the markers under the strings are coloured like a piano's keys so you can see where you are.
// Tap a string to sound it (as on the real thing, the finger is the fret); slide along it and
// the note follows fret by fret.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;

const STRINGS: [u8; 3] = [12, 16, 24];

const WOOD: Color32 = Color32::from_rgb(0xc9, 0x9a, 0x5e);
const WOOD_DARK: Color32 = Color32::from_rgb(0xb0, 0x82, 0x4a);

impl App {
    pub(super) fn pocket_harpejji(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let b = |s: &str| egui::Button::new(RichText::new(s).size(18.0)).min_size(Vec2::new(42.0, 34.0));
            if ui.add(b("−")).clicked() {
                self.pocket_release_all();
                self.s.harp_base = self.s.harp_base.saturating_sub(12).max(12);
            }
            ui.label(RichText::new(theory::note_name_oct(self.s.harp_base)).size(16.0).strong()).on_hover_text("The lowest string's open note");
            if ui.add(b("+")).clicked() {
                self.pocket_release_all();
                self.s.harp_base = (self.s.harp_base + 12).min(72);
            }
            ui.separator();
            for n in STRINGS {
                if ui.add(egui::Button::new(RichText::new(format!("{n}")).size(14.0)).selected(self.s.harp_strings == n).min_size(Vec2::new(38.0, 34.0))).on_hover_text("Strings: 12 is big and easy, 16 like the G16, 24 like the K24").clicked() {
                    self.pocket_release_all();
                    self.s.harp_strings = n;
                }
            }
            ui.label(RichText::new("strings").size(13.0).color(text_dim()));
            ui.separator();
            let sc = self.s.harp_look == 1;
            if ui.add(egui::Button::new(RichText::new(if sc { "Scale colours" } else { "Piano colours" }).size(14.0)).min_size(Vec2::new(0.0, 34.0))).on_hover_text("Markers like a piano's keys (as on the harpejji), or coloured by what each note does in the scale").clicked() {
                self.s.harp_look = if sc { 0 } else { 1 };
            }
            if ui.add(egui::Button::new(RichText::new("Names").size(14.0)).selected(self.s.harp_names).min_size(Vec2::new(0.0, 34.0))).clicked() {
                self.s.harp_names = !self.s.harp_names;
            }
            if sc {
                ui.separator();
                self.pocket_scale_row(ui, false);
            }
        });
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::click_and_drag());
        self.harp_board(ui, rect);
    }

    fn harp_board(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ns = (self.s.harp_strings as usize).clamp(6, 32);
        let sw = rect.width() / ns as f32;
        // frets: about a finger tall, at least six
        let nf = ((rect.height() / 34.0).floor() as usize).clamp(6, 24);
        let fh = rect.height() / nf as f32;
        let base = self.s.harp_base as i32;
        let note = |s: usize, f: usize| base + 2 * s as i32 + f as i32;
        // the cells: string s, fret f (fret 0 at the bottom, nearest you)
        let mut zones: Vec<(Rect, u8)> = Vec::with_capacity(ns * nf);
        for s in 0..ns {
            for f in 0..nf {
                let n = note(s, f);
                if !(0..=127).contains(&n) {
                    continue;
                }
                let r = Rect::from_min_size(Pos2::new(rect.left() + s as f32 * sw, rect.bottom() - (f + 1) as f32 * fh), Vec2::new(sw, fh));
                zones.push((r, n as u8));
            }
        }
        let _ = self.touch_play(ui, "harpejji", &zones);
        // which string each finger is on (a note sits on two strings; light the one touched)
        let fingers = self.fingers(ui);
        let touched: Vec<(usize, usize)> = fingers.iter().filter(|f| rect.contains(**f)).map(|f| (((f.x - rect.left()) / sw) as usize, ((rect.bottom() - f.y) / fh) as usize)).collect();
        let held = |n: u8| self.held.iter().any(|h| h[n as usize] > 0);
        let ri = self.s.scale_root.min(ROOTS.len() - 1);
        let root_pc = ROOTS[ri].1 % 12;
        let p = ui.painter_at(rect);
        // the board: wood, a darker grain stripe on every other string's lane
        p.rect_filled(rect, 6.0, WOOD);
        for s in (1..ns).step_by(2) {
            let r = Rect::from_min_size(Pos2::new(rect.left() + s as f32 * sw, rect.top()), Vec2::new(sw, rect.height()));
            p.rect_filled(r, 0.0, WOOD_DARK.gamma_multiply(0.35));
        }
        // fret wires across
        for f in 1..nf {
            let y = rect.bottom() - f as f32 * fh;
            p.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.5_f32, Color32::from_rgb(0x8a, 0x8a, 0x8a)));
        }
        // the markers: a little tile under each string at each fret, piano-coloured
        for s in 0..ns {
            for f in 0..nf {
                let n = note(s, f);
                if !(0..=127).contains(&n) {
                    continue;
                }
                let n = n as u8;
                let pc = n % 12;
                let black = matches!(pc, 1 | 3 | 6 | 8 | 10);
                let cx = rect.left() + (s as f32 + 0.5) * sw;
                let cy = rect.bottom() - (f as f32 + 0.5) * fh;
                let on = touched.contains(&(s, f)) || (held(n) && !touched.iter().any(|t| note(t.0, t.1) == n as i32));
                let tile = Rect::from_center_size(Pos2::new(cx, cy), Vec2::new((sw * 0.42).min(26.0), (fh * 0.5).min(20.0)));
                let fill = if on {
                    YOURS
                } else if self.s.harp_look == 1 {
                    let inside = theory::scale_mask(root_pc, &SCALES[self.s.scale_idx.min(SCALES.len() - 1)]) & (1 << pc) != 0;
                    if inside { super::pocket_ui::degree_colour(((pc as i32 - root_pc as i32).rem_euclid(12)) as u8).1 } else { Color32::from_rgba_unmultiplied(0, 0, 0, 40) }
                } else if black {
                    Color32::from_rgb(0x1c, 0x1a, 0x18)
                } else {
                    Color32::from_rgb(0xf6, 0xf2, 0xe8)
                };
                if on {
                    p.rect_filled(tile.expand(5.0), 6.0, YOURS.gamma_multiply(0.35));
                }
                p.rect_filled(tile, 2.0, fill);
                if self.s.harp_names && (pc == 0 || on) {
                    let ink = if on || !black || self.s.harp_look == 1 { Color32::BLACK } else { Color32::WHITE };
                    let name = if pc == 0 { theory::note_name_oct(n) } else { super::pocket_ui::pc_names(root_pc, SCALES[self.s.scale_idx.min(SCALES.len() - 1)].steps)[pc as usize].to_string() };
                    p.text(tile.center(), Align2::CENTER_CENTER, name, FontId::proportional((fh * 0.3).clamp(9.0, 13.0)), ink);
                }
            }
        }
        // the strings themselves, thicker toward the bass; a sounding string glows
        for s in 0..ns {
            let x = rect.left() + (s as f32 + 0.5) * sw - sw * 0.33;
            let live = touched.iter().any(|t| t.0 == s);
            let w = 2.6 - 1.4 * s as f32 / ns as f32;
            let col = if live { YOURS } else { Color32::from_rgb(0xd8, 0xd8, 0xdc) };
            p.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(w + 0.8, Color32::from_black_alpha(70)));
            p.line_segment([Pos2::new(x - 0.6, rect.top()), Pos2::new(x - 0.6, rect.bottom())], Stroke::new(w, col));
        }
        // the felt by you
        let felt = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - 5.0), rect.max);
        p.rect_filled(felt, 0.0, Color32::from_rgb(0x22, 0x22, 0x22));
    }
}
