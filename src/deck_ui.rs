// Noodle — the 4-track tape's screen: the reels, the transport, four coloured tracks you can see
// the sound on, speed (backwards too), a loop between two marks, and lift / drop.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;
use crate::deck::{DeckMsg, MAX_SECS, PEAK_EVERY, TRACKS};

#[derive(Default)]
pub(super) struct DeckUi {
    loaded: bool,
    /// each track's overview (peaks, one per PEAK_EVERY samples)
    pub peaks: [Vec<f32>; TRACKS],
    /// loop marks (samples)
    mark_in: Option<usize>,
    mark_out: Option<usize>,
    lifted: bool,
}

impl App {
    pub(super) fn deck_peak(&mut self, t: u8, i: u32, v: f32) {
        let p = &mut self.deck.peaks[(t as usize).min(TRACKS - 1)];
        let i = i as usize;
        if p.len() <= i {
            p.resize(i + 1, 0.0);
        }
        p[i] = v;
    }

    fn deck_dir() -> std::path::PathBuf {
        crate::sounds::user_dir().join("tape")
    }

    fn deck_load(&mut self) {
        if self.deck.loaded {
            return;
        }
        self.deck.loaded = true;
        let n = (self.sample_rate as f32 * MAX_SECS) as usize;
        let mut tracks: Box<[Vec<i16>; TRACKS]> = Box::new(std::array::from_fn(|_| vec![0i16; n]));
        // the tape you saved last time comes back (at this sample rate's length)
        let mut used = [0usize; TRACKS];
        for (k, t) in tracks.iter_mut().enumerate() {
            if let Ok(mut r) = hound::WavReader::open(Self::deck_dir().join(format!("track-{}.wav", k + 1))) {
                for (i, s) in r.samples::<i16>().take(n).enumerate() {
                    t[i] = s.unwrap_or(0);
                    used[k] = i + 1;
                }
                // its overview
                let pk = &mut self.deck.peaks[k];
                pk.clear();
                for c in t[..used[k]].chunks(PEAK_EVERY) {
                    pk.push(c.iter().map(|v| (*v as f32 / 32767.0).abs()).fold(0.0, f32::max));
                }
            }
        }
        let _ = self.tx.send(Cmd::Deck(DeckMsg::Load(tracks, Vec::with_capacity(n), used)));
    }

    /// The tape, lent by the engine: each track as a WAV, and a mix of all four; then it goes back.
    pub(super) fn deck_save(&mut self, tracks: Box<[Vec<i16>; TRACKS]>, used: [usize; TRACKS]) {
        let dir = Self::deck_dir();
        let sr = self.sample_rate;
        let res = (|| -> Result<(), String> {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let spec = |ch| hound::WavSpec { channels: ch, sample_rate: sr, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
            for k in 0..TRACKS {
                let f = dir.join(format!("track-{}.wav", k + 1));
                if used[k] == 0 {
                    let _ = std::fs::remove_file(&f);
                    continue;
                }
                let mut w = hound::WavWriter::create(&f, spec(1)).map_err(|e| e.to_string())?;
                for s in &tracks[k][..used[k]] {
                    w.write_sample(*s).map_err(|e| e.to_string())?;
                }
                w.finalize().map_err(|e| e.to_string())?;
            }
            // the mix, at each track's level
            let len = used.iter().copied().max().unwrap_or(0);
            if len > 0 {
                let lv: [f32; TRACKS] = std::array::from_fn(|k| self.p.deck_level[k].get());
                let mut w = hound::WavWriter::create(dir.join("mix.wav"), spec(1)).map_err(|e| e.to_string())?;
                for i in 0..len {
                    let v: f32 = (0..TRACKS).map(|k| if i < used[k] { tracks[k][i] as f32 * lv[k] } else { 0.0 }).sum();
                    w.write_sample(v.clamp(-32767.0, 32767.0) as i16).map_err(|e| e.to_string())?;
                }
                w.finalize().map_err(|e| e.to_string())?;
            }
            Ok(())
        })();
        // the tape goes straight back, whatever happened
        let _ = self.tx.send(Cmd::Deck(DeckMsg::Load(tracks, Vec::new(), used)));
        match res {
            Ok(()) => {
                self.notice(format!("Tape saved: {} (each track, and mix.wav)", dir.display()), GOOD, 6.0);
                #[cfg(feature = "desktop")]
                {
                    let opener = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
                    let _ = std::process::Command::new(opener).arg(&dir).spawn();
                }
            }
            Err(e) => self.notice(format!("Couldn't save the tape: {e}"), BAD, 6.0),
        }
    }

    pub(super) fn deck_card(&mut self, ui: &mut egui::Ui) {
        card_h(ui, "4-TRACK TAPE", 900.0, 260.0, |ui| self.deck_view(ui));
    }

    pub(super) fn deck_view(&mut self, ui: &mut egui::Ui) {
        self.deck_load();
        let p = self.p.clone();
        let sr = self.sample_rate.max(8000) as f32;
        let head = p.deck_head.load(Relaxed) as usize;
        let len = p.deck_len.load(Relaxed) as usize;
        let playing = p.deck_play.load(Relaxed);
        let rec = p.deck_rec.load(Relaxed);
        let arm = (p.deck_arm.load(Relaxed) as usize).min(TRACKS - 1);
        let speed = p.deck_speed.get();
        let k = knob_k().powf(0.8);
        let bh = 32.0 * k;
        let secs = |s: usize| {
            let t = s as f32 / sr;
            format!("{}:{:04.1}", (t / 60.0) as u32, t % 60.0)
        };
        // ---- the reels and the transport ----
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(150.0 * k, 64.0 * k), Sense::hover());
            let pt = ui.painter();
            pt.rect_filled(r, 8.0, Color32::from_rgb(0x10, 0x10, 0x12));
            // the reels turn with the tape: the left one empties as the head moves on
            let turn = head as f32 / sr * 2.4;
            let frac = if len > 0 { (head as f32 / len.max(1) as f32).min(1.0) } else { 0.0 };
            for (i, cx) in [r.left() + r.width() * 0.28, r.left() + r.width() * 0.72].iter().enumerate() {
                let c = Pos2::new(*cx, r.center().y - 2.0);
                let full = if i == 0 { 1.0 - frac * 0.6 } else { 0.4 + frac * 0.6 };
                let rr = r.height() * 0.38;
                pt.circle_filled(c, rr * (0.45 + 0.55 * full), Color32::from_rgb(0x3a, 0x2a, 0x20));
                pt.circle_stroke(c, rr, Stroke::new(1.5_f32, Color32::from_gray(200)));
                for s in 0..3 {
                    let a = turn * if i == 0 { 1.0 } else { 1.3 } + s as f32 * std::f32::consts::TAU / 3.0;
                    pt.line_segment([c + Vec2::new(a.cos(), a.sin()) * rr * 0.2, c + Vec2::new(a.cos(), a.sin()) * rr * 0.9], Stroke::new(1.5_f32, Color32::from_gray(200)));
                }
                pt.circle_filled(c, rr * 0.18, Color32::from_gray(200));
            }
            pt.text(Pos2::new(r.center().x, r.bottom() - 7.0), Align2::CENTER_CENTER, format!("{} / {}", secs(head), secs(len)), FontId::monospace(10.0 * k), if rec { Color32::from_rgb(0xff, 0x50, 0x50) } else { Color32::from_gray(210) });
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new("⏮").size(16.0 * k)).min_size(Vec2::new(40.0, bh))).on_hover_text("Back to the start (or the loop's start)").clicked() {
                        let to = if p.deck_loop.load(Relaxed) { p.deck_loop_a.load(Relaxed) as usize } else { 0 };
                        let _ = self.tx.send(Cmd::Deck(DeckMsg::Seek(to)));
                    }
                    if big_toggle(ui, playing, if playing { "■ STOP" } else { "▶ PLAY" }, GOOD, Vec2::new(90.0, 32.0) * k).on_hover_text("Play or stop the deck").clicked() {
                        p.deck_play.store(!playing, Relaxed);
                        if playing {
                            p.deck_rec.store(false, Relaxed);
                        }
                    }
                    let red = Color32::from_rgb(0xff, 0x40, 0x40);
                    if big_toggle(ui, rec, "● REC", red, Vec2::new(80.0, 32.0) * k).on_hover_text("Record what you play onto the chosen track (the others play along)").clicked() {
                        p.deck_rec.store(!rec, Relaxed);
                        if !rec {
                            p.deck_play.store(true, Relaxed);
                        }
                    }
                    ui.separator();
                    let lp = p.deck_loop.load(Relaxed);
                    if ui.add(egui::Button::new(RichText::new("⟲ Loop").size(14.0 * k)).selected(lp).min_size(Vec2::new(0.0, bh))).on_hover_text("Loop between the In and Out marks").clicked() {
                        p.deck_loop.store(!lp, Relaxed);
                    }
                    if ui.add(egui::Button::new(RichText::new("In").size(14.0 * k)).min_size(Vec2::new(0.0, bh))).on_hover_text("Mark the loop's (and the lift's) start where the head is").clicked() {
                        self.deck.mark_in = Some(head);
                        p.deck_loop_a.store(head as u32, Relaxed);
                    }
                    if ui.add(egui::Button::new(RichText::new("Out").size(14.0 * k)).min_size(Vec2::new(0.0, bh))).on_hover_text("Mark the loop's (and the lift's) end where the head is").clicked() {
                        self.deck.mark_out = Some(head);
                        p.deck_loop_b.store(head as u32, Relaxed);
                    }
                    ui.separator();
                    let marked = matches!((self.deck.mark_in, self.deck.mark_out), (Some(a), Some(b)) if b > a);
                    if ui.add_enabled(marked, egui::Button::new(RichText::new("✂ Lift").size(14.0 * k)).min_size(Vec2::new(0.0, bh))).on_hover_text("Take the marked stretch out of the chosen track (it's kept to drop)").clicked() {
                        let (a, b) = (self.deck.mark_in.unwrap_or(0), self.deck.mark_out.unwrap_or(0));
                        let _ = self.tx.send(Cmd::Deck(DeckMsg::Lift { track: arm, from: a, to: b }));
                        let pk = &mut self.deck.peaks[arm];
                        for i in a / PEAK_EVERY..(b / PEAK_EVERY).min(pk.len()) {
                            pk[i] = 0.0;
                        }
                        self.deck.lifted = true;
                    }
                    if ui.add_enabled(self.deck.lifted, egui::Button::new(RichText::new("↓ Drop").size(14.0 * k)).min_size(Vec2::new(0.0, bh))).on_hover_text("Put the lifted stretch into the chosen track at the head").clicked() {
                        let _ = self.tx.send(Cmd::Deck(DeckMsg::Drop { track: arm, at: head }));
                        // (the overview catches up as the tape plays; mark it roughly now)
                        if let (Some(a), Some(b)) = (self.deck.mark_in, self.deck.mark_out) {
                            let n = (b - a) / PEAK_EVERY;
                            let pk = &mut self.deck.peaks[arm];
                            let at = head / PEAK_EVERY;
                            if pk.len() < at + n {
                                pk.resize(at + n, 0.0);
                            }
                            for v in pk[at..at + n].iter_mut() {
                                *v = v.max(0.3);
                            }
                        }
                    }
                    ui.separator();
                    if ui.add_enabled(len > 0 && !rec, egui::Button::new(RichText::new("💾 Save tape").size(14.0 * k)).min_size(Vec2::new(0.0, bh))).on_hover_text("Each track as a WAV, and a mix of all four; the tape comes back next time you open Noodle").clicked() {
                        let _ = self.tx.send(Cmd::Deck(DeckMsg::Lend));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Speed").size(13.0 * k).color(text_dim()));
                    let mut s = speed;
                    if ui.add_sized(Vec2::new(160.0 * k, 20.0), egui::Slider::new(&mut s, -2.0..=2.0).show_value(false)).on_hover_text("Varispeed: faster is higher, slower is lower, left of the middle plays backwards").changed() {
                        // a little pull towards the usual speeds
                        for snap in [-1.0f32, -0.5, 0.5, 1.0] {
                            if (s - snap).abs() < 0.05 {
                                s = snap;
                            }
                        }
                        p.deck_speed.set(s);
                    }
                    for (l, v) in [("◀ Reverse", -1.0f32), ("½", 0.5), ("1×", 1.0), ("2×", 2.0)] {
                        if ui.add(egui::Button::new(RichText::new(l).size(13.0 * k)).selected((speed - v).abs() < 0.01)).on_hover_text("Playback speed (the pitch follows, like a turntable)").clicked() {
                            p.deck_speed.set(v);
                        }
                    }
                    ui.label(RichText::new(format!("{speed:+.2}×")).size(13.0 * k).monospace());
                });
            });
        });
        ui.add_space(4.0);
        // ---- the four tracks ----
        let cap = (sr * MAX_SECS) as usize;
        let shown = (len.max(head).max((sr * 8.0) as usize) as f32 * 1.15).min(cap as f32) as usize;
        let lane_h = 30.0 * k;
        for t in 0..TRACKS {
            ui.horizontal(|ui| {
                let col = super::four_ui::FOUR_COLS[t];
                let on = t == arm;
                let b = egui::Button::new(RichText::new(format!("{}", t + 1)).size(15.0 * k).strong().color(Color32::BLACK)).fill(if on { col } else { col.gamma_multiply(0.45) }).min_size(Vec2::new(34.0 * k, lane_h));
                if ui.add(b).on_hover_text("Choose this track to record onto (and to lift from / drop into)").clicked() {
                    p.deck_arm.store(t as u8, Relaxed);
                }
                let mut lv = p.deck_level[t].get();
                if ui.add_sized(Vec2::new(70.0 * k, lane_h), egui::Slider::new(&mut lv, 0.0..=1.0).show_value(false)).on_hover_text("This track's level (all the way down: muted)").changed() {
                    p.deck_level[t].set(lv);
                }
                if ui.add(egui::Button::new(RichText::new("✕").size(12.0 * k)).min_size(Vec2::new(26.0, lane_h))).on_hover_text("Wipe this track").clicked() {
                    let _ = self.tx.send(Cmd::Deck(DeckMsg::Clear(t)));
                    self.deck.peaks[t].clear();
                }
                let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), lane_h), Sense::click_and_drag());
                let pt = ui.painter_at(r);
                pt.rect_filled(r, 4.0, Color32::from_rgb(0x14, 0x15, 0x18));
                let x_of = |s: usize| r.left() + r.width() * (s as f32 / shown.max(1) as f32);
                if let (Some(a), Some(b)) = (self.deck.mark_in, self.deck.mark_out) {
                    if b > a {
                        pt.rect_filled(Rect::from_x_y_ranges(x_of(a)..=x_of(b), r.y_range()), 0.0, Color32::from_white_alpha(if p.deck_loop.load(Relaxed) { 22 } else { 10 }));
                    }
                }
                // the sound on it
                let pk = &self.deck.peaks[t];
                let n = (shown / PEAK_EVERY).max(1);
                let cols = (r.width() / 2.0) as usize;
                for cx in 0..cols {
                    let i0 = cx * n / cols;
                    let i1 = ((cx + 1) * n / cols).max(i0 + 1);
                    let v = pk.get(i0..i1.min(pk.len())).map(|s| s.iter().cloned().fold(0.0f32, f32::max)).unwrap_or(0.0);
                    if v > 0.002 {
                        let x = r.left() + cx as f32 * 2.0 + 1.0;
                        let h = (v.sqrt() * r.height() * 0.48).max(1.0);
                        pt.line_segment([Pos2::new(x, r.center().y - h), Pos2::new(x, r.center().y + h)], Stroke::new(1.5_f32, col.gamma_multiply(if on { 1.0 } else { 0.7 })));
                    }
                }
                // the head
                let hx = x_of(head);
                pt.line_segment([Pos2::new(hx, r.top()), Pos2::new(hx, r.bottom())], Stroke::new(2.0_f32, if rec && on { Color32::from_rgb(0xff, 0x40, 0x40) } else { Color32::WHITE }));
                if (resp.clicked() || resp.dragged()) && !rec {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let s = ((pos.x - r.left()) / r.width()).clamp(0.0, 1.0) * shown as f32;
                        let _ = self.tx.send(Cmd::Deck(DeckMsg::Seek(s as usize)));
                    }
                }
            });
        }
        ui.label(RichText::new("Press REC and play: it goes onto the chosen track while the other three play back. Click a track to move the head; In/Out mark a loop (and what Lift takes).").size(11.0).color(text_dim()));
        if playing || rec {
            ui.ctx().request_repaint();
        }
    }
}
