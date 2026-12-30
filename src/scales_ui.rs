// Noodle — Learn › Scales: every scale Noodle knows, written out on a staff (spelled properly,
// one letter per degree where the scale allows it), up and back down, with the degrees under
// it — and you can hear it, slow it down, loop it, or take it straight to the game as a drill.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::orn_help::{draw_example, Step};
use super::*;

/// The play id the scale examples use for the shared example player (the ornaments use < 1000).
const PLAY_ID: i32 = 10_000;

/// A scale up an octave and back down, as notes to draw and play.
pub(super) fn scale_steps(root_pc: u8, steps: &[u8], ms: u32) -> Vec<Step> {
    let base = 60 + root_pc;
    let mut up: Vec<u8> = steps.iter().map(|s| base + s).collect();
    up.push(base + 12);
    let down: Vec<u8> = up.iter().rev().skip(1).copied().collect();
    up.iter().chain(down.iter()).map(|&k| Step { key: Some(k), ms, main: true, bend: 0.0 }).collect()
}

impl App {
    pub(super) fn scales_page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Root").color(text_dim()));
            for (i, r) in ROOTS.iter().enumerate() {
                if ui.selectable_label(self.s.scales_root == i, RichText::new(r.0).size(15.0)).on_hover_text("Start the scales on this note").clicked() {
                    self.s.scales_root = i;
                }
            }
            ui.separator();
            ui.label(RichText::new("Speed").color(text_dim()));
            for (v, l) in [(1.0f32, "100%"), (0.5, "50%"), (0.25, "25%")] {
                if ui.selectable_label((self.orn_help_speed - v).abs() < 0.01, l).on_hover_text("How fast the examples play").clicked() {
                    self.orn_help_speed = v;
                }
            }
            ui.toggle_value(&mut self.orn_help_loop, "🔁 Loop").on_hover_text("Play it over and over");
            ui.toggle_value(&mut self.s.scales_piano, "🖐 Piano fingering").on_hover_text("Right- and left-hand fingers under each scale (1 = thumb … 5 = little finger), going up; come down with the same fingers in reverse");
            if ui.button("■").on_hover_text("Stop").clicked() {
                self.orn_play.gen.fetch_add(1, Relaxed);
                self.orn_play.ex.store(-1, Relaxed);
            }
        });
        // the groups, to narrow it down
        let mut groups: Vec<&str> = Vec::new();
        for sc in SCALES {
            if !groups.contains(&sc.group) {
                groups.push(sc.group);
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Show").color(text_dim()));
            if ui.selectable_label(self.s.scales_group.is_empty(), "All").on_hover_text("Every scale").clicked() {
                self.s.scales_group.clear();
            }
            for g in &groups {
                if ui.selectable_label(self.s.scales_group == *g, *g).on_hover_text("Only scales from here").clicked() {
                    self.s.scales_group = g.to_string();
                }
            }
        });
        ui.label(
            RichText::new("Written without a key signature, so every sharp and flat is in front of its note. ▶ plays it up and down on the sound you're on; Drill it takes it to the game.")
                .size(12.0)
                .color(text_dim()),
        );
        ui.add_space(4.0);
        let root = self.s.scales_root.min(ROOTS.len() - 1);
        let root_pc = ROOTS[root].1;
        let playing = self.orn_play.ex.load(Relaxed);
        let at = self.orn_play.step.load(Relaxed);
        let mut play: Option<(i32, Vec<Step>)> = None;
        let mut drill: Option<usize> = None;
        let mut show: Option<usize> = None;
        egui::ScrollArea::vertical().id_salt("scales_page").auto_shrink([false, false]).show(ui, |ui| {
            // as many columns of cards as fit (a card wants ~620 px)
            let avail = ui.available_width();
            let cols = ((avail / 640.0).floor() as usize).max(1);
            let card_w = avail / cols as f32 - 48.0;
            for g in &groups {
                if !self.s.scales_group.is_empty() && *g != self.s.scales_group {
                    continue;
                }
                ui.add_space(6.0);
                ui.label(RichText::new(*g).size(17.0).strong().color(YOURS));
                let idx: Vec<usize> = SCALES.iter().enumerate().filter(|(_, sc)| sc.group == *g).map(|(i, _)| i).collect();
                for row in idx.chunks(cols) {
                ui.horizontal_top(|ui| {
            for &i in row {
                let sc = &SCALES[i];
                let id = PLAY_ID + i as i32;
                let speller = theory::Speller::for_scale(root, sc);
                let steps = scale_steps(root_pc, sc.steps, 320);
                egui::Frame::new().fill(card_hi()).corner_radius(8.0).inner_margin(10.0).show(ui, |ui| {
                    ui.set_width(card_w);
                    ui.set_min_height(300.0);
                    ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("{} {}", speller.name(root_pc), sc.name)).size(16.0).strong());
                        let on = playing == id;
                        if ui.button(if on { "■ Stop" } else { "▶ Hear it" }).on_hover_text("Hear the scale").clicked() {
                            if on {
                                self.orn_play.gen.fetch_add(1, Relaxed);
                                self.orn_play.ex.store(-1, Relaxed);
                            } else {
                                play = Some((id, steps.clone()));
                            }
                        }
                        if ui.button("🎹 Show on keys").on_hover_text("Light this scale up on the keyboard (Play page too)").clicked() {
                            show = Some(i);
                        }
                        if ui.button("🎮 Drill it").on_hover_text("Practise this scale in the game").clicked() {
                            drill = Some(i);
                        }
                        if !sc.aka.is_empty() {
                            ui.label(RichText::new(format!("also: {}", sc.aka)).size(12.0).color(text_dim()));
                        }
                    });
                    let w = card_w.min(80.0 + steps.len() as f32 * 36.0).max(260.0);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 124.0), Sense::hover());
                    draw_example(ui.painter(), r, &steps, &speller, ink_col(self.s.score_dark), false, if playing == id { at } else { -1 }, self.s.score_dark, self.music_font);
                    // the note names and degrees under the notes going up (same x as the staff)
                    let piano = self.s.scales_piano.then(|| crate::piano_fing::fingering(root_pc, sc.steps));
                    let (nr, _) = ui.allocate_exact_size(Vec2::new(w, if piano.is_some() { 72.0 } else { 34.0 }), Sense::hover());
                    let sp = 9.0f32;
                    let x0 = r.left() + 10.0 + sp * 5.0;
                    let span = r.right() - 16.0 - x0;
                    let n = steps.len() as f32;
                    let up = sc.steps.len() + 1;
                    for (k, s) in steps.iter().take(up).enumerate() {
                        let x = x0 + span * k as f32 / n + 6.0;
                        let key = s.key.unwrap_or(60);
                        let iv = (key - 60 - root_pc) % 12;
                        let lit = playing == id && (at as usize == k || at as usize == steps.len() - 1 - k);
                        let col = if lit { YOURS } else { fg() };
                        ui.painter().text(Pos2::new(x, nr.top() + 8.0), Align2::CENTER_CENTER, speller.name(key % 12), FontId::proportional(13.0), col);
                        let deg = if k + 1 == up { "8" } else { theory::degree_name(sc.steps, iv) };
                        ui.painter().text(Pos2::new(x, nr.top() + 25.0), Align2::CENTER_CENTER, deg, FontId::proportional(11.5), text_dim());
                        if let Some(pf) = &piano {
                            let rh = pf.right.get(k).copied().unwrap_or(0);
                            let lh = pf.left.get(k).copied().unwrap_or(0);
                            ui.painter().text(Pos2::new(x, nr.top() + 44.0), Align2::CENTER_CENTER, rh.to_string(), FontId::proportional(13.0), LIVE);
                            ui.painter().text(Pos2::new(x, nr.top() + 62.0), Align2::CENTER_CENTER, lh.to_string(), FontId::proportional(13.0), ARP);
                        }
                    }
                    if let Some(pf) = &piano {
                        ui.painter().text(Pos2::new(nr.left() + 6.0, nr.top() + 44.0), Align2::LEFT_CENTER, "RH", FontId::proportional(11.0), LIVE);
                        ui.painter().text(Pos2::new(nr.left() + 6.0, nr.top() + 62.0), Align2::LEFT_CENTER, "LH", FontId::proportional(11.0), ARP);
                        let x_end = x0 + span * up as f32 / n + 10.0;
                        ui.painter().text(
                            Pos2::new(x_end, nr.top() + 53.0),
                            Align2::LEFT_CENTER,
                            if pf.standard { "standard fingering" } else { "suggested: no standard for this scale — thumb off the black keys" },
                            FontId::proportional(11.0),
                            text_dim(),
                        );
                    }
                    ui.add(egui::Label::new(RichText::new(sc.hint).size(13.0)).wrap());
                    let d = theory::describe(sc.steps);
                    if d != "major" && d != "natural minor" {
                        ui.label(RichText::new(format!("{}.", capitalise(&d))).size(13.0).color(LIVE));
                    }
                    for line in explain(sc.steps, &speller, root_pc) {
                        ui.add(egui::Label::new(RichText::new(line).size(12.0).color(text_dim())).wrap());
                    }
                    });
                });
            }
                });
                ui.add_space(6.0);
                }
            }
        });
        if let Some((id, steps)) = play {
            self.orn_help_play(id, steps, ui.ctx().clone());
        }
        if let Some(i) = show {
            self.s.scale_root = root;
            self.s.scale_idx = i;
            self.s.scale_on = true;
            self.rebuild_walk();
        }
        if let Some(i) = drill {
            self.s.scale_root = root;
            self.s.scale_idx = i;
            self.s.g_pattern = 0;
            self.rebuild_walk();
            self.s.learn_tab = 0;
            self.set_mode(2);
        }
    }
}

/// What makes the scale sound the way it does, for learners: its step pattern (W H …), its home
/// chord, and the intervals that stand out (augmented 2nds, a tritone above the root).
pub(super) fn explain(steps: &[u8], speller: &theory::Speller, root_pc: u8) -> Vec<String> {
    let mut out = Vec::new();
    let mut all: Vec<u8> = steps.to_vec();
    all.push(12);
    let gap_name = |g: u8| match g {
        1 => "H",
        2 => "W",
        3 => "W+H",
        4 => "2W",
        _ => "?",
    };
    let pattern: Vec<&str> = all.windows(2).map(|w| gap_name(w[1] - w[0])).collect();
    out.push(format!("Steps: {}  (W = whole step, two keys over; H = half step, the very next key)", pattern.join(" ")));
    let name = |iv: u8| speller.name((root_pc + iv) % 12);
    if steps.len() == 7 {
        // the home chord: root, 3rd and 5th of the scale
        let (t, f) = (steps[2], steps[4]);
        let q = match (t, f) {
            (4, 7) => Some("major"),
            (3, 7) => Some("minor"),
            (3, 6) => Some("diminished (a flat 5th)"),
            (4, 8) => Some("augmented (an augmented 5th)"),
            _ => None,
        };
        if let Some(q) = q {
            out.push(format!("Home chord: {} {} {} — {}.", name(0), name(t), name(f), q));
        }
        let aug: Vec<String> = all.windows(2).filter(|w| w[1] - w[0] == 3).map(|w| format!("{}–{}", name(w[0]), name(w[1] % 12))).collect();
        if !aug.is_empty() {
            out.push(format!(
                "Augmented 2nd{} {}: a step and a half between neighbours — the leap that makes it sound Middle-Eastern, klezmer or Balkan.",
                if aug.len() > 1 { "s" } else { "" },
                aug.join(" and ")
            ));
        }
    }
    if steps.contains(&6) && !steps.contains(&5) && !steps.contains(&7) {
        out.push(format!("No perfect 5th: its {} is a tritone above the root, so it never quite settles.", name(6)));
    } else if steps.contains(&6) {
        out.push(format!("{} is a tritone (three whole steps) above the root: the tense, restless note.", name(6)));
    }
    if steps.contains(&1) {
        out.push(format!("{} sits a half step above the root: dark, Phrygian / Spanish / klezmer colour.", name(1)));
    }
    out
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn ink_col(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0xe6, 0xe6, 0xea)
    } else {
        Color32::from_rgb(0x1c, 0x1c, 0x22)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freygish_names_its_augmented_second() {
        let sc = SCALES.iter().find(|s| s.name.starts_with("Freygish")).unwrap();
        let ri = ROOTS.iter().position(|r| r.0 == "D").unwrap();
        let sp = theory::Speller::for_scale(ri, sc);
        let lines = explain(sc.steps, &sp, 2).join("\n");
        assert!(lines.contains("E♭–F♯"), "{lines}");
        assert!(lines.contains("Home chord: D F♯ A — major"), "{lines}");
        assert!(lines.contains("Steps: H W+H H W H W W"), "{lines}");
    }

    #[test]
    fn scales_go_up_an_octave_and_back() {
        let s = scale_steps(2, &[0, 2, 4, 5, 7, 9, 11], 300);
        let keys: Vec<u8> = s.iter().filter_map(|x| x.key).collect();
        assert_eq!(keys.first(), Some(&62));
        assert_eq!(keys[7], 74);
        assert_eq!(keys.last(), Some(&62));
        assert_eq!(keys.len(), 15);
    }

    #[test]
    fn every_scale_is_spelled_one_letter_a_degree_where_it_can_be() {
        // seven-note scales: no letter used twice (D harmonic minor is D E F G A B♭ C♯)
        for (ri, r) in ROOTS.iter().enumerate() {
            for sc in SCALES.iter().filter(|s| s.steps.len() == 7) {
                let sp = theory::Speller::for_scale(ri, sc);
                let mut letters: Vec<char> = sc.steps.iter().map(|s| sp.name((r.1 + s) % 12).chars().next().unwrap()).collect();
                letters.sort();
                letters.dedup();
                assert_eq!(letters.len(), 7, "{} {}", r.0, sc.name);
            }
        }
    }
}
