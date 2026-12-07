// Noodle — the GROOVE strip at the top of the Synth rack: one transport for everything that
// keeps time. Play / stop all, the tempo, swing, the metronome, where you are in the bar, and
// a switch for each part (drums, tracker, arpeggiator, looper) so a groove can be built and
// broken down from one place while you play.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;
use crate::tracker::Msg as TMsg;

impl App {
    fn groove_running(&self) -> bool {
        self.p.drums_on.load(Relaxed) || self.p.trk_playing.load(Relaxed) || matches!(self.p.loop_state.load(Relaxed), lstate::PLAY | lstate::DUB)
    }

    /// Everything that keeps time stops: drums, tracker, looper (the loop is kept).
    pub(super) fn groove_stop(&mut self) {
        self.p.drums_on.store(false, Relaxed);
        if self.p.trk_playing.load(Relaxed) {
            let _ = self.tx.send(Cmd::Tracker(TMsg::Stop));
        }
        if matches!(self.p.loop_state.load(Relaxed), lstate::PLAY | lstate::DUB) {
            let _ = self.tx.send(Cmd::LoopStop);
        }
    }

    pub(super) fn groove_card(&mut self, ui: &mut egui::Ui) {
        let p = self.p.clone();
        let t = now_s(&self.t0);
        let pulse = ((t * 6.0).sin() * 0.5 + 0.5) as f32;
        card_h(ui, "GROOVE", 900.0, 60.0, |ui| {
            let k = knob_k().powf(0.8);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0 * k;
                // play / stop all: the drums start, the tracker follows their bar
                let running = self.groove_running();
                if big_toggle(ui, running, if running { "■ STOP ALL" } else { "▶ PLAY" }, GOOD, Vec2::new(120.0, 34.0) * k)
                    .on_hover_text("Start the drums (and the tracker with them, if it's switched on below) · stop everything that keeps time")
                    .clicked()
                {
                    if running {
                        self.groove_stop();
                    } else {
                        p.drums_on.store(true, Relaxed);
                        if self.s.groove_trk {
                            let _ = self.tx.send(Cmd::Tracker(TMsg::Play { order: 0, row: 0, one: false }));
                        }
                    }
                }
                self.bpm_lcd(ui);
                let mut sw = p.swing.get();
                if knob(ui, "Swing", &mut sw, 0.0, ARP, pct) {
                    p.swing.set(sw);
                }
                let m = p.metro_on.load(Relaxed);
                if big_toggle(ui, m, "♩ CLICK", YOURS, Vec2::new(78.0, 28.0) * k).on_hover_text("Metronome").clicked() {
                    p.metro_on.store(!m, Relaxed);
                }
                ui.separator();
                // where you are: a light per step, the beats marked; bar.beat beside it
                let step = p.drum_step.load(Relaxed);
                let on = p.drums_on.load(Relaxed);
                let cell = 14.0 * k;
                let (r, _) = ui.allocate_exact_size(Vec2::new(cell * 16.0 + 6.0, cell + 8.0), Sense::hover());
                let pa = ui.painter();
                for s in 0..16u8 {
                    let c = Pos2::new(r.left() + 3.0 + cell * (s as f32 + 0.5), r.center().y);
                    let lit = on && s == step;
                    let beat = s % 4 == 0;
                    let col = if lit { if beat { Color32::from_rgb(0xff, 0x4d, 0x5e) } else { Color32::from_rgb(0xff, 0xc0, 0x50) } } else if beat { gray(70) } else { gray(42) };
                    pa.circle_filled(c, cell * if beat { 0.36 } else { 0.28 }, col);
                }
                let b = p.beat.get();
                let bar_txt = if on { format!("{}.{}", (b / 4.0).floor() as i64 % 1000 + 1, (b.floor() as i64).rem_euclid(4) + 1) } else { "—.—".into() };
                ui.label(RichText::new(bar_txt).monospace().size(15.0 * k).color(if on { GOOD } else { text_dim() }));
                ui.separator();
                // the parts: lit = running; click to bring one in or out
                let drums = p.drums_on.load(Relaxed);
                if big_toggle(ui, drums, "DRUMS", Color32::from_rgb(0xff, 0x4d, 0x5e), Vec2::new(78.0, 28.0) * k).on_hover_text("Drums in / out").clicked() {
                    p.drums_on.store(!drums, Relaxed);
                }
                let trk = p.trk_playing.load(Relaxed);
                if big_toggle(ui, trk || self.s.groove_trk, "TRACKER", Color32::from_rgb(0x6c, 0xff, 0x8c), Vec2::new(86.0, 28.0) * k)
                    .on_hover_text("The tracker song in / out (it locks to the drums' bar). While it's lit, ▶ PLAY starts it too.")
                    .clicked()
                {
                    if trk {
                        let _ = self.tx.send(Cmd::Tracker(TMsg::Stop));
                        self.s.groove_trk = false;
                    } else {
                        self.s.groove_trk = true;
                        if drums {
                            let _ = self.tx.send(Cmd::Tracker(TMsg::Play { order: 0, row: 0, one: false }));
                        }
                    }
                }
                let arp = p.arp_on.load(Relaxed);
                if big_toggle(ui, arp, "ARP", ARP, Vec2::new(60.0, 28.0) * k).on_hover_text("Arpeggiator on / off (it plays the keys you hold, in time with the drums)").clicked() {
                    p.arp_on.store(!arp, Relaxed);
                }
                let ls = p.loop_state.load(Relaxed);
                let (ll, lc) = match ls {
                    lstate::EMPTY => ("● LOOP", BAD),
                    lstate::REC => ("✓ LOOP", BAD.gamma_multiply(0.55 + 0.45 * pulse)),
                    lstate::PLAY => ("+ LAYER", LOOPC),
                    lstate::DUB => ("✓ LAYER", LIVE.gamma_multiply(0.55 + 0.45 * pulse)),
                    _ => ("▶ LOOP", LOOPC),
                };
                if big_toggle(ui, ls != lstate::EMPTY, ll, lc, Vec2::new(86.0, 28.0) * k)
                    .on_hover_text("The looper's main button: record a loop, finish it, add a layer, play it again")
                    .clicked()
                {
                    let _ = self.tx.send(Cmd::LoopButton);
                }
            });
            if self.groove_running() {
                ui.ctx().request_repaint();
            }
        });
    }
}
