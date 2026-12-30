// Noodle — Live mode: up to eight sounds lined up for a gig or a jam, and one press (a button
// here, a footswitch, any pad you teach it) moves to the next — like Omnisphere's Live mode.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;
use crate::settings::LiveSlot;

impl App {
    fn live_now(&self) -> LiveSlot {
        let mode = self.p.mode.load(Relaxed);
        let main_name = self.preset_name(self.s.main);
        let name = if mode == 1 { format!("{main_name} + {}", self.preset_name(self.s.layer)) } else { main_name };
        LiveSlot { name, main: self.s.main, layer: self.s.layer, mode, blend: self.p.blend.load(Relaxed), transpose: self.p.transpose.load(Relaxed) }
    }

    fn live_go(&mut self, i: usize) {
        let Some(sl) = self.s.live.get(i).cloned() else { return };
        self.s.live_cur = i;
        self.p.mode.store(sl.mode, Relaxed);
        self.p.blend.store(sl.blend, Relaxed);
        self.p.transpose.store(sl.transpose, Relaxed);
        self.set_preset(false, sl.main);
        if sl.mode > 0 {
            self.set_preset(true, sl.layer);
        }
        let col = LIVE;
        self.notice(format!("Live {}: {}", i + 1, sl.name), col, 1.6);
    }

    /// A few made-up sounds lined up, for screenshots.
    pub(super) fn live_demo(&self) -> Vec<LiveSlot> {
        ["Grand piano", "Warm pad + Strings", "Rhodes", "Fat bass"]
            .iter()
            .map(|n| LiveSlot { name: n.to_string(), main: self.s.main, layer: self.s.layer, ..Default::default() })
            .collect()
    }

    /// One step through the lined-up sounds (a footswitch press).
    pub(super) fn live_step(&mut self, d: i32) {
        let n = self.s.live.len();
        if n == 0 {
            return;
        }
        let i = (self.s.live_cur as i32 + d).rem_euclid(n as i32) as usize;
        self.live_go(i);
    }

    pub(super) fn live_card(&mut self, ui: &mut egui::Ui) {
        let col = Color32::from_rgb(0xff, 0xb0, 0x30);
        card_h(ui, "LIVE", 900.0, 80.0, |ui| {
            let k = knob_k().powf(0.8);
            ui.horizontal_wrapped(|ui| {
                if ui.button(RichText::new("◀").size(16.0 * k)).on_hover_text("The sound before").clicked() {
                    self.live_step(-1);
                }
                let mut go = None;
                let mut clear = None;
                for i in 0..8usize {
                    let filled = i < self.s.live.len();
                    let on = filled && i == self.s.live_cur;
                    let label = if filled { format!("{}  {}", i + 1, self.s.live[i].name) } else { format!("{}  +  add", i + 1) };
                    let b = egui::Button::new(RichText::new(label).size(13.0 * k).color(if on { Color32::BLACK } else { fg() }))
                        .fill(if on { col } else { card_hi() })
                        .min_size(Vec2::new(110.0, 40.0) * k)
                        .truncate();
                    let r = ui.add(b).on_hover_text(if filled { "Click: play with this sound · right-click: put the sound you have now here, or empty it" } else { "Click: put the sound you have now here" });
                    if r.clicked() {
                        if filled {
                            go = Some(i);
                        } else {
                            let now = self.live_now();
                            self.s.live.push(now);
                            self.s.live_cur = self.s.live.len() - 1;
                        }
                    }
                    r.context_menu(|ui| {
                        if ui.button("Put the sound I have now here").on_hover_text("Keep the sound you have now in this slot").clicked() {
                            let now = self.live_now();
                            if i < self.s.live.len() {
                                self.s.live[i] = now;
                            } else {
                                self.s.live.push(now);
                            }
                            ui.close();
                        }
                        if filled && ui.button("Empty this one").on_hover_text("Empty this slot").clicked() {
                            clear = Some(i);
                            ui.close();
                        }
                    });
                    if !filled {
                        break; // one empty slot at a time, at the end
                    }
                }
                if let Some(i) = clear {
                    self.s.live.remove(i);
                    self.s.live_cur = self.s.live_cur.min(self.s.live.len().saturating_sub(1));
                }
                if let Some(i) = go {
                    self.live_go(i);
                }
                if ui.button(RichText::new("▶").size(16.0 * k)).on_hover_text("The next sound").clicked() {
                    self.live_step(1);
                }
            });
            ui.horizontal(|ui| {
                let learning = self.learning == Some(target::LIVE);
                if ui.selectable_label(learning, if learning { "Press your footswitch…" } else { "Footswitch: teach it" }).on_hover_text("Press this, then your footswitch (or any pad or button on your controller): from then on each press moves to the next sound").clicked() {
                    self.learning = if learning { None } else { Some(target::LIVE) };
                    self.p.learn.store(!learning, Relaxed);
                }
                ui.label(RichText::new("Line up the sounds for a set (each remembers its layer, blend and transpose), then step through them hands-free.").size(11.0).color(text_dim()));
            });
        });
    }
}
