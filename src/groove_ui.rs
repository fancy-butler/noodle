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
        self.p.drums_on.load(Relaxed) || self.p.trk_playing.load(Relaxed) || self.p.count_in_left.load(Relaxed) > 0 || matches!(self.p.loop_state.load(Relaxed), lstate::PLAY | lstate::DUB)
    }

    /// Everything that keeps time stops: drums, tracker, looper (the loop is kept).
    pub(super) fn groove_stop(&mut self) {
        let _ = self.tx.send(Cmd::Transport { count_in: false, drums: false, tracker: false, looper: false });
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
        card_h(ui, "GROOVE", 900.0, 190.0, |ui| {
            let k = knob_k().powf(0.8);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0 * k;
                // play / stop all: the drums start, the tracker follows their bar
                let running = self.groove_running();
                let counting = p.count_in_left.load(Relaxed);
                let label = if counting > 0 { format!("{counting}…") } else if running { "■ STOP ALL".into() } else { "▶ PLAY".into() };
                if big_toggle(ui, running, &label, GOOD, Vec2::new(120.0, 34.0) * k)
                    .on_hover_text("Start the drums, the tracker (if it's lit below) and a stopped loop, all on the same downbeat · stop everything that keeps time")
                    .clicked()
                {
                    if running {
                        self.groove_stop();
                    } else {
                        let looper = p.loop_state.load(Relaxed) == lstate::STOPPED;
                        let _ = self.tx.send(Cmd::Transport { count_in: self.s.count_in, drums: true, tracker: self.s.groove_trk, looper });
                    }
                }
                if big_toggle(ui, self.s.count_in, "1 2 3 4", YOURS, Vec2::new(70.0, 28.0) * k).on_hover_text("Count-in: ▶ PLAY clicks a bar first, then everything comes in together").clicked() {
                    self.s.count_in = !self.s.count_in;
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
                // bar.beat from the shared grid's first downbeat (whatever started it)
                let (b, o, gb) = (p.beat.get(), p.grid_origin.get(), (p.grid_bar.get() as f64).max(1.0));
                let on = on || !o.is_nan();
                let bar_txt = if !o.is_nan() && b >= o { let r = b - o; format!("{}.{}", (r / gb).floor() as i64 % 1000 + 1, (r % gb).floor() as i64 + 1) } else if counting > 0 { format!("-{counting}") } else { "—.—".into() };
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
            ui.add_space(2.0);
            self.groove_mixer(ui, k);
            self.scenes_row(ui, k);
            self.export_row(ui, k);
            if self.groove_running() {
                ui.ctx().request_repaint();
            }
        });
    }

    /// The mixer: a fader, mute and solo for each part, and the sidechain pump.
    fn groove_mixer(&mut self, ui: &mut egui::Ui, k: f32) {
        use crate::engine::{MIX_BASS, MIX_DRUMS, MIX_SYNTH, MIX_TRK};
        let p = self.p.clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0 * k;
            ui.label(RichText::new("MIX").monospace().strong().color(text_dim()));
            for (bit, name, col) in [(MIX_SYNTH, "SYNTH", YOURS), (MIX_DRUMS, "DRUMS", Color32::from_rgb(0xff, 0x4d, 0x5e)), (MIX_BASS, "BASS", Color32::from_rgb(0x4d, 0xc8, 0xff)), (MIX_TRK, "TRACKER", Color32::from_rgb(0x6c, 0xff, 0x8c))] {
                egui::Frame::new().fill(Color32::from_rgb(0x22, 0x24, 0x28)).corner_radius(6.0).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let heard = crate::engine::audible(bit, self.s.mix_mute, self.s.mix_solo);
                        ui.label(RichText::new(name).monospace().size(12.0 * k).color(if heard { col } else { text_dim() }));
                        let mut v = match bit {
                            MIX_SYNTH => self.s.mix_synth,
                            MIX_DRUMS => p.drum_vol.get(),
                            MIX_BASS => self.s.bass_vol,
                            _ => p.trk_vol.get(),
                        };
                        if ui.add(egui::Slider::new(&mut v, 0.0..=1.0).show_value(false)).on_hover_text(format!("{name} level")).changed() {
                            match bit {
                                MIX_SYNTH => self.s.mix_synth = v,
                                MIX_DRUMS => {
                                    p.drum_vol.set(v);
                                    self.s.drum_vol = v;
                                }
                                MIX_BASS => self.s.bass_vol = v,
                                _ => p.trk_vol.set(v),
                            }
                        }
                        let m = self.s.mix_mute & bit != 0;
                        if ui.add(egui::Button::new(RichText::new("M").strong().color(if m { Color32::BLACK } else { fg() })).fill(if m { BAD } else { gray(50) })).on_hover_text(format!("Mute {name}")).clicked() {
                            self.s.mix_mute ^= bit;
                        }
                        let s = self.s.mix_solo & bit != 0;
                        if ui.add(egui::Button::new(RichText::new("S").strong().color(if s { Color32::BLACK } else { fg() })).fill(if s { YOURS } else { gray(50) })).on_hover_text(format!("Solo {name}: hear only the soloed parts")).clicked() {
                            self.s.mix_solo ^= bit;
                        }
                    });
                });
            }
            ui.separator();
            let mut v = self.s.pump;
            if knob(ui, "Pump", &mut v, 0.0, GOOD, pct) {
                self.s.pump = v;
            }
            ui.label(RichText::new("Sidechain: the synth and bass duck on every kick and swell back").size(11.0).color(text_dim()));
        });
    }

    /// The groove's patterns as a MIDI file: drums, bassline, and the pads' progression.
    fn export_midi(&mut self) {
        use crate::groove_export::*;
        let p = &self.p;
        let slot = (p.drum_cur.load(Relaxed) as usize).min(DRUM_SLOTS - 1);
        let rows: Vec<u16> = (0..DRUM_ROWS).map(|r| p.drum_bank[slot][r].load(Relaxed)).collect();
        let bars = self.s.export_bars.clamp(1, 64) as u32;
        let drums = drum_events(&rows, p.drum_accent[slot].load(Relaxed), p.drum_bank_len[slot].load(Relaxed), p.drum_eighth[slot].load(Relaxed), &crate::engine::DRUM_NOTES, bars);
        let bass = if self.s.bass_on || self.s.bass_steps.iter().any(|s| s.note.is_some()) { bass_events(&self.s.bass_steps, self.s.bass_len, self.s.bass_root, bars) } else { vec![] };
        let chords = if self.s.pads_src == 1 {
            let g = &crate::progressions::GENRES[self.s.pads_genre.min(crate::progressions::GENRES.len() - 1)];
            let pr = &g.progs[self.s.pads_prog.min(g.progs.len() - 1)];
            let cs: Vec<Vec<u8>> = crate::progressions::chords(pr.numerals).iter().map(|c| crate::progressions::voicing(g.key, c)).collect();
            chord_events(&cs, pr.beats, bars)
        } else {
            vec![]
        };
        let path = crate::export::file_for("Noodle groove", "mid");
        let bpm = p.bpm.get();
        self.groove_msg = Some(match write(&path, bpm, &[("Drums", 0, drums), ("Bass", 38, bass), ("Chords", 89, chords)]) {
            Ok(()) => format!("Saved {} ({bars} bars)", path.display()),
            Err(e) => e,
        });
    }

    /// The bounce: start recording what you hear, or stop and save it.
    fn bounce_toggle(&mut self) {
        if self.grec.is_some() {
            let _ = self.tx.send(Cmd::Bounce(None));
            return;
        }
        // up to 10 minutes, made here so the audio thread never allocates
        let sr = self.p.sample_rate.load(Relaxed).max(8000) as usize;
        let buf: Vec<i16> = Vec::with_capacity(sr * 2 * 600);
        let _ = self.tx.send(Cmd::Bounce(Some(buf)));
        self.grec = Some(GrooveRec { t0: now_s(&self.t0), bpm: self.p.bpm.get(), notes: Vec::new() });
        self.groove_msg = None;
    }

    /// The bounce is back from the engine: the WAV, and the notes played over it as MIDI.
    pub(super) fn bounce_done(&mut self, pcm: Vec<i16>, sr: u32) {
        let Some(rec) = self.grec.take() else { return };
        let wav = crate::export::file_for("Noodle bounce", "wav");
        let mid = wav.with_extension("mid");
        let secs = pcm.len() as f32 / 2.0 / sr as f32;
        // played notes → (start, len) in ticks at the tempo when recording started
        let tick = |s: f64| (s * rec.bpm as f64 / 60.0 * crate::groove_export::PPQ as f64).max(0.0) as u32;
        let mut open: std::collections::HashMap<(u8, u8), (f64, u8)> = Default::default();
        let mut evs: Vec<crate::groove_export::Ev> = Vec::new();
        let end = rec.notes.last().map(|n| n.0).unwrap_or(0.0);
        for (t, key, vel, src) in &rec.notes {
            let ch = if *src == crate::engine::src::ARP { 3 } else { 0 };
            if let Some((t0, v0)) = open.remove(&(ch, *key)) {
                evs.push(crate::groove_export::Ev { at: tick(t0), len: tick(*t).saturating_sub(tick(t0)).max(1), ch, key: *key, vel: v0 });
            }
            if *vel > 0 {
                open.insert((ch, *key), (*t, *vel));
            }
        }
        // anything still held when the bounce stopped
        for ((ch, key), (t0, v0)) in open {
            evs.push(crate::groove_export::Ev { at: tick(t0), len: tick(end).saturating_sub(tick(t0)).max(crate::groove_export::PPQ / 4), ch, key, vel: v0 });
        }
        evs.sort_by_key(|e| e.at);
        let mk = |want: u8| -> Vec<crate::groove_export::Ev> { evs.iter().filter(|e| e.ch == want).copied().collect() };
        let (keys, arp) = (mk(0), mk(3));
        let n_notes = keys.len() + arp.len();
        let bpm = rec.bpm;
        let msg = std::sync::Arc::new(std::sync::Mutex::new(None::<String>));
        let m2 = msg.clone();
        std::thread::spawn(move || {
            let r = crate::groove_export::write_wav(&wav, sr, &pcm);
            let mut s = match r {
                Ok(()) => format!("Saved {} ({:.0}:{:04.1})", wav.display(), (secs / 60.0).floor(), secs % 60.0),
                Err(e) => format!("Couldn't save the bounce: {e}"),
            };
            if n_notes > 0 && crate::groove_export::write(&mid, bpm, &[("Played", 0, keys), ("Arpeggiator", 81, arp)]).is_ok() {
                s.push_str(&format!(" · the notes played: {}", mid.file_name().unwrap_or_default().to_string_lossy()));
            }
            *m2.lock().unwrap() = Some(s);
        });
        self.groove_msg = Some("Saving the bounce…".into());
        self.grec_done = Some(msg);
    }

    fn export_row(&mut self, ui: &mut egui::Ui, k: f32) {
        if let Some(m) = self.grec_done.as_ref().and_then(|m| m.lock().ok().and_then(|g| g.clone())) {
            self.groove_msg = Some(m);
            self.grec_done = None;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0 * k;
            ui.label(RichText::new("OUT").monospace().strong().color(text_dim()));
            let rec = self.grec.is_some();
            let t = now_s(&self.t0);
            let pulse = ((t * 4.0).sin() * 0.5 + 0.5) as f32;
            let label = if rec {
                let f = self.p.bounce_frames.load(Relaxed) as f32 / self.p.sample_rate.load(Relaxed).max(1) as f32;
                format!("■ STOP {:.0}:{:02.0}", (f / 60.0).floor(), f % 60.0)
            } else {
                "⏺ BOUNCE".to_string()
            };
            if big_toggle(ui, rec, &label, BAD.gamma_multiply(if rec { 0.55 + 0.45 * pulse } else { 1.0 }), Vec2::new(110.0, 28.0) * k)
                .on_hover_text("Record what you hear (everything, through the effects) to a WAV in Music/Noodle; the notes you and the arpeggiator play are saved beside it as MIDI. Up to 10 minutes.")
                .clicked()
            {
                self.bounce_toggle();
            }
            if rec {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
            }
            ui.separator();
            if ui.button("⬇ MIDI").on_hover_text("The patterns as a MIDI file for a DAW: the drums, the bassline, and the chord pads' progression (when the pads are from a genre)").clicked() {
                self.export_midi();
            }
            for b in [1u8, 2, 4, 8, 16] {
                if ui.selectable_label(self.s.export_bars == b, format!("{b} bar{}", if b == 1 { "" } else { "s" })).on_hover_text("How many bars to save").clicked() {
                    self.s.export_bars = b;
                }
            }
            if ui.button("Open folder").on_hover_text("Open Music/Noodle, where bounces and MIDI go").clicked() {
                let opener = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
                let _ = std::process::Command::new(opener).arg(crate::export::out_dir()).spawn();
            }
            if let Some(m) = &self.groove_msg {
                ui.label(RichText::new(m).size(11.5).color(GOOD));
            }
        });
    }
}

/// A bounce in progress: when it started, the tempo, and the notes played (secs, key, vel, src).
pub(super) struct GrooveRec {
    t0: f64,
    bpm: f32,
    pub notes: Vec<(f64, u8, u8, u8)>,
}

impl GrooveRec {
    pub fn note(&mut self, now: f64, key: u8, vel: u8, src: u8) {
        if src == crate::engine::src::LIVE || src == crate::engine::src::ARP {
            self.notes.push((now - self.t0, key, vel, src));
        }
    }
}

impl App {
    /// Punch-in effects: hold a pad and the whole mix stutters, reverses, stops like a tape…;
    /// let go and it snaps back (two fingers: the newest wins).
    pub(super) fn punch_card(&mut self, ui: &mut egui::Ui) {
        let col = Color32::from_rgb(0xff, 0x4f, 0x8b);
        self.punch_seen = Some(std::time::Instant::now());
        card_h(ui, "PUNCH-IN", 900.0, 90.0, |ui| {
            let k = knob_k().powf(0.8);
            let n = crate::punch::PUNCHES.len();
            let gap = 6.0;
            let w = ((ui.available_width() - gap * (n as f32 - 1.0)) / n as f32).max(58.0);
            let h = 48.0 * k;
            let fingers = self.fingers(ui);
            let mut held: u8 = 0;
            let cur = self.p.punch.load(Relaxed);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(gap);
                for (i, (name, tip)) in crate::punch::PUNCHES.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
                    let down = fingers.iter().any(|f| r.contains(*f));
                    let id = i as u8 + 1;
                    if down && (held == 0 || id == cur) {
                        held = id;
                    }
                    let on = down;
                    let p = ui.painter();
                    p.rect_filled(r, 8.0, if on { col } else { card_hi() });
                    p.rect_stroke(r, 8.0, Stroke::new(1.0_f32, col.gamma_multiply(0.6)), egui::StrokeKind::Inside);
                    let g = p.layout(name.to_string(), FontId::proportional(13.0 * k), if on { Color32::BLACK } else { fg() }, w - 8.0);
                    let at = r.center() - g.size() / 2.0;
                    p.galley(at, g, fg());
                    resp.on_hover_text(format!("{tip} — hold it"));
                }
            });
            ui.label(RichText::new("Hold a pad: the whole mix goes through it; let go and it snaps back. Repeats and the filters follow the tempo.").size(11.0).color(text_dim()));
            if held != cur {
                self.p.punch.store(held, Relaxed);
            }
            if held != 0 {
                ui.ctx().request_repaint();
            }
        });
    }
}
