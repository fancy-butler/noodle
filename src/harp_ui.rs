// Noodle — Learn › Harmonica: a harp drawn hole by hole from Brendan Power's tuning charts —
// blow notes and blow bends above the comb, draw notes and draw bends below — in any key.
// Every note you play on the keyboard (or into the mic) lights up wherever it is on the harp,
// with its tab; the Play scale shows which holes and bends make it; click any note to hear it
// on the recorded Hohner harmonicas.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;
use crate::harp::{find, pitches, positions, spots, Spot, TUNINGS};

const KEYS: [&str; 12] = ["C", "D♭", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];
const NOTE: [&str; 12] = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];

impl App {
    pub(super) fn harp_page(&mut self, ui: &mut egui::Ui) {
        let ti = self.s.harp_tuning.min(TUNINGS.len() - 1);
        let t = &TUNINGS[ti];
        let key = self.s.harp_key % 12;
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Harmonica").size(22.0).strong());
            ui.separator();
            ui.label(RichText::new("Tuning").color(text_dim()));
            egui::ComboBox::from_id_salt("harp_tuning").selected_text(t.name).width(210.0).show_ui(ui, |ui| {
                for (i, x) in TUNINGS.iter().enumerate() {
                    if ui.selectable_label(ti == i, x.name).on_hover_text(x.about).clicked() {
                        self.s.harp_tuning = i;
                        // its usual key (an Irish Session Harp is a D harp, a Melody Maker a G)
                        self.s.harp_key = x.key;
                    }
                }
            });
            ui.label(RichText::new("Key").color(text_dim()));
            let m = if t.minor { "m" } else { "" };
            egui::ComboBox::from_id_salt("harp_key").selected_text(format!("{}{m}", KEYS[key as usize])).width(60.0).show_ui(ui, |ui| {
                for (i, n) in KEYS.iter().enumerate() {
                    ui.selectable_value(&mut self.s.harp_key, i as u8, format!("{n}{m}"));
                }
            });
            ui.separator();
            for (v, l) in [(false, "Notes"), (true, "Tab")] {
                if ui.selectable_label(self.s.harp_tab == v, l).on_hover_text("Write each spot as its note name, or as harmonica tab (4 blow, -4 draw, -3' bent)").clicked() {
                    self.s.harp_tab = v;
                }
            }
            ui.separator();
            self.harp_sound_button(ui, t.slide);
            ui.separator();
            self.mic_row(ui);
        });
        ui.label(RichText::new(t.about).size(12.5).color(text_dim()));
        // the keys it plays in (a major-key diatonic)
        if !t.slide && !t.minor && !t.name.starts_with("Lucky 13") && t.name != "Melody Maker" {
            let p = positions(key);
            let k = |(pc, mi): (u8, bool)| format!("{}{}", KEYS[pc as usize], if mi { "m" } else { "" });
            ui.label(
                RichText::new(format!(
                    "This harp plays in:  1st {} (major — folk, country) · 2nd {} (Mixolydian — blues, rock, pop) · 3rd {} (Dorian — minor blues) · 4th {} (minor melodies)",
                    k(p[0]),
                    k(p[1]),
                    k(p[2]),
                    k(p[3])
                ))
                .size(13.0)
                .color(YOURS),
            );
        }
        ui.add_space(6.0);

        // what's sounding: keys held, and the mic
        let mut now: Vec<u8> = (0..128u8).filter(|k| self.held[0][*k as usize] > 0 || self.held[2][*k as usize] > 0).collect();
        if let Some(r) = self.reading(0) {
            let k = r.written.round().clamp(0.0, 127.0) as u8;
            if !now.contains(&k) {
                now.push(k);
            }
        }
        let mask = self.scale_mask();
        let clicked = self.harp_draw(ui, ti, key, &now, mask);
        if let Some(n) = clicked {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Cmd::RawNote { key: n, vel: 96 });
                std::thread::sleep(std::time::Duration::from_millis(700));
                let _ = tx.send(Cmd::RawNote { key: n, vel: 0 });
            });
        }

        // where the notes you're playing are
        ui.add_space(8.0);
        if now.is_empty() {
            ui.label(RichText::new("Play a note (keyboard, or 🎤 Listen and play your harp) and every place it lives on this harp lights up, with its tab.").color(text_dim()));
        }
        for n in &now {
            let f = find(t, key, *n);
            let name = theory::note_name_oct(*n);
            let txt = if f.is_empty() {
                format!("{name}: not on this harp{}", if t.slide { "" } else { " (an overblow or overdraw, or out of range)" })
            } else {
                let parts: Vec<String> = f.iter().map(|s| format!("{} ({})", s.tab(), describe(s))).collect();
                format!("{name}: {}", parts.join(" · "))
            };
            ui.label(RichText::new(txt).size(16.0).color(LIVE));
        }

        // the scale, as a path through the holes
        if mask != 0 {
            ui.add_space(8.0);
            let root = (self.s.scale_root % 12) as u8;
            let mut line = Vec::new();
            for n in pitches(t, key).first().map(|x| x.0).unwrap_or(60)..=pitches(t, key).last().map(|x| x.0.max(x.1)).unwrap_or(96) {
                if mask & (1 << (n % 12)) != 0 {
                    if let Some(s) = find(t, key, n).first() {
                        line.push(format!("{}{}", if n % 12 == root { "▸" } else { "" }, s.tab()));
                    }
                }
            }
            ui.label(RichText::new(format!("The Play scale on this harp, low to high (▸ = the root):  {}", line.join("  "))).size(14.0).color(YOURS));
        }
        ui.add_space(10.0);
        ui.label(
            RichText::new(
                "Layouts: Brendan Power's tuning charts (brendan-power.com) — Richter and PowerBender from his PowerBender book, the rest from his tunings page. Bends follow each hole's two reeds, as on his diagrams: the higher reed bends down to just above the lower one. Overblows and overdraws aren't shown.",
            )
            .size(11.0)
            .color(text_dim()),
        );
    }

    /// Use the recorded Hohner harmonica (Special 20 for a diatonic, Super 64 for a chromatic).
    fn harp_sound_button(&mut self, ui: &mut egui::Ui, chromatic: bool) {
        let want = if chromatic { "Chromatic harmonica, Super 64" } else { "Harmonica, Special 20 in C" };
        let Some(pk) = crate::packs::PACKS.iter().find(|p| p.name == want) else { return };
        if crate::packs::installed(pk) {
            let bp = (sounds::SAMPLE_BANK, sounds::inst_id(&crate::packs::installed_path(pk)));
            let on = self.s.main == bp;
            if ui.add_enabled(!on, egui::Button::new(if on { "🔊 Recorded harmonica" } else { "🔊 Use the recorded harmonica" })).on_hover_text(pk.credit).clicked() {
                if !self.presets.iter().any(|p| (p.bank, p.prog) == bp) {
                    self.add_native_presets();
                }
                self.set_preset(false, bp);
            }
        } else {
            match self.dl.status(pk.name) {
                Some(crate::packs::Status::Working(n, tot)) => {
                    ui.add(egui::ProgressBar::new(n as f32 / tot.max(1) as f32).desired_width(110.0).text("harmonica…"));
                }
                _ => {
                    if ui.button(format!("⬇ Get the recorded harmonica ({})", pk.name)).on_hover_text(format!("{} — free (CC0). Until then the notes play on your current sound.", pk.credit)).clicked() {
                        self.dl.start(*pk, ui.ctx().clone());
                    }
                }
            }
        }
    }

    /// The harp: blow bends, blow notes, the comb with hole numbers, draw notes, draw bends.
    /// Returns a note clicked.
    fn harp_draw(&self, ui: &mut egui::Ui, ti: usize, key: u8, now: &[u8], mask: u16) -> Option<u8> {
        let t = &TUNINGS[ti];
        let sp = spots(t, key);
        let n_holes = t.holes.len();
        let max_bend = |draw: bool| sp.iter().filter(|s| s.draw == draw && !s.slide).map(|s| s.bend).max().unwrap_or(0) as usize;
        let (up, down) = if t.slide { (1, 1) } else { (max_bend(false), max_bend(true)) };
        let w = (ui.available_width() - 64.0).min(1500.0);
        let cw = (w / n_holes as f32).clamp(44.0, 110.0);
        let ch = (cw * 0.5).clamp(26.0, 44.0);
        let comb_h = ch * 1.3;
        let rows = up + 1 + 1 + down; // bends/slide, blow, (comb), draw, bends/slide
        let h = ch * rows as f32 + comb_h + 16.0;
        let lw = 64.0;
        let (full, resp) = ui.allocate_exact_size(Vec2::new(lw + cw * n_holes as f32, h), Sense::click());
        let pa = ui.painter_at(full.expand(2.0));
        let rect = Rect::from_min_max(Pos2::new(full.left() + lw, full.top()), full.max);
        let x_of = |hole: usize| rect.left() + cw * hole as f32;
        // rows: 0..up = blow bends (deepest at top) / slide; up = blow; then comb; then draw, draw bends
        let comb_top = rect.top() + ch * (up + 1) as f32 + 4.0;
        let y_blow = |bend: usize| rect.top() + ch * (up - bend) as f32;
        let y_draw = |bend: usize| comb_top + comb_h + 4.0 + ch * bend as f32;
        // the comb and covers
        pa.rect_filled(Rect::from_min_size(Pos2::new(rect.left(), comb_top), Vec2::new(cw * n_holes as f32, comb_h)), 6.0, Color32::from_rgb(0x9a, 0xa0, 0xa8));
        for hole in 0..n_holes {
            let c = Pos2::new(x_of(hole) + cw / 2.0, comb_top + comb_h / 2.0);
            pa.rect_filled(Rect::from_center_size(c, Vec2::new(cw * 0.55, comb_h * 0.62)), 4.0, Color32::from_rgb(0x1a, 0x1a, 0x1e));
            pa.text(c, Align2::CENTER_CENTER, format!("{}", hole + 1), FontId::proportional(comb_h * 0.42), Color32::from_gray(220));
        }
        pa.text(Pos2::new(rect.left() - 6.0, y_blow(0) + ch / 2.0), Align2::RIGHT_CENTER, "blow", FontId::proportional(11.0), text_dim());
        pa.text(Pos2::new(rect.left() - 6.0, y_draw(0) + ch / 2.0), Align2::RIGHT_CENTER, "draw", FontId::proportional(11.0), text_dim());
        if t.slide {
            pa.text(Pos2::new(rect.left() - 6.0, y_blow(1) + ch / 2.0), Align2::RIGHT_CENTER, "slide in", FontId::proportional(10.0), text_dim());
            pa.text(Pos2::new(rect.left() - 6.0, y_draw(1) + ch / 2.0), Align2::RIGHT_CENTER, "slide in", FontId::proportional(10.0), text_dim());
        }
        let mut cells: Vec<(Rect, u8)> = Vec::new();
        for s in &sp {
            let row = if t.slide { if s.slide { 1 } else { 0 } } else { s.bend as usize };
            let y = if s.draw { y_draw(row) } else { y_blow(row) };
            let r = Rect::from_min_size(Pos2::new(x_of(s.hole) + 3.0, y + 2.0), Vec2::new(cw - 6.0, ch - 4.0));
            let lit = now.contains(&s.note);
            let in_scale = mask != 0 && mask & (1 << (s.note % 12)) != 0;
            let plain = s.bend == 0 && !s.slide;
            let fill = if lit {
                LIVE
            } else if in_scale {
                if plain { YOURS.gamma_multiply(0.75) } else { YOURS.gamma_multiply(0.35) }
            } else if plain {
                Color32::from_rgb(0x34, 0x3a, 0x44)
            } else {
                Color32::from_rgb(0x24, 0x28, 0x2e)
            };
            pa.rect_filled(r, 6.0, fill);
            if !plain {
                pa.rect_stroke(r, 6.0, Stroke::new(1.0_f32, gray(70)), StrokeKind::Inside);
            }
            let label = if self.s.harp_tab { s.tab() } else { format!("{}{}", NOTE[(s.note % 12) as usize], s.note / 12 - 1) };
            let ink = if lit || (in_scale && plain) { Color32::BLACK } else if plain { fg() } else { text_dim() };
            pa.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional((ch * if plain { 0.5 } else { 0.42 }).min(cw * 0.3)), ink);
            cells.push((r, s.note));
        }
        if resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                return cells.iter().find(|(r, _)| r.contains(p)).map(|(_, n)| *n);
            }
        }
        None
    }
}

/// In words: "draw, bent a semitone", "blow", "slide in, draw".
fn describe(s: &Spot) -> String {
    let base = if s.draw { "draw" } else { "blow" };
    match (s.slide, s.bend) {
        (true, _) => format!("slide in, {base}"),
        (false, 0) => base.to_string(),
        (false, 1) => format!("{base}, bent a semitone"),
        (false, 2) => format!("{base}, bent a tone"),
        (false, n) => format!("{base}, bent {n} semitones"),
    }
}
