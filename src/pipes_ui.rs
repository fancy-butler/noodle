// Noodle — drones, regulators and the recorded uilleann sets.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

impl App {
    pub(super) fn select_pipe(&mut self, i: usize) {
        let pp = &crate::pipes::PIPES[i.min(crate::pipes::PIPES.len() - 1)];
        self.s.pipe_idx = i;
        self.s.pipe_closed = false;
        if let Some(c) = crate::fingering::chart_for_pipe(i) {
            self.s.fing_idx = c;
        }
        self.s.pipe_drones = pp.drones.iter().map(|d| d.2).collect();

        self.scale_on = true;
        self.s.scale_idx = theory::scale_index(pp.scale);
        self.s.scale_root = ROOTS.iter().position(|r| r.1 == pp.tonic % 12).unwrap_or(9);
        self.rebuild_walk();
    }

    pub(super) fn set_drone_mode(&mut self, m: u8) {
        self.pipe_auto = false;
        if self.s.drone_mode == 1 && m != 1 {
            let _ = self.tx.send(Cmd::Panic); // leaving bagpipes: make sure the chanter stops
        }
        self.s.drone_mode = m;
        match m {
            1 => {
                let i = self.s.pipe_idx;
                self.select_pipe(i);
                self.drone_running = true;
            }
            2 => self.drone_running = true,
            3 => {
                self.set_preset(false, (0, 20)); // GM Reed Organ ≈ harmonium
                self.scale_on = true;
                self.rebuild_walk();
            }
            _ => self.drone_running = false,
        }
    }

    /// Push the drone/pipe/harmonium state to the engine every frame (cheap atomics).
    pub(super) fn apply_drones(&mut self) {
        let p = &self.p;
        let mode = self.s.drone_mode;
        let root_pc = ROOTS[self.s.scale_root].1 as i32;
        let mut cents = [i32::MIN; 13];
        let mut tone = 3u8;
        match mode {
            1 => {
                let pp = &crate::pipes::PIPES[self.s.pipe_idx.min(crate::pipes::PIPES.len() - 1)];
                // tonic follows the Scale key, staying in the pipe's register
                let base = pp.tonic as i32;
                let mut tonic = base - base.rem_euclid(12) + root_pc;
                if tonic - base > 6 {
                    tonic -= 12;
                } else if base - tonic > 6 {
                    tonic += 12;
                }
                p.pipe_tonic.store(tonic.clamp(0, 127) as u8, Relaxed);
                for (i, d) in pp.drones.iter().enumerate().take(4) {
                    if i < 4 && self.s.pipe_drones.get(i).copied().unwrap_or(d.2) {
                        cents[i] = (tonic + d.0 as i32) * 100 + self.s.pipe_tune;
                    }
                }
                tone = pp.tone;
            }
            2 => {
                let sa = if self.s.shruti_low { 48 } else { 60 } + root_pc;
                for semi in 0..=12 {
                    if self.s.shruti_switches & (1 << semi) != 0 {
                        cents[semi] = (sa + semi as i32) * 100;
                    }
                }
            }
            3 => {
                // harmonium drone stops: Sa, Pa, Ma, Sa'
                let sa = 48 + root_pc;
                for (bit, semi) in [(3u8, 0i32), (4, 7), (5, 5), (6, 12)] {
                    if self.s.harm_stops & (1 << bit) != 0 {
                        cents[semi as usize] = (sa + semi) * 100;
                    }
                }
            }
            _ => {}
        }
        self.sync_recorded_regs();
        let mut rec = self.drone_rec_on();
        // a recording stretched more than a couple of semitones (the Scale key moved the pipes
        // far from the set's own key) sounds wrong: modelled drones take that key instead
        if rec > 0 && cents[0] != i32::MIN && (cents[0] as f64 - self.dloop_native).abs() > 250.0 {
            rec = 0;
        }
        // a sample set with its own drones (the FreePats pipe): they play from the set, below its chanter
        let own = mode == 1 && matches!(self.s.pipe_idx, 9 | 10) && self.p.pipe_rec.load(Relaxed);
        let mut want: Vec<(u8, u8)> = Vec::new();
        if own && self.drone_running {
            let vel = (self.s.drone_level.clamp(0.0, 1.0) * 100.0).round().max(1.0) as u8;
            for c in cents.iter().filter(|c| **c != i32::MIN) {
                let mut k = ((*c as f32) / 100.0).round() as i32;
                while k >= 60 {
                    k -= 12; // the set's drones live below its chanter (G2/G3 recordings)
                }
                let k = k.clamp(36, 59) as u8;
                if !want.iter().any(|x| x.0 == k) {
                    want.push((k, vel));
                }
            }
        }
        if own {
            cents = [i32::MIN; 13];
        }
        self.sync_set_drones(want);
        let p = &self.p;
        if rec > 0 && mode == 1 {
            // one recording of the whole set: it sounds at the tenor's pitch, the others ride along
            p.drone_rec_cents.store(cents[0], Relaxed);
            // the drones it holds go quiet as models; any extra one (the smallpipes' fifth) stays modelled
            for c in cents.iter_mut().take(rec) {
                *c = i32::MIN;
            }
        } else {
            p.drone_rec_cents.store(i32::MIN, Relaxed);
        }
        for i in 0..13 {
            p.drone_cents[i].store(cents[i], Relaxed);
        }
        p.chanter_voice.store(self.s.pipe_idx.min(crate::pipes::CHANTERS.len() - 1) as u8, Relaxed);
        p.chanter_level.set(self.s.chanter_level);
        p.harm_octaves.store(self.s.harm_stops & 0b111, Relaxed);
        if mode == 3 {
            self.drone_running = self.s.harm_stops & 0b111_1000 != 0;
        }
        p.drone_tone.store(tone, Relaxed);
        p.drone_level.set(self.s.drone_level);
        p.drone_bass.set(self.s.drone_bass);
        p.drone_strike.store(self.s.drone_strike, Relaxed);
        p.drone_on.store(self.drone_running && mode != 0, Relaxed);
        // in accordion mode the drones sound on their own: no chanter, no harmonium chords
        p.pipe_mode.store(mode == 1 && !self.acc_mode, Relaxed);
        p.pipe_just.store(self.s.pipe_just, Relaxed);
        p.pipe_tune.store(self.s.pipe_tune, Relaxed);
        p.pipe_continuous.store(self.s.pipe_cont, Relaxed);
        p.pipe_closed.store(self.s.pipe_closed || self.s.pipe_idx == 4, Relaxed);
        p.regs_on.store(self.s.regs_on && self.s.drone_mode == 1 && self.s.pipe_idx == 3, Relaxed);
        // the low keys only turn into regulators when you ask, and only with the window open
        p.regs_keys.store(self.s.regs_low_keys && self.regs_open, Relaxed);
        p.regs_pads.store(self.uil_mode, Relaxed);
        // the tune's melody on your sound
        let mine = match (&self.song, self.s.tune_mine) {
            (Some(song), true) if !song.own_sound => {
                // channel 1 holds the melody in tunes (chords go on 2); otherwise the busiest non-drum part
                let mel = if song.channels & 1 != 0 {
                    Some(0)
                } else {
                    (0..16usize).filter(|c| *c != 9 && song.channels & (1 << c) != 0).max_by_key(|c| (song.notes_per_ch[*c], std::cmp::Reverse(*c)))
                };
                mel.map(|c| 1u16 << c).unwrap_or(0)
            }
            _ => 0,
        };
        p.song_mine.store(mine, Relaxed);
        self.orn_mine = mine;
        p.reg_level.set(self.s.reg_level);
        p.chord_on.store(mode == 3 && !self.acc_mode, Relaxed);
        p.chord_kind.store(self.s.chord_kind, Relaxed);
    }

    pub(super) fn drone_card(&mut self, ui: &mut egui::Ui) {
        let title = match self.s.drone_mode {
            1 => "DRONE · BAGPIPES",
            2 => "DRONE · SHRUTI BOX",
            3 => "DRONE · HARMONIUM",
            _ => "DRONE",
        };
        card(ui, title, 300.0, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for (i, n) in ["Off", "Bagpipes", "Shruti", "Harmonium"].iter().enumerate() {
                    if ui.selectable_label(self.s.drone_mode == i as u8, RichText::new(*n).size(12.5)).on_hover_text("How the drones play").clicked() && self.s.drone_mode != i as u8 {
                        self.set_drone_mode(i as u8);
                    }
                }
            });
            let key = ROOTS[self.s.scale_root].0;
            match self.s.drone_mode {
                0 => {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Bagpipes: drones + a just-tuned chanter that never drops out.\nShruti: Sa–Pa drones to sing with.\nHarmonium: one key = the right chord in your Scale key.").size(11.5).color(text_dim()));
                }
                1 => {
                    let pp = &crate::pipes::PIPES[self.s.pipe_idx.min(crate::pipes::PIPES.len() - 1)];
                    let tonic = self.p.pipe_tonic.load(Relaxed);
                    if self.s.pipe_drones.len() != pp.drones.len() {
                        self.s.pipe_drones = pp.drones.iter().map(|d| d.2).collect();

                    }
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(200.0);
                            if ui.button(RichText::new(format!("{} ▾", pp.name)).strong()).on_hover_text("Choose a bagpipe").clicked() {
                                self.pipe_picker = true;
                            }
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                                for (i, d) in pp.drones.iter().enumerate() {
                                    let on = self.s.pipe_drones[i];
                                    let nn = theory::note_name_oct((tonic as i32 + d.0 as i32).clamp(0, 127) as u8);
                                    let txt = RichText::new(format!("{} {}", d.1, nn)).size(11.0).color(if on { Color32::BLACK } else { fg() });
                                    if ui.add(egui::Button::new(txt).fill(if on { GOOD } else { card_hi() }).corner_radius(9.0)).on_hover_text("Drone on/off").clicked() {
                                        self.s.pipe_drones[i] = !on;
                                    }
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Sound").size(11.5).color(text_dim()));
                                let pi = self.s.pipe_idx;
                                self.pipe_sound_tag(ui, pi);
                            });
                            // chanter: recorded or modelled (pipes that have a recording)
                            let pi = self.s.pipe_idx;
                            if let Some(pk) = Self::rec_pack(pi) {
                                let have = crate::packs::installed(&pk);
                                let busy = matches!(self.dl.status(pk.name), Some(crate::packs::Status::Working(..)));
                                let picked = self.s.pipe_sounds.iter().any(|x| x.0 == pi);
                                let rec = self.rec_wanted(pi) && have && !picked;
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    ui.label(RichText::new("Chanter").size(11.5).color(text_dim()));
                                    let lab = if busy { "⬇ Recorded…" } else if have { "Recorded" } else { "⬇ Recorded" };
                                    if ui.selectable_label(rec, lab).on_hover_text(pk.credit).clicked() {
                                        self.set_rec_wanted(pi, true);
                                        self.s.pipe_sounds.retain(|x| x.0 != pi);
                                        if !have && !busy {
                                            self.dl.start(pk, ui.ctx().clone());
                                        }
                                    }
                                    if ui.selectable_label(!rec && !picked, "Modelled").on_hover_text("Synthesised from measurements of real chanters").clicked() {
                                        self.set_rec_wanted(pi, false);
                                        self.s.pipe_sounds.retain(|x| x.0 != pi);
                                    }
                                });
                            }
                            if let Some((pk, n)) = Self::drone_pack(self.s.pipe_idx) {
                                // drones: recorded or modelled
                                let have = crate::packs::installed(&pk);
                                let busy = matches!(self.dl.status(pk.name), Some(crate::packs::Status::Working(..)));
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    ui.label(RichText::new("Drones").size(11.5).color(text_dim()));
                                    let pi = self.s.pipe_idx;
                                    let rec = self.drones_rec_wanted(pi) && have;
                                    let lab = if busy { "⬇ Recorded…" } else if have { "Recorded" } else { "⬇ Recorded" };
                                    if ui.selectable_label(rec, lab).on_hover_text(format!("{} — the drones in one recording, so they go on and off together", pk.credit)).clicked() {
                                        self.set_drones_rec_wanted(pi, true);
                                        if !have && !busy {
                                            self.dl.start(pk, ui.ctx().clone());
                                        }
                                    }
                                    if ui.selectable_label(!rec, "Modelled").on_hover_text("Synthesised drones: each one on and off on its own").clicked() {
                                        self.set_drones_rec_wanted(pi, false);
                                    }
                                });
                                if self.drones_rec_wanted(self.s.pipe_idx) && have && !self.s.pipe_drones.iter().take(n).all(|x| *x) {
                                    ui.label(RichText::new("Recorded drones play together — turn those drones on, or this plays modelled ones").size(10.5).color(text_dim()));
                                }
                            }
                            if let Some(st) = Self::orn_style(self.s.pipe_idx) {
                                let (lab, tip) = match st {
                                    crate::ornament::Style::Irish => ("Ornaments: Irish", "Tunes played on these pipes (Hear it) get a piper's ornaments: cuts, taps, rolls, crans. The score stays plain."),
                                    crate::ornament::Style::Highland => ("Ornaments: Highland", "Tunes played on these pipes (Hear it) get gracenotes, doublings, grips, taorluaths, throws and birls. The score stays plain."),
                                    crate::ornament::Style::Klezmer => ("Ornaments: klezmer", "Krekhts, dreydlekh and glitshn"),
                                };
                                ui.checkbox(&mut self.s.pipe_orn, lab).on_hover_text(tip);
                            }
                            ui.checkbox(&mut self.s.pipe_just, "Just tuning").on_hover_text("Chanter notes tuned pure against the drones (5-limit just intonation) instead of piano tuning");
                            ui.checkbox(&mut self.s.pipe_cont, "Never stops").on_hover_text("Chanter keeps sounding with all fingers up, like real pipes. STOP or Esc silences it. (With a wind controller your breath decides.)");
                        });
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(78.0, 92.0), Sense::click());
                        ui.painter().rect_filled(r, 8.0, deep());
                        crate::pipe_art::draw(ui.painter(), r.shrink(4.0), self.s.pipe_idx);
                        if resp.on_hover_text(pp.note).clicked() {
                            self.pipe_picker = true;
                        }
                    });
                }
                2 => {
                    ui.horizontal(|ui| {
                        let mut preset = None;
                        egui::ComboBox::from_id_salt("shruti").selected_text("Presets").width(96.0).show_ui(ui, |ui| {
                            for (i, (n, _)) in crate::pipes::SHRUTI.iter().enumerate() {
                                if ui.selectable_label(false, *n).on_hover_text("Set the drones to this").clicked() {
                                    preset = Some(i);
                                }
                            }
                        });
                        if let Some(i) = preset {
                            self.s.shruti_switches = crate::pipes::SHRUTI[i].1.iter().fold(0u16, |m, r| m | (1 << *r));
                        }
                        ui.label(RichText::new(format!("Sa = {key}")).strong().color(GOOD)).on_hover_text("Follows the Scale key");
                        ui.selectable_value(&mut self.s.shruti_low, true, "Low");
                        ui.selectable_value(&mut self.s.shruti_low, false, "Mid");
                        let lab = if self.s.sargam { "Sa Re" } else { "C D" };
                        ui.toggle_value(&mut self.s.sargam, lab).on_hover_text("Lever labels: sargam or note names");
                    });
                    let labels: [String; 13] = std::array::from_fn(|semi| {
                        if self.s.sargam {
                            ["Sa", "re", "Re", "ga", "Ga", "Ma", "Ma'", "Pa", "dha", "Dha", "ni", "Ni", "Sa'"][semi].to_string()
                        } else {
                            self.speller().name(((ROOTS[self.s.scale_root].1 as usize + semi) % 12) as u8)
                        }
                    });
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(280.0, 104.0), Sense::click());
                    let rects = crate::pipe_art::shruti_lever_rects(r);
                    let hover = resp.hover_pos().and_then(|pos| rects.iter().position(|lr| lr.expand(3.0).contains(pos)));
                    crate::pipe_art::draw_shruti(ui.painter(), r, self.s.shruti_switches, &labels, hover, fg());
                    if resp.clicked() {
                        if let Some(i) = hover {
                            self.s.shruti_switches ^= 1 << crate::pipe_art::SHRUTI_LEVERS[i];
                            self.drone_running = true;
                        }
                    }
                    resp.on_hover_text("Flip a lever to open that reed");
                }
                _ => {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        for (i, n) in crate::pipes::CHORD_TYPES.iter().enumerate() {
                            if ui.selectable_label(self.s.chord_kind == i as u8, RichText::new(*n).size(11.5)).on_hover_text("What kind of chords the regulators play").clicked() {
                                self.s.chord_kind = i as u8;
                            }
                        }
                    });
                    let mut lit = [false; 128];
                    for src_h in &self.held {
                        for (k, v) in src_h.iter().enumerate() {
                            if *v > 0 {
                                lit[k] = true;
                            }
                        }
                    }
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(280.0, 104.0), Sense::click());
                    let rects = crate::pipe_art::harmonium_stop_rects(r);
                    let hover = resp.hover_pos().and_then(|pos| rects.iter().position(|sr| sr.contains(pos)));
                    crate::pipe_art::draw_harmonium(ui.painter(), r, self.s.harm_stops, &lit, hover, fg());
                    if resp.clicked() {
                        if let Some(i) = hover {
                            self.s.harm_stops ^= 1 << i;
                        }
                    }
                    resp.on_hover_text("Pull a stop: Bass / Male / Female reeds, or Sa / Pa / Ma / Sa' drones");
                }
            }
            if self.s.drone_mode != 0 {
                ui.horizontal(|ui| {
                    let mut lv = self.s.drone_level;
                    if knob(ui, "Drones", &mut lv, 0.6, GOOD, pct) {
                        self.s.drone_level = lv;
                    }
                    if self.s.drone_mode == 1 {
                        let mut cl = self.s.chanter_level;
                        if knob(ui, "Chanter", &mut cl, 0.7, LIVE, pct) {
                            self.s.chanter_level = cl;
                        }
                        if self.s.pipe_idx == 3 {
                            // the regulators' own volume (same as the Level in the Regulators window)
                            let mut rl = self.s.reg_level;
                            if knob(ui, "Regulators", &mut rl, 0.6, ARP, pct) {
                                self.s.reg_level = rl;
                            }
                        }
                        let mut t = (self.s.pipe_tune as f32 + 100.0) / 200.0;
                        if knob(ui, "Tune", &mut t, 0.5, LIVE, |v| format!("{:+.0} ¢", v * 200.0 - 100.0)) {
                            self.s.pipe_tune = (t * 200.0 - 100.0).round() as i32;
                        }
                    }
                    if self.s.drone_mode != 3 {
                        let on = self.drone_running;
                        let lbl = match (on, self.s.drone_mode) {
                            (false, 1) => "▶ STRIKE IN",
                            (false, _) => "▶ START",
                            (true, _) => "■ STOP",
                        };
                        if big_toggle(ui, on, lbl, GOOD, Vec2::new(110.0, 30.0)).on_hover_text("Drones on / off").clicked() {
                            self.drone_running = !on;
                            if on {
                                let _ = self.tx.send(Cmd::Panic); // also silences the chanter
                            }
                        }
                    }
                    if self.s.drone_mode == 1 && self.s.pipe_idx == 3 {
                        if ui
                            .add(egui::Button::new(RichText::new("🎛 Regulators").strong()).selected(self.regs_open))
                            .on_hover_text("The uilleann regulators: tenor, baritone and bass, struck with the wrist")
                            .clicked()
                        {
                            self.regs_open = !self.regs_open;
                        }
                    }
                });
            }
        });
    }

    /// What note comes next: walk target, next game note, or next note of your part in a song.
    pub(super) fn next_target(&self) -> Option<u8> {
        if self.scale_on && self.walk {
            return self.walk_seq.get(self.walk_pos).copied();
        }
        let song = self.song.as_ref()?;
        let pos = self.p.song_pos.get();
        let mask = self.game.as_ref().map(|g| g.mask).unwrap_or(self.song_user);
        if mask == 0 {
            return None;
        }
        song.notes.iter().find(|n| n.start >= pos - 0.03 && mask & (1 << n.ch) != 0).map(|n| n.key)
    }

    /// Highland pipes with the recorded chanter downloaded: the bagpipe module plays it (one note
    /// at a time over the drones) instead of the model; your own sound comes back afterwards.
    /// The recorded chanter for a pipe, if there is one: Highland (0), uilleann (3).
    /// Which pipes have a real recorded sound: (what's recorded, who recorded it).
    pub(super) fn pipe_recording(pipe: usize) -> Option<(&'static str, &'static str)> {
        match pipe {
            0 => Some(("chanter and drones", "Harmonic Frontier Audio (chanter, CC BY-NC) and Iain McCurdy (drones, CC BY)")),
            1 => Some(("chanter and drones", "Harmonic Frontier Audio, CC BY-NC (free for non-commercial use)")),
            3 => Some(("chanter, drones and regulators", "Fancy Butler, CC0")),
            9 | 10 => Some(("chanter and drones (a bagpipe in G)", "FreePats / Gilles Sadowski, CC0")),
            _ => None,
        }
    }

    /// A small "REAL" / "MODELLED" tag for a pipe, with what it means on hover.
    pub(super) fn pipe_sound_tag(&self, ui: &mut egui::Ui, pipe: usize) {
        match (Self::pipe_recording(pipe), Self::rec_pack(pipe)) {
            (Some((what, who)), Some(pk)) => {
                let have = crate::packs::installed(&pk);
                let txt = RichText::new(if have { "● REAL" } else { "⬇ REAL" }).size(10.5).strong().color(Color32::BLACK);
                ui.add(egui::Label::new(txt.background_color(GOOD))).on_hover_text(format!(
                    "Recorded from a real instrument: {what} — {who}.{}",
                    if have { "" } else { " Not downloaded yet: pick it and click Recorded (or Get sounds)." }
                ));
            }
            _ => {
                ui.add(egui::Label::new(RichText::new("MODELLED").size(10.5).color(text_dim()))).on_hover_text("No free recording of this pipe exists to ship, so Noodle synthesises it from measurements and descriptions of real ones.");
            }
        }
    }

    pub(super) fn rec_pack(pipe: usize) -> Option<crate::packs::Pack> {
        let name = match pipe {
            // Highland: the HFA chanter (a pro recording); the older CC0 one if that's what's here
            0 => {
                let find = |n: &str| crate::packs::PACKS.iter().find(|p| p.name == n).copied();
                let hfa = find("Great Highland chanter (HFA)")?;
                let old = find("Great Highland chanter (recorded)")?;
                return Some(if !crate::packs::installed(&hfa) && crate::packs::installed(&old) { old } else { hfa });
            }
            1 => "Scottish smallpipes (recorded)",
            3 => "Uilleann chanter (recorded)",
            // a central-European pipe in G (FreePats): the nearest real thing to these two
            9 | 10 => "Bagpipe in G (with drones)",
            _ => return None,
        };
        crate::packs::PACKS.iter().find(|p| p.name == name).copied()
    }

    pub(super) fn regs_pack() -> crate::packs::Pack {
        *crate::packs::PACKS.iter().find(|p| p.name == "Uilleann regulators (recorded)").expect("regs pack")
    }

    /// Hand the recorded regulators to the engine when wanted and downloaded (and take them back when not).
    pub(super) fn sync_recorded_regs(&mut self) {
        let path = crate::packs::installed_path(&Self::regs_pack());
        let want = self.s.uil_regs_rec && path.exists();
        let have = self.regs_sent.is_some();
        if want && self.regs_sent.as_ref() != Some(&path) {
            self.regs_sent = Some(path.clone());
            match crate::drone_rec::load_regs(&path) {
                Ok(r) => {
                    let _ = self.tx.send(Cmd::RegSet(Some(std::sync::Arc::new(r))));
                }
                Err(e) => eprintln!("recorded regulators: {e}"),
            }
        } else if !want && have {
            self.regs_sent = None;
            let _ = self.tx.send(Cmd::RegSet(None));
        }
    }

    /// The pipes' ornament style for this pipe, if it has one.
    pub(super) fn orn_style(pipe: usize) -> Option<crate::ornament::Style> {
        match pipe {
            3 => Some(crate::ornament::Style::Irish),
            0..=2 => Some(crate::ornament::Style::Highland),
            _ => None,
        }
    }

    /// A tune's melody on your sound gets a player's feel (lilt, push and pull, accents, breaths)
    /// and, on pipes, whistles and flutes, their ornaments — in the sound only; the score stays plain.
    pub(super) fn sync_ornaments(&mut self, mine: u16) {
        // an arrangement does its own ornaments, part by part
        if self.arr.is_some() {
            return;
        }
        let Some(song) = self.song.clone() else {
            self.orn_sent.clear();
            self.orn_marks.clear();
            return;
        };
        let _forced = matches!(self.s.tune_orn, 1 | 2);
        // the melody channel: the one on your sound, or (ornaments asked for by name) the tune's melody
        let ch = if mine != 0 {
            mine.trailing_zeros() as u8
        } else if song.channels & 1 != 0 {
            0
        } else {
            (0..16u8).filter(|c| *c != 9 && song.channels & (1 << c) != 0).max_by_key(|c| song.notes_per_ch[*c as usize]).unwrap_or(0)
        };
        let on_pipes = mine != 0 && self.s.drone_mode == 1 && Self::orn_style(self.s.pipe_idx).is_some();
        let name = self.preset_name(self.s.main).to_lowercase();
        let winds = !on_pipes && (name.contains("whistle") || (name.contains("flute") && !name.contains("pan")));
        use crate::ornament::Style;
        let style = match self.s.tune_orn {
            1 => Some(Style::Irish),
            2 => Some(Style::Highland),
            3 => None,
            4 => Some(Style::Klezmer),
            // a klezmer tune (by its rhythm or name) gets klezmer ornaments on your sound
            _ if mine != 0 && self.tune_info.as_ref().map(|i| is_klezmer(&i.rhythm, &i.title)).unwrap_or(false) => Some(Style::Klezmer),
            _ if mine == 0 => None,
            _ if on_pipes => {
                if self.s.pipe_orn { Self::orn_style(self.s.pipe_idx) } else { None }
            }
            _ if winds && self.s.pipe_orn => Some(Style::Irish),
            _ => None,
        };
        let feel = mine != 0 && self.s.tune_feel;
        let pipe_style = if on_pipes { Self::orn_style(self.s.pipe_idx) } else { None };
        let lo = song.notes.iter().filter(|n| n.ch == ch).map(|n| n.key).min().unwrap_or(62);
        let hi = song.notes.iter().filter(|n| n.ch == ch).map(|n| n.key).max().unwrap_or(81);
        let tonic = if style == Some(Style::Highland) {
            // Highland: pipe music is written with low A = A4 whatever the drones are tuned to,
            // so a tune in the chanter's G4–A5 compass keeps that; anything else takes low A
            // a tone above the low G at or below its lowest note
            // (a tune that dips below the chanter still gets its gracenotes on High G, not a
            // G in the middle of the staff); only a tune pitched a whole octave away moves it
            {
                let mut ks: Vec<i32> = song.notes.iter().filter(|n| n.ch == ch).map(|n| n.key as i32).collect();
                ks.sort();
                let median = ks.get(ks.len() / 2).copied().unwrap_or(74);
                let _ = (lo, hi);
                (69 + 12 * ((median - 74) as f32 / 12.0).round() as i32).clamp(45, 93) as u8
            }
        } else if on_pipes && pipe_style == style {
            self.p.pipe_tonic.load(Relaxed)
        } else {
            // Irish, D chanter / whistle: the D at or below the tune's lowest note
            lo - ((lo as i32 + 12 - 2) % 12) as u8
        };
        let key = format!("{:p}|{:?}|{}|{}|{}|{}|{}", Arc::as_ptr(&song), style, tonic, mine, feel, on_pipes, ch);
        if key == self.orn_sent {
            return;
        }
        let was = self.orn_sent.contains("|true|") || self.orn_sent.contains("Some(");
        self.orn_sent = key;
        self.orn_marks.clear();
        if style.is_none() && !feel {
            if was {
                let _ = self.tx.send(Cmd::SongSwap(song));
            }
            return;
        }
        let seed = song.name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
        let mut s = if feel { crate::ornament::feel(&song, ch, !on_pipes, seed) } else { (*song).clone() };
        if feel && style == Some(Style::Klezmer) {
            s = crate::ornament::klezmer_feel(&s, ch);
        }
        if let Some(st) = style {
            let felt = crate::ornament::melody(&s, ch);
            let (o, marks) = crate::ornament::apply_marked(&s, ch, st, tonic);
            s = o;
            // the staff shows the tune as written: pin each mark to the written note it came from
            // (Feel moves notes a little, and can add or drop a breath, so match by key and time)
            let plain = crate::ornament::melody(&song, ch);
            self.orn_marks = marks
                .into_iter()
                .filter_map(|(i, mk)| {
                    let f = felt.get(i)?;
                    plain
                        .iter()
                        .filter(|n| n.2 == f.2)
                        .min_by(|a, b| (a.0 - f.0).abs().partial_cmp(&(b.0 - f.0).abs()).unwrap())
                        .filter(|n| (n.0 - f.0).abs() < 0.25)
                        .map(|n| (n.0, n.1, n.2, mk))
                })
                .collect();
        }
        let _ = self.tx.send(Cmd::SongSwap(Arc::new(s)));
    }

    /// Hold (or let go of) the sample set's own drone notes; re-strike when the sound changes.
    pub(super) fn sync_set_drones(&mut self, want: Vec<(u8, u8)>) {
        let main = self.s.main;
        if self.set_drones_for != Some(main) {
            // a new sound on the channel forgot the old notes
            self.set_drones.clear();
            self.set_drones_for = Some(main);
        }
        if want == self.set_drones {
            return;
        }
        for (k, _) in self.set_drones.iter() {
            if !want.iter().any(|w| w.0 == *k) {
                let _ = self.tx.send(Cmd::RawNote { key: *k, vel: 0 });
            }
        }
        for (k, v) in want.iter() {
            if !self.set_drones.iter().any(|w| w == &(*k, *v)) {
                if self.set_drones.iter().any(|w| w.0 == *k) {
                    let _ = self.tx.send(Cmd::RawNote { key: *k, vel: 0 });
                }
                let _ = self.tx.send(Cmd::RawNote { key: *k, vel: *v });
            }
        }
        self.set_drones = want;
    }

    /// A pipe's recorded drones: the pack, and how many of its drones (from the first) the recording holds.
    pub(super) fn drone_pack(pipe: usize) -> Option<(crate::packs::Pack, usize)> {
        let (name, n) = match pipe {
            0 => ("Highland drones (recorded)", 3),
            1 => ("Scottish smallpipes drones (recorded)", 2),
            3 => ("Uilleann drones (recorded)", 3),
            _ => return None,
        };
        crate::packs::PACKS.iter().find(|p| p.name == name).map(|p| (*p, n))
    }

    pub(super) fn drones_rec_wanted(&self, pipe: usize) -> bool {
        match pipe {
            0 => self.s.ghb_drones_rec,
            1 => self.s.ssp_drones_rec,
            3 => self.s.uil_drones_rec,
            _ => false,
        }
    }

    pub(super) fn set_drones_rec_wanted(&mut self, pipe: usize, on: bool) {
        match pipe {
            0 => self.s.ghb_drones_rec = on,
            1 => self.s.ssp_drones_rec = on,
            3 => self.s.uil_drones_rec = on,
            _ => {}
        }
    }

    /// Recorded drones: wanted, downloaded, loaded, and every drone in the recording switched on.
    /// Returns how many drones (from the first) the recording plays, 0 = none.
    pub(super) fn drone_rec_on(&mut self) -> usize {
        let pi = self.s.pipe_idx;
        let Some((pk, n)) = Self::drone_pack(pi) else { return 0 };
        let want = self.s.drone_mode == 1 && self.drones_rec_wanted(pi);
        let path = crate::packs::installed_path(&pk);
        if want && path.exists() && self.dloop_sent.as_ref() != Some(&path) {
            self.dloop_sent = Some(path.clone());
            match crate::drone_rec::load(&path) {
                Ok(d) => {
                    self.dloop_native = d.cents;
                    let _ = self.tx.send(Cmd::DroneLoop(Some(std::sync::Arc::new(d))));
                    self.dloop_ok = true;
                }
                Err(e) => {
                    eprintln!("recorded drones: {e}");
                    self.dloop_ok = false;
                }
            }
        }
        let all = self.s.pipe_drones.len() >= n && self.s.pipe_drones[..n].iter().all(|x| *x);
        if want && self.dloop_ok && all { n } else { 0 }
    }

    pub(super) fn rec_wanted(&self, pipe: usize) -> bool {
        match pipe {
            0 => self.s.ghb_rec,
            1 => self.s.ssp_rec,
            3 => self.s.uil_rec,
            9 | 10 => self.s.gpipe_rec,
            _ => false,
        }
    }

    pub(super) fn set_rec_wanted(&mut self, pipe: usize, on: bool) {
        match pipe {
            0 => self.s.ghb_rec = on,
            1 => self.s.ssp_rec = on,
            3 => self.s.uil_rec = on,
            9 | 10 => self.s.gpipe_rec = on,
            _ => {}
        }
    }

    pub(super) fn bank_label(&self) -> String {
        self.s.soundfont.as_ref().and_then(|p| std::path::Path::new(p).file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "your sound bank".into())
    }

    pub(super) fn sync_recorded_chanter(&mut self) {
        let on = self.s.drone_mode == 1 && !self.acc_mode && !self.oc_mode;
        let pi = self.s.pipe_idx;
        let rec_bp = Self::rec_pack(pi).filter(crate::packs::installed).map(|pk| (sounds::SAMPLE_BANK, sounds::inst_id(&crate::packs::installed_path(&pk))));
        // the chanter sound for this pipe: one you picked from your banks, or its recorded one
        // Play › Bagpipes is always the pipes on screen (their recording, or modelled): no
        // other sound sticks to them there
        let mut picked = if self.uil_mode { None } else { self.s.pipe_sounds.iter().find(|x| x.0 == pi).map(|x| (x.1, x.2)) };
        // you picked another sound while the pipes are up: it becomes the chanter (over the
        // drones), instead of being put back every frame
        if on && !self.uil_mode {
            if let Some(was) = self.chanter_set {
                if self.s.main != was && Some(self.s.main) != picked {
                    let m = self.s.main;
                    self.s.pipe_sounds.retain(|x| x.0 != pi);
                    self.s.pipe_sounds.push((pi, m.0, m.1));
                    picked = Some(m);
                }
            }
        }
        let bp = if !on {
            None
        } else if let Some(bp) = picked {
            Some(bp)
        } else if self.rec_wanted(pi) {
            rec_bp
        } else {
            None
        };
        if let Some(bp) = bp {
            // rescan once for a sound that isn't listed yet — never every frame
            if bp.0 >= sounds::SAMPLE_BANK && !self.presets.iter().any(|p| (p.bank, p.prog) == bp) && self.rescanned_for != Some(bp) {
                self.rescanned_for = Some(bp);
                self.add_native_presets();
            }
            if self.s.main != bp && self.presets.iter().any(|p| (p.bank, p.prog) == bp) {
                if self.rec_prev_main.is_none() {
                    self.rec_prev_main = Some(self.s.main);
                }
                self.set_preset(false, bp);
            }
        } else if let Some(prev) = self.rec_prev_main.take() {
            self.set_preset(false, prev);
        }
        // only once it has actually become the sound: until then (still loading, just downloaded)
        // a different main is not you picking another sound
        self.chanter_set = if on && bp.is_some() && Some(self.s.main) == bp { bp } else { None };
        self.p.pipe_rec.store(bp.is_some() && Some(self.s.main) == bp, Relaxed);
    }

    /// The uilleann regulators: three rows of keys on the stock, struck singly or a row at a time.
    pub(super) fn regs_window(&mut self, ctx: &egui::Context) {
        use crate::pipes::{REGS, REG_ROWS};
        let usable = self.s.drone_mode == 1 && self.s.pipe_idx == 3 && !self.acc_mode;
        if !self.regs_open || !usable {
            // (the Uilleann page's picture holds its own key down)
            if self.uil_reg_mouse.is_none() {
                for r in 0..3 {
                    self.p.reg_keys[r].store(0, Relaxed);
                }
            }
            self.reg_mouse = None;
            self.reg_mouse_row = None;
            return;
        }
        let mut open = true;
        let tonic = self.p.pipe_tonic.load(Relaxed) as i32;
        // pipers' names: C natural (not B♯) on a D set
        let nm = |pc: u8| ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "G♯", "A", "B♭", "B"][(pc % 12) as usize].to_string();
        egui::Window::new("Uilleann regulators").open(&mut open).resizable(true).default_size(Vec2::new(620.0, 330.0)).show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut on = self.s.regs_on;
                if ui.checkbox(&mut on, "Regulators on").on_hover_text("The uilleann regulators: chords under the chanter").changed() {
                    self.s.regs_on = on;
                }
                let mut lv = self.s.reg_level;
                if ui.add(egui::Slider::new(&mut lv, 0.0..=1.0).show_value(false).text("Level")).on_hover_text("How loud the regulators are").changed() {
                    self.s.reg_level = lv;
                }
                ui.separator();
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
                if ui.selectable_label(!rec, "Modelled").on_hover_text("Synthesised regulators").clicked() {
                    self.s.uil_regs_rec = false;
                }
                ui.separator();
                let mut lk = self.s.regs_low_keys;
                if ui.checkbox(&mut lk, "Low keys play regulators").on_hover_text("Keys below the chanter's low D strike regulator chords instead of nothing. Only while this window is open.").changed() {
                    self.s.regs_low_keys = lk;
                }
                ui.separator();
                ui.label("Stock on the");
                for (v, t) in [(false, "right"), (true, "left")] {
                    if ui.selectable_label(self.s.regs_left == v, t).on_hover_text("Which hand plays the regulators").clicked() {
                        self.s.regs_left = v;
                    }
                }
            });
            ui.label(
                RichText::new("Click a key, or a row's strip underneath for the whole row (the wrist). Computer keys 1–5 strike rows. With \"Low keys play regulators\" on, the keys below the chanter's low note strike rows by letter: C → C/A/C · B → G · A → D · G → G/D · F♯ → F♯.")
                    .size(11.5)
                    .color(text_dim()),
            );
            // rows from the computer keys 1–5
            let num = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
            let typed: Vec<usize> = ui.input(|i| num.iter().enumerate().filter(|(_, k)| i.key_down(**k)).map(|(n, _)| n).collect());

            let avail = ui.available_size();
            let w = avail.x.max(420.0);
            let h = (w * 0.48).min(avail.y.max(220.0));
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
            let pnt = ui.painter_at(rect);
            // wood
            pnt.rect_filled(rect, 8.0, Color32::from_rgb(120, 34, 20));
            for i in 0..14 {
                let y = rect.top() + rect.height() * (i as f32 + 0.5) / 14.0;
                let a = if i % 2 == 0 { 10 } else { 4 };
                pnt.line_segment([Pos2::new(rect.left() + 6.0, y), Pos2::new(rect.right() - 6.0, y + 3.0)], Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, a)));
            }
            let puck_w = h * 0.30;
            let flip = self.s.regs_left;
            let board = if flip { Rect::from_min_max(rect.min + Vec2::new(10.0, 8.0), Pos2::new(rect.right() - puck_w - 10.0, rect.bottom() - 8.0)) } else { Rect::from_min_max(Pos2::new(rect.left() + puck_w + 10.0, rect.top() + 8.0), rect.max - Vec2::new(10.0, 8.0)) };
            let puck_c = if flip { Pos2::new(rect.right() - puck_w * 0.55, rect.bottom() - puck_w * 0.6) } else { Pos2::new(rect.left() + puck_w * 0.55, rect.bottom() - puck_w * 0.6) };
            let puck_r = puck_w * 0.36;
            let strip_h = board.height() * 0.13;
            let row_h = (board.height() - strip_h) / 3.0;
            let col_w = board.width() / 5.0;
            let col_x = |c: usize| if flip { board.right() - col_w * (c as f32 + 0.5) } else { board.left() + col_w * (c as f32 + 0.5) };
            let key_rect = |r: usize, k: usize| Rect::from_center_size(Pos2::new(col_x(k), board.top() + row_h * (r as f32 + 0.5)), Vec2::new(col_w * 0.78, row_h * 0.62));
            let strip_rect = |c: usize| Rect::from_center_size(Pos2::new(col_x(c), board.bottom() - strip_h * 0.5), Vec2::new(col_w * 0.86, strip_h * 0.8));

            // what the mouse is on
            let pos = resp.interact_pointer_pos().or(resp.hover_pos());
            let mut hover_key = None;
            let mut hover_row = None;
            let mut hover_puck = false;
            if let Some(p) = pos {
                for (r, (_, keys)) in REGS.iter().enumerate() {
                    for k in 0..keys.len() {
                        if key_rect(r, k).contains(p) {
                            hover_key = Some((r, k));
                        }
                    }
                }
                for c in 0..5 {
                    if strip_rect(c).contains(p) {
                        hover_row = Some(c);
                    }
                }
                hover_puck = p.distance(puck_c) < puck_r;
            }
            if resp.is_pointer_button_down_on() {
                self.reg_mouse = hover_key;
                self.reg_mouse_row = hover_row;
            } else {
                self.reg_mouse = None;
                self.reg_mouse_row = None;
            }
            if resp.clicked() && hover_puck {
                let on = self.drone_running;
                self.drone_running = !on;
                if on {
                    let _ = self.tx.send(Cmd::Panic);
                }
            }
            // keys down: mouse + rows (typed or the strip)
            let mut bits = [0u8; 3];
            if let Some((r, k)) = self.reg_mouse {
                bits[r] |= 1 << k;
            }
            for row in typed.iter().copied().chain(self.reg_mouse_row) {
                for r in 0..3 {
                    let k = REG_ROWS[row][r];
                    if k >= 0 {
                        bits[r] |= 1 << k;
                    }
                }
            }
            for r in 0..3 {
                self.p.reg_keys[r].store(bits[r], Relaxed);
            }
            // draw: regulator bodies, keys, strips, puck
            for (r, (name, keys)) in REGS.iter().enumerate() {
                let y = board.top() + row_h * (r as f32 + 0.5);
                let x0 = if flip { col_x(keys.len() - 1) - col_w * 0.5 } else { col_x(0) - col_w * 0.5 };
                let x1 = if flip { col_x(0) + col_w * 0.5 } else { col_x(keys.len() - 1) + col_w * 0.5 };
                pnt.rect_filled(Rect::from_min_max(Pos2::new(x0, y - row_h * 0.16), Pos2::new(x1, y + row_h * 0.16)), 4.0, Color32::from_rgb(28, 36, 58));
                pnt.text(Pos2::new(if flip { x1 - 4.0 } else { x0 + 4.0 }, y - row_h * 0.42), if flip { Align2::RIGHT_TOP } else { Align2::LEFT_TOP }, *name, FontId::proportional(11.0), Color32::from_rgba_unmultiplied(255, 230, 200, 150));
                let sounding = self.p.reg_sounding[r].load(Relaxed);
                for (k, off) in keys.iter().enumerate() {
                    let kr = key_rect(r, k);
                    let note = (tonic + *off as i32).clamp(0, 127) as u8;
                    let down = bits[r] & (1 << k) != 0;
                    let lit = sounding == note;
                    let ivory = if lit { YOURS } else if down { Color32::from_rgb(214, 200, 170) } else if hover_key == Some((r, k)) { Color32::from_rgb(250, 244, 226) } else { Color32::from_rgb(236, 226, 200) };
                    // key: a lever with a round touch at its end
                    let lever = Rect::from_center_size(kr.center(), Vec2::new(kr.width(), kr.height() * 0.42));
                    pnt.rect_filled(lever, kr.height() * 0.2, ivory);
                    let head = Pos2::new(if flip { kr.right() - kr.height() * 0.34 } else { kr.left() + kr.height() * 0.34 }, kr.center().y);
                    pnt.circle_filled(head, kr.height() * 0.42, ivory);
                    pnt.circle_stroke(head, kr.height() * 0.42, Stroke::new(1.0_f32, Color32::from_rgb(150, 130, 100)));
                    pnt.text(head, Align2::CENTER_CENTER, nm(note % 12), FontId::proportional((kr.height() * 0.36).clamp(10.0, 18.0)), Color32::from_rgb(60, 40, 25));
                }
            }
            for c in 0..5 {
                let sr_ = strip_rect(c);
                let down = typed.contains(&c) || self.reg_mouse_row == Some(c);
                let names: Vec<String> = (0..3).filter_map(|r| {
                    let k = REG_ROWS[c][r];
                    (k >= 0).then(|| nm(((tonic + REGS[r].1[k as usize] as i32).rem_euclid(12)) as u8))
                }).collect();
                let fill = if down { YOURS } else if hover_row == Some(c) { Color32::from_rgba_unmultiplied(255, 255, 255, 50) } else { Color32::from_rgba_unmultiplied(0, 0, 0, 70) };
                pnt.rect_filled(sr_, 5.0, fill);
                pnt.text(sr_.center(), Align2::CENTER_CENTER, format!("{} · {}", c + 1, names.join("/")), FontId::proportional(11.5), if down { Color32::BLACK } else { Color32::from_rgb(255, 235, 210) });
            }
            // drone puck
            let on = self.drone_running;
            pnt.circle_filled(puck_c, puck_r, Color32::from_rgb(232, 222, 196));
            pnt.circle_filled(puck_c, puck_r * 0.72, Color32::from_rgb(40, 34, 30));
            pnt.circle_filled(puck_c, puck_r * 0.5, if on { GOOD } else { Color32::from_rgb(220, 205, 170) });
            pnt.circle_filled(puck_c, puck_r * 0.2, Color32::from_rgb(40, 34, 30));
            pnt.text(puck_c + Vec2::new(0.0, puck_r + 4.0), Align2::CENTER_TOP, if on { "drones on" } else { "drones" }, FontId::proportional(11.0), Color32::from_rgb(255, 235, 210));
            if hover_puck {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            ctx.request_repaint();
        });
        if !open {
            self.regs_open = false;
        }
    }

    pub(super) fn pipe_picker(&mut self, ctx: &egui::Context) {
        if !self.pipe_picker {
            return;
        }
        let mut open = true;
        let mut pick = None;
        egui::Window::new("Choose your pipes").collapsible(false).resizable(false).open(&mut open).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            egui::Grid::new("pipes_grid").spacing([10.0, 10.0]).show(ui, |ui| {
                for (i, pp) in crate::pipes::PIPES.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(150.0, 172.0), Sense::click());
                    let sel = i == self.s.pipe_idx;
                    let bgc = if resp.hovered() { card_hi() } else { card_bg() };
                    ui.painter().rect_filled(r, 10.0, bgc);
                    if sel {
                        ui.painter().rect_stroke(r, 10.0, Stroke::new(2.5_f32, LIVE), StrokeKind::Inside);
                    }
                    let art = Rect::from_min_size(r.min + Vec2::new(15.0, 8.0), Vec2::new(120.0, 120.0));
                    ui.painter().rect_filled(art, 8.0, deep());
                    crate::pipe_art::draw(ui.painter(), art.shrink(6.0), i);
                    if let (Some(_), Some(pk)) = (Self::pipe_recording(i), Self::rec_pack(i)) {
                        let have = crate::packs::installed(&pk);
                        let tag = Rect::from_min_size(Pos2::new(art.right() - 50.0, art.top() + 4.0), Vec2::new(46.0, 16.0));
                        ui.painter().rect_filled(tag, 8.0, if have { GOOD } else { GOOD.gamma_multiply(0.55) });
                        ui.painter().text(tag.center(), Align2::CENTER_CENTER, if have { "REAL" } else { "⬇ REAL" }, FontId::proportional(10.0), Color32::BLACK);
                    }
                    ui.painter().text(Pos2::new(r.center().x, r.bottom() - 34.0), Align2::CENTER_CENTER, pp.name, FontId::proportional(12.5), fg());
                    let drones = pp.drones.iter().filter(|d| d.2).count();
                    let key = if matches!(pp.tonic % 12, 1 | 3 | 8 | 10) { theory::NOTE_FLAT[(pp.tonic % 12) as usize] } else { theory::NOTE_SHARP[(pp.tonic % 12) as usize] };
                    ui.painter().text(Pos2::new(r.center().x, r.bottom() - 16.0), Align2::CENTER_CENTER, format!("{key} · {drones} drone{}", if drones == 1 { "" } else { "s" }), FontId::proportional(11.0), text_dim());
                    let tip = match Self::pipe_recording(i) {
                        Some((what, who)) => format!("{}\n\nREAL: recorded {what} — {who}.", pp.note),
                        None => format!("{}\n\nModelled: no free recording of this pipe exists to ship.", pp.note),
                    };
                    if resp.on_hover_text(tip).clicked() {
                        pick = Some(i);
                    }
                    if i % 4 == 3 {
                        ui.end_row();
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new("REAL = recorded from a real set of pipes (⬇ = not downloaded yet; pick it and click Recorded).  The rest are modelled: no free recording of them exists to ship.").size(11.5).color(text_dim()));
        });
        if let Some(i) = pick {
            self.select_pipe(i);
            self.pipe_picker = false;
        } else if !open {
            self.pipe_picker = false;
        }
    }
}
