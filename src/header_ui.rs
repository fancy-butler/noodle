// Noodle — the header (pages, views, sound, status), the bars under it, the help.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

impl App {
    /// Go to a page. Leaving Learn's game puts the instrument you were playing back.
    pub(super) fn set_page(&mut self, pg: u8) {
        if self.s.page == pg {
            return;
        }
        let was = self.s.page;
        self.s.page = pg;
        if was == 2 {
            self.learn_leave();
        }
        // Learn is played on a plain keyboard (or the game): no accordion, ocarina or bagpipes
        let want = if pg == 2 { if self.s.learn_tab == 0 { 2 } else { 0 } } else { self.s.play_view as usize };
        let cur = if self.acc_mode { 1 } else if self.game_mode { 2 } else if self.oc_mode { 3 } else if self.uil_mode { 4 } else { 0 };
        if want != cur && (want == 2 || cur == 2 || pg == 0 || pg == 2) {
            self.set_mode(want);
        }
        if pg == 2 {
            self.learn_enter();
        }
    }

    /// Into Learn: keep Play's sound and bagpipes for later, stop the pipes and drones, and put
    /// on Learn's own sound.
    pub(super) fn learn_enter(&mut self) {
        // Learn is one player on one staff: an arrangement (a trio's three staves and parts) ends here
        self.arr_off();
        if self.learn_stash.is_none() {
            self.learn_stash = Some((self.s.main, self.s.drone_mode));
        }
        if self.s.drone_mode != 0 {
            self.set_drone_mode(0);
            self.p.drone_on.store(false, Relaxed);
            self.p.pipe_mode.store(false, Relaxed);
        }
        self.learn_snd = None;
        self.learn_sound();
    }

    /// Out of Learn: remember Learn's piano, and put Play's sound and bagpipes back.
    pub(super) fn learn_leave(&mut self) {
        if self.learn_snd == Some(None) {
            self.s.learn_main = self.s.main;
        }
        if self.s.drone_mode == 1 && self.pipe_auto {
            self.set_drone_mode(0);
        }
        self.learn_snd = None;
        if let Some((main, drone)) = self.learn_stash.take() {
            if drone != self.s.drone_mode {
                self.set_drone_mode(drone);
            }
            if main != self.s.main {
                self.set_preset(false, main);
            }
        }
    }

    /// Learn's sound: the instrument whose chart is up (its real sound), else Learn's piano.
    /// Only when that changes, so a sound you pick yourself stays.
    pub(super) fn learn_sound(&mut self) {
        if self.learn_stash.is_none() {
            return;
        }
        let chart = if self.s.learn_tab == 2 {
            self.s.learn_chart.or_else(|| self.s.kb_inst.as_deref().and_then(|n| crate::fingering::CHARTS.iter().position(|c| c.name == n))).map(|c| (c, if self.s.learn_chart.is_some() { self.s.learn_tr } else { self.s.kb_inst_tr }))
        } else {
            None
        };
        if self.learn_snd == Some(chart) {
            return;
        }
        if self.learn_snd == Some(None) {
            self.s.learn_main = self.s.main;
        }
        self.learn_snd = Some(chart);
        match chart {
            Some((c, t)) => {
                let keep = self.s.keep_sound;
                self.s.keep_sound = false;
                self.apply_chart_sound(c.min(crate::fingering::CHARTS.len() - 1), t);
                self.s.keep_sound = keep;
            }
            None => {
                if self.s.drone_mode == 1 && self.pipe_auto {
                    self.set_drone_mode(0);
                }
                let want = self.s.learn_main;
                let want = if self.presets.iter().any(|p| (p.bank, p.prog) == want) { want } else { (0, 0) };
                if want != self.s.main && self.presets.iter().any(|p| (p.bank, p.prog) == want) {
                    self.set_preset(false, want);
                }
            }
        }
    }

    /// The page tabs, and on Play the instrument it shows.
    pub(super) fn page_tabs(&mut self, ui: &mut egui::Ui) {
        let mut want = self.s.page;
        egui::Frame::new().fill(card_bg()).corner_radius(8.0).inner_margin(egui::Margin::same(3)).show(ui, |ui| ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (i, n, tip) in [
                (0u8, "Play", "Play your sound: on the keyboard, or as an accordion, ocarina or set of uilleann pipes"),
                (1, "Tunes", "Tunes and songs: the library, the score, Arrange"),
                (2, "Learn", "The game, ornaments and how they're played, fingering charts"),
                (3, "Setup", "Sounds to download, audio and MIDI, wind controllers"),
            ] {
                let on = self.s.page == i;
                let b = egui::Button::new(RichText::new(n).size(15.0).strong().color(if on { Color32::BLACK } else { fg() })).fill(if on { YOURS } else { Color32::TRANSPARENT }).min_size(Vec2::new(0.0, 28.0));
                if ui.add(b).on_hover_text(tip).clicked() {
                    want = i;
                }
            }
        }));
        if want != self.s.page {
            self.set_page(want);
        }
    }

    /// Play's instrument views, under the header.
    pub(super) fn play_tabs(&mut self, ui: &mut egui::Ui) {
        let cur = self.s.play_view;
        let mut pick = cur;
        egui::Frame::new().fill(card_bg()).corner_radius(8.0).inner_margin(egui::Margin::same(3)).show(ui, |ui| ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (i, n, tip) in [
                (0u8, "🎹 Keyboard", "Play your sound from the keyboard, with drones, looper and fingerings"),
                (5, "🕹 Synth", "The fun stuff: drums, arpeggiator, filter and effects, retro and chip sounds"),
                (1, "Accordion", "Turn Noodle into a button accordion: Irish, Scottish, French, English diatonics, C-griff, B-griff, bayan, Finnish. Space is the bellows."),
                (3, "Ocarina", "A big 12-hole ocarina that shows which holes to cover for every note you play, and the next one in a song"),
                (4, "Bagpipes", "Bagpipes, all in one place: pick a chanter — Highland, smallpipes, uilleann (with its regulators), Border, Northumbrian, gaitas, gaida… — with its drones and live fingering"),
                (6, "✋ Touch", "The touch instruments, big on the screen: Hex (Lumatone-style), Wave (Seaboard-style), Harpejji, Omnichord, Tombola, Stylophone. Mouse or touchscreen"),
                (7, "☕ Cozy", "Lo-fi in one place: soft drums under a worn tape, a lo-fi progression on big chord pads (or the band plays it), keys for the melody, and the looper"),
            ] {
                let on = cur == i;
                let b = egui::Button::new(RichText::new(n).size(14.0).color(if on { Color32::BLACK } else { fg() })).fill(if on { LIVE } else { Color32::TRANSPARENT }).min_size(Vec2::new(0.0, 26.0));
                if ui.add(b).on_hover_text(tip).clicked() {
                    pick = i;
                }
            }
        }));
        if pick != cur {
            self.switch_play_view(pick);
        }
    }

    /// Go to one of Play's views (Keyboard, Synth, Accordion, Ocarina, Bagpipes).
    pub(super) fn switch_play_view(&mut self, pick: u8) {
        let cur = self.s.play_view;
        if pick == cur {
            return;
        }
        if cur == 7 {
            self.cozy_leave();
        }
        if pick == 7 {
            // (Cozy sets itself up when it's first drawn)
            self.s.play_view = 7;
            return;
        }
        let is_synth = |b: i32| matches!(b, sounds::SYNTH_BANK | sounds::EURO_BANK | sounds::ITALO_BANK | sounds::HOUSE_BANK | sounds::BALKAN_BANK | sounds::LOFI_BANK | sounds::CHIP_BANK | sounds::FM_BANK);
        if pick == 5 {
            // into the Synth view: your synth sound (a Synthwave one the first time); the
            // instrument you had is kept for when you go back
            if !is_synth(self.s.main.0) {
                self.s.trad_main = Some(self.s.main);
                let want = self.s.synth_main.unwrap_or((sounds::SYNTH_BANK, 0));
                self.set_preset(false, want);
            }
        } else if cur == 5 && is_synth(self.s.main.0) {
            self.s.synth_main = Some(self.s.main);
            if let Some(t) = self.s.trad_main.take() {
                self.set_preset(false, t);
            }
        }
        if (pick == 5) != (cur == 5) {
            self.fx_switch(pick == 5);
        }
        self.s.play_view = pick;
        self.set_mode(pick as usize);
    }

    pub(super) fn header(&mut self, ui: &mut egui::Ui) {
        // the rows on the left; the status (MIDI, audio, level, theme, help, panels) in the top
        // right corner, which was empty
        let cw = self.hdr_right_w.max(120.0) + 12.0;
        if ui.available_width() < cw + 770.0 {
            // a narrow window: the status gets its own line along the top, right-aligned
            ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), ui.spacing().interact_size.y + 4.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.header_status(ui);
                let used = ui.min_rect().width();
                if (used - self.hdr_right_w).abs() > 1.0 && used < ui.available_width() + used - 1.0 {
                    self.hdr_right_w = used.min(700.0);
                }
            });
            self.header_rows(ui, None);
            return;
        }
        // the status, pinned to the top-right corner
        let top = ui.cursor().min;
        let total = ui.available_width();
        let h = ui.spacing().interact_size.y + 6.0;
        let rr = Rect::from_min_size(Pos2::new(top.x + total - cw, top.y), Vec2::new(cw, h));
        let mut right = ui.new_child(egui::UiBuilder::new().max_rect(rr).layout(egui::Layout::right_to_left(egui::Align::Center)));
        self.header_status(&mut right);
        let used = right.min_rect().width();
        if (used - self.hdr_right_w).abs() > 1.0 {
            self.hdr_right_w = used;
            ui.ctx().request_repaint();
        }
        // the rows: the first one stops short of the status corner; the ones under it have the
        // whole width
        ui.allocate_ui_with_layout(Vec2::new(total, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            self.header_rows(ui, Some(total - cw));
        });
    }

    pub(super) fn header_rows(&mut self, ui: &mut egui::Ui, first_w: Option<f32>) {
        ui.scope(|ui| {
        if let Some(w) = first_w {
            ui.set_max_width(w);
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("NOODLE").size(24.0).strong().color(LIVE));
            // the version, and the update when there is one: right by the name, never off the edge
            match self.updater.get() {
                crate::update::State::Available(r) => {
                    if ui.add(egui::Button::new(RichText::new(format!("⬆ Update to {}", r.version)).strong().color(Color32::BLACK)).fill(GOOD)).on_hover_text("A new Noodle is out: see what's new and update").clicked() {
                        self.update_open = true;
                    }
                }
                crate::update::State::Done(v) => {
                    if ui.add(egui::Button::new(RichText::new(format!("↻ Restart into {v}")).strong().color(Color32::BLACK)).fill(GOOD)).on_hover_text("Restart Noodle now to use the new version").clicked() {
                        crate::update::restart();
                    }
                }
                crate::update::State::Installing(_) => {
                    ui.add(egui::Spinner::new());
                }
                _ => {
                    if ui.add(egui::Button::new(RichText::new(format!("v{}", crate::VERSION)).size(11.0).color(text_dim())).frame(false)).on_hover_text("Check for a newer Noodle").clicked() {
                        self.updater.check(ui.ctx().clone());
                        self.update_open = true;
                    }
                }
            }
            ui.add_space(8.0);
            self.page_tabs(ui);
            if self.s.page == 0 {
                // Play's instruments, right beside it, so they're where the old mode tabs were
                ui.add_space(4.0);
                self.play_tabs(ui);
            }
        });
        });
        ui.horizontal_wrapped(|ui| {
            // the sound: ◀ name ▶ ☆ family, kept together
            ui.horizontal(|ui| {
            if ui.add(egui::Button::new(RichText::new("◀").size(18.0))).on_hover_text("Previous sound (←)").clicked() {
                self.step_preset(false, -1);
            }
            self.preset_combo(ui, false, 300.0);
            // a recorded version of this General MIDI sound exists: offer it right here
            if self.s.main.0 < sounds::SAMPLE_BANK {
                if let Some(pk) = crate::packs::better_for_gm(self.s.main.1) {
                    if crate::packs::installed(pk) {
                        let b = egui::Button::new(RichText::new(format!("★ Use recorded {}", pk.name.split(" (").next().unwrap_or(pk.name).to_lowercase())).color(Color32::BLACK)).fill(GOOD);
                        if ui.add(b).on_hover_text(pk.credit).clicked() {
                            let bp = (sounds::SAMPLE_BANK, sounds::inst_id(&crate::packs::installed_path(pk)));
                            if !self.presets.iter().any(|p| (p.bank, p.prog) == bp) {
                                self.add_native_presets();
                            }
                            self.set_preset(false, bp);
                        }
                    } else {
                        match self.dl.status(pk.name) {
                            Some(crate::packs::Status::Working(n, t)) => {
                                ui.add(egui::ProgressBar::new(n as f32 / t.max(1) as f32).desired_width(110.0).text("recording…"));
                            }
                            _ => {
                                // an offer, not a shout: one yellow button (Get sounds) is enough
                                let b = egui::Button::new(RichText::new("⬇ Real recording").color(YOURS)).stroke(Stroke::new(1.0_f32, YOURS)).fill(Color32::TRANSPARENT);
                                if ui.add(b).on_hover_text(format!("{} — a free recorded instrument ({}). The General MIDI sound you're hearing is a cheap stand-in.", pk.name, pk.credit)).clicked() {
                                    self.dl.start(*pk, ui.ctx().clone());
                                }
                            }
                        }
                    }
                }
            }
            if ui.add(egui::Button::new(RichText::new("▶").size(18.0))).on_hover_text("Next sound (→)").clicked() {
                self.step_preset(false, 1);
            }
            let cur = self.s.main;
            let is_fav = self.s.favorites.contains(&cur);
            if ui
                .add(egui::Button::new(RichText::new(if is_fav { "★" } else { "☆" }).size(18.0).color(if is_fav { YOURS } else { text_dim() })).frame(false))
                .on_hover_text("Favourite this sound")
                .clicked()
            {
                if is_fav {
                    self.s.favorites.retain(|f| *f != cur);
                } else {
                    self.s.favorites.push(cur);
                }
            }
            // find a sound by name, right here: typing opens the sound list filtered to it
            let before = self.sound_search.clone();
            let te = ui.add(egui::TextEdit::singleline(&mut self.sound_search).id(egui::Id::new("header_search")).hint_text("🔍 Find a sound…").desired_width(150.0));
            let te = te.on_hover_text("Type an instrument's name (clarinet, dizi, accordion, harp…): the list opens with every match. The keys don't play while you type here.");
            if self.sound_search != before && !self.sound_search.trim().is_empty() {
                self.browser = Some(false);
            }
            if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.sound_search.clear();
            }
            let cat = match self.category {
                None => "All sounds".to_string(),
                Some(99) => "★ Favourites".to_string(),
                Some(f) => GM_FAMILIES[f].to_string(),
            };
            let cat_col = self.category.and_then(Self::family_style).map(|s| s.0.lerp_to_gamma(Color32::WHITE, 0.15)).unwrap_or(fg());
            egui::ComboBox::from_id_salt("cat").selected_text(RichText::new(cat).color(cat_col)).width(130.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.category, None, "All sounds");
                ui.selectable_value(&mut self.category, Some(99), "★ Favourites");
                ui.separator();
                for (i, f) in GM_FAMILIES.iter().enumerate() {
                    match Self::family_style(i) {
                        Some(st) => {
                            if i == 16 {
                                ui.separator();
                            }
                            if Self::styled_row(ui, f, self.category == Some(i), st) {
                                self.category = Some(i);
                            }
                        }
                        None => {
                            ui.selectable_value(&mut self.category, Some(i), *f);
                        }
                    }
                }
            });
            });
            ui.separator();
            // Single / Layer / Split and Transpose: tucked into one button that says what's set
            let mut mode = self.p.mode.load(Relaxed);
            let mut tr = self.p.transpose.load(Relaxed);
            let summary = {
                let mut s = vec![];
                if mode == 1 {
                    s.push("Layer".to_string());
                }
                if mode == 2 {
                    s.push("Split".to_string());
                }
                if tr != 0 {
                    s.push(format!("{:+}", tr));
                }
                if s.is_empty() { "⚙ Layer · split · transpose".to_string() } else { format!("⚙ {}", s.join(" · ")) }
            };
            let lit = mode != 0 || tr != 0;
            ui.menu_button(RichText::new(summary).color(if lit { YOURS } else { text_dim() }), |ui| {
                ui.horizontal(|ui| {
                    for (i, n) in ["Single", "Layer", "Split"].iter().enumerate() {
                        if ui.selectable_label(mode == i as u8, RichText::new(*n).size(14.0)).on_hover_text(match i {
                            0 => "One sound across the keyboard",
                            1 => "Two sounds stacked on every key",
                            _ => "Second sound below the split point",
                        }).clicked() {
                            mode = i as u8;
                        }
                    }
                });
                if mode == 1 {
                    // a stack, like Omnisphere's: the two sounds blended rather than just added
                    ui.label(RichText::new("Blend the two sounds").color(text_dim()));
                    let mut b = self.p.blend.load(Relaxed);
                    for (i, n, tip) in [
                        (0u8, "Both, always", "Every key plays both sounds"),
                        (1, "By how hard you play", "Soft notes play the first sound, hard ones the second, in between a mix — a gentle whistle that turns breathy when you dig in"),
                        (2, "With the mod wheel", "The mod wheel fades from the first sound to the second (instead of adding vibrato)"),
                    ] {
                        if ui.radio(b == i, n).on_hover_text(tip).clicked() {
                            b = i;
                        }
                    }
                    self.p.blend.store(b, Relaxed);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Transpose").color(text_dim()));
                    if ui.small_button("−8va").on_hover_text("Down an octave").clicked() {
                        tr -= 12;
                    }
                    if ui.small_button("−").on_hover_text("Down a semitone").clicked() {
                        tr -= 1;
                    }
                    ui.label(RichText::new(format!("{:+}", tr)).strong().monospace());
                    if ui.small_button("+").on_hover_text("Up a semitone").clicked() {
                        tr += 1;
                    }
                    if ui.small_button("+8va").on_hover_text("Up an octave").clicked() {
                        tr += 12;
                    }
                });
            });
            self.p.mode.store(mode, Relaxed);
            if mode > 0 {
                if ui.small_button("◀").on_hover_text("Move the split point down a key").clicked() {
                    self.step_preset(true, -1);
                }
                self.preset_combo(ui, true, 200.0);
                if ui.small_button("▶").on_hover_text("Move the split point up a key").clicked() {
                    self.step_preset(true, 1);
                }
                let mut lv = self.p.layer_vol.get();
                if ui.add(egui::Slider::new(&mut lv, 0.0..=1.0).show_value(false)).on_hover_text("Second sound volume").changed() {
                    self.p.layer_vol.set(lv);
                }
                if mode == 2 {
                    let mut sp = self.p.split.load(Relaxed) as i32;
                    ui.label(RichText::new("split").color(text_dim()));
                    if ui
                        .add(egui::DragValue::new(&mut sp).range(24..=96).custom_formatter(|v, _| theory::note_name_oct(v as u8)))
                        .on_hover_text("Notes below this go to the second sound")
                        .changed()
                    {
                        self.p.split.store(sp as u8, Relaxed);
                    }
                }
            }
            self.p.transpose.store(tr.clamp(-36, 36), Relaxed);
            ui.separator();
            // the Synth view's GROOVE strip has the tempo, tap and click: not twice
            if self.s.page == 0 && self.s.play_view == 5 && self.s.show_groove {
                return;
            }
            let mut bpm = self.p.bpm.get();
            if ui.add(egui::DragValue::new(&mut bpm).range(40.0..=260.0).speed(0.4).fixed_decimals(0).suffix(" bpm")).on_hover_text("Tempo: drag, or double-click to type").changed() {
                self.p.bpm.set(bpm);
            }
            if ui.button("Tap").on_hover_text("Tap 3+ times").clicked() {
                self.tap_tempo();
            }
            // metronome: light blinks on the beat (brighter on the bar)
            let on = self.p.metro_on.load(Relaxed);
            let beat = self.p.beat.get();
            let beats = self.p.metro_beats.load(Relaxed).max(1) as i64;
            let frac = beat.fract() as f32;
            let first = (beat.floor() as i64).rem_euclid(beats) == 0;
            let (r, resp) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::click());
            let glow = if on { (1.0 - frac * 3.0).max(0.0) } else { 0.0 };
            ui.painter().circle_filled(r.center(), 5.5, gray(55));
            if glow > 0.0 {
                ui.painter().circle_filled(r.center(), 5.5, if first { LIVE } else { GOOD }.gamma_multiply(glow));
            }
            if resp.clicked() {
                self.p.metro_on.store(!on, Relaxed);
            }
            if ui.selectable_label(on, RichText::new("Metronome").size(12.5)).on_hover_text("Click on every beat (higher on the first beat of the bar)").clicked() {
                self.p.metro_on.store(!on, Relaxed);
            }
            if on {
                let mut b = self.s.metro_beats;
                egui::ComboBox::from_id_salt("metro_beats").selected_text(format!("{b}/4")).width(44.0).show_ui(ui, |ui| {
                    for n in [2u8, 3, 4, 5, 6, 7, 9, 12] {
                        ui.selectable_value(&mut b, n, format!("{n}/4"));
                    }
                });
                if b != self.s.metro_beats {
                    self.s.metro_beats = b;
                    self.p.metro_beats.store(b, Relaxed);
                }
                let mut v = self.s.metro_vol * 100.0;
                if ui.add(egui::DragValue::new(&mut v).range(0.0..=100.0).speed(1.0).suffix("%")).on_hover_text("Click volume").changed() {
                    self.s.metro_vol = v / 100.0;
                    self.p.metro_vol.set(self.s.metro_vol);
                }
            }

        });
    }

    /// The battery, where there is one: a little cell and its charge (red when low, a bolt while
    /// charging). Laid out right to left, as the headers' corners are.
    pub(super) fn battery_badge(&mut self, ui: &mut egui::Ui) {
        let Some((pct, charging)) = crate::platform::battery() else { return };
        let col = if charging { GOOD } else if pct <= 15 { BAD } else if pct <= 30 { Color32::from_rgb(0xf2, 0xc1, 0x4e) } else { fg() };
        ui.label(RichText::new(format!("{pct}%")).size(13.0).color(col));
        let (r, resp) = ui.allocate_exact_size(Vec2::new(26.0, 14.0), Sense::hover());
        let p = ui.painter();
        let body = Rect::from_min_size(r.min, Vec2::new(23.0, 14.0));
        p.rect_stroke(body, 3.0, Stroke::new(1.5_f32, col), egui::StrokeKind::Inside);
        p.rect_filled(Rect::from_min_size(Pos2::new(body.right(), body.center().y - 3.0), Vec2::new(2.5, 6.0)), 1.0, col);
        let fill = Rect::from_min_size(body.min + Vec2::new(2.5, 2.5), Vec2::new((body.width() - 5.0) * pct as f32 / 100.0, body.height() - 5.0));
        p.rect_filled(fill, 1.5, col);
        if charging {
            let c = body.center();
            p.add(egui::Shape::convex_polygon(vec![c + Vec2::new(1.5, -6.0), c + Vec2::new(-4.0, 1.0), c + Vec2::new(0.0, 1.0), c + Vec2::new(-1.5, 6.0), c + Vec2::new(4.0, -1.0), c + Vec2::new(0.0, -1.0)], Color32::BLACK, Stroke::NONE));
        }
        resp.on_hover_text(if charging { format!("Battery {pct}%, charging") } else { format!("Battery {pct}%") });
    }

    /// F11 or Ctrl+F, wherever the keyboard is: the next full-screen stage.
    pub(super) fn stage_keys(&mut self, ctx: &egui::Context) {
        let hit = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } if *key == egui::Key::F11 || (*key == egui::Key::F && modifiers.command))));
        if hit {
            self.set_stage((self.stage + 1) % 3, ctx);
        }
    }

    /// Normal (0), just play (1: full screen, the instrument alone) or the phone layout (2: full
    /// screen, touch-first). The phone has no window to fill, so it only toggles 0 and 2's look.
    pub(super) fn set_stage(&mut self, st: u8, ctx: &egui::Context) {
        if st == self.stage {
            return;
        }
        if self.stage == 2 || st == 2 {
            // between layouts: let go of anything held on the one being left
            self.pocket_release_all();
        }
        self.stage = st;
        if !cfg!(target_os = "android") {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(st > 0));
        }
    }

    /// Just play's floating bar (top right): the sound, the next stage, and out.
    pub(super) fn stage_bar(&mut self, ctx: &egui::Context) {
        egui::Area::new(egui::Id::new("stage_bar")).anchor(Align2::RIGHT_TOP, Vec2::new(-10.0, 8.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::new().fill(panel().gamma_multiply(0.92)).corner_radius(8.0).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let b = |s: &str| egui::Button::new(RichText::new(s).size(16.0)).min_size(Vec2::new(40.0, 36.0));
                    if ui.add(b("◀")).on_hover_text("The sound before").clicked() {
                        self.step_preset(false, -1);
                    }
                    ui.label(RichText::new(self.preset_name(self.s.main)).size(15.0).color(YOURS));
                    if ui.add(b("▶")).on_hover_text("The next sound").clicked() {
                        self.step_preset(false, 1);
                    }
                    ui.separator();
                    if ui.add(b("📱")).on_hover_text("The phone layout, full screen (F11 / Ctrl+F)").clicked() {
                        self.set_stage(2, ui.ctx());
                    }
                    if ui.add(b("✕")).on_hover_text("Out of full screen (F11 / Ctrl+F cycles: normal → just play → phone layout)").clicked() {
                        self.set_stage(0, ui.ctx());
                    }
                });
            });
        });
    }

    pub(super) fn header_status(&mut self, ui: &mut egui::Ui) {
        self.battery_badge(ui);
        let ctx = ui.ctx().clone();
        if !self.pocket_now && ui.button("⛶").on_hover_text("Full screen, just play: the instrument alone (F11 or Ctrl+F; again for the phone layout, again to come back)").clicked() {
            self.set_stage(1, &ctx);
        }
        ui.menu_button("▦ Panels", |ui| {
            ui.checkbox(&mut self.s.show_groove, "Groove (play all · tempo)");
            ui.checkbox(&mut self.s.show_bass, "Bass sequencer");
            ui.checkbox(&mut self.s.show_pads, "Chord pads");
            ui.checkbox(&mut self.s.show_loop, "Looper");
            ui.checkbox(&mut self.s.show_drums, "Drums");
            ui.checkbox(&mut self.s.show_arp, "Arpeggiator");
            ui.checkbox(&mut self.s.show_xy, "XY pad");
            ui.checkbox(&mut self.s.show_tracker, "Tracker");
            ui.checkbox(&mut self.s.show_tape, "Lo-fi tape");
            ui.checkbox(&mut self.s.show_stylo, "Stylophone");
            ui.checkbox(&mut self.s.show_grain, "Grains (granular, on recorded instruments)");
            ui.checkbox(&mut self.s.show_orb, "Orb (one dot moves the whole sound)");
            ui.checkbox(&mut self.s.show_flex, "Flex-mod (wire LFOs, wheel, breath… to any knob)");
            ui.checkbox(&mut self.s.show_tombola, "Tombola (notes bounce in a spinning shape)");
            ui.checkbox(&mut self.s.show_deck, "4-track tape (record, varispeed, reverse, lift and drop)");
            ui.checkbox(&mut self.s.show_mixer, "Mixer (a fader for each part, and EQ)");
            ui.checkbox(&mut self.s.show_ctl, "Controller (your pad / knob controller drawn, lit as you use it; teach it any device)");
            ui.checkbox(&mut self.s.show_live, "Live (sounds lined up for a set, footswitch steps)");
            if ui.checkbox(&mut self.s.show_drone, "Drone · bagpipes · shruti · harmonium").on_hover_text("Show the drone panel: bagpipe drones, shruti box, harmonium").changed() && !self.s.show_drone {
                // nothing keeps sounding from a hidden panel
                self.s.drone_mode = 0;
                self.p.drone_on.store(false, Relaxed);
                self.p.pipe_mode.store(false, Relaxed);
            }
            ui.separator();
            ui.label(RichText::new("Fingering").size(11.0).color(text_dim()));
            ui.radio_value(&mut self.s.fing_mode, 0, "Auto: when the sound has a fingering");
            ui.radio_value(&mut self.s.fing_mode, 1, "Always");
            ui.radio_value(&mut self.s.fing_mode, 2, "Off");
            ui.separator();
            ui.checkbox(&mut self.s.hide_modules, "Hide all panels (F2)");
            ui.separator();
            if ui.button("↺ Reset knobs & effects").on_hover_text("Volumes, filter, resonance, drive, reverb, delay, chorus, Shape, pedals, Flex, Orb, Grains and Tape back to how Noodle starts — for knobs a controller left turned. Your sounds, grooves and knob bindings stay").clicked() {
                self.reset_knobs();
                ui.close();
            }
            ui.separator();
            ui.label(RichText::new(format!("Noodle {}", crate::VERSION)).size(11.0).color(text_dim()));
            ui.checkbox(&mut self.s.check_updates, "Check for updates when Noodle starts");
            if ui.button("Check for updates now").on_hover_text("See if there's a newer Noodle").clicked() {
                self.updater.check(ui.ctx().clone());
                self.update_open = true;
            }
        });
        ui.menu_button("?", |ui| {
            if ui.button("Keys & shortcuts (F1)").on_hover_text("Every key and shortcut in Noodle").clicked() {
                self.show_help = !self.show_help;
                ui.close();
            }
            if ui.button("Welcome — what do you play?").on_hover_text("The first-run welcome again: pick what you play").clicked() {
                self.s.welcomed = false;
                ui.close();
            }
        });
        let (icon, tip) = match self.s.theme {
            1 => ("☀", "Light mode — click for follow-system"),
            2 => ("◐", "Following your system theme — click for dark"),
            _ => ("🌙", "Dark mode — click for light"),
        };
        if ui.button(icon).on_hover_text(format!("{tip}  (F3)")).clicked() {
            self.s.theme = (self.s.theme + 1) % 3;
        }
        // output level: shows whether Noodle itself is hitting its limiter
        let pk = self.p.out_peak.get();
        self.p.out_peak.set(0.0);
        let now = now_s(&self.t0);
        self.meter = (self.meter * 0.9).max(pk);
        if pk >= 0.85 {
            self.meter_hot = now;
        }
        let (mr, _) = ui.allocate_exact_size(Vec2::new(54.0, 12.0), Sense::hover());
        let hot = now - self.meter_hot < 2.0;
        let pnt = ui.painter();
        pnt.rect_filled(mr, 3.0, gray(35));
        let w = (self.meter / 1.0).clamp(0.0, 1.0) * mr.width();
        let col = if self.meter >= 0.85 { BAD } else if self.meter >= 0.5 { YOURS } else { GOOD };
        pnt.rect_filled(Rect::from_min_size(mr.min, Vec2::new(w, mr.height())), 3.0, col);
        pnt.line_segment([Pos2::new(mr.left() + mr.width() * 0.85, mr.top()), Pos2::new(mr.left() + mr.width() * 0.85, mr.bottom())], Stroke::new(1.0_f32, Color32::WHITE));
        if hot {
            pnt.rect_stroke(mr, 3.0, Stroke::new(2.0_f32, BAD), StrokeKind::Outside);
        }
        ui.interact(mr, ui.id().with("outmeter"), Sense::hover()).on_hover_text("Noodle's output level. Green and yellow are normal. Red = louder than the ceiling, so the limiter is turning it down (cleanly; the outline stays lit for 2 s). Distortion while this is green or yellow is happening after Noodle: the interface or the speakers.");
        let cpu = self.p.cpu.get();
        // fixed width, so a changing number doesn't shove the bar about
        ui.add_sized(Vec2::new(52.0, 16.0), egui::Label::new(RichText::new(format!("DSP {:.0}%", cpu * 100.0)).size(11.0).color(if cpu > 0.7 { BAD } else { text_dim() })));
        let ok = self.p.audio_ok.load(Relaxed);
        let frames = self.p.audio_frames.load(Relaxed);
        let sr = self.p.sample_rate.load(Relaxed).max(1);
        let ms_now = frames as f32 * 1000.0 / sr as f32;
        // some systems (Android) hand over a different block size every callback: show the
        // largest of the last few seconds, so the label holds still
        if ms_now > self.lat_shown.0 + 0.05 || now - self.lat_shown.1 > 3.0 {
            self.lat_shown = (ms_now, now);
        }
        let ms = self.lat_shown.0;
        let label = match (&self.audio_info, ok) {
            (Ok(a), true) => RichText::new(format!("🔊 {a} · {ms:.1} ms ▾")).size(11.0).color(if ms > 12.0 { YOURS } else { text_dim() }),
            (Ok(_), false) => RichText::new("🔇 Audio stalled ▾").size(11.0).color(BAD),
            (Err(_), _) => RichText::new("🔇 No audio output ▾").size(11.0).color(BAD),
        };
        let mut pick = None;
        ui.menu_button(label, |ui| {
            ui.label(RichText::new("Latency (buffer size)").strong());
            ui.label(RichText::new("System = use the buffer your sound system already runs; never changes your sound card's setup (best with Mbox Control & other apps). Smaller numbers feel tighter but change the buffer for every app and can crackle.").size(11.0).color(text_dim()));
            if ui.selectable_label(self.s.latency == 0, "System (recommended)").on_hover_text("Let the system choose the audio buffer (best for most)").clicked() {
                pick = Some(0);
                ui.close();
            }
            for f in [32u32, 64, 128, 256, 512, 1024] {
                let txt = format!("{f} samples  ≈ {:.1} ms", f as f32 * 1000.0 / sr as f32);
                if ui.selectable_label(self.s.latency == f, txt).on_hover_text("A smaller buffer is quicker to respond; a bigger one crackles less").clicked() {
                    pick = Some(f);
                    ui.close();
                }
            }
            ui.separator();
            match &self.audio_info {
                Ok(a) => ui.label(RichText::new(format!("Device: {a}\nSound card asks for {frames} samples at a time.")).size(11.0).color(text_dim())),
                Err(e) => ui.label(RichText::new(e).size(11.0).color(BAD)),
            };
            if ui.button("↻ Reconnect audio").on_hover_text("Open the audio output again (after unplugging headphones, say)").clicked() {
                pick = Some(self.s.latency);
                ui.close();
            }
        });
        if let Some(f) = pick {
            self.restart_audio(f);
        }
        let all = self.devices.lock().map(|d| d.clone()).unwrap_or_default();
        let on: Vec<String> = all.iter().filter(|n| !n.starts_with('-')).cloned().collect();
        let label = if on.is_empty() {
            RichText::new("○ No MIDI keyboard yet ▾").size(12.0).color(text_dim())
        } else {
            RichText::new(format!("● {} ▾", on.join(", "))).size(12.0).color(GOOD)
        };
        let mut toggled = None;
        ui.menu_button(label, |ui| {
            ui.label(RichText::new("MIDI inputs (untick to ignore)").size(11.0).color(text_dim()));
            if all.is_empty() {
                ui.label("Nothing plugged in yet.");
            }
            for n in &all {
                let name = n.trim_start_matches('-').to_string();
                let mut enabled = !n.starts_with('-');
                if ui.checkbox(&mut enabled, &name).on_hover_text("Listen to this MIDI device (untick to ignore it)").changed() {
                    toggled = Some((name, enabled));
                }
            }
            ui.separator();
            ui.label(RichText::new("MIDI out").size(11.0).color(text_dim()));
            let mut out = self.s.midi_out;
            if ui.checkbox(&mut out, "Send what I play to other apps").on_hover_text("Everything you play in Noodle (MIDI keyboard, computer keys, accordion buttons) goes out of a MIDI port called \"Noodle\". In MuseScore: Preferences → I/O → MIDI input: Noodle, then press N and play to enter notes.").changed() {
                self.s.midi_out = out;
                self.p.midi_out.store(out, Relaxed);
            }
            let st = self.midi_out_status.lock().map(|s| s.clone()).unwrap_or_default();
            if self.s.midi_out && !st.is_empty() {
                ui.label(RichText::new(st).size(11.0).color(text_dim()));
            }
        });
        if let Some((name, enabled)) = toggled {
            self.s.midi_off.retain(|x| *x != name);
            if !enabled {
                self.s.midi_off.push(name);
            }
            if let Ok(mut b) = self.blocked.lock() {
                *b = self.s.midi_off.clone();
            }
        }
        // the sounds: always in the corner, the one yellow button
        if ui.add(egui::Button::new(RichText::new("🎷 Get sounds").strong().color(Color32::BLACK)).fill(YOURS).corner_radius(8.0)).on_hover_text("Free recorded instruments to download: whistles, pipes, harmonicas, flutes, reeds, brass, strings, pianos — one at a time or all at once").clicked() {
            self.packs_open = !self.packs_open;
        }
    }

    // ---------- learn bar: view, scales, songs ----------
    /// The score / falling notes, by the View setting.
    pub(super) fn views(&mut self, ui: &mut egui::Ui, rect: Rect) {
        match self.s.view {
            0 => self.waterfall(ui, rect),
            1 => self.score(ui, rect),
            3 => self.page_view(ui, rect),
            _ => {
                let split = rect.top() + rect.height() * 0.55;
                let top = Rect::from_min_max(rect.min, Pos2::new(rect.right(), split - 2.0));
                let bot = Rect::from_min_max(Pos2::new(rect.left(), split + 2.0), rect.max);
                self.score(ui, top);
                self.waterfall(ui, bot);
            }
        }
    }

    /// On Play: one line for the tune that's loaded, with the way to the Tunes page.
    pub(super) fn now_playing(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if let Some(song) = self.song.clone() {
                let playing = self.p.song_playing.load(Relaxed);
                if ui.button(if playing { "⏸" } else { "▶" }).on_hover_text("Play or pause the tune").clicked() {
                    let _ = self.tx.send(Cmd::SongPlay(!playing));
                }
                ui.label(RichText::new(&song.name).strong());
                let pos = self.p.song_pos.get() as f32;
                let fmt = |t: f32| format!("{}:{:02}", (t / 60.0) as i32, (t % 60.0) as i32);
                ui.label(RichText::new(format!("{} / {}", fmt(pos), fmt(self.play_dur(&song) as f32))).monospace().size(12.0).color(text_dim()));
                if ui.button("Open in Tunes →").on_hover_text("The tune's page: the score, Arrange, the mix, Feel and ornaments").clicked() {
                    self.s.tunes_lib = false;
                    self.set_page(1);
                }
            } else if ui.add(egui::Button::new(RichText::new("🎵 Tunes & songs").strong().color(Color32::BLACK)).fill(YOURS).corner_radius(8.0)).on_hover_text("Find a tune or song to play along with").clicked() {
                self.s.tunes_lib = true;
                self.set_page(1);
            }
        });
    }

    pub(super) fn view_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("View").color(text_dim()));
            for (i, n) in ["Falling notes", "Score", "Both", "📄 Page"].iter().enumerate() {
                if ui.selectable_label(self.s.view == i as u8, *n).on_hover_text("How the tune is shown: falling notes, the score, both, or a printable page").clicked() {
                    self.s.view = i as u8;
                }
            }
            if self.s.view == 3 {
                ui.label(RichText::new("Tap a note: play from it · hold one (right-click): loop to it · tap above the staff: write a chord").size(11.5).color(text_dim()));
                // your own chords: back to the tune's, or share them
                if let Some(text) = self.last_abc.clone() {
                    let key = Self::abc_key(&text);
                    let mine = key.as_ref().is_some_and(|k| Self::arrangements().contains_key(k));
                    if mine {
                        ui.label(RichText::new("✎ your chords").size(12.0).color(YOURS));
                        if ui.small_button("↺ The tune's own").on_hover_text("Forget your chords for this tune: back to the ones it came with (or none)").clicked() {
                            let mut all = Self::arrangements();
                            all.remove(key.as_ref().unwrap());
                            Self::save_arrangements_pub(&all);
                            self.reload_keeping_place(&text);
                        }
                        if ui.small_button("📋 Copy with my chords").on_hover_text("The tune's ABC with your chords in it, to send to your session: Noodle opens it with your chords; anything else reads the tune as ever").clicked() {
                            let v = Self::arrangements().remove(key.as_ref().unwrap()).unwrap_or_default();
                            ui.ctx().copy_text(crate::abc::with_noodle_chords(&text, &v));
                            self.song_note = Some("✓ Copied: the tune with your chords, ready to paste".into());
                        }
                    }
                }
                if self.page_loop.is_some() && ui.small_button("✕ Loop").on_hover_text("Stop looping: play on through").clicked() {
                    self.page_loop = None;
                }
                if self.page_shot.is_none() && ui.small_button("💾 Save page").on_hover_text(if cfg!(target_os = "android") { "The page as a PDF (A4) to save, print or send" } else { "The page as a PDF (A4) and a picture (PNG), on paper colours, into Music › Noodle" }).clicked() {
                    self.page_save_start();
                }
                if let Some(m) = &self.page_saved {
                    let ok = m.starts_with('✓');
                    let r = ui.add(egui::Label::new(RichText::new(m).size(11.5).color(if ok { GOOD } else if m.starts_with('✗') { BAD } else { LIVE })).sense(egui::Sense::click()));
                    #[cfg(not(target_os = "android"))]
                    if ok && r.on_hover_text("Click to open the folder").clicked() {
                        let opener = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
                        let _ = std::process::Command::new(opener).arg(crate::export::out_dir()).spawn();
                    }
                    #[cfg(target_os = "android")]
                    let _ = r;
                }
                // the tab line: which instrument (and tuning)
                let names = crate::fretboard::INSTRUMENTS;
                let cur = names.get(self.s.tab_inst as usize).map(|i| i.name.split(" (").next().unwrap_or(i.name)).unwrap_or("No tab");
                egui::ComboBox::from_id_salt("tab_inst").selected_text(format!("Tab: {cur}")).show_ui(ui, |ui| {
                    if ui.selectable_label(self.s.tab_inst == 255, "No tab").on_hover_text("No tab line under the staff").clicked() {
                        self.s.tab_inst = 255;
                    }
                    for (i, inst) in names.iter().enumerate().filter(|(_, i)| i.fretted) {
                        if ui.selectable_label(self.s.tab_inst as usize == i, inst.name).on_hover_text("Write the tab for this instrument").clicked() {
                            self.s.tab_inst = i as u8;
                            // (tenor banjo: Irish GDAE, as the tunes are played)
                            self.s.tab_tuning = crate::fretboard::tunings(i).iter().position(|t| i == 15 && t.0.contains("G D A E")).unwrap_or(0) as u8;
                        }
                    }
                });
                if (self.s.tab_inst as usize) < names.len() {
                    let tunings = crate::fretboard::tunings(self.s.tab_inst as usize);
                    if tunings.len() > 1 {
                        let cur = tunings.get(self.s.tab_tuning as usize).map(|t| t.0).unwrap_or("");
                        egui::ComboBox::from_id_salt("tab_tuning").selected_text(cur).show_ui(ui, |ui| {
                            for (i, t) in tunings.iter().enumerate() {
                                if ui.selectable_label(self.s.tab_tuning as usize == i, t.0).on_hover_text("Write the tab for this tuning").clicked() {
                                    self.s.tab_tuning = i as u8;
                                }
                            }
                        });
                    }
                    // a capo: the frets written from it, the tune sounding where it is
                    let mut c = self.s.tab_capo;
                    ui.label("Capo").on_hover_text("Frets in the tab are counted from the capo; the tune still sounds in its key");
                    if ui.small_button("-").clicked() { c = c.saturating_sub(1); }
                    ui.label(if c == 0 { "none".to_string() } else { c.to_string() });
                    if ui.small_button("+").on_hover_text("Capo up a fret").clicked() { c = (c + 1).min(9); }
                    self.s.tab_capo = c;
                }
            }
            let lbl = if self.s.score_dark { "🌙 Dark staff" } else { "☀ Paper staff" };
            ui.toggle_value(&mut self.s.score_dark, lbl).on_hover_text("Staff colours");
            if self.s.view != 0 {
                ui.toggle_value(&mut self.s.jianpu, "123 Jianpu").on_hover_text("Read the tune in jianpu (numbered notation): 1–7 are the degrees of the major scale on the key shown as 1=, dots above and below change the octave, underlines halve a beat, – holds it, 0 is a rest");
                if self.s.jianpu {
                    self.jp_key_picker(ui);
                }
            }
            if self.s.view != 0 && !self.s.jianpu {
                let names = ["Staff: auto", "Treble", "Treble 8 (an octave down)", "Grand staff"];
                let tips = [
                    "A tune's melody on one treble staff (an octave-down treble for low ones), songs with a bass part on the grand staff",
                    "One treble staff; low notes get ledger lines",
                    "Treble clef with an 8 under it: written an octave above where it sounds (low whistle, guitar, tenor voice)",
                    "Treble and bass together, split at middle C",
                ];
                let cur = (self.s.staff_mode as usize).min(3);
                egui::ComboBox::from_id_salt("staff_mode").selected_text(names[cur].split(" (").next().unwrap_or("")).width(96.0).show_ui(ui, |ui| {
                    for i in 0..4 {
                        ui.selectable_value(&mut self.s.staff_mode, i as u8, names[i]).on_hover_text(tips[i]);
                    }
                });
            }
            let w = (self.s.written as usize).min(WRITTEN.len() - 1);
            egui::ComboBox::from_id_salt("written").selected_text(WRITTEN[w].0.split(" (").next().unwrap_or("")).width(118.0).show_ui(ui, |ui| {
                for (i, (n, _)) in WRITTEN.iter().enumerate() {
                    ui.selectable_value(&mut self.s.written, i as u8, *n);
                }
            }).response.on_hover_text("Show the staff in written pitch for your instrument (sax, clarinet, whistle…)");
            ui.separator();
            let was = self.scale_on;
            ui.toggle_value(&mut self.scale_on, RichText::new("🎼 Scale").strong());
            if was != self.scale_on {
                self.rebuild_walk();
                if !self.scale_on {
                    self.walk = false;
                    self.p.scale_snap.store(false, Relaxed);
                }
            }
            let mut changed = false;
            egui::ComboBox::from_id_salt("root").selected_text(ROOTS[self.s.scale_root].0).width(46.0).height(400.0).show_ui(ui, |ui| {
                for (i, r) in ROOTS.iter().enumerate() {
                    changed |= ui.selectable_value(&mut self.s.scale_root, i, r.0).changed();
                }
            });
            let sidx = self.s.scale_idx.min(SCALES.len() - 1);
            egui::ComboBox::from_id_salt("scale").selected_text(SCALES[sidx].name).width(240.0).height(600.0).show_ui(ui, |ui| {
                let te = ui.add(egui::TextEdit::singleline(&mut self.scale_filter).hint_text(format!("🔍 search {} scales & other names…", SCALES.len())).desired_width(200.0));
                if !te.has_focus() && self.scale_filter.is_empty() {
                    te.request_focus(); // type straight away; keys don't play notes while searching
                }
                let f = self.scale_filter.to_lowercase();
                let mut group = "";
                for (i, sc) in SCALES.iter().enumerate() {
                    if !f.is_empty()
                        && !sc.name.to_lowercase().contains(&f)
                        && !sc.aka.to_lowercase().contains(&f)
                        && !sc.group.to_lowercase().contains(&f)
                        && !sc.hint.to_lowercase().contains(&f)
                    {
                        continue;
                    }
                    if sc.group != group {
                        group = sc.group;
                        ui.label(RichText::new(group).size(11.0).color(YOURS));
                    }
                    let label = if sc.aka.is_empty() {
                        egui::text::LayoutJob::simple_singleline(sc.name.into(), FontId::proportional(14.0), fg())
                    } else {
                        let mut j = egui::text::LayoutJob::default();
                        j.append(sc.name, 0.0, egui::TextFormat::simple(FontId::proportional(14.0), fg()));
                        j.append(&format!("   {}", sc.aka), 0.0, egui::TextFormat::simple(FontId::proportional(11.5), text_dim()));
                        j
                    };
                    changed |= ui.selectable_value(&mut self.s.scale_idx, i, label).changed();
                }
            });
            if changed {
                self.scale_on = true;
                self.scale_filter.clear();
                self.rebuild_walk();
            }
            if self.scale_on {
                let mut snap = self.p.scale_snap.load(Relaxed);
                if ui.toggle_value(&mut snap, "Snap").on_hover_text("Wrong notes get bent to the nearest scale note — can't play a bum note").changed() {
                    self.p.scale_snap.store(snap, Relaxed);
                }
                if ui.toggle_value(&mut self.walk, "Walk it").on_hover_text("Play the scale up and down one note at a time; the next note is outlined").changed() {
                    self.walk_pos = 0;
                    self.walk_laps = 0;
                }
                // plays the scale by itself: the tune you have loaded stays loaded
                const HEAR_ID: i32 = 990_001;
                let on = self.orn_play.ex.load(Relaxed) == HEAR_ID;
                if ui.button(if on { "■ Stop" } else { "▶ Hear the scale" }).on_hover_text("Plays the scale up and back down; the tune you have loaded stays loaded").clicked() {
                    if on {
                        self.orn_play.gen.fetch_add(1, Relaxed);
                        self.orn_play.ex.store(-1, Relaxed);
                    } else {
                        let steps = super::scales_ui::scale_steps(ROOTS[self.s.scale_root].1, SCALES[sidx].steps, 320);
                        self.orn_help_play(HEAR_ID, steps, ui.ctx().clone());
                    }
                }
                let sp = self.speller();
                let alt = theory::character(SCALES[sidx].steps).altered;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    for st in SCALES[sidx].steps {
                        let n = sp.name((ROOTS[self.s.scale_root].1 + st) % 12);
                        let c = if *st == 0 { SC_ROOT } else if alt & (1 << st) != 0 { SC_CHAR } else { pick(GOOD, Color32::from_rgb(0x1a, 0x8a, 0x3e)) };
                        ui.label(RichText::new(n).strong().size(15.0).color(c)).on_hover_text(theory::degree_name(SCALES[sidx].steps, *st));
                    }
                });
                let mut keys = self.s.scale_style == 0;
                if ui.toggle_value(&mut keys, "Colour keys").on_hover_text("On: whole keys coloured — red root, purple for the notes that give the scale its character, green for the rest, grey for notes outside the scale. Off: small dots.").changed() {
                    self.s.scale_style = if keys { 0 } else { 1 };
                }
                if self.walk {
                    ui.label(RichText::new(format!("step {}/{} · laps {}", self.walk_pos + 1, self.walk_seq.len(), self.walk_laps)).color(YOURS));
                }
            }
        });
        if self.scale_on {
            let sc = &SCALES[self.s.scale_idx.min(SCALES.len() - 1)];
            let root_pc = ROOTS[self.s.scale_root].1;
            let ch = theory::character(sc.steps);
            let sp = self.speller();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let chip = |ui: &mut egui::Ui, c: Color32, t: String| {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                    ui.painter().rect_filled(r, 3.0, c);
                    ui.label(RichText::new(t).size(13.0).strong());
                };
                let short = sc.name.split(" (").next().unwrap_or(sc.name).trim_start_matches("Irish/Scottish: ");
                ui.label(RichText::new(format!("{} {} =", sp.name(root_pc), short)).size(13.0));
                ui.label(RichText::new(theory::describe(sc.steps)).size(13.0).strong().color(fg()));
                ui.add_space(10.0);
                chip(ui, SC_ROOT, format!("root {}", sp.name(root_pc)));
                if ch.altered != 0 {
                    let notes: Vec<String> = (0..12u8).filter(|i| ch.altered & (1 << i) != 0).map(|i| format!("{} ({})", sp.name((root_pc + i) % 12), theory::degree_name(sc.steps, i))).collect();
                    chip(ui, SC_CHAR, format!("what makes it {}: {}", short, notes.join(", ")));
                }
                chip(ui, SC_WHITE, "rest of the scale".into());
            });
            let mut line = String::new();
            if !sc.aka.is_empty() {
                line.push_str(&format!("Also called: {}.  ", sc.aka));
            }
            line.push_str(sc.hint);
            if !line.is_empty() {
                ui.label(RichText::new(line).size(11.5).color(text_dim()));
            }
        }

    }

    /// Tunes page: the tune's controls (transport, key, Feel, ornaments, Arrange, mix, play along).
    /// Melody against the band, and how much the tune swings.
    fn tune_mix(&mut self, ui: &mut egui::Ui) {
        let band = self.song.as_ref().map(|s| s.notes.iter().any(|n| n.ch != 0)).unwrap_or(false);
        let has = self.tune_info.as_ref().map(|i| !i.chords.is_empty()).unwrap_or(false);
        if has && self.s.abc_backing {
            // how the backing plays, and on what
            let (mut st, mut pg) = (self.s.abc_style, self.s.abc_backing_prog);
            let styles = crate::abc::BACKING_STYLES;
            egui::ComboBox::from_id_salt("back_style").selected_text(styles[(st as usize).min(styles.len() - 1)].0).width(96.0).show_ui(ui, |ui| {
                for (i, (n, tip)) in styles.iter().enumerate() {
                    ui.selectable_value(&mut st, i as u8, *n).on_hover_text(*tip);
                }
            }).response.on_hover_text("How the backing plays the chords");
            let sounds = crate::abc::BACKING_SOUNDS;
            let cur = sounds.iter().find(|s| s.1 == pg).map(|s| s.0).unwrap_or("Guitar");
            egui::ComboBox::from_id_salt("back_sound").selected_text(cur).width(96.0).show_ui(ui, |ui| {
                for (n, p) in sounds {
                    ui.selectable_value(&mut pg, p, n);
                }
            }).response.on_hover_text("What the backing plays on");
            if st != self.s.abc_style || pg != self.s.abc_backing_prog {
                self.s.abc_style = st;
                self.s.abc_backing_prog = pg;
                self.reload_tune_feel();
            }
        }
        if band {
            ui.label(RichText::new("Melody").size(12.0).color(text_dim()));
            let mut b = self.s.abc_balance;
            let r = ui.add(egui::Slider::new(&mut b, -1.0..=1.0).show_value(false)).on_hover_text(format!(
                "Melody against the band (chords and drums). Left: melody only · right: band only, to play the tune over it yourself. Now: melody {:.0}% · band {:.0}%. Double-click: even.",
                (1.0 - b).min(1.0) * 100.0,
                (1.0 + b).min(1.0) * 100.0
            ));
            if r.double_clicked() {
                b = 0.0;
            }
            if b != self.s.abc_balance {
                self.s.abc_balance = b;
                self.p.tune_bal.set(b);
            }
            ui.label(RichText::new("Band").size(12.0).color(text_dim()));
        }
        let auto = self.s.abc_swing < 0;
        if ui.selectable_label(!auto, "Swing").on_hover_text("Off: the swing the tune type has (a hornpipe swings, a reel doesn't). On: your own, from straight to full triplet; on jigs it leans on the first of each three.").clicked() {
            self.s.abc_swing = if auto { 30 } else { -1 };
            self.reload_tune_feel();
        }
        if !auto {
            let mut v = self.s.abc_swing;
            let r = ui.add(egui::Slider::new(&mut v, 0..=100).suffix("%").integer());
            self.s.abc_swing = v;
            if r.drag_stopped() || (r.changed() && !r.dragged()) {
                self.reload_tune_feel();
            }
        }
    }

    fn reload_tune_feel(&mut self) {
        if let Some(text) = self.last_abc.clone() {
            self.reload_keeping_place(&text);
        }
    }

    pub(super) fn tune_bar(&mut self, ui: &mut egui::Ui) {
        // song bar
        ui.horizontal_wrapped(|ui| {
            if let Some((_, n)) = &self.score_pending {
                ui.add(egui::Spinner::new());
                let what = if n.to_lowercase().ends_with(".pdf") { format!("Reading the sheet music in {n} (Audiveris, about half a minute)…") } else { format!("Opening {n}…") };
                ui.label(RichText::new(what).color(text_dim()));
            } else if let Some(song) = &self.song {
                ui.label(RichText::new(&song.name).strong().size(14.0));
            } else {
                ui.label(RichText::new("No tune loaded: pick one to play along, Walk it, or play it as a Game").color(text_dim()));
            }
            if let Some(e) = &self.song_err {
                ui.label(RichText::new(e).color(BAD));
            }
            if let Some(n) = &self.song_note {
                ui.label(RichText::new(n).color(GOOD));
            }
            let Some(song) = self.song.clone() else { return };
            let playing = self.p.song_playing.load(Relaxed);
            if ui.button("⏮").on_hover_text("Back to the start").clicked() {
                let _ = self.tx.send(Cmd::SongSeek(0.0));
            }
            if big_toggle(ui, playing, if playing { "⏸" } else { "▶" }, GOOD, Vec2::new(40.0, 22.0)).on_hover_text("Play or pause").clicked() {
                let _ = self.tx.send(Cmd::SongPlay(!playing));
            }
            let mut pos = self.p.song_pos.get() as f32;
            let fmt = |t: f32| format!("{}:{:02}", (t / 60.0) as u32, (t % 60.0) as u32);
            let pd = self.play_dur(&song) as f32;
            ui.label(RichText::new(format!("{} / {}", fmt(pos), fmt(pd))).monospace().size(12.0));
            if ui.add(egui::Slider::new(&mut pos, 0.0..=pd).show_value(false)).on_hover_text("Where you are in the tune (drag to jump)").changed() {
                let _ = self.tx.send(Cmd::SongSeek(pos as f64));
            }
            let mut spd = self.p.song_speed.get() * 100.0;
            if ui.add(egui::Slider::new(&mut spd, 25.0..=150.0).suffix("%").integer().text("speed")).on_hover_text("Play slower to learn it, faster to push yourself (the pitch stays)").changed() {
                self.p.song_speed.set(spd / 100.0);
            }
            self.jam_controls(ui);
            let waiting = self.p.song_waiting.load(Relaxed);
            let wlabel = if waiting { "⏳ Waiting for you" } else { "Wait for me" };
            if ui
                .toggle_value(&mut self.song_wait, RichText::new(wlabel).color(if waiting { YOURS } else { fg() }))
                .on_hover_text("Song pauses at each of YOUR notes until you play them")
                .changed()
            {
                self.p.song_wait.store(self.song_wait, Relaxed);
            }
            let mut sv = self.p.song_vol.get();
            if ui.add(egui::Slider::new(&mut sv, 0.0..=1.0).show_value(false)).on_hover_text("Song volume").changed() {
                self.p.song_vol.set(sv);
            }
            if let Some((si, ii)) = self.set_play {
                if let Some(st) = self.sets.get(si) {
                    let pos = st.items[..=ii.min(st.items.len().saturating_sub(1))].iter().filter(|x| !x.heading).count();
                    let n = st.items.iter().filter(|x| !x.heading).count();
                    ui.label(RichText::new(format!("{} · {pos}/{n}", st.name)).size(12.0).color(YOURS));
                    if ui.button("⏭ Next tune").on_hover_text("On to the next tune in the set").clicked() {
                        self.set_next();
                    }
                }
            }
            if ui.button("✕").on_hover_text("Close song").clicked() {
                self.set_song(None, 0);
            }
        });
        if let Some(song) = self.song.clone() {
            ui.horizontal_wrapped(|ui| {
                if self.song.is_some() {
                    ui.label(RichText::new("Key").color(text_dim())).on_hover_text("Move the whole tune up or down, in semitones. Your keyboard's Transpose is separate.");
                    let k = self.song_key;
                    if ui.small_button("−").on_hover_text("Down a semitone").clicked() {
                        self.set_song_key(k - 1);
                    }
                    let shown = if k == 0 { "as written".to_string() } else { format!("{:+}", k) };
                    if ui.add(egui::Label::new(RichText::new(shown).strong().monospace()).sense(egui::Sense::click())).on_hover_text("Click to put it back as written").clicked() {
                        self.set_song_key(0);
                    }
                    if ui.small_button("+").on_hover_text("Up a semitone").clicked() {
                        self.set_song_key(k + 1);
                    }
                    if ui.small_button("8va↓").on_hover_text("Down an octave").clicked() {
                        self.set_song_key(k - 12);
                    }
                    if ui.small_button("8va↑").on_hover_text("Up an octave").clicked() {
                        self.set_song_key(k + 12);
                    }
                    if let Some((lo, hi)) = self.instrument_compass() {
                        if ui.small_button("⇕ Fit").on_hover_text(format!("Move the tune by octaves into your instrument's range ({}–{}). Tunes from The Session are written where a fiddle plays them; whistles and pipes play most an octave up.", theory::note_name_oct(lo), theory::note_name_oct(hi))).clicked() {
                            self.fit_tune_octave();
                        }
                    }
                    if self.tune_info.is_some() && self.last_abc.is_some() {
                        let has = self.tune_info.as_ref().map(|i| !i.chords.is_empty()).unwrap_or(false);
                        let mut on = self.s.abc_backing;
                        let r = ui.add_enabled(has, egui::Button::new("🎸 Chords").selected(on && has));
                        let r = r.on_hover_text(if has { "Chords on or off" } else { "This tune has no chord symbols" });
                        if r.clicked() {
                            on = !on;
                            self.s.abc_backing = on;
                            let k = self.song_key;
                            let pos = self.p.song_pos.get();
                            let playing = self.p.song_playing.load(Relaxed);
                            let text = self.last_abc.clone().unwrap();
                            self.load_abc(&text);
                            let _ = self.tx.send(Cmd::SongSeek(pos));
                            if playing {
                                let _ = self.tx.send(Cmd::SongPlay(true));
                            }
                            self.set_song_key(k);
                        }
                        self.tune_mix(ui);
                    }
                    ui.separator();
                }

                // the melody plays on your instrument, or on the tune's own
                ui.checkbox(&mut self.s.tune_feel, "Feel").on_hover_text("Play the melody like a person: a reel's swing, a jig's lilt, a little push and pull through each phrase, and — on whistles, flutes and other winds — accents, swells and breaths. Off: exactly as written.");
                ui.label(RichText::new("Ornaments").color(text_dim()));
                let orn_names = ["Auto", "Irish", "Highland", "Off", "Klezmer"];
                egui::ComboBox::from_id_salt("tune_orn")
                    .selected_text(orn_names[(self.s.tune_orn as usize).min(4)])
                    .width(78.0)
                    .show_ui(ui, |ui| {
                        for (i, (n, tip)) in [
                            ("Auto", "Irish on uilleann pipes, whistles and flutes; Highland on Scottish pipes; nothing on anything else"),
                            ("Irish", "Cuts, taps, rolls, crans and pops on any tune, on any sound"),
                            ("Highland", "Gracenotes, doublings, grips, taorluaths, throws and birls on any tune"),
                            ("Off", "Just the notes"),
                            ("Klezmer", "Krekhts (the sob at the end of a held note), dreydlekh (quick turns) and glitshn (slides up into a note) on any tune"),
                        ]
                        .iter()
                        .enumerate()
                        {
                            ui.selectable_value(&mut self.s.tune_orn, i as u8, *n).on_hover_text(*tip);
                        }
                    });
                if !self.orn_marks.is_empty() {
                    ui.checkbox(&mut self.s.orn_colour, "colour").on_hover_text("Colour each ornament on the staff by kind");
                }
                if ui.button("?").on_hover_text("How the ornaments work and how they're fingered: Irish, and Highland pipe gracings").clicked() {
                    self.orn_help = !self.orn_help;
                    self.orn_help_hl = if self.s.tune_orn == 4 || (self.s.tune_orn == 0 && self.tune_info.as_ref().map(|i| is_klezmer(&i.rhythm, &i.title)).unwrap_or(false)) { 2 } else if self.s.tune_orn == 2 || (self.s.tune_orn == 0 && self.s.drone_mode == 1 && matches!(Self::orn_style(self.s.pipe_idx), Some(crate::ornament::Style::Highland))) { 1 } else { 0 };
                }
                ui.separator();
                self.arrange_ui(ui);
                ui.separator();
                ui.label(RichText::new("Melody on").color(text_dim()));
                let mine = self.s.tune_mine;
                if ui.selectable_label(mine, "your sound").on_hover_text(format!("The tune's melody plays on the instrument you're on ({})", self.preset_name(self.s.main))).clicked() {
                    self.s.tune_mine = true;
                }
                if ui.selectable_label(!mine, "the tune's own").on_hover_text("The tune plays on the instruments written in it").clicked() {
                    self.s.tune_mine = false;
                }
                ui.end_row();
                if self.arr.is_some() {
                    self.arrange_mixer(ui);
                    ui.end_row();
                }
                ui.label(RichText::new("Play along — mute:").color(YOURS)).on_hover_text("Click a part to mute it so YOU play it instead. It turns yellow on the staff and the notes you should hit show there. Turn on \"Wait for me\" and the tune pauses until you hit each note. Click again to hear it played.");
                for ch in 0..16u16 {
                    if song.channels & (1 << ch) == 0 {
                        continue;
                    }
                    let prog = song.programs[ch as usize];
                    let is_tune = self.tune_info.is_some();
                    let inst = if ch == 9 {
                        "Drums".to_string()
                    } else if is_tune && ch == 0 {
                        "Melody".to_string()
                    } else if is_tune && ch == 1 {
                        "Chords".to_string()
                    } else if prog >= 0 {
                        self.presets.iter().find(|p| p.bank == 0 && p.prog == prog as i32).map(|p| p.name.clone()).unwrap_or(format!("Prog {}", prog + 1))
                    } else {
                        "Piano".into()
                    };
                    let on = self.song_user & (1 << ch) != 0;
                    let txt = RichText::new(if self.tune_info.is_some() { format!("{}{}", if on { "🔇 " } else { "" }, inst) } else { format!("{}{} · {} ({})", if on { "🔇 " } else { "" }, ch + 1, inst, song.notes_per_ch[ch as usize]) }).size(11.5).color(if on { Color32::BLACK } else { fg() });
                    if ui.add(egui::Button::new(txt).fill(if on { YOURS } else { card_hi() }).corner_radius(10.0)).on_hover_text("This part: click to play it yourself (Noodle goes quiet on it)").clicked() {
                        self.song_user ^= 1 << ch;
                        self.p.song_user.store(self.song_user, Relaxed);
                    }
                }
            });
        }
    }

    pub(super) fn kb_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            self.naming_row(ui);
            ui.separator();
            ui.label(RichText::new("Keys").color(text_dim()));
            for (size, _) in KB_SIZES {
                if ui.selectable_label(self.s.kb_size == size, RichText::new(size.to_string()).size(12.5)).on_hover_text("How many keys the on-screen keyboard shows").clicked() {
                    self.set_kb_size(size);
                }
            }
            if self.s.kb_size < 88 {
                if ui.small_button("◀ oct").on_hover_text("Shift the on-screen keys down an octave").clicked() && self.s.kb_lo >= 12 {
                    self.s.kb_lo -= 12;
                }
                if ui.small_button("oct ▶").on_hover_text("Shift the on-screen keys up an octave").clicked() && self.range().1 + 12 <= 127 {
                    self.s.kb_lo += 12;
                }
                ui.toggle_value(&mut self.s.kb_follow, "Follow").on_hover_text("Slide along when you play outside the visible keys (e.g. after Oct +/−)");
                let (lo, hi) = self.range();
                ui.label(RichText::new(format!("{} – {}", theory::note_name_oct(lo), theory::note_name_oct(hi))).monospace().size(12.0).color(text_dim()));
            }
            ui.separator();
            // the computer keys' octave: A is this C (Z / X move it)
            ui.label(RichText::new("⌨ A =").color(text_dim())).on_hover_text("Your computer keys: A W S E D F T G Y H U J K… play notes from this C. Z / X move them an octave.");
            if ui.small_button("◀").on_hover_text("Computer keys down an octave (Z)").clicked() {
                self.s.kb_octave = (self.s.kb_octave - 1).max(0);
            }
            ui.label(RichText::new(format!("C{}", self.s.kb_octave)).monospace().size(12.5).strong());
            if ui.small_button("▶").on_hover_text("Computer keys up an octave (X)").clicked() {
                self.s.kb_octave = (self.s.kb_octave + 1).min(8);
            }
            ui.separator();
            // on-screen wheels: what a keyboard's bend and mod wheels, an expression pedal and a
            // portamento switch would send, for when there's no controller (or it has none)
            ui.label(RichText::new("Bend").color(text_dim()));
            let mut b = self.ui_bend;
            let r = ui.add(egui::Slider::new(&mut b, -1.0..=1.0).show_value(false).trailing_fill(false)).on_hover_text("Pitch bend, ±2 semitones: drag and let go, it springs back");
            if r.drag_stopped() || (!r.dragged() && b != 0.0 && !r.changed()) {
                b = 0.0;
            }
            if b != self.ui_bend {
                self.ui_bend = b;
                let v = (8192.0 + b * 8191.0).round().clamp(0.0, 16383.0) as u16;
                let _ = self.tx.send(Cmd::Midi([0xE0, (v & 0x7F) as u8, (v >> 7) as u8]));
            }
            for (label, cc, tip) in [("Mod", 1u8, "Mod wheel: vibrato"), ("Expr", 11u8, "Expression: how loud, under the volume (a swell pedal, a breath)")] {
                ui.label(RichText::new(label).color(text_dim()));
                let cur = if cc == 1 { &mut self.s.ui_mod } else { &mut self.s.ui_expr };
                let before = *cur;
                ui.add(egui::Slider::new(cur, 0..=127).show_value(false)).on_hover_text(tip);
                if *cur != before {
                    let v = *cur;
                    let _ = self.tx.send(Cmd::Midi([0xB0, cc, v]));
                }
            }
            let was = (self.s.porta, self.s.porta_time);
            ui.toggle_value(&mut self.s.porta, "Glide").on_hover_text("Portamento: each note slides in from the last one (recorded and built-in sounds)");
            if self.s.porta {
                ui.add(egui::Slider::new(&mut self.s.porta_time, 0..=127).show_value(false)).on_hover_text("Glide time");
            }
            if self.porta_sent.is_none() {
                // first frame: the saved wheels into the synths
                let _ = self.tx.send(Cmd::Midi([0xB0, 1, self.s.ui_mod]));
                let _ = self.tx.send(Cmd::Midi([0xB0, 11, self.s.ui_expr]));
            }
            if was != (self.s.porta, self.s.porta_time) || self.porta_sent != Some((self.s.porta, self.s.porta_time)) {
                self.porta_sent = Some((self.s.porta, self.s.porta_time));
                let _ = self.tx.send(Cmd::Midi([0xB0, 65, if self.s.porta { 127 } else { 0 }]));
                let _ = self.tx.send(Cmd::Midi([0xB0, 5, self.s.porta_time]));
            }
            ui.separator();
            ui.label(RichText::new("Layout").color(text_dim()));
            for (i, n) in ["Classic", "MiniLab 3"].iter().enumerate() {
                if ui.selectable_label(self.s.layout == i as u8, *n).on_hover_text("Classic: Noodle's own layout. MiniLab 3: laid out like Arturia's controller").clicked() {
                    self.s.layout = i as u8;
                    if i == 1 && self.s.kb_size == 88 {
                        self.set_kb_size(25);
                    }
                }
            }
            ui.separator();
            ui.label(RichText::new("Controller").color(text_dim()));
            let mut names: Vec<&str> = vec!["Auto-detect", "Off (raw MIDI)", "Arturia MiniLab 3"];
            names.extend(crate::controllers::PRESETS.iter().map(|p| p.name));
            egui::ComboBox::from_id_salt("ctrl").selected_text(names[(self.s.controller as usize).min(names.len() - 1)]).width(150.0).show_ui(ui, |ui| {
                for (i, n) in names.iter().enumerate() {
                    ui.selectable_value(&mut self.s.controller, i as u8, *n);
                }
                ui.separator();
                ui.label(RichText::new("Not listed? Right-click any knob in Noodle and turn one on your controller.").size(11.0).color(text_dim()));
            });
            if self.ml3_active {
                ui.label(RichText::new("● MiniLab 3 mapped").size(11.5).color(GOOD)).on_hover_text("Knobs, faders, pads and the main encoder are mapped 1:1");
            } else if let Some(i) = self.ctl_preset {
                let p = &crate::controllers::PRESETS[i];
                let mut tip = String::new();
                for (n, (cc, t)) in crate::controllers::map(p).into_iter().enumerate() {
                    let what = if n < p.knobs.len() { format!("Knob {}", n + 1) } else { format!("Fader {}", n - p.knobs.len() + 1) };
                    tip += &format!("{what} (CC {cc}) → {}\n", target::name(t));
                }
                if !p.note.is_empty() {
                    tip += &format!("\nOn the controller: {}", p.note);
                }
                ui.label(RichText::new(format!("● {} mapped", p.name.split(" (").next().unwrap_or(p.name))).size(11.5).color(GOOD)).on_hover_text(tip);
            }
            if !self.s.learned.is_empty() {
                let tip: String = self.s.learned.iter().map(|(c, t)| format!("CC {c} → {}\n", target::name(*t))).collect();
                if ui.small_button(format!("{} learned ✕", self.s.learned.len())).on_hover_text(format!("{tip}\nClick to forget them")).clicked() {
                    self.s.learned.clear();
                }
            }
            ui.separator();
            ui.label(RichText::new("Wind").color(text_dim()));
            let wn = ["Auto-detect", "Off", "On"];
            egui::ComboBox::from_id_salt("wind").selected_text(wn[self.s.wind.min(2) as usize]).width(96.0).show_ui(ui, |ui| {
                for (i, n) in wn.iter().enumerate() {
                    ui.selectable_value(&mut self.s.wind, i as u8, *n);
                }
            }).response.on_hover_text("EWI / Aerophone / any breath controller: breath → expression");
            if self.wind_active {
                ui.label(RichText::new("● breath").size(11.5).color(ARP));
            }
            ui.label(RichText::new("V view · F2 panels · F1 help").size(11.0).color(text_dim()));
        });
    }

    pub(super) fn help(&mut self, ctx: &egui::Context) {
        if !self.show_help {
            return;
        }
        egui::Window::new("Keys & shortcuts").collapsible(false).resizable(false).open(&mut self.show_help).show(ctx, |ui| {
            egui::Grid::new("help").num_columns(2).spacing([20.0, 6.0]).show(ui, |ui| {
                for (k, v) in [
                    ("A W S E D F T G Y H U J K O L P ;", "play notes (piano layout on your computer keys)"),
                    ("Z / X", "octave down / up for computer keys"),
                    ("← / →", "previous / next sound"),
                    ("Space", "drums play / stop"),
                    ("Esc", "panic: all notes off, stop loop"),
                    ("V", "cycle view: falling notes → score → both"),
                    ("F3 / ☀🌙 button", "dark / light / follow system theme"),
                    ("F2", "hide / show the sound, arp, drum and looper panels"),
                    ("Drag & drop", ".mid songs or .sf2 sound banks onto the window"),
                    ("Knobs", "drag up/down, scroll, Shift = fine, double-click = reset"),
                    ("MIDI", "any keyboard is picked up automatically, even if you plug it in later. Pads on channel 10 play drums. Program Change switches sounds."),
                ] {
                    ui.label(RichText::new(k).strong().monospace());
                    ui.label(v);
                    ui.end_row();
                }
            });
        });
    }
}
