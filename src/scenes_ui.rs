// Noodle — SCENES: snapshots of the whole groove (drum pattern, which parts are in, the
// bassline and its sound, the mixer's mutes, the pump, the effects) in eight slots. Click a
// full slot and the groove changes to it at the top of the next bar (at once when stopped);
// click an empty one to save what's playing now.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

#[derive(Clone, serde::Serialize, serde::Deserialize, Default, PartialEq)]
pub struct Scene {
    pub drum_slot: usize,
    pub drums: bool,
    pub bass_on: bool,
    pub bass_steps: Vec<crate::bass::Step>,
    pub bass_sound: u8,
    pub bass_knobs: [f32; 5],
    pub arp: bool,
    pub pads_on: bool,
    pub mix_mute: u8,
    pub pump: f32,
    /// cutoff, resonance, reverb, delay mix, drive
    pub fx: [f32; 5],
}

#[derive(Default)]
pub(super) struct SceneState {
    /// the scene waiting for the bar, and the step last seen (a smaller one = a new bar)
    pending: Option<usize>,
    last_step: u8,
    /// the scene last brought in
    pub current: Option<usize>,
}

impl App {
    fn scene_now(&self) -> Scene {
        let p = &self.p;
        Scene {
            drum_slot: self.s.drum_sel,
            drums: p.drums_on.load(Relaxed),
            bass_on: self.s.bass_on,
            bass_steps: self.s.bass_steps.clone(),
            bass_sound: self.s.bass_sound,
            bass_knobs: self.s.bass_knobs,
            arp: p.arp_on.load(Relaxed),
            pads_on: self.s.pads_on,
            mix_mute: self.s.mix_mute,
            pump: self.s.pump,
            fx: [p.cutoff.get(), p.resonance.get(), p.reverb.get(), p.delay_mix.get(), p.drive.get()],
        }
    }

    fn scene_apply(&mut self, i: usize) {
        let Some(Some(sc)) = self.s.scenes.get(i).cloned() else { return };
        let p = self.p.clone();
        self.s.drum_sel = sc.drum_slot;
        p.drum_cur.store(sc.drum_slot as u8, Relaxed);
        p.drums_on.store(sc.drums, Relaxed);
        self.s.bass_on = sc.bass_on;
        self.s.bass_steps = sc.bass_steps.clone();
        self.s.bass_sound = sc.bass_sound;
        self.s.bass_knobs = sc.bass_knobs;
        p.arp_on.store(sc.arp, Relaxed);
        self.s.pads_on = sc.pads_on;
        self.s.mix_mute = sc.mix_mute;
        self.s.pump = sc.pump;
        p.cutoff.set(sc.fx[0]);
        p.resonance.set(sc.fx[1]);
        p.reverb.set(sc.fx[2]);
        p.delay_mix.set(sc.fx[3]);
        p.drive.set(sc.fx[4]);
        self.scenes.current = Some(i);
        self.groove_push();
    }

    /// Each frame: a waiting scene comes in when the bar turns over (or now, if stopped).
    pub(super) fn scenes_tick(&mut self) {
        let step = self.p.drum_step.load(Relaxed);
        let playing = self.p.drums_on.load(Relaxed);
        if let Some(i) = self.scenes.pending {
            if !playing || (step != 255 && step < self.scenes.last_step) {
                self.scenes.pending = None;
                self.scene_apply(i);
            }
        }
        self.scenes.last_step = step;
    }

    pub(super) fn scenes_row(&mut self, ui: &mut egui::Ui, k: f32) {
        if self.s.scenes.len() < 8 {
            self.s.scenes.resize(8, None);
        }
        let t = now_s(&self.t0);
        let pulse = ((t * 6.0).sin() * 0.5 + 0.5) as f32;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0 * k;
            ui.label(RichText::new("SCENES").monospace().strong().color(text_dim()));
            let gold = Color32::from_rgb(0xff, 0xc8, 0x50);
            for i in 0..8 {
                let full = self.s.scenes[i].is_some();
                let here = self.scenes.current == Some(i) && full;
                let waiting = self.scenes.pending == Some(i);
                let fill = if waiting { gold.gamma_multiply(0.45 + 0.55 * pulse) } else if here { gold } else if full { Color32::from_rgb(0x5a, 0x4a, 0x2a) } else { gray(40) };
                let txt = RichText::new(format!("{}", i + 1)).strong().size(15.0 * k).color(if here || waiting { Color32::BLACK } else if full { fg() } else { text_dim() });
                let r = ui
                    .add(egui::Button::new(txt).fill(fill).corner_radius(6.0).min_size(Vec2::new(40.0, 30.0) * k))
                    .on_hover_text(if full { "Click: change to this scene at the next bar · right-click: save over it, or clear it" } else { "Click: save the groove as it is now into this slot" });
                if r.clicked() {
                    if full {
                        if self.p.drums_on.load(Relaxed) {
                            self.scenes.pending = Some(i);
                            // the drum pattern changes on the bar by itself
                            self.p.drum_queue.store(self.s.scenes[i].as_ref().unwrap().drum_slot as u8, Relaxed);
                        } else {
                            self.scene_apply(i);
                        }
                    } else {
                        self.s.scenes[i] = Some(self.scene_now());
                        self.scenes.current = Some(i);
                    }
                }
                r.context_menu(|ui| {
                    if ui.button("💾 Save the groove here").on_hover_text("Keep the groove as it is now in this scene").clicked() {
                        self.s.scenes[i] = Some(self.scene_now());
                        self.scenes.current = Some(i);
                        ui.close();
                    }
                    if full && ui.button("🗑 Clear this scene").on_hover_text("Empty this scene").clicked() {
                        self.s.scenes[i] = None;
                        if self.scenes.current == Some(i) {
                            self.scenes.current = None;
                        }
                        ui.close();
                    }
                });
            }
            ui.label(RichText::new("Empty slot: click to save the groove · full: click to go there on the next bar · right-click to save over or clear").size(11.0).color(text_dim()));
        });
        if self.scenes.pending.is_some() {
            ui.ctx().request_repaint();
        }
    }
}
