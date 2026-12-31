// Noodle — the panels and the Synth view's rack: effects, controller, wind, arpeggiator, drums, looper.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

impl App {
    /// The effects as they stand: reverb, chorus, delay, repeats, filter, resonance, drive, delay time.
    pub(super) fn fx_now(&self) -> [f32; 8] {
        let p = &self.p;
        [p.reverb.get(), p.chorus.get(), p.delay_mix.get(), p.delay_fb.get(), p.cutoff.get(), p.resonance.get(), p.drive.get(), p.delay_time.load(Relaxed) as f32]
    }

    pub(super) fn fx_set(&self, f: [f32; 8]) {
        let p = &self.p;
        p.reverb.set(f[0]);
        p.chorus.set(f[1]);
        p.delay_mix.set(f[2]);
        p.delay_fb.set(f[3]);
        p.cutoff.set(f[4]);
        p.resonance.set(f[5]);
        p.drive.set(f[6]);
        p.delay_time.store(f[7] as u8, Relaxed);
    }

    /// Every knob back to how Noodle starts: volumes, filter, resonance, drive, the effects
    /// (both the Synth view's and your instruments'), the Shape sliders, the pedals, and Flex,
    /// Orb, Grains and Tape off. For knobs a controller turned and left turned. Your sounds,
    /// grooves, tunes and knob bindings stay.
    pub(super) fn reset_knobs(&mut self) {
        let d = crate::settings::Settings::default();
        self.s.pull_from(&self.p);
        let s = &mut self.s;
        s.master = d.master;
        s.layer_vol = d.layer_vol;
        s.reverb = d.reverb;
        s.chorus = d.chorus;
        s.delay_mix = d.delay_mix;
        s.delay_fb = d.delay_fb;
        s.delay_time = d.delay_time;
        s.cutoff = d.cutoff;
        s.resonance = d.resonance;
        s.drive = d.drive;
        s.arp_gate = d.arp_gate;
        s.swing = d.swing;
        s.drum_vol = d.drum_vol;
        s.bass_vol = d.bass_vol;
        s.bass_knobs = d.bass_knobs;
        s.mix_synth = d.mix_synth;
        s.pump = d.pump;
        s.acc_vol = d.acc_vol;
        s.tape_on = d.tape_on;
        s.tape_knobs = d.tape_knobs;
        s.tape_cozy = d.tape_cozy;
        s.drum_filter = d.drum_filter;
        s.shape = d.shape.clone();
        s.pedal_amt = d.pedal_amt;
        s.flex_on = d.flex_on;
        s.orb_on = d.orb_on;
        s.gran_on = d.gran_on;
        s.gran = d.gran;
        s.porta = d.porta;
        s.fx_synth = None;
        s.fx_trad = None;
        s.eq = [0.0; 5];
        self.s.push_to(&self.p);
        let p = &self.p;
        for a in [&p.squash, &p.fold, &p.crush, &p.flanger] {
            a.set(0.0);
        }
        self.shape_apply();
        let _ = self.tx.send(Cmd::Panic);
        self.notice("Knobs and effects back to how Noodle starts".into(), GOOD, 3.0);
    }

    /// Going between the Synth view and your instruments: each keeps its own effects.
    pub(super) fn fx_switch(&mut self, to_synth: bool) {
        let now = self.fx_now();
        if to_synth {
            self.s.fx_trad = Some(now);
            self.fx_set(self.s.fx_synth.unwrap_or(now));
        } else {
            self.s.fx_synth = Some(now);
            self.fx_set(self.s.fx_trad.unwrap_or(Self::FX_CLEAN));
        }
    }

    // ---------- module cards ----------
    pub(super) fn rack_device(&mut self, ui: &mut egui::Ui, id: u8) {
        let prev = POP_DEV.with(|d| d.replace(Some(id)));
        self.rack_device_draw(ui, id);
        POP_DEV.with(|d| d.set(prev));
        if let Some(r) = POP_REQ.with(|q| q.take()) {
            if self.pocket_now {
                // on the phone: the tracker has its own tab; anything else gets a page of its own
                if r == 7 {
                    self.s.pocket_tab = 14;
                } else {
                    self.s.pocket_solo = r;
                }
            } else if r == 7 {
                self.s.trk_window = true;
            } else if !self.s.popped.contains(&r) {
                self.s.popped.push(r);
            }
        }
    }

    /// Rack devices popped out (↗), each in a window of its own; closing one puts it back.
    pub(super) fn popped_windows(&mut self, ctx: &egui::Context) {
        if self.pocket_now || self.s.popped.is_empty() {
            return;
        }
        for id in self.s.popped.clone() {
            let name = POP_NAMES.with(|n| n.borrow().get(&id).cloned()).unwrap_or_else(|| "Device".into());
            let title = name.split_whitespace().map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_string() + &c.as_str().to_lowercase()).unwrap_or_default() }).collect::<Vec<_>>().join(" ");
            let vb = egui::ViewportBuilder::default().with_title(format!("Noodle — {title}")).with_inner_size([940.0, 440.0]).with_min_inner_size([420.0, 200.0]);
            let mut close = false;
            ctx.show_viewport_immediate(egui::ViewportId::from_hash_of(("noodle_dev", id)), vb, |ctx, class| {
                let mut body = |ui: &mut egui::Ui| {
                    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                        let was = RACK.with(|r| r.replace(true));
                        POP_IN_WINDOW.with(|w| w.set(true));
                        let prev = POP_DEV.with(|d| d.replace(Some(id)));
                        self.rack_device_draw(ui, id);
                        POP_DEV.with(|d| d.set(prev));
                        POP_IN_WINDOW.with(|w| w.set(false));
                        RACK.with(|r| r.set(was));
                    });
                };
                if class == egui::ViewportClass::Embedded {
                    let mut open = true;
                    egui::Window::new(title.clone()).id(egui::Id::new(("dev_win", id))).open(&mut open).default_size([700.0, 320.0]).show(ctx, |ui| body(ui));
                    close = !open;
                } else {
                    egui::CentralPanel::default().frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin::same(8))).show(ctx, |ui| body(ui));
                    close = ctx.input(|i| i.viewport().close_requested());
                }
            });
            if close {
                self.s.popped.retain(|x| *x != id);
            }
        }
    }

    pub(super) fn rack_device_draw(&mut self, ui: &mut egui::Ui, id: u8) {
        match id {
            9 => self.synth_device(ui),
            0 => self.fx_card(ui),
            1 => self.wind_card(ui),
            2 => self.loop_card(ui),
            3 => self.drum_card(ui),
            6 => self.xy_card(ui),
            7 => self.tracker_card(ui),
            8 => self.tape_card(ui),
            10 => self.stylo_card(ui),
            11 => {
                self.groove_card(ui);
                self.punch_card(ui);
            }
            12 => self.bass_card(ui),
            13 => self.pads_card(ui),
            14 => self.grain_card(ui),
            15 => self.orb_card(ui),
            16 => self.live_card(ui),
            17 => self.flex_card(ui),
            19 => self.deck_card(ui),
            20 => self.mixer_card(ui),
            21 => self.ctl_card(ui),
            18 => {
                card_h(ui, "TOMBOLA", 900.0, 300.0, |ui| self.tombola_view(ui, false));
            }
            _ => self.arp_card(ui),
        }
    }

    /// The Synth view's rack: the synth across the top, then the smaller devices side by side
    /// in pairs (half-rack units), so nothing sits in a wide empty plate.
    pub(super) fn rack_body(&mut self, ui: &mut egui::Ui, ids: Vec<u8>, full: f32) {
        // devices popped out into their own windows: not in the rack, a button to bring each back
        let ids: Vec<u8> = ids.into_iter().filter(|i| !self.s.popped.contains(i)).collect();
        if !self.s.popped.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("In their own windows:").size(11.5).color(text_dim()));
                for id in self.s.popped.clone() {
                    let name = POP_NAMES.with(|n| n.borrow().get(&id).cloned()).unwrap_or_else(|| format!("Device {id}"));
                    if ui.small_button(format!("↙ {name}")).on_hover_text("Put it back in the rack").clicked() {
                        self.s.popped.retain(|x| *x != id);
                    }
                }
            });
        }
        let gap = 6.0;
        let half = (full - gap) / 2.0;
        // a bigger rack: text and buttons grow with the knobs
        let k = KNOB_SCALE.with(|k| k.get());
        let fk = k.powf(0.8);
        let st = ui.style_mut();
        for f in st.text_styles.values_mut() {
            f.size *= fk;
        }
        st.spacing.interact_size *= fk;
        st.spacing.button_padding *= fk;
        st.spacing.item_spacing.x *= fk;
        self.four_strip(ui);
        ui.add_space(gap);
        let w = ui.scope(|ui| self.rack_device(ui, 9)).response.rect.width();
        if w > full + 1.0 && std::env::var_os("NOODLE_LAYOUT_CHECK").is_some() {
            eprintln!("LAYOUT: the synth needs {w:.0}, the rack is {full:.0}");
        }
        if full < 900.0 {
            for id in ids {
                let w = ui.scope(|ui| self.rack_device(ui, id)).response.rect.width();
                if w > full + 1.0 && std::env::var_os("NOODLE_LAYOUT_CHECK").is_some() {
                    eprintln!("LAYOUT: rack device {id} needs {w:.0}, the rack is {full:.0}");
                }
            }
            return;
        }
        // devices go in pairs; one that didn't fit in half the width last time it was tried
        // gets the full width (and the next one with it) until the window is wide enough
        let need = |ui: &egui::Ui, id: u8| ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::new(("rack_need", id)))).unwrap_or(0.0);
        let rows = rack_rows(&ids, |id| if WIDE.contains(&id) { f32::MAX } else { need(ui, id) }, half);
        for (i, pair) in rows.iter().enumerate() {
            if pair.len() == 1 && (WIDE.contains(&pair[0]) || need(ui, pair[0]) > half + 1.0) {
                let w = ui.scope(|ui| self.rack_device(ui, pair[0])).response.rect.width();
                if w > full + 1.0 && std::env::var_os("NOODLE_LAYOUT_CHECK").is_some() {
                    // too wide even for a row of its own: it runs off the rack
                    eprintln!("LAYOUT: rack device {} needs {w:.0}, the rack is {full:.0}", pair[0]);
                }
                ui.add_space(3.0);
                continue;
            }
            // both halves of a row as tall as the taller one (its height from the last frame)
            let hid = egui::Id::new(("rack_row_h", i));
            let row_h = ui.ctx().data(|d| d.get_temp::<f32>(hid)).unwrap_or(0.0);
            let mut nat: f32 = 0.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for id in pair {
                    ui.allocate_ui_with_layout(Vec2::new(half, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(half);
                        RACK_MIN_H.with(|h| h.set(row_h));
                        self.rack_device(ui, *id);
                        RACK_MIN_H.with(|h| h.set(0.0));
                        let w = ui.min_rect().width();
                        let nid = egui::Id::new(("rack_need", *id));
                        if ui.ctx().data(|d| d.get_temp::<f32>(nid)) != Some(w) {
                            ui.ctx().data_mut(|d| d.insert_temp(nid, w));
                            if w > half + 1.0 {
                                ui.ctx().request_repaint();
                            }
                        }
                        nat = nat.max(RACK_NAT_H.with(|h| h.get()));
                    });
                }
            });
            if (nat - row_h).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(hid, nat));
                ui.ctx().request_repaint();
            }
            ui.add_space(3.0);
        }
    }

    pub(super) fn modules(&mut self, ui: &mut egui::Ui) {
        // the cards in order; each row takes as many as fit the window (widths from the last
        // frame), so a narrow window gets a second row instead of cards running off the edge
        let mut ids: Vec<u8> = vec![0];
        if self.wind_active {
            ids.push(1);
        }
        // trad up front: drums and the arpeggiator live on the Synth view, drones on the Keyboard one
        let synth = self.s.play_view == 5;
        // on the Synth view the XY pad pairs with the effects, drums with the arpeggiator
        if synth {
            // the Synth view, in the order you build a groove: the transport, the drums, the
            // parts that play along (arpeggiator, looper), the sound's effects, then the toys.
            // Pairs are devices of about the same height, so no half-row stands empty.
            ids.clear();
            for (on, id) in [
                (self.s.show_live, 16u8),
                (self.s.show_groove, 11u8),
                (self.s.show_drums, 3),
                (self.s.show_bass, 12),
                (self.s.show_pads, 13),
                (self.s.show_arp, 4),
                (self.s.show_loop, 2),
                (true, 0),
                (self.s.show_grain, 14),
                (self.s.show_orb, 15),
                (self.s.show_flex, 17),
                (self.s.show_tombola, 18),
                (self.s.show_deck, 19),
                (self.s.show_mixer, 20),
                (self.s.show_ctl, 21),
                (self.s.show_tape, 8),
                (self.s.show_xy, 6),
                (self.s.show_stylo, 10),
                (self.s.show_tracker, 7),
            ] {
                if on {
                    ids.push(id);
                }
            }
            if self.wind_active {
                ids.push(1);
            }
        } else {
            for (on, id) in [(self.s.show_live, 16u8), (self.s.show_grain, 14), (self.s.show_orb, 15), (self.s.show_flex, 17), (self.s.show_loop, 2), (self.s.show_drone, 5)] {
                if on {
                    ids.push(id);
                }
            }
        }
        if synth {
            // the Synth view: a rack, one device above the other — the synth itself on top
            RACK.with(|r| r.set(true));
            ui.spacing_mut().item_spacing.y = 3.0;
            // like a studio rack: the synth across the top, then the smaller devices side by
            // side in pairs (half-rack units), so nothing sits in a wide empty plate
            let avail = ui.available_width();
            let full = avail.min(2100.0);
            // the knobs grow with the window, so a big screen gets a big rack, not a small
            // one floating in empty space
            // the scale is what fills the window's height, found over a few frames (capped by
            // the width, so nothing runs off the side)
            let avail_h = ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::new("rack_avail_h"))).unwrap_or(800.0);
            let kid = egui::Id::new("rack_k");
            let kw = (full / 850.0).clamp(1.0, 2.0);
            let k = ui.ctx().data(|d| d.get_temp::<f32>(kid)).unwrap_or(1.0).clamp(1.0, kw);
            KNOB_SCALE.with(|c| c.set(k));
            let pad = ((avail - full) / 2.0).max(0.0);
            let used = ui
                .horizontal_top(|ui| {
                    ui.add_space(pad);
                    ui.vertical(|ui| {
                        ui.set_width(full);
                        self.rack_body(ui, ids, full);
                    })
                    .response
                    .rect
                    .height()
                })
                .inner;
            KNOB_SCALE.with(|c| c.set(1.0));
            let ratio = avail_h * 0.97 / used.max(50.0);
            let nk = (k * ratio.powf(0.6)).clamp(1.0, kw);
            if (ratio - 1.0).abs() > 0.04 && (nk - k).abs() > 0.01 {
                ui.ctx().data_mut(|d| d.insert_temp(kid, nk));
                ui.ctx().request_repaint();
            }
            RACK.with(|r| r.set(false));
            return;
        }
        let gap = ui.spacing().item_spacing.x;
        let avail = ui.available_width();
        let mut rows: Vec<Vec<u8>> = vec![Vec::new()];
        let mut x = 0.0;
        for id in ids {
            let w = self.card_w[id as usize].max(120.0);
            if x > 0.0 && x + w > avail {
                rows.push(Vec::new());
                x = 0.0;
            }
            rows.last_mut().unwrap().push(id);
            x += w + gap;
        }
        // one card to a row: stretch them all to the rail's width, so there's no ragged edge
        // of empty space beside them
        let single = rows.iter().all(|r| r.len() <= 1);
        CARD_FILL.with(|c| c.set(if single { (avail - 22.0).max(0.0) } else { 0.0 }));
        for row in rows {
            ui.horizontal_top(|ui| {
                for id in row {
                    let x0 = ui.cursor().min.x;
                    match id {
                        0 if self.s.layout == 1 => self.minilab_card(ui),
                        0 => self.fx_card(ui),
                        1 => self.wind_card(ui),
                        2 => self.loop_card(ui),
                        3 => self.drum_card(ui),
                        4 => self.arp_card(ui),
                        14 => self.grain_card(ui),
                        15 => self.orb_card(ui),
                        16 => self.live_card(ui),
                        17 => self.flex_card(ui),
                        _ => self.drone_card(ui),
                    }
                    let w = ui.cursor().min.x - x0 - gap;
                    // remember the card's own width, not the stretched one, so the rows are
                    // still worked out from what each card needs
                    if !single && w > 10.0 && (w - self.card_w[id as usize]).abs() > 1.0 {
                        self.card_w[id as usize] = w;
                        ui.ctx().request_repaint();
                    }
                }
            });
        }
        CARD_FILL.with(|c| c.set(0.0));
    }

    pub(super) fn fx_card(&mut self, ui: &mut egui::Ui) {
        let p = self.p.clone();
        let patch = self.preset_name(self.s.main);
        card(ui, if rack() { "EFFECTS" } else { "SOUND" }, 262.0, |ui| {
            let _ = &patch;
            let one_row = rack();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let mut v = p.reverb.get();
                if knob(ui, "Reverb", &mut v, 0.35, GOOD, pct) {
                    p.reverb.set(v)
                }
                let mut v = p.chorus.get();
                if knob(ui, "Chorus", &mut v, 0.0, GOOD, pct) {
                    p.chorus.set(v)
                }
                let mut v = p.delay_mix.get();
                if knob(ui, "Delay", &mut v, 0.0, ARP, pct) {
                    p.delay_mix.set(v)
                }
                let mut v = p.delay_fb.get();
                if knob(ui, "Repeats", &mut v, 0.35, ARP, pct) {
                    p.delay_fb.set(v)
                }
                if !one_row {
                    ui.end_row();
                }
                let mut v = p.cutoff.get();
                if knob(ui, "Filter", &mut v, 1.0, LIVE, |v| if v > 0.995 { "open".into() } else { format!("{:.0} Hz", 40.0 * 500f32.powf(v)) }) {
                    p.cutoff.set(v)
                }
                let mut v = p.resonance.get();
                if knob(ui, "Reso", &mut v, 0.1, LIVE, pct) {
                    p.resonance.set(v)
                }
                let mut v = p.drive.get();
                if knob(ui, "Drive", &mut v, 0.0, BAD, pct) {
                    p.drive.set(v)
                }
                let mut v = p.master.get();
                if knob(ui, "Volume", &mut v, 0.8, fg(), pct) {
                    p.master.set(v)
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Delay time").size(11.0).color(text_dim()));
                let mut dt = p.delay_time.load(Relaxed) as usize;
                for (i, (n, _)) in DELAY_TIMES.iter().enumerate() {
                    if ui.selectable_label(dt == i, RichText::new(*n).size(11.0)).on_hover_text("How long between echoes").clicked() {
                        dt = i;
                    }
                }
                p.delay_time.store(dt as u8, Relaxed);
                ui.separator();
                if ui.button("↺ Clean").on_hover_text("Effects off: a little reverb, the filter open, no drive, no delay").clicked() {
                    self.fx_set(Self::FX_CLEAN);
                }
            });
            ui.label(RichText::new(if self.s.play_view == 5 { "The Synth view's own effects, on the instrument only — the drums have their own level and filter." } else { "Your instruments' effects: the Synth view keeps its own." }).size(10.5).color(text_dim()));
        });
    }

    /// Controller-shaped panel laid out like the MiniLab 3's top surface so every
    /// knob, fader, pad and strip sits where it is on the hardware.
    pub(super) fn minilab_card(&mut self, ui: &mut egui::Ui) {
        let p = self.p.clone();
        let now = now_s(&self.t0);
        let mapped = self.ml3_active;
        let last = (0..128usize).max_by(|a, b| self.cc_seen[*a].partial_cmp(&self.cc_seen[*b]).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(0);
        let heard = if self.cc_seen[last] > 0.0 {
            let t = p.cc_map[last].load(Relaxed);
            let to = if t == target::NONE { "not mapped".to_string() } else { format!("→ {}", target::name(t)) };
            format!("  ·  last knob: CC {} = {} {}", last, self.cc_vals[last], to)
        } else {
            "  ·  no knob/fader messages received yet".to_string()
        };
        let title_s = if mapped { format!("MINILAB 3  ·  mapped 1:1{heard}") } else { format!("MINILAB 3 LAYOUT  ·  not detected (Controller: MiniLab 3 to force){heard}") };
        let title = title_s.as_str();
        let cur_name = self.preset_name(self.s.main);
        let cat = match self.category {
            None => "All sounds".to_string(),
            Some(99) => "Favourites".to_string(),
            Some(f) => GM_FAMILIES[f].to_string(),
        };
        let mut browse = 0i32;
        let mut pad_press: Option<(u8, bool)> = None;
        card_h(ui, title, 610.0, 196.0, |ui| {
            let (area, _) = ui.allocate_exact_size(Vec2::new(610.0, 176.0), Sense::hover());
            let o = area.min;
            let painter = ui.painter().clone();
            let hot = |cc: u8| {
                let daw = MINILAB3_MAP.iter().position(|(c, _)| *c == cc).map(|i| MINILAB3_DAW_MAP[i].0);
                now - self.cc_seen[cc as usize] < 0.5 || daw.is_some_and(|d| now - self.cc_seen[d as usize] < 0.5)
            };
            // --- left column: shift/hold, oct, touch strips
            let btn = |r: Rect, label: &str, lit: bool| {
                painter.rect_filled(r, 4.0, if lit { fg() } else { card_hi() });
                painter.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(10.5), if lit { Color32::BLACK } else { text_dim() });
            };
            btn(Rect::from_min_size(o + Vec2::new(0.0, 0.0), Vec2::new(40.0, 18.0)), "Shift", hot(9) && self.cc_vals[9] > 0);
            btn(Rect::from_min_size(o + Vec2::new(46.0, 0.0), Vec2::new(40.0, 18.0)), "Hold", false);
            btn(Rect::from_min_size(o + Vec2::new(0.0, 24.0), Vec2::new(40.0, 18.0)), "Oct −", false);
            btn(Rect::from_min_size(o + Vec2::new(46.0, 24.0), Vec2::new(40.0, 18.0)), "Oct +", false);
            let strip_l = Rect::from_min_size(o + Vec2::new(6.0, 50.0), Vec2::new(28.0, 120.0));
            let strip_r = Rect::from_min_size(o + Vec2::new(52.0, 50.0), Vec2::new(28.0, 120.0));
            for r in [strip_l, strip_r] {
                painter.rect_filled(r, 5.0, gray(38));
            }
            let by = strip_l.center().y - (self.bend as f32 / 8192.0) * (strip_l.height() / 2.0 - 6.0);
            painter.rect_filled(Rect::from_center_size(Pos2::new(strip_l.center().x, by), Vec2::new(24.0, 6.0)), 2.0, if self.bend != 0 { LIVE } else { gray(140) });
            let mv = self.cc_vals[1] as f32 / 127.0;
            painter.rect_filled(Rect::from_min_max(Pos2::new(strip_r.left(), strip_r.bottom() - mv * strip_r.height()), strip_r.max), 5.0, ARP.gamma_multiply(0.8));
            painter.text(strip_l.center_bottom() + Vec2::new(0.0, -8.0), Align2::CENTER_CENTER, "bend", FontId::proportional(9.5), text_dim());
            painter.text(strip_r.center_bottom() + Vec2::new(0.0, -8.0), Align2::CENTER_CENTER, "mod", FontId::proportional(9.5), fg());
            // --- display + main encoder
            let disp = Rect::from_min_size(o + Vec2::new(98.0, 0.0), Vec2::new(84.0, 118.0));
            painter.rect_filled(disp, 6.0, Color32::from_rgb(8, 9, 11));
            let screen = Rect::from_min_size(disp.min + Vec2::new(6.0, 6.0), Vec2::new(72.0, 46.0));
            painter.rect_filled(screen, 3.0, Color32::from_rgb(18, 22, 28));
            let (mut l1, mut l2) = (String::new(), String::new());
            for w in cur_name.split_whitespace() {
                if l2.is_empty() && l1.chars().count() + w.chars().count() < 12 {
                    if !l1.is_empty() {
                        l1.push(' ');
                    }
                    l1.push_str(w);
                } else {
                    if !l2.is_empty() {
                        l2.push(' ');
                    }
                    l2.push_str(w);
                }
            }
            let l2: String = l2.chars().take(13).collect();
            let (l1, l2) = (l1.as_str(), l2.as_str());
            painter.text(screen.min + Vec2::new(4.0, 4.0), Align2::LEFT_TOP, cat.chars().take(12).collect::<String>(), FontId::proportional(8.5), text_dim());
            painter.text(screen.min + Vec2::new(4.0, 17.0), Align2::LEFT_TOP, l1.trim(), FontId::proportional(11.0), Color32::WHITE);
            painter.text(screen.min + Vec2::new(4.0, 30.0), Align2::LEFT_TOP, l2.trim(), FontId::proportional(11.0), Color32::WHITE);
            let enc_c = Pos2::new(disp.center().x, disp.bottom() - 32.0);
            let enc_r = Rect::from_center_size(enc_c, Vec2::splat(44.0));
            let enc = ui.interact(enc_r, ui.id().with("ml3enc"), Sense::click_and_drag());
            painter.circle_filled(enc_c, 18.0, if hot(114) || hot(112) || enc.hovered() { gray(70) } else { gray(40) });
            painter.circle_stroke(enc_c, 18.0, Stroke::new(1.0_f32, gray(90)));
            if enc.dragged() {
                let d = enc.drag_delta();
                let acc = ui.data_mut(|m| {
                    let a = m.get_temp_mut_or_default::<f32>(ui.id().with("ml3acc"));
                    *a += d.x - d.y;
                    let steps = (*a / 24.0).trunc();
                    *a -= steps * 24.0;
                    steps as i32
                });
                browse += acc;
            }
            let sc = if enc.hovered() { ui.input(|i| i.raw_scroll_delta.y) } else { 0.0 };
            if sc.abs() > 0.5 {
                browse += if sc > 0.0 { -1 } else { 1 };
            }
            enc.on_hover_text("Main encoder: browse sounds (Shift + turn on the hardware = category)");
            // --- 8 knobs, 2 rows of 4
            for (i, cc) in ML3_KNOBS.iter().enumerate() {
                let t = p.cc_map[*cc as usize].load(Relaxed);
                let t = if t == target::NONE { MINILAB3_MAP[i].1 } else { t };
                let x = 192.0 + (i % 4) as f32 * 58.0;
                let y = (i / 4) as f32 * 60.0;
                let r = Rect::from_min_size(o + Vec2::new(x, y), Vec2::new(56.0, 62.0));
                if hot(*cc) {
                    painter.circle_filled(r.center_top() + Vec2::new(0.0, 24.0), 23.0, LIVE.gamma_multiply(0.25));
                }
                ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                    let mut v = tget(&p, t);
                    let col = match t {
                        target::FILTER | target::RESO => LIVE,
                        target::DRIVE => BAD,
                        target::DELAY | target::REPEATS | target::ARP_GATE => ARP,
                        _ => GOOD,
                    };
                    if knob(ui, target::name(t), &mut v, tget(&Params::new(), t), col, pct) {
                        tset(&p, t, v);
                    }
                });
            }
            // --- 4 faders
            for (i, cc) in ML3_FADERS.iter().enumerate() {
                let t = MINILAB3_MAP[8 + i].1;
                let r = Rect::from_min_size(o + Vec2::new(434.0 + i as f32 * 42.0, 0.0), Vec2::new(36.0, 120.0));
                ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                    let mut v = tget(&p, t);
                    if fader(ui, target::name(t), &mut v, GOOD, hot(*cc)) {
                        tset(&p, t, v);
                    }
                });
            }
            // --- 8 pads under the knobs/faders
            for i in 0..8usize {
                let r = Rect::from_min_size(o + Vec2::new(98.0 + i as f32 * 63.0, 128.0), Vec2::new(55.0, 44.0));
                let resp = ui.interact(r, ui.id().with(("ml3pad", i)), Sense::click_and_drag());
                let age = (now - self.pad_hit[i]) as f32;
                let glow = (1.0 - age / 0.35).clamp(0.0, 1.0);
                painter.rect_filled(r, 6.0, Color32::from_rgb(14, 15, 18));
                painter.rect_stroke(r, 6.0, Stroke::new(2.0 + 2.0 * glow, YOURS.gamma_multiply(0.35 + 0.65 * glow)), StrokeKind::Inside);
                if glow > 0.0 {
                    painter.rect_filled(r.shrink(3.0), 5.0, YOURS.gamma_multiply(0.5 * glow));
                }
                painter.text(r.center_bottom() + Vec2::new(0.0, -8.0), Align2::CENTER_CENTER, format!("{}", i + 1), FontId::proportional(10.0), text_dim());
                if resp.drag_started() || resp.is_pointer_button_down_on() && !resp.dragged() && resp.clicked() {
                    pad_press = Some((i as u8, true));
                }
                if resp.drag_stopped() {
                    pad_press = Some((i as u8, false));
                }
                resp.on_hover_text("Pad: drum hit (pads send notes on channel 10)");
            }
        });
        if browse != 0 {
            self.step_preset(false, browse.signum());
        }
        if let Some((i, on)) = pad_press {
            let note = 36 + i;
            let _ = self.tx.send(Cmd::Midi(if on { [0x99, note, 110] } else { [0x89, note, 0] }));
        }
    }

    pub(super) fn wind_card(&mut self, ui: &mut egui::Ui) {
        let p = self.p.clone();
        let title = if self.wind_name.is_empty() { "WIND".to_string() } else { format!("WIND · {}", midi_short(&self.wind_name)) };
        card(ui, &title, 250.0, |ui| {
            ui.horizontal_top(|ui| {
                // breath meter
                let (r, _) = ui.allocate_exact_size(Vec2::new(30.0, 150.0), Sense::hover());
                let pnt = ui.painter();
                pnt.rect_filled(r, 6.0, gray(35));
                let b = p.breath_val.get().clamp(0.0, 1.0);
                let fill = Rect::from_min_max(Pos2::new(r.left(), r.bottom() - b * r.height()), r.max);
                pnt.rect_filled(fill, 6.0, ARP.lerp_to_gamma(LIVE, b));
                pnt.text(r.center_bottom() + Vec2::new(0.0, -8.0), Align2::CENTER_CENTER, "air", FontId::proportional(10.0), fg());
                ui.vertical(|ui| {
                    let names: [(u8, &str); 5] = [(0, "Auto"), (2, "CC2 Breath"), (11, "CC11 Expression"), (7, "CC7 Volume"), (200, "Aftertouch")];
                    let mut src = p.breath_src.load(Relaxed);
                    let locked = p.breath_locked.load(Relaxed);
                    let cur = names.iter().find(|n| n.0 == src).map(|n| n.1).unwrap_or("Auto");
                    let label = if src == 0 && locked != 0 {
                        format!("Auto → {}", names.iter().find(|n| n.0 == locked).map(|n| n.1).unwrap_or("?"))
                    } else {
                        cur.to_string()
                    };
                    egui::ComboBox::from_id_salt("breath_src").selected_text(label).width(170.0).show_ui(ui, |ui| {
                        for (id, n) in names {
                            ui.selectable_value(&mut src, id, n);
                        }
                    });
                    p.breath_src.store(src, Relaxed);
                    ui.horizontal(|ui| {
                        let mut c = p.breath_curve.get();
                        if knob(ui, "Response", &mut c, 0.5, ARP, |v| if v < 0.4 { "soft".into() } else if v > 0.6 { "hard".into() } else { "linear".into() }) {
                            p.breath_curve.set(c);
                        }
                        let mut f = p.breath_filter.get();
                        if knob(ui, "Air→Filter", &mut f, 0.3, LIVE, pct) {
                            p.breath_filter.set(f);
                        }
                    });
                    ui.label(RichText::new("Breath drives expression; blowing harder also opens the filter.").size(10.5).color(text_dim()));
                    ui.label(RichText::new("Aerophone: MIDI CONTROL on, 'MIDI Ctrl Sound' Off to silence its own sounds.").size(10.5).color(text_dim()));
                });
            });
        });
    }

    pub(super) fn arp_card(&mut self, ui: &mut egui::Ui) {
        let p = self.p.clone();
        card(ui, "ARPEGGIATOR", 190.0, |ui| {
            if rack() {
                let fk = knob_k().powf(0.8);
                for (_, f) in ui.style_mut().text_styles.iter_mut() {
                    f.size *= 1.18;
                }
                ui.spacing_mut().button_padding *= 1.3 * fk;
            }
            ui.horizontal(|ui| {
                let on = p.arp_on.load(Relaxed);
                if big_toggle(ui, on, if on { "ARP ON" } else { "ARP OFF" }, ARP, Vec2::new(90.0, 30.0)).on_hover_text("Switch the arpeggiator on: hold a chord and it plays the notes one by one").clicked() {
                    p.arp_on.store(!on, Relaxed);
                }
                let mut latch = p.arp_latch.load(Relaxed);
                if ui.checkbox(&mut latch, "Latch").on_hover_text("Keeps playing after you let go").changed() {
                    p.arp_latch.store(latch, Relaxed);
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                let mut m = p.arp_mode.load(Relaxed) as usize;
                for (i, n) in ARP_MODES.iter().enumerate() {
                    if ui.selectable_label(m == i, RichText::new(*n).size(if rack() { 14.0 } else { 11.5 })).on_hover_text("The order the notes go in").clicked() {
                        m = i;
                    }
                }
                p.arp_mode.store(m as u8, Relaxed);
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                let mut how = p.arp_notes.load(Relaxed);
                let sc = SCALES[self.s.scale_idx.min(SCALES.len() - 1)].name;
                let mode_name = if self.scale_on { format!("{} {}", ROOTS[self.s.scale_root].0, sc) } else { "a scale".to_string() };
                for (i, n, tip) in [
                    (0u8, "Keys held", "Plays exactly the keys you hold: the classic arp".to_string()),
                    (1, "Mode chord", format!("Each key you hold becomes its chord in {mode_name} (1-3-5, the scale's own 3rd and 5th)")),
                    (2, "Mode run", format!("Each key you hold runs up {mode_name} for an octave")),
                ] {
                    if ui.selectable_label(how == i, RichText::new(n).size(if rack() { 14.0 } else { 11.5 })).on_hover_text(tip).clicked() {
                        how = i;
                    }
                }
                p.arp_notes.store(how, Relaxed);
                if how != 0 && !self.scale_on {
                    ui.label(RichText::new("← turn Scale on (View bar) to pick the mode").size(10.5).color(YOURS));
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                let mut r = p.arp_rate.load(Relaxed) as usize;
                for (i, (n, _)) in ARP_RATES.iter().enumerate() {
                    if ui.selectable_label(r == i, RichText::new(*n).size(if rack() { 14.0 } else { 11.5 })).on_hover_text("How fast the notes go").clicked() {
                        r = i;
                    }
                }
                p.arp_rate.store(r as u8, Relaxed);
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Oct").size(if rack() { 14.0 } else { 11.5 }).color(text_dim()));
                let mut o = p.arp_oct.load(Relaxed);
                for i in 1..=4u8 {
                    if ui.selectable_label(o == i, RichText::new(i.to_string()).size(if rack() { 14.0 } else { 11.5 })).on_hover_text("How many octaves the pattern climbs").clicked() {
                        o = i;
                    }
                }
                p.arp_oct.store(o, Relaxed);
                let mut g = p.arp_gate.get();
                if knob(ui, "Gate", &mut g, 0.6, ARP, pct) {
                    p.arp_gate.set(g.max(0.05));
                }
            });
            // one key held, nothing to climb: the arp can only repeat that note — say why
            let live = self.held[0].iter().filter(|&&v| v > 0).count();
            if p.arp_on.load(Relaxed) && live == 1 && p.arp_oct.load(Relaxed) == 1 && p.arp_notes.load(Relaxed) == 0 && p.arp_mode.load(Relaxed) != 4 {
                ui.label(
                    RichText::new("One key with Oct 1 just repeats that note: pick Oct 2–4 to climb octaves, Mode chord/run to arpeggiate the scale from it, or hold more keys.")
                        .size(11.5)
                        .color(Color32::from_rgb(0xff, 0xc8, 0x60)),
                );
            }
        });
    }

    /// Tap tempo: three or more taps within a couple of seconds set the BPM.
    pub(super) fn tap_tempo(&mut self) {
        let t = now_s(&self.t0);
        self.taps.retain(|x| t - x < 2.5);
        self.taps.push(t);
        if self.taps.len() >= 3 {
            let d = (self.taps[self.taps.len() - 1] - self.taps[0]) / (self.taps.len() - 1) as f64;
            self.p.bpm.set((60.0 / d).clamp(40.0, 260.0) as f32);
        }
    }

    /// The drum machine's tempo display: drag it up/down or scroll to change, double-click
    /// for 120, ◀ ▶ nudge by one, TAP to tap it in. The same tempo as the header's.
    pub(super) fn bpm_lcd(&mut self, ui: &mut egui::Ui) {
        let k = knob_k().powf(0.8);
        let p = self.p.clone();
        let mut bpm = p.bpm.get();
        if ui.small_button("◀").on_hover_text("Slower").clicked() {
            bpm = (bpm.round() - 1.0).max(40.0);
        }
        let (r, resp) = ui.allocate_exact_size(Vec2::new(92.0, 24.0) * k, Sense::click_and_drag());
        let pa = ui.painter();
        pa.rect_filled(r, 3.0, Color32::from_rgb(0x08, 0x16, 0x0c));
        pa.rect_stroke(r, 3.0, Stroke::new(1.0_f32, Color32::from_gray(10)), StrokeKind::Inside);
        // the beat blinks a dot in the corner while the drums play
        let beat = p.beat.get();
        let lit = p.drums_on.load(Relaxed) && beat.fract() < 0.18;
        pa.circle_filled(r.right_top() + Vec2::new(-6.0, 6.0) * k, 2.2 * k, if lit { Color32::from_rgb(0xff, 0x3a, 0x2a) } else { Color32::from_rgb(0x30, 0x12, 0x10) });
        pa.text(r.left_center() + Vec2::new(7.0 * k, 0.0), Align2::LEFT_CENTER, format!("{:>3.0}", bpm), FontId::monospace(15.0 * k), Color32::from_rgb(0x6c, 0xff, 0x8c));
        pa.text(r.right_center() + Vec2::new(-12.0 * k, 2.0 * k), Align2::RIGHT_CENTER, "BPM", FontId::monospace(9.0 * k), Color32::from_rgb(0x3c, 0xa0, 0x55));
        if resp.dragged() {
            bpm -= resp.drag_delta().y * 0.3;
        }
        if resp.hovered() {
            let sc = ui.input(|i| i.raw_scroll_delta.y);
            if sc != 0.0 {
                bpm += sc.signum();
            }
        }
        if resp.double_clicked() {
            bpm = 120.0;
        }
        let resp = resp.on_hover_text("Tempo: drag up/down or scroll · double-click for 120");
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        if ui.small_button("▶").on_hover_text("Faster").clicked() {
            bpm = (bpm.round() + 1.0).min(260.0);
        }
        if ui.button("TAP").on_hover_text("Tap 3+ times on the beat").clicked() {
            self.tap_tempo();
            bpm = p.bpm.get();
        }
        if (bpm - p.bpm.get()).abs() > 0.001 {
            p.bpm.set(bpm.clamp(40.0, 260.0));
        }
        if p.drums_on.load(Relaxed) {
            ui.ctx().request_repaint();
        }
    }

    /// The drum machine's kit: None = the SoundFont's, 0.. chip kits, 100.. synth drum machines,
    /// 200.. recorded kits (loaded in the background; one not downloaded yet is fetched first).
    pub(super) fn set_drum_kit_chip(&mut self, k: Option<usize>) {
        if let Some(k) = k.filter(|k| *k >= 200) {
            let Some(pk) = crate::packs::KITS.get(k - 200) else { return };
            if !crate::packs::installed(pk) {
                // get it, then switch to it when it's here (see drum_card)
                self.kit_pending = Some(k);
                self.dl.start(*pk, self.egui_ctx.clone());
                return;
            }
            self.s.drum_chip = Some(k);
            let (path, tx) = (crate::packs::installed_path(pk), self.tx.clone());
            std::thread::spawn(move || {
                if let Ok(i) = crate::sampler::load(&path) {
                    let _ = tx.send(Cmd::DrumInst(Some(Arc::new(crate::native::InstDef::Sampler(Arc::new(i))))));
                }
            });
            return;
        }
        self.s.drum_chip = k;
        let inst = k.map(|k| Arc::new(if k >= 100 { crate::native::InstDef::TrDrums(k - 100) } else { crate::native::InstDef::ChipDrums(k) }));
        let _ = self.tx.send(Cmd::DrumInst(inst));
    }

    /// What the rows play in this kit, where it isn't kick, snare …
    fn kit_rows(&self) -> Option<[&'static str; DRUM_ROWS]> {
        match self.s.drum_chip {
            Some(102) | Some(202) => crate::tr::row_names(2),
            Some(200) | Some(201) => Some(["Kick", "Snare", "Rim click", "Hat", "Open hat", "Lo tom", "Hi tom", "Crash"]),
            _ => None,
        }
    }

    /// Every drum slot as it stands: (rows, steps, accents).
    fn drum_state(&self) -> Vec<([u16; DRUM_ROWS], u8, u16)> {
        let p = &self.p;
        (0..DRUM_SLOTS).map(|k| (std::array::from_fn(|r| p.drum_bank[k][r].load(Relaxed)), p.drum_bank_len[k].load(Relaxed), p.drum_accent[k].load(Relaxed))).collect()
    }

    /// Undo (or redo) the last change to the drum patterns: a click, a style loaded, a pad take.
    pub(super) fn drum_undo(&mut self, redo: bool) {
        let cur = self.drum_state();
        let v = if redo { self.drum_hist.redo(&cur) } else { self.drum_hist.undo(&cur) };
        if let Some(v) = v {
            for (k, (rows, len, acc)) in v.iter().enumerate() {
                for r in 0..DRUM_ROWS {
                    self.p.drum_bank[k][r].store(rows[r], Relaxed);
                }
                self.p.drum_bank_len[k].store(*len, Relaxed);
                self.p.drum_accent[k].store(*acc, Relaxed);
            }
        }
    }

    pub(super) fn drum_card(&mut self, ui: &mut egui::Ui) {
        // a recorded kit that was downloading: switch to it once it's here
        if let Some(k) = self.kit_pending {
            match crate::packs::KITS.get(k - 200).map(|p| (crate::packs::installed(p), self.dl.status(p.name))) {
                Some((true, _)) => {
                    self.kit_pending = None;
                    self.set_drum_kit_chip(Some(k));
                }
                Some((_, Some(crate::packs::Status::Failed(_)))) | None => self.kit_pending = None,
                _ => ui.ctx().request_repaint_after(std::time::Duration::from_millis(300)),
            }
        }
        let st = self.drum_state();
        self.drum_hist.track(&st);
        let p = self.p.clone();
        let t = now_s(&self.t0);
        let pulse = ((t * 6.0).sin() * 0.5 + 0.5) as f32;
        card(ui, "DRUMS", 560.0, |ui| {
            let sel = self.s.drum_sel.min(DRUM_SLOTS - 1);
            let playing = p.drums_on.load(Relaxed);
            ui.horizontal_wrapped(|ui| {
                if big_toggle(ui, playing, if playing { "■ STOP" } else { "▶ PLAY" }, GOOD, Vec2::new(78.0, 26.0)).on_hover_text("Space").clicked() {
                    p.drums_on.store(!playing, Relaxed);
                }
                let rec = p.drum_rec.load(Relaxed);
                let rec_col = if rec && playing { BAD.gamma_multiply(0.55 + 0.45 * pulse) } else { BAD };
                if big_toggle(ui, rec, "● REC", rec_col, Vec2::new(64.0, 26.0))
                    .on_hover_text("Record from your pads: while the pattern plays, each pad hit lands on the nearest step. Hit hard to accent it.")
                    .clicked()
                {
                    p.drum_rec.store(!rec, Relaxed);
                    if !rec && !playing {
                        p.drums_on.store(true, Relaxed);
                    }
                }
                // the GROOVE strip has the tempo when it's showing
                if !self.s.show_groove {
                    self.bpm_lcd(ui);
                }
                let mut pick = None;
                egui::ComboBox::from_id_salt("pattern").selected_text(format!("{} · {}", (b'A' + sel as u8) as char, self.s.drum_slot_names.get(sel).cloned().unwrap_or_default())).width(150.0).show_ui(ui, |ui| {
                    ui.label(RichText::new(format!("Load a style into slot {}", (b'A' + sel as u8) as char)).size(11.0).color(text_dim()));
                    for (i, (n, _, _)) in PATTERNS.iter().enumerate() {
                        if ui.selectable_label(false, *n).on_hover_text("Load this style into the slot").clicked() {
                            pick = Some((n.to_string(), PATTERNS[i].1, PATTERNS[i].2, Vec::new(), 0u16));
                        }
                    }
                    ui.separator();
                    ui.label(RichText::new("Balkan (odd meters count in 8ths)").size(11.0).color(text_dim()));
                    for (n, rows, len) in BALKAN_EVEN {
                        if ui.selectable_label(false, *n).on_hover_text("Load this style into the slot").clicked() {
                            pick = Some((n.to_string(), *rows, *len, Vec::new(), 0));
                        }
                    }
                    for (n, rows, len, groups, acc) in BALKAN {
                        if ui.selectable_label(false, *n).on_hover_text("Load this style into the slot").clicked() {
                            pick = Some((n.to_string(), *rows, *len, groups.to_vec(), *acc));
                        }
                    }
                });
                if let Some((n, rows, len, groups, acc)) = pick {
                    for r in 0..DRUM_ROWS {
                        p.drum_bank[sel][r].store(rows[r], Relaxed);
                    }
                    p.drum_bank_len[sel].store(len, Relaxed);
                    p.drum_accent[sel].store(acc, Relaxed);
                    // an odd meter counts in 8ths, grouped (2+2+3 …); everything else in 16ths
                    p.drum_eighth[sel].store(!groups.is_empty(), Relaxed);
                    self.s.drum_groups.resize(DRUM_SLOTS, Vec::new());
                    self.s.drum_groups[sel] = groups;
                    if let Some(name) = self.s.drum_slot_names.get_mut(sel) {
                        *name = n;
                    }
                }
                let kit = p.drum_kit.load(Relaxed);
                let kname = match self.s.drum_chip {
                    Some(k) if k >= 200 => crate::packs::KITS.get(k - 200).map(|p| p.name).unwrap_or("Kit").to_string(),
                    Some(k) if k >= 100 => format!("{}", crate::tr::MODELS[(k - 100).min(crate::tr::MODELS.len() - 1)]),
                    Some(k) => format!("👾 {}", crate::chip::DRUM_KITS[k.min(crate::chip::DRUM_KITS.len() - 1)]),
                    None => KITS.iter().find(|k| k.1 == kit).map(|k| k.0).unwrap_or("Kit").to_string(),
                };
                let mut chip_pick: Option<Option<usize>> = None;
                egui::ComboBox::from_id_salt("kit").selected_text(kname).width(120.0).show_ui(ui, |ui| {
                    for (n, prog) in KITS {
                        if ui.selectable_label(self.s.drum_chip.is_none() && kit == *prog, *n).on_hover_text("Play the drums with this kit").clicked() {
                            p.drum_kit.store(*prog, Relaxed);
                            chip_pick = Some(None);
                        }
                    }
                    ui.separator();
                    ui.label(RichText::new("Recorded kits (free, downloaded once)").size(11.0).color(text_dim()));
                    for (i, pk) in crate::packs::KITS.iter().enumerate() {
                        let have = crate::packs::installed(pk);
                        let busy = matches!(self.dl.status(pk.name), Some(crate::packs::Status::Working(..)));
                        let label = if have { pk.name.to_string() } else if busy { format!("⏳ {} …", pk.name) } else { format!("⬇ {}", pk.name) };
                        if ui.selectable_label(self.s.drum_chip == Some(200 + i), label).on_hover_text(pk.credit).clicked() {
                            chip_pick = Some(Some(200 + i));
                        }
                    }
                    ui.separator();
                    ui.label(RichText::new("Synth drum machines (tune & decay each drum)").size(11.0).color(text_dim()));
                    for (i, n) in crate::tr::MODELS.iter().enumerate() {
                        if ui.selectable_label(self.s.drum_chip == Some(100 + i), n.to_string()).on_hover_text("Play the drums with this drum machine").clicked() {
                            chip_pick = Some(Some(100 + i));
                        }
                    }
                    ui.separator();
                    ui.label(RichText::new("Chip & 80s kits").size(11.0).color(text_dim()));
                    for (i, n) in crate::chip::DRUM_KITS.iter().enumerate() {
                        if ui.selectable_label(self.s.drum_chip == Some(i), format!("👾 {n}")).on_hover_text("Play the drums with this 8-bit chip").clicked() {
                            chip_pick = Some(Some(i));
                        }
                    }
                });
                if let Some(c) = chip_pick {
                    self.set_drum_kit_chip(c);
                }
                // playing a chip voice with a SoundFont kit? offer the matching chip kit
                if self.s.drum_chip.is_none() && (sounds::SYNTH_BANK..=sounds::HOUSE_BANK).contains(&self.s.main.0) {
                    if ui.small_button("🌆 80s drums").on_hover_text("Gated-reverb 80s kit to match the synth").clicked() {
                        self.set_drum_kit_chip(Some(5));
                    }
                }
                if self.s.drum_chip != Some(102) && self.s.main.0 == sounds::BALKAN_BANK {
                    if ui.small_button("🥁 Tapan kit").on_hover_text("Tapan and tarabuka to go with the Balkan sound").clicked() {
                        self.set_drum_kit_chip(Some(102));
                    }
                }
                if self.s.drum_chip.is_none() && self.s.main.0 == sounds::CHIP_BANK {
                    let chip = crate::chip::PATCHES[(self.s.main.1 as usize).min(crate::chip::PATCHES.len() - 1)].chip;
                    let k = match chip {
                        "NES" => 0,
                        "Game Boy" => 1,
                        "C64 SID" => 2,
                        "Sega Genesis" | "Sega Master System" => 3,
                        _ => 4,
                    };
                    if ui.small_button(format!("👾 {} drums", crate::chip::DRUM_KITS[k])).on_hover_text("Match the drums to your chip sound").clicked() {
                        self.set_drum_kit_chip(Some(k));
                    }
                }
                let mut len = p.drum_bank_len[sel].load(Relaxed);
                let eighth = p.drum_eighth[sel].load(Relaxed);
                if eighth {
                    // an odd meter: its count and grouping
                    let g = self.s.drum_groups.get(sel).cloned().unwrap_or_default();
                    let gs = g.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("+");
                    ui.label(RichText::new(format!("{len}/8{}", if gs.is_empty() { String::new() } else { format!(" ({gs})") })).monospace().size(11.5).color(Color32::from_rgb(0xf2, 0xca, 0x48)))
                        .on_hover_text("Steps are 8ths in this slot; the colours follow the beats");
                }
                for l in [12u8, 16] {
                    if ui.selectable_label(len == l && !eighth, RichText::new(format!("{l}")).size(11.0)).on_hover_text(if l == 12 { "12 steps: 6/8, 3/4" } else { "16 steps: 4/4" }).clicked() {
                        len = l;
                        p.drum_eighth[sel].store(false, Relaxed);
                        if let Some(g) = self.s.drum_groups.get_mut(sel) {
                            g.clear();
                        }
                    }
                }
                p.drum_bank_len[sel].store(len, Relaxed);
            });
            // pattern slots, fill, chain
            let cur = p.drum_cur.load(Relaxed) as usize;
            let queued = p.drum_queue.load(Relaxed) as usize;
            let chain_on = p.chain_on.load(Relaxed);
            ui.horizontal_wrapped(|ui| {
                for i in 0..DRUM_SLOTS {
                    let letter = ((b'A' + i as u8) as char).to_string();
                    let empty = (0..DRUM_ROWS).all(|r| p.drum_bank[i][r].load(Relaxed) == 0);
                    let is_playing = playing && cur == i;
                    let fill = if is_playing {
                        LIVE
                    } else if queued == i && playing {
                        LIVE.gamma_multiply(0.35 + 0.5 * pulse)
                    } else {
                        card_hi()
                    };
                    let txt = RichText::new(letter).strong().size(14.0).color(if is_playing || (queued == i && playing) { Color32::BLACK } else if empty { text_dim() } else { fg() });
                    let mut b = egui::Button::new(txt).fill(fill).corner_radius(6.0).min_size(Vec2::new(28.0, 26.0));
                    if sel == i {
                        b = b.stroke(Stroke::new(2.0_f32, YOURS));
                    }
                    let name = self.s.drum_slot_names.get(i).cloned().unwrap_or_default();
                    let r = ui.add(b).on_hover_text(format!("{name}\nClick: edit this pattern, and switch to it at the next bar while playing"));
                    if r.clicked() {
                        self.s.drum_sel = i;
                        if playing && !chain_on {
                            p.drum_queue.store(i as u8, Relaxed);
                        } else if !playing {
                            p.drum_cur.store(i as u8, Relaxed);
                        }
                    }
                }
                ui.add_space(6.0);
                let fill_now = p.drum_fill_now.load(Relaxed);
                let fill_q = p.drum_fill.load(Relaxed);
                let fcol = if fill_now { BAD } else if fill_q { BAD.gamma_multiply(0.4 + 0.5 * pulse) } else { card_hi() };
                if ui.add(egui::Button::new(RichText::new("FILL").strong().color(if fill_now || fill_q { Color32::BLACK } else { fg() })).fill(fcol).corner_radius(6.0).min_size(Vec2::new(44.0, 26.0))).on_hover_text("A one-bar fill next bar, ending on a crash").clicked() {
                    p.drum_fill.store(true, Relaxed);
                }
                let ccol = if chain_on { ARP } else { card_hi() };
                if ui.add(egui::Button::new(RichText::new("⛓ CHAIN").strong().color(if chain_on { Color32::BLACK } else { fg() })).fill(ccol).corner_radius(6.0).min_size(Vec2::new(0.0, 26.0))).on_hover_text("Play the arrangement: patterns in order, for so many bars each").clicked() {
                    p.chain_on.store(!chain_on, Relaxed);
                }
                if ui.small_button("✎").on_hover_text("Edit the arrangement").clicked() {
                    self.chain_open = !self.chain_open;
                }
                if ui.add_enabled(self.drum_hist.can_undo(), egui::Button::new("↶")).on_hover_text("Undo (Ctrl+Z)").clicked() {
                    self.drum_undo(false);
                }
                if ui.add_enabled(self.drum_hist.can_redo(), egui::Button::new("↷")).on_hover_text("Redo (Ctrl+Shift+Z or Ctrl+Y)").clicked() {
                    self.drum_undo(true);
                }
                if chain_on && playing {
                    let ci = p.chain_pos.load(Relaxed) as usize;
                    if let Some(e) = self.s.drum_chain.get(ci) {
                        ui.label(RichText::new(format!("{} {}/{}", (b'A' + e.0) as char, p.chain_bar.load(Relaxed) + 1, e.2)).size(12.0).color(ARP));
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("A click on a lit step:").size(12.0).color(text_dim()));
                for (i, n, tip) in [
                    (0u8, "On / off", "Toggles the step"),
                    (1, "Odds", "How likely the step plays: always → 75% → 50% → 25%"),
                    (2, "Repeat", "How many times the step hits: once → twice → three → four (a ratchet)"),
                    (3, "Pitch", "The step's own pitch: as set → up → down → an octave up (the synth drum kits)"),
                ] {
                    if ui.selectable_label(self.s.drum_tool == i, n).on_hover_text(tip).clicked() {
                        self.s.drum_tool = i;
                    }
                }
            });
            ui.horizontal(|ui| {
                // step grid for the selected slot, drawn like a TR-style groove box: a run of
                // step LEDs on top, pads in four colour groups, step numbers underneath
                let k = knob_k();
                let lw = 62.0 * k.powf(0.8);
                // a full row: the steps grow to fill it (up to a comfortable pad size)
                let cw = ((ui.available_width() - lw - 90.0 * k) / 16.0).clamp(19.0, 46.0 * k);
                let chh = (cw * 0.72).clamp(17.0 * k, 26.0 * k);
                let led_h = 12.0 * k;
                let num_h = 13.0 * k;
                // the pattern's rows plus an accent row under them
                let nrows = DRUM_ROWS + 1;
                let size = Vec2::new(lw + cw * 16.0, led_h + chh * nrows as f32 + num_h + 3.0);
                let (full, resp) = ui.allocate_exact_size(size, Sense::click());
                let painter = ui.painter_at(full.expand(2.0));
                // the pads' area (clicks are worked out from it)
                let rect = Rect::from_min_size(full.min + Vec2::new(0.0, led_h), Vec2::new(size.x, chh * nrows as f32 + 3.0));
                let accents = p.drum_accent[sel].load(Relaxed);
                // a kit whose rows aren't kick, snare …: its own names
                let row_names = self.kit_rows();
                let step = if playing && cur == sel { p.drum_step.load(Relaxed) } else { 255 };
                let len = p.drum_bank_len[sel].load(Relaxed) as usize;
                let mute = p.drum_mute.load(Relaxed);
                // the TR colours: red, orange, yellow, cream, a group to each beat
                const TR: [Color32; 4] = [Color32::from_rgb(0xe2, 0x42, 0x2e), Color32::from_rgb(0xf0, 0x8c, 0x22), Color32::from_rgb(0xf2, 0xca, 0x48), Color32::from_rgb(0xf0, 0xe8, 0xd2)];
                // colour groups: an odd meter's beats (2+2+3 …), else 4s (3s in 12)
                let groups = if p.drum_eighth[sel].load(Relaxed) { self.s.drum_groups.get(sel).cloned().unwrap_or_default() } else { Vec::new() };
                let group = |s: usize| {
                    if !groups.is_empty() {
                        let mut acc = 0usize;
                        for (gi, g) in groups.iter().enumerate() {
                            acc += *g as usize;
                            if s < acc {
                                return gi % 4;
                            }
                        }
                        return (groups.len() - 1) % 4;
                    }
                    if len == 12 { (s / 3) % 4 } else { (s / 4) % 4 }
                };
                let ink = rack_ink();
                // step LEDs
                for s in 0..16 {
                    let c = Pos2::new(rect.left() + lw + (s as f32 + 0.5) * cw, full.top() + led_h * 0.45);
                    let lit = s as u8 == step;
                    let on_col = Color32::from_rgb(0xff, 0x3a, 0x2a);
                    if lit {
                        painter.circle_filled(c, 4.5 * k, on_col.gamma_multiply(0.3));
                    }
                    painter.circle_filled(c, 2.6 * k, if s >= len { gray(30) } else if lit { on_col } else { Color32::from_rgb(0x4a, 0x16, 0x12) });
                }
                for r in 0..nrows {
                    if r == DRUM_ROWS {
                        // accents: steps hit harder (the whole kit), drawn as red keys
                        let y = rect.top() + r as f32 * chh + 3.0;
                        painter.line_segment([Pos2::new(rect.left(), y - 2.0), Pos2::new(rect.right(), y - 2.0)], Stroke::new(1.0_f32, ink.gamma_multiply(0.25)));
                        painter.text(Pos2::new(rect.left(), y + chh / 2.0), Align2::LEFT_CENTER, "ACCENT", FontId::monospace(10.5 * k.powf(0.8)), Color32::from_rgb(0xff, 0x6a, 0x55));
                        for s in 0..16 {
                            let x = rect.left() + lw + s as f32 * cw;
                            let cell = Rect::from_min_size(Pos2::new(x + 1.5, y + 1.5), Vec2::new(cw - 3.0, chh - 3.0));
                            if s >= len {
                                painter.rect_filled(cell, 3.0, gray(22));
                                continue;
                            }
                            let red = Color32::from_rgb(0xe2, 0x2a, 0x1e);
                            if accents & (1 << s) != 0 {
                                painter.rect_filled(cell, 3.0, if s as u8 == step { red.lerp_to_gamma(Color32::WHITE, 0.5) } else { red });
                                painter.text(cell.center(), Align2::CENTER_CENTER, ">", FontId::monospace(10.0 * k.powf(0.8)), Color32::WHITE);
                            } else {
                                painter.rect_filled(cell, 3.0, Color32::from_rgb(0x1c, 0x1c, 0x1e));
                                painter.rect_stroke(cell, 3.0, Stroke::new(1.0_f32, red.gamma_multiply(0.35)), StrokeKind::Inside);
                            }
                        }
                        continue;
                    }
                    let y = rect.top() + r as f32 * chh;
                    let muted = mute & (1 << r) != 0;
                    painter.text(Pos2::new(rect.left(), y + chh / 2.0), Align2::LEFT_CENTER, row_names.map(|n| n[r]).unwrap_or(DRUM_NAMES[r]).to_uppercase(), FontId::monospace(10.5 * k.powf(0.8)), if muted { BAD } else { ink.gamma_multiply(0.85) });
                    if muted {
                        painter.line_segment([Pos2::new(rect.left(), y + chh / 2.0), Pos2::new(rect.left() + lw - 6.0, y + chh / 2.0)], Stroke::new(1.5_f32, BAD));
                    }
                    let bits = p.drum_bank[sel][r].load(Relaxed);
                    for s in 0..16 {
                        let x = rect.left() + lw + s as f32 * cw;
                        let cell = Rect::from_min_size(Pos2::new(x + 1.5, y + 1.5), Vec2::new(cw - 3.0, chh - 3.0));
                        let on = bits & (1 << s) != 0;
                        let tr = TR[group(s)];
                        let here = s as u8 == step;
                        if s >= len {
                            painter.rect_filled(cell, 3.0, gray(22));
                            continue;
                        }
                        if on {
                            let mut c = if muted { tr.gamma_multiply(0.35) } else { tr };
                            if here {
                                c = c.lerp_to_gamma(Color32::WHITE, 0.55);
                            }
                            // a lit pad: its colour, a lighter top edge, a dark lip
                            painter.rect_filled(cell.translate(Vec2::new(0.0, 1.0)), 3.0, Color32::from_black_alpha(140));
                            painter.rect_filled(cell, 3.0, c);
                            let top = Rect::from_min_size(cell.min + Vec2::new(2.0, 1.5), Vec2::new(cell.width() - 4.0, (cell.height() * 0.3).max(2.0)));
                            painter.rect_filled(top, 2.0, Color32::from_white_alpha(70));
                            // the step's extras: odds, repeats, pitch
                            let two = |a: &std::sync::atomic::AtomicU32| (a.load(Relaxed) >> (2 * s)) & 3;
                            let (od, ra, pi) = (two(&p.drum_odds[sel][r]), two(&p.drum_ratch[sel][r]), two(&p.drum_pitch[sel][r]));
                            let mut tag = String::new();
                            if od > 0 {
                                tag.push_str(["", "¾", "½", "¼"][od as usize]);
                            }
                            if ra > 0 {
                                tag.push_str(["", "×2", "×3", "×4"][ra as usize]);
                            }
                            if pi > 0 {
                                tag.push_str(["", "↑", "↓", "8"][pi as usize]);
                            }
                            if od > 0 {
                                painter.rect_filled(cell, 3.0, Color32::from_black_alpha([0, 50, 100, 150][od as usize]));
                            }
                            if !tag.is_empty() {
                                painter.text(cell.center(), Align2::CENTER_CENTER, tag, FontId::proportional((chh * 0.5).clamp(9.0, 13.0)), Color32::BLACK);
                            }
                        } else {
                            painter.rect_filled(cell, 3.0, Color32::from_rgb(0x1c, 0x1c, 0x1e));
                            painter.rect_stroke(cell, 3.0, Stroke::new(1.0_f32, tr.gamma_multiply(if here { 0.9 } else { 0.28 })), StrokeKind::Inside);
                        }
                    }
                }
                // step numbers under the pads, in their group's colour
                for s in 0..len.min(16) {
                    let c = Pos2::new(rect.left() + lw + (s as f32 + 0.5) * cw, rect.bottom() + num_h * 0.55);
                    painter.text(c, Align2::CENTER_CENTER, format!("{}", s + 1), FontId::monospace(9.0 * k.powf(0.8)), TR[group(s)].gamma_multiply(0.8));
                }
                if resp.clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let r = ((pos.y - rect.top()) / chh).floor();
                        if r as usize == DRUM_ROWS || (pos.y - rect.top()) > chh * DRUM_ROWS as f32 {
                            let s = ((pos.x - rect.left() - lw) / cw).floor();
                            if (0.0..16.0).contains(&s) {
                                p.drum_accent[sel].fetch_xor(1 << s as u16, Relaxed);
                            }
                        } else if pos.x < rect.left() + lw {
                            if r >= 0.0 && (r as usize) < DRUM_ROWS {
                                p.drum_mute.store(mute ^ (1 << r as u8), Relaxed);
                            }
                        } else {
                            let s = ((pos.x - rect.left() - lw) / cw).floor();
                            if s >= 0.0 && s < 16.0 && r >= 0.0 && (r as usize) < DRUM_ROWS {
                                let r = r as usize;
                                let s = s as u32;
                                let lit = p.drum_bank[sel][r].load(Relaxed) & (1 << s) != 0;
                                if lit && self.s.drum_tool > 0 {
                                    // step the lit step's odds / repeats / pitch round its four values
                                    let a = match self.s.drum_tool {
                                        1 => &p.drum_odds[sel][r],
                                        2 => &p.drum_ratch[sel][r],
                                        _ => &p.drum_pitch[sel][r],
                                    };
                                    let w = a.load(Relaxed);
                                    let cur = (w >> (2 * s)) & 3;
                                    a.store((w & !(3 << (2 * s))) | (((cur + 1) & 3) << (2 * s)), Relaxed);
                                } else {
                                    let v = p.drum_bank[sel][r].load(Relaxed) ^ (1 << s as u16);
                                    p.drum_bank[sel][r].store(v, Relaxed);
                                }
                            }
                        }
                    }
                }
                resp.on_hover_text("Click a step to toggle it · click a row name to mute that row · ACCENT steps hit harder");
                ui.vertical(|ui| {
                    let mut sw = p.swing.get();
                    if knob(ui, "Swing", &mut sw, 0.0, GOOD, pct) {
                        p.swing.set(sw);
                    }
                    let mut dv = p.drum_vol.get();
                    if knob(ui, "Level", &mut dv, 0.8, GOOD, pct) {
                        p.drum_vol.set(dv);
                    }
                    // the drums' own filter: the Effects panel is the instrument's and doesn't touch them
                    let mut df = p.drum_filter.get();
                    if knob(ui, "Filter", &mut df, 0.5, Color32::from_rgb(0x40, 0xd0, 0xff), |v| {
                        if (v - 0.5).abs() < 0.01 { "open".into() } else if v < 0.5 { format!("low-pass {:.0}%", (0.5 - v) * 200.0) } else { format!("high-pass {:.0}%", (v - 0.5) * 200.0) }
                    }) {
                        self.s.drum_filter = df;
                        p.drum_filter.set(df);
                    }
                });
            });
            // the synth drum machines: tune and decay for each drum, like the knobs above each
            // instrument on the real boxes
            if self.s.drum_chip.is_some_and(|k| (100..200).contains(&k)) {
                let short: [&str; DRUM_ROWS] = self.kit_rows().unwrap_or(["Kick", "Snare", "Clap", "Hat", "Open hat", "Lo tom", "Hi tom", "Crash"]);
                let col = Color32::from_rgb(0xf0, 0x8c, 0x22);
                for (name, which) in [("TUNE", 0), ("DECAY", 1)] {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_sized(Vec2::new(62.0 * knob_k().powf(0.8), 40.0), egui::Label::new(RichText::new(name).monospace().size(10.5 * knob_k().powf(0.8)).color(text_dim())));
                        for r in 0..DRUM_ROWS {
                            let a = if which == 0 { &crate::tr::TUNE[r] } else { &crate::tr::DECAY[r] };
                            let mut v = crate::tr::get(a);
                            let ch = if which == 0 {
                                knob(ui, short[r], &mut v, 0.5, col, |v| {
                                    let st = ((v - 0.5) * 24.0).round();
                                    if st == 0.0 { "as built".into() } else { format!("{st:+} semitones") }
                                })
                            } else {
                                knob(ui, short[r], &mut v, 0.5, Color32::from_rgb(0xf2, 0xca, 0x48), |v| format!("×{:.2} length", crate::tr::decay_mul(v)))
                            };
                            if ch {
                                crate::tr::set(a, v);
                            }
                        }
                    });
                }
            }
        });
    }

    pub(super) fn chain_window(&mut self, ctx: &egui::Context) {
        if !self.chain_open {
            return;
        }
        let p = self.p.clone();
        let mut open = true;
        let mut changed = false;
        egui::Window::new("⛓ Drum arrangement").open(&mut open).collapsible(false).resizable(false).default_width(360.0).show(ctx, |ui| {
            ui.label(RichText::new("Patterns play in this order, each for its number of bars, then it loops. Tick Fill to end that part with a fill.").size(12.0).color(text_dim()));
            ui.add_space(4.0);
            let playing_i = if p.chain_on.load(Relaxed) && p.drums_on.load(Relaxed) { p.chain_pos.load(Relaxed) as usize } else { usize::MAX };
            let mut remove = None;
            let mut up = None;
            egui::Grid::new("chain").num_columns(5).spacing([8.0, 4.0]).show(ui, |ui| {
                for (i, e) in self.s.drum_chain.iter_mut().enumerate() {
                    ui.label(RichText::new(if i == playing_i { "▶" } else { " " }).color(ARP));
                    egui::ComboBox::from_id_salt(("chain_slot", i)).selected_text(((b'A' + e.0) as char).to_string()).width(44.0).show_ui(ui, |ui| {
                        for s in 0..DRUM_SLOTS as u8 {
                            if ui.selectable_value(&mut e.0, s, ((b'A' + s) as char).to_string()).changed() {
                                changed = true;
                            }
                        }
                    });
                    if ui.add(egui::DragValue::new(&mut e.2).range(1..=256).suffix(" bars")).on_hover_text("How many bars this part plays").changed() {
                        changed = true;
                    }
                    if ui.checkbox(&mut e.1, "Fill").on_hover_text("End this part with a fill").changed() {
                        changed = true;
                    }
                    ui.horizontal(|ui| {
                        if i > 0 && ui.small_button("▲").on_hover_text("Move this part earlier").clicked() {
                            up = Some(i);
                        }
                        if ui.small_button("✕").on_hover_text("Take this part out of the chain").clicked() {
                            remove = Some(i);
                        }
                    });
                    ui.end_row();
                }
            });
            if let Some(i) = up {
                self.s.drum_chain.swap(i, i - 1);
                changed = true;
            }
            if let Some(i) = remove {
                self.s.drum_chain.remove(i);
                changed = true;
            }
            ui.horizontal(|ui| {
                if self.s.drum_chain.len() < CHAIN_MAX && ui.button("+ Add part").on_hover_text("Add a part to the chain").clicked() {
                    let last = self.s.drum_chain.last().map(|e| e.0).unwrap_or(0);
                    self.s.drum_chain.push(((last + 1) % DRUM_SLOTS as u8, false, 4));
                    changed = true;
                }
                let total: u32 = self.s.drum_chain.iter().map(|e| e.2 as u32).sum();
                ui.label(RichText::new(format!("{total} bars per loop")).color(text_dim()));
            });
        });
        if changed {
            for (i, c) in self.s.drum_chain.iter().enumerate() {
                p.chain[i].store((c.0 as u16 & 7) | if c.1 { 8 } else { 0 } | (c.2.clamp(1, 4095) << 4), Relaxed);
            }
            p.chain_len.store(self.s.drum_chain.len() as u8, Relaxed);
        }
        if !open {
            self.chain_open = false;
        }
    }

    pub(super) fn loop_card(&mut self, ui: &mut egui::Ui) {
        let p = self.p.clone();
        let tx = self.tx.clone();
        let t = now_s(&self.t0);
        card(ui, "LOOPER", 200.0, |ui| {
            let st = p.loop_state.load(Relaxed);
            let lw = if rack() { ui.available_width().min(640.0) } else { 180.0 };
            let pulse = ((t * 4.0).sin() * 0.5 + 0.5) as f32;
            let passes = p.loop_passes.load(Relaxed);
            let beats = p.loop_beats.get();
            let bars = (beats / 4.0).max(0.25);
            // what's happening, in words
            let (status, scol) = match st {
                lstate::EMPTY => ("Empty".to_string(), text_dim()),
                lstate::REC => ("● RECORDING".to_string(), BAD.gamma_multiply(0.6 + 0.4 * pulse)),
                lstate::PLAY => (format!("▶ Playing · {bars} bar{} · {passes} layer{}", if bars == 1.0 { "" } else { "s" }, if passes == 1 { "" } else { "s" }), GOOD),
                lstate::DUB => ("● Adding a layer".to_string(), LIVE.gamma_multiply(0.6 + 0.4 * pulse)),
                _ => (format!("■ Stopped · {bars} bar{} · {passes} layer{}", if bars == 1.0 { "" } else { "s" }, if passes == 1 { "" } else { "s" }), text_dim()),
            };
            ui.label(RichText::new(status).strong().color(scol));
            // the main action for this state
            let (label, col, tip) = match st {
                lstate::EMPTY => ("● Record a loop", BAD, "Start recording what you play. Press again to finish and hear it repeat."),
                lstate::REC => ("✓ Finish loop", BAD.gamma_multiply(0.6 + 0.4 * pulse), "Stop recording; the loop starts repeating (length rounds to whole bars)"),
                lstate::PLAY => ("+ Add a layer", GOOD, "Record more on top while it plays"),
                lstate::DUB => ("✓ Keep this layer", LIVE.gamma_multiply(0.6 + 0.4 * pulse), "Finish the layer you're adding"),
                _ => ("▶ Play loop", GOOD, "Play the loop from the start"),
            };
            if ui
                .add_sized(Vec2::new(lw, 44.0 * knob_k().powf(0.8)), egui::Button::new(RichText::new(label).size(17.0 * knob_k().powf(0.8)).strong().color(Color32::BLACK)).fill(col).corner_radius(10.0))
                .on_hover_text(tip)
                .clicked()
            {
                let _ = tx.send(Cmd::LoopButton);
            }
            // progress through the loop, the bars marked
            let (r, _) = ui.allocate_exact_size(Vec2::new(lw, 14.0), Sense::hover());
            ui.painter().rect_filled(r, 4.0, gray(40));
            if st != lstate::EMPTY {
                let mut f = r;
                f.set_width(r.width() * p.loop_pos.get().clamp(0.0, 1.0));
                ui.painter().rect_filled(f, 4.0, if st == lstate::REC { BAD } else { LOOPC });
                if st != lstate::REC && bars >= 1.0 {
                    let n = bars.round() as i32;
                    for i in 1..n {
                        let x = r.left() + r.width() * i as f32 / n as f32;
                        ui.painter().line_segment([Pos2::new(x, r.top()), Pos2::new(x, r.bottom())], Stroke::new(1.5_f32, gray(20)));
                    }
                }
            }
            // the ways out, named for what they do in this state
            ui.horizontal_wrapped(|ui| {
                match st {
                    lstate::EMPTY => {}
                    lstate::REC => {
                        if ui.button("✕ Cancel").on_hover_text("Throw this recording away").clicked() {
                            let _ = tx.send(Cmd::LoopClear);
                        }
                    }
                    lstate::DUB => {
                        if ui.button("✕ Drop this layer").on_hover_text("Throw away the layer being recorded").clicked() {
                            let _ = tx.send(Cmd::LoopUndo);
                        }
                        if ui.button("■ Stop").on_hover_text("Keep the layer and stop playback").clicked() {
                            let _ = tx.send(Cmd::LoopStop);
                        }
                    }
                    lstate::PLAY => {
                        if ui.add(egui::Button::new(RichText::new("■ Stop").strong())).on_hover_text("Stop playback (Esc also stops)").clicked() {
                            let _ = tx.send(Cmd::LoopStop);
                        }
                        if passes > 1 && ui.button("↶ Remove last layer").on_hover_text("Undo the last layer you added").clicked() {
                            let _ = tx.send(Cmd::LoopUndo);
                        }
                        if ui.button("🗑 Delete loop").on_hover_text("Throw the loop away").clicked() {
                            let _ = tx.send(Cmd::LoopClear);
                        }
                    }
                    _ => {
                        if ui.button("🗑 Delete loop").on_hover_text("Throw the loop away").clicked() {
                            let _ = tx.send(Cmd::LoopClear);
                        }
                    }
                }
            });
            let hint = match st {
                lstate::EMPTY => "Record a few bars, finish, and it repeats while you play over it.",
                lstate::REC => "Play now. Finish when you're done — it rounds to whole bars.",
                _ => "Each layer keeps the sound it was played with.",
            };
            ui.label(RichText::new(hint).size(10.5).color(text_dim()));
        });
    }
}

/// Devices that always take a full row: the transport, the drums, the tracker.
const WIDE: [u8; 6] = [11, 3, 12, 13, 7, 16];

/// How the rack's devices sit: two to a row (half-rack units) where they fit, a full row for a
/// device too wide for half. Narrow devices pair up with the next narrow one, so a wide device
/// in between doesn't leave half a row empty.
fn rack_rows(ids: &[u8], need: impl Fn(u8) -> f32, half: f32) -> Vec<Vec<u8>> {
    let mut rows = Vec::new();
    let mut waiting: Option<u8> = None;
    for &id in ids {
        if need(id) > half + 1.0 {
            rows.push(vec![id]);
        } else if let Some(w) = waiting.take() {
            rows.push(vec![w, id]);
        } else {
            waiting = Some(id);
        }
    }
    if let Some(w) = waiting {
        rows.push(vec![w]);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::rack_rows;

    #[test]
    fn narrow_devices_pair_and_wide_ones_get_a_row() {
        // 7 = the tracker, wider than half
        let need = |id: u8| if id == 7 { 900.0 } else { 400.0 };
        assert_eq!(rack_rows(&[0, 6, 3, 4, 7, 2], need, 600.0), vec![vec![0, 6], vec![3, 4], vec![7], vec![2]]);
        // a wide one in the middle of a pair doesn't strand the first half
        assert_eq!(rack_rows(&[0, 7, 6], need, 600.0), vec![vec![7], vec![0, 6]]);
        // everything fits: pairs, the odd one out alone
        assert_eq!(rack_rows(&[0, 1, 2], |_| 100.0, 600.0), vec![vec![0, 1], vec![2]]);
        // nothing fits half: one a row
        assert_eq!(rack_rows(&[0, 1], |_| 900.0, 600.0), vec![vec![0], vec![1]]);
    }
}
