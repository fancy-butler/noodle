// Noodle — fingering charts and playing a tune as another instrument.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

impl App {
    /// Fingering panel: follows the sound (auto), always shown, or off.
    /// Playing as a real instrument (Play as), here. The Synth view is free play whatever the
    /// Keyboard view was set to: no range limit, no fingerings, its own sound — and the setting
    /// is still there when you go back.
    pub(super) fn real_instrument(&self) -> bool {
        self.s.kb_inst.is_some() && !self.synth_view()
    }

    pub(super) fn synth_view(&self) -> bool {
        self.s.page == 0 && self.s.play_view == 5
    }

    pub(super) fn fingering_visible(&mut self) -> bool {
        if self.synth_view() {
            return false;
        }
        if self.real_instrument() && !self.acc_mode && !self.oc_mode && !self.game_mode {
            return true;
        }
        match self.s.fing_mode {
            1 => true,
            2 => false,
            _ => {
                // what are we emulating? the bagpipe module wins, then the sound's name
                let want = if self.s.drone_mode == 1 {
                    // the chart you're on if it's for this pipe (open or covered), else the pipe's own
                    if crate::fingering::pipe_for_chart(self.s.fing_idx) == Some(self.s.pipe_idx) {
                        Some((self.s.fing_idx, self.s.fing_tr))
                    } else {
                        crate::fingering::chart_for_pipe(self.s.pipe_idx).map(|c| (c, 0))
                    }
                } else {
                    crate::fingering::chart_for_sound(&self.preset_name(self.s.main))
                };
                let key = format!("{:?}{:?}", self.s.main, want);
                if key != self.fing_auto_key {
                    self.fing_auto_key = key;
                    if let Some((c, t)) = want {
                        self.s.fing_idx = c;
                        self.s.fing_tr = t;
                    }
                }
                want.is_some()
            }
        }
    }

    /// Fingering as a side pane you can open and close: big charts, now and next.
    pub(super) fn fingering_pane(&mut self, ctx: &egui::Context) {
        use crate::fingering::{lookup, parse, CHARTS};
        // the Uilleann page draws its own fingering
        if self.uil_mode || !self.fingering_visible() {
            return;
        }
        if !self.s.fing_pane {
            egui::SidePanel::right("fing_tab").exact_width(30.0).resizable(false).frame(egui::Frame::new().fill(panel())).show(ctx, |ui| {
                let r = ui.max_rect();
                let resp = ui.allocate_rect(r, Sense::click());
                let p = ui.painter();
                if resp.hovered() {
                    p.rect_filled(r, 0.0, card_hi());
                }
                p.text(Pos2::new(r.center().x, r.top() + 18.0), Align2::CENTER_CENTER, "◂", FontId::proportional(16.0), YOURS);
                let word = "FINGERING";
                for (i, ch) in word.chars().enumerate() {
                    p.text(Pos2::new(r.center().x, r.top() + 44.0 + i as f32 * 15.0), Align2::CENTER_CENTER, ch.to_string(), FontId::proportional(12.0), fg());
                }
                if resp.on_hover_text("Open the fingering pane").clicked() {
                    self.s.fing_pane = true;
                }
            });
            return;
        }
        let idx = self.s.fing_idx.min(CHARTS.len() - 1);
        egui::SidePanel::right("fing_pane").resizable(true).default_width(self.s.fing_pane_w.clamp(260.0, 900.0)).width_range(240.0..=1000.0).frame(egui::Frame::new().fill(panel()).inner_margin(egui::Margin::same(10))).show(ctx, |ui| {
            self.s.fing_pane_w = ui.available_width() + 20.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new("FINGERING").size(13.0).strong().color(text_dim()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("▸ Hide").on_hover_text("Fold the pane away (it stays as a tab on the right)").clicked() {
                        self.s.fing_pane = false;
                    }
                    if ui.button("⊞ Whole chart").on_hover_text("Every note of this instrument's fingering chart at once").clicked() {
                        self.show_chart = !self.show_chart;
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                let mut picked_chart = false;
                egui::ComboBox::from_id_salt("fing").selected_text(CHARTS[idx].name).width(200.0).show_ui(ui, |ui| {
                    for (i, c) in CHARTS.iter().enumerate() {
                        if ui.selectable_value(&mut self.s.fing_idx, i, c.name).on_hover_text(format!("From: {}", c.source)).clicked() {
                            self.s.fing_tr = 0;
                            picked_chart = true;
                        }
                    }
                });
                if picked_chart {
                    self.chart_picked();
                }
                if !CHARTS[idx].trans.is_empty() {
                    let tr = CHARTS[idx].trans;
                    let ti = self.s.fing_tr.min(tr.len() - 1);
                    egui::ComboBox::from_id_salt("fing_tr").selected_text(tr[ti].0).width(110.0).show_ui(ui, |ui| {
                        for (i, t) in tr.iter().enumerate() {
                            ui.selectable_value(&mut self.s.fing_tr, i, t.0);
                        }
                    });
                }
                ui.toggle_value(&mut self.s.fing_any, "any 8va").on_hover_text("Notes outside the instrument's range show the same note in its range");
            });
            if !self.acc_mode && !self.oc_mode {
                self.chart_sound_row(ui, idx);
            }
            let chart = &CHARTS[idx];
            let tr: i8 = chart.trans.get(self.s.fing_tr.min(chart.trans.len().saturating_sub(1))).map(|t| t.1).unwrap_or(0);
            let held = (0..128u8).rev().find(|k| self.held[0][*k as usize] > 0);
            let now_key = held.or(self.last_live);
            let next_key = self.next_target();
            let avail = ui.available_size();
            let foot = 34.0;
            let (r, _) = ui.allocate_exact_size(Vec2::new(avail.x, (avail.y - foot).max(200.0)), Sense::hover());
            // now big on top, next smaller underneath; side by side when the pane is wide
            let wide = r.width() > r.height() * 0.9;
            let (now_r, next_r) = if wide {
                let split = r.left() + r.width() * 0.6;
                (Rect::from_min_max(r.min, Pos2::new(split - 6.0, r.bottom())), Rect::from_min_max(Pos2::new(split + 6.0, r.top() + r.height() * 0.2), r.max))
            } else {
                let split = r.top() + r.height() * 0.62;
                (Rect::from_min_max(r.min, Pos2::new(r.right(), split - 6.0)), Rect::from_min_max(Pos2::new(r.left() + r.width() * 0.15, split + 6.0), Pos2::new(r.right() - r.width() * 0.15, r.bottom())))
            };
            ui.painter().rect_filled(now_r, 12.0, card_bg());
            ui.painter().rect_filled(next_r, 12.0, card_bg().gamma_multiply(0.7));
            let speller = self.speller();
            let mut flagged = false;
            let mut draw = |rect: Rect, key: Option<u8>, ghost: bool, prefix: &str| {
                let rect = rect.shrink(10.0);
                match key {
                    Some(k) => {
                        let found = lookup(chart, k, self.s.fing_any, tr);
                        let name = if tr != 0 && chart.name.starts_with("Sax") { format!("{} wr.", theory::note_name_oct((k as i32 - tr as i32).clamp(0, 127) as u8)) } else { theory::note_name_oct(k) };
                        let label = match found {
                            Some((e, exact)) => {
                                if e.check {
                                    flagged = true;
                                }
                                let jp = if self.s.jianpu { format!(" · {}", self.jp_chart_text(chart, tr as i32, k)) } else { String::new() };
                                let tip = crate::fingering::tip(e.states).map(|t| format!("\n{t}")).unwrap_or_default();
                                format!("{prefix}{}{jp}{}{}{tip}", if speller.name(k % 12).len() > 0 { name } else { String::new() }, if exact { "" } else { " (8va)" }, if e.check { " ?" } else { "" })
                            }
                            None => format!("{prefix}{name} — not on this instrument"),
                        };
                        let st = found.map(|(e, _)| parse(e.states));
                        crate::pipe_art::draw_fingering(ui.painter(), rect, chart, st.as_deref(), &label, ghost, fg());
                    }
                    None => crate::pipe_art::draw_fingering(ui.painter(), rect, chart, None, if ghost { "next —" } else { "play a note" }, ghost, fg()),
                }
            };
            draw(now_r, now_key, false, "");
            if next_key.is_some() {
                draw(next_r, next_key, true, "next ");
            } else {
                ui.painter().text(next_r.center(), Align2::CENTER_CENTER, "Walk it, Game\nor a song shows\nthe next one here", FontId::proportional(12.0), text_dim());
            }
            if flagged {
                ui.label(RichText::new("? = hard to read on the source chart — please confirm").size(11.0).color(YOURS));
            } else if !chart.note.is_empty() {
                ui.label(RichText::new(chart.note).size(11.0).color(text_dim()));
            }
        });
    }

    pub(super) fn chart_window(&mut self, ctx: &egui::Context) {
        use crate::fingering::{parse, CHARTS};
        if !self.show_chart && !self.docked(3) {
            return;
        }
        // on the Learn page you can look at any chart without changing what you play
        let learn = self.docked(3);
        // your instrument: what you play as (Play › Real instrument), or the piano itself
        let yours = self.s.kb_inst.clone();
        let your_name = yours.clone().unwrap_or_else(|| "Piano / keyboard".into());
        let piano_view = learn && self.s.learn_chart.is_none() && yours.is_none();
        let idx = if learn { self.s.learn_chart.unwrap_or(self.s.fing_idx) } else { self.s.fing_idx }.min(CHARTS.len() - 1);
        let chart = &CHARTS[idx];
        let title = if piano_view { "Piano — scale fingering".to_string() } else { format!("{} — every note", chart.name) };
        let mut open = true;
        let mut hear: Option<u8> = None;
        let mut aim: Option<u8> = None;
        let mut trill: Option<(u8, u8)> = None;
        let tr = chart.trans.get(self.s.learn_tr.min(chart.trans.len().saturating_sub(1))).map(|t| t.1).unwrap_or(0) as i32;
        self.dockable(egui::Window::new(title).open(&mut open).collapsible(false).resizable(true).default_width(980.0), 3).show(ctx, |ui| {
            if learn {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Instrument").color(text_dim()));
                    let shown = if piano_view { format!("🎹 {your_name} (yours)") } else if self.s.learn_chart.is_none() { format!("{} (yours)", chart.name) } else { chart.name.to_string() };
                    egui::ComboBox::from_id_salt("learn_chart").selected_text(RichText::new(shown).size(15.0)).width(300.0).show_ui(ui, |ui| {
                        // yours first, always
                        if ui.selectable_label(self.s.learn_chart.is_none(), RichText::new(format!("↩ {your_name} — your instrument")).strong()).on_hover_text("Back to the chart for the instrument you play").clicked() {
                            self.s.learn_chart = None;
                        }
                        ui.separator();
                        for (i, c) in CHARTS.iter().enumerate() {
                            if ui.selectable_label(self.s.learn_chart == Some(i), c.name).on_hover_text("Show this instrument's fingerings").clicked() {
                                self.s.learn_chart = Some(i);
                                self.s.learn_tr = 0;
                            }
                        }
                    });
                    if self.s.learn_chart.is_some() && ui.button(RichText::new(format!("↩ Back to {your_name}")).size(14.0)).on_hover_text("Your instrument (set in Play › Real instrument; piano if none)").clicked() {
                        self.s.learn_chart = None;
                    }
                    if !piano_view && !chart.trans.is_empty() {
                        let ti = self.s.learn_tr.min(chart.trans.len() - 1);
                        egui::ComboBox::from_id_salt("learn_tr").selected_text(chart.trans[ti].0).show_ui(ui, |ui| {
                            for (i, t) in chart.trans.iter().enumerate() {
                                ui.selectable_value(&mut self.s.learn_tr, i, t.0);
                            }
                        });
                    }
                    ui.separator();
                    self.mic_row(ui);
                });
                if piano_view {
                    self.piano_chart(ui);
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(if self.mic.is_some() { "Click a fingering to aim for it (and hear it); play, and the chart lights up the note you're on." } else { "Click a fingering to hear its note." }).size(12.0).color(text_dim()));
                    if chart.name.starts_with("Ocarina") {
                        ui.label(RichText::new("The small view under each one is the underside: the two thumb holes.").size(12.0).color(text_dim()));
                    }
                });
            }
            ui.label(RichText::new(format!("Transcribed from: {}.  ? = hard to read on that chart, please confirm.", chart.source)).size(11.0).color(text_dim()));
            if chart.name.starts_with("Flute (8-key") {
                ui.label(RichText::new("Read each picture left to right like the flute: the three top-hand holes, then the three bottom-hand ones. Keys on the flute's left side are drawn above the holes (C♮ and B♭ by the top hand, the foot keys E♭ C♯ C at the end); keys on its right side below (G♯, long F, short F). Pressed keys are named under each picture.").size(12.0).color(fg()));
            }
            if chart.name.starts_with("Flute (Boehm") {
                ui.label(RichText::new("Read each picture left to right like the flute: left hand 1-2-3 · G♯ key (up, little finger) · right hand 1-2-3 with the two trill keys above · E♭ key · foot rollers C♯ C B stacked at the end. Underneath: the B♭ thumb lever and the B thumb key; the small B♭ under the right hand is the side lever. Pressed keys are named under each picture.").size(12.0).color(fg()));
            }
            if learn && (self.mic.is_some() || self.tune_target.is_some() || std::env::var("NOODLE_FAKE_HZ").is_ok()) {
                self.tuner_panel(ui, chart, tr);
                ui.add_space(6.0);
            }
            if learn && chart.name.starts_with("Dizi") {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Show").color(text_dim()));
                    ui.selectable_value(&mut self.s.dizi_trill, 0, "The notes");
                    for (n, l) in [(1, "〰 Trills: a semitone"), (2, "a tone"), (3, "a minor 3rd"), (4, "a major 3rd")] {
                        ui.selectable_value(&mut self.s.dizi_trill, n, l).on_hover_text("Trill fingerings from the 6-hole dizi tremolo chart: start on the left one, alternate with the right one. Click to hear it.");
                    }
                });
                if self.s.dizi_trill > 0 {
                    if let Some(p) = self.dizi_trill_grid(ui, chart, tr) {
                        trill = Some(p);
                    }
                    return;
                }
            }
            let heard = if learn { self.reading(tr).map(|r| r.written.round() as i32) } else { None };
            // a wide instrument (the ocarina, seen from above) gets wide cells
            let wide = crate::pipe_art::is_wide(chart);
            // keyed woodwinds get bigger pictures, so each key's shape reads at a glance
            let keyed = chart.holes.iter().filter(|h| matches!(h.0, crate::fingering::Hole::Key | crate::fingering::Hole::KeyL | crate::fingering::Hole::Small)).count() >= 4;
            let cw = if chart.name.starts_with("Ocarina") { 156.0 } else if wide { 250.0 } else if keyed { 112.0 } else { 78.0 };
            let ch = if chart.name.starts_with("Ocarina") { 170.0 } else if wide { 140.0 } else if keyed { 300.0 } else { 230.0 };
            let per_row = ((ui.available_width() / cw) as usize).clamp(4, 16);
            egui::ScrollArea::vertical().max_height(ui.ctx().content_rect().height() - 160.0).show(ui, |ui| {
            for row in chart.fings.chunks(per_row) {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(cw * per_row as f32, ch), Sense::click());
                for (i, e) in row.iter().enumerate() {
                    let cell = Rect::from_min_size(r.min + Vec2::new(i as f32 * cw, 0.0), Vec2::new(cw - 2.0, ch));
                    let st = parse(e.states);
                    let jp = if self.s.jianpu { format!(" {}", self.jp_chart_text(chart, tr, (e.midi as i32 + tr).clamp(0, 127) as u8)) } else { String::new() };
                    let tip = crate::fingering::tip(e.states).map(|t| format!("\n{t}")).unwrap_or_default();
                    let label = format!("{}{jp}{}{}{tip}", theory::note_name_oct(e.midi), if e.alt { " alt" } else { "" }, if e.check { " ?" } else { "" });
                    let label = if chart.name.starts_with("Sax") { format!("{label} wr.") } else { label };
                    if resp.hovered() && resp.hover_pos().map(|p| cell.contains(p)).unwrap_or(false) {
                        ui.painter().rect_filled(cell, 6.0, LIVE.gamma_multiply(0.12));
                    }
                    // the note you're aiming for, and the one you're playing
                    if self.tune_target == Some(e.midi) {
                        ui.painter().rect_stroke(cell, 6.0, Stroke::new(2.0_f32, YOURS), egui::StrokeKind::Inside);
                    }
                    if heard == Some(e.midi as i32) {
                        let ok = self.tune_target.map(|t| t == e.midi).unwrap_or(true);
                        ui.painter().rect_filled(cell, 6.0, if ok { GOOD } else { BAD }.gamma_multiply(0.22));
                    }
                    crate::pipe_art::draw_fingering(ui.painter(), cell, chart, Some(&st), &label, false, if e.check { YOURS } else { fg() });
                    if resp.clicked() && resp.interact_pointer_pos().map(|p| cell.contains(p)).unwrap_or(false) {
                        hear = Some((e.midi as i32 + tr).clamp(0, 127) as u8);
                        aim = Some(e.midi);
                    }
                }
            }
            });
        });
        if let Some((a, b)) = trill {
            // a trill: the two notes alternating, quickly, a dozen times
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                for i in 0..14 {
                    let k = if i % 2 == 0 { a } else { b };
                    let _ = tx.send(Cmd::RawNote { key: k, vel: 92 });
                    std::thread::sleep(std::time::Duration::from_millis(if i == 0 { 260 } else { 80 }));
                    let _ = tx.send(Cmd::RawNote { key: k, vel: 0 });
                }
            });
        }
        if let Some(a) = aim {
            // click the note you're aiming for again to stop aiming
            self.tune_target = if self.tune_target == Some(a) { None } else { Some(a) };
        }
        if let Some(k) = hear {
            let tx = self.tx.clone();
            let _ = tx.send(Cmd::RawNote { key: k, vel: 96 });
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(700));
                let _ = tx.send(Cmd::RawNote { key: k, vel: 0 });
            });
        }
        if !open {
            self.show_chart = false;
        }
    }

    /// The dizi's trill fingerings for one interval: each start note with its two fingerings
    /// side by side. Returns the two notes to play when one is clicked.
    fn dizi_trill_grid(&mut self, ui: &mut egui::Ui, chart: &crate::fingering::Chart, tr: i32) -> Option<(u8, u8)> {
        use crate::fingering::{DIZI_TRILLS, TRILL_NOTES};
        let by = self.s.dizi_trill;
        let low = chart.fings.iter().map(|f| f.midi).min().unwrap_or(69) as i32;
        let mut play = None;
        let (cw, ch) = (78.0, 230.0);
        let pair_w = cw * 2.0 + 14.0;
        let per_row = ((ui.available_width() / pair_w) as usize).clamp(2, 8);
        let list: Vec<&crate::fingering::Trill> = DIZI_TRILLS.iter().filter(|t| t.by == by).collect();
        egui::ScrollArea::vertical().max_height(ui.ctx().content_rect().height() - 160.0).show(ui, |ui| {
            for row in list.chunks(per_row) {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(pair_w * per_row as f32, ch + 34.0), Sense::click());
                for (i, t) in row.iter().enumerate() {
                    let from = low + t.from as i32;
                    let to = from + by as i32;
                    let x = r.min.x + i as f32 * pair_w;
                    let head = Rect::from_min_size(Pos2::new(x, r.min.y), Vec2::new(pair_w - 14.0, 20.0));
                    let jp = |k: i32| if self.s.jianpu { format!(" {}", self.jp_chart_text(chart, tr, (k + tr).clamp(0, 127) as u8)) } else { String::new() };
                    ui.painter().text(head.center(), Align2::CENTER_CENTER, format!("{}{} tr {}{}", theory::note_name_oct(from.clamp(0, 127) as u8), jp(from), theory::note_name_oct(to.clamp(0, 127) as u8), jp(to)), FontId::proportional(14.0), fg());
                    let a = Rect::from_min_size(Pos2::new(x, r.min.y + 18.0), Vec2::new(cw - 2.0, ch));
                    let b = Rect::from_min_size(Pos2::new(x + cw, r.min.y + 18.0), Vec2::new(cw - 2.0, ch));
                    let note = TRILL_NOTES[t.note as usize];
                    let hovered = resp.hover_pos().map(|p| a.union(b).contains(p)).unwrap_or(false);
                    if hovered {
                        ui.painter().rect_filled(a.union(b), 6.0, LIVE.gamma_multiply(0.12));
                    }
                    let ink = if t.note == 4 || t.note == 1 { YOURS } else { fg() };
                    crate::pipe_art::draw_fingering(ui.painter(), a, chart, Some(&crate::fingering::parse(t.before)), "start", false, ink);
                    crate::pipe_art::draw_fingering(ui.painter(), b, chart, Some(&crate::fingering::parse(t.after)), "⇄ trill", false, ink);
                    if !note.is_empty() {
                        let nr = Rect::from_min_size(Pos2::new(x, a.bottom() - 2.0), Vec2::new(pair_w - 14.0, 18.0));
                        let g = ui.painter().layout(note.to_string(), FontId::proportional(11.0), Color32::from_rgb(0xe0, 0x7a, 0x20), nr.width());
                        ui.painter().galley(nr.min, g, fg());
                    }
                    if resp.clicked() && resp.interact_pointer_pos().map(|p| a.union(b).contains(p)).unwrap_or(false) {
                        play = Some(((from + tr).clamp(0, 127) as u8, (to + tr).clamp(0, 127) as u8));
                    }
                }
            }
            ui.label(RichText::new("From the 6-hole dizi tremolo chart. Wider than a major 3rd, alternate the two notes' ordinary fingerings.").size(11.0).color(text_dim()));
        });
        play
    }

    /// Fingering charts when your instrument is the piano: the scale on a keyboard with the
    /// right hand's fingers above the keys and the left's below.
    fn piano_chart(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Scale").color(text_dim()));
            for (i, r) in ROOTS.iter().enumerate() {
                if ui.selectable_label(self.s.scale_root == i, r.0).on_hover_text("The scale starts on this note").clicked() {
                    self.s.scale_root = i;
                    self.rebuild_walk();
                }
            }
            let cur = SCALES[self.s.scale_idx.min(SCALES.len() - 1)].name;
            let mut pick = None;
            egui::ComboBox::from_id_salt("piano_scale").selected_text(cur).width(220.0).show_ui(ui, |ui| {
                for (i, sc) in SCALES.iter().enumerate() {
                    if ui.selectable_label(self.s.scale_idx == i, sc.name).on_hover_text("Show this scale's fingerings").clicked() {
                        pick = Some(i);
                    }
                }
            });
            if let Some(i) = pick {
                self.s.scale_idx = i;
                self.rebuild_walk();
            }
            if ui.button("♯ All scales…").on_hover_text("Learn › Scales: every scale on a staff, with fingering").clicked() {
                self.s.scales_piano = true;
                self.s.learn_tab = 4;
            }
        });
        let ri = self.s.scale_root.min(ROOTS.len() - 1);
        let sc = &SCALES[self.s.scale_idx.min(SCALES.len() - 1)];
        let root_pc = ROOTS[ri].1;
        let fg_ = crate::piano_fing::fingering(root_pc, sc.steps);
        let speller = theory::Speller::for_scale(ri, sc);
        let base = 60 + root_pc;
        let mut keys: Vec<u8> = sc.steps.iter().map(|s| base + s).collect();
        keys.push(base + 12);
        // a keyboard from the C at or below the root to the B past the top
        let lo = base - root_pc;
        let hi = base + 12 + (11 - root_pc);
        let whites: Vec<u8> = (lo..=hi).filter(|k| !crate::piano_fing::is_black(*k)).collect();
        let w = (ui.available_width() - 40.0).min(1100.0);
        let ww = w / whites.len() as f32;
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 300.0), Sense::hover());
        let p = ui.painter_at(r);
        let top = r.top() + 50.0;
        let kh = 170.0;
        let x_white = |k: u8| r.left() + whites.iter().position(|x| *x == k).unwrap_or(0) as f32 * ww;
        let center = |k: u8| if crate::piano_fing::is_black(k) { x_white(k - 1) + ww } else { x_white(k) + ww / 2.0 };
        for &k in &whites {
            let on = keys.contains(&k);
            let rect = Rect::from_min_size(Pos2::new(x_white(k), top), Vec2::new(ww - 2.0, kh));
            p.rect_filled(rect, 4.0, if on { Color32::from_rgb(0xff, 0xe2, 0xb0) } else { Color32::from_gray(235) });
            p.rect_stroke(rect, 4.0, Stroke::new(1.0_f32, Color32::from_gray(90)), egui::StrokeKind::Inside);
        }
        for k in lo..=hi {
            if crate::piano_fing::is_black(k) {
                let on = keys.contains(&k);
                let rect = Rect::from_min_size(Pos2::new(center(k) - ww * 0.3, top), Vec2::new(ww * 0.6, kh * 0.62));
                p.rect_filled(rect, 3.0, if on { Color32::from_rgb(0xd9, 0x7a, 0x1e) } else { Color32::from_gray(25) });
            }
        }
        // the fingers: right hand above, left hand below; note names on the keys
        for (i, &k) in keys.iter().enumerate() {
            let x = center(k);
            let ny = if crate::piano_fing::is_black(k) { top + kh * 0.62 - 14.0 } else { top + kh - 16.0 };
            p.text(Pos2::new(x, ny), Align2::CENTER_CENTER, speller.name(k % 12), FontId::proportional(13.0), if crate::piano_fing::is_black(k) { Color32::WHITE } else { Color32::from_gray(30) });
            if let Some(f) = fg_.right.get(i) {
                p.circle_filled(Pos2::new(x, top - 22.0), 13.0, LIVE);
                p.text(Pos2::new(x, top - 22.0), Align2::CENTER_CENTER, f.to_string(), FontId::proportional(15.0), Color32::BLACK);
            }
            if let Some(f) = fg_.left.get(i) {
                p.circle_filled(Pos2::new(x, top + kh + 22.0), 13.0, ARP);
                p.text(Pos2::new(x, top + kh + 22.0), Align2::CENTER_CENTER, f.to_string(), FontId::proportional(15.0), Color32::BLACK);
            }
        }
        p.text(Pos2::new(r.left(), top - 22.0), Align2::RIGHT_CENTER, "RH ", FontId::proportional(13.0), LIVE);
        p.text(Pos2::new(r.left(), top + kh + 22.0), Align2::RIGHT_CENTER, "LH ", FontId::proportional(13.0), ARP);
        ui.label(
            RichText::new(format!(
                "{} {} going up: right hand's fingers above the keys, left hand's below (1 = thumb … 5 = little finger). Come down with the same fingers in reverse. {}",
                speller.name(root_pc),
                sc.name,
                if fg_.standard { "This is the standard fingering." } else { "There's no standard fingering for this scale; this one follows the usual rules (thumb off the black keys)." }
            ))
            .size(12.5)
            .color(text_dim()),
        );
        ui.label(RichText::new("Learning another instrument? Pick it above — ↩ brings you back here.").size(12.0).color(text_dim()));
    }

    /// The chart's range, sounding pitch (lowest..highest fingering + transposition).
    pub(super) fn chart_range(&self, idx: usize) -> (u8, u8) {
        let c = &crate::fingering::CHARTS[idx.min(crate::fingering::CHARTS.len() - 1)];
        let tr = c.trans.get(self.s.fing_tr.min(c.trans.len().saturating_sub(1))).map(|t| t.1).unwrap_or(0) as i32;
        let lo = c.fings.iter().map(|f| f.midi).min().unwrap_or(0) as i32 + tr;
        let hi = c.fings.iter().map(|f| f.midi).max().unwrap_or(127) as i32 + tr;
        (lo.clamp(0, 127) as u8, hi.clamp(0, 127) as u8)
    }

    /// Free play vs real range: which instrument range to show on the keys and refuse outside of.
    pub(super) fn apply_range(&mut self) {
        let chart = if self.oc_mode || (!self.acc_mode && !self.game_mode && self.fingering_visible()) { Some(self.s.fing_idx) } else { None };
        let real = if self.oc_mode { self.s.real_range } else { self.real_instrument() };
        self.inst_range = match chart {
            Some(c) if self.oc_mode || real => Some(self.chart_range(c)),
            _ => None,
        };
        let (lo, hi) = match self.inst_range {
            Some(r) if real => r,
            _ => (0, 127),
        };
        self.p.range_lo.store(lo, Relaxed);
        self.p.range_hi.store(hi, Relaxed);
        self.range_chart = chart;
    }

    /// Free play | Real range switch (only when the sound has a fingering chart).
    pub(super) fn range_switch(&mut self, ui: &mut egui::Ui) {
        let Some(c) = self.range_chart else { return };
        let name = crate::fingering::CHARTS[c].name.split(" (").next().unwrap_or("").to_string();
        let (lo, hi) = self.chart_range(c);
        let mut real = self.s.real_range;
        ui.selectable_value(&mut real, false, "Free play").on_hover_text("Every key sounds, like a synth. Fingerings for notes out of range show the same note an octave in.");
        ui.selectable_value(&mut real, true, format!("{name} range")).on_hover_text(format!("Only the notes a real {} plays ({}–{}) sound; the rest flash red. Fingerings exact.", name.to_lowercase(), theory::note_name_oct(lo), theory::note_name_oct(hi)));
        if real != self.s.real_range {
            self.s.real_range = real;
            self.s.fing_any = !real;
        }
    }

    /// The best sound we have for a General MIDI program: the recorded pack if it's installed.
    pub(super) fn best_sound(&mut self, gm: i32) -> (i32, i32) {
        let rec = crate::packs::better_for_gm(gm).filter(|pk| crate::packs::installed(pk)).map(|pk| (sounds::SAMPLE_BANK, sounds::inst_id(&crate::packs::installed_path(pk))));
        match rec {
            Some(bp) => {
                if !self.presets.iter().any(|p| (p.bank, p.prog) == bp) {
                    self.add_native_presets();
                }
                bp
            }
            None => (0, gm),
        }
    }

    /// A chart was picked in the fingering pane: the sound follows (that instrument's sound,
    /// the recorded one if downloaded) unless "Keep my own sound". In Real instrument mode
    /// sync_play_as already does this.
    pub(super) fn chart_picked(&mut self) {
        if self.s.kb_inst.is_some() || self.acc_mode || self.oc_mode || self.game_mode {
            return;
        }
        let c = self.s.fing_idx.min(crate::fingering::CHARTS.len() - 1);
        let t = self.s.fing_tr;
        self.apply_chart_sound(c, t);
        // the chart stays what you picked even if the sound's own name points elsewhere
        // (a sopilka chart on the GM recorder sound, say); with a sound that has no chart
        // at all (kept your piano) the pane switches to always-on so it doesn't vanish
        if crate::fingering::chart_for_sound(&self.preset_name(self.s.main)).is_none() && self.s.drone_mode != 1 && self.s.fing_mode == 0 {
            self.s.fing_mode = 1;
        }
        self.fing_auto_key = format!("{:?}{:?}", self.s.main, crate::fingering::chart_for_sound(&self.preset_name(self.s.main)));
    }

    /// The sound you chose for this chart, if you chose one.
    pub(super) fn chart_sound_pick(&self, c: usize) -> Option<(i32, i32)> {
        let n = crate::fingering::CHARTS.get(c)?.name;
        self.s.chart_sounds.iter().find(|x| x.0 == n).map(|x| (x.1, x.2)).filter(|bp| self.presets.iter().any(|p| (p.bank, p.prog) == *bp))
    }

    pub(super) fn remember_chart_sound(&mut self, c: usize, bp: Option<(i32, i32)>) {
        let n = crate::fingering::CHARTS[c.min(crate::fingering::CHARTS.len() - 1)].name.to_string();
        self.s.chart_sounds.retain(|x| x.0 != n);
        if let Some(bp) = bp {
            self.s.chart_sounds.push((n, bp.0, bp.1));
        }
    }

    /// Put on the chart's sound: the one you picked for it before; else for bagpipe charts the
    /// modelled pipe, for the rest the recorded instrument if downloaded (General MIDI otherwise).
    /// Nothing changes with "Keep my own sound", or while you run the bagpipe module yourself.
    pub(super) fn apply_chart_sound(&mut self, c: usize, t: usize) {
        use crate::fingering::{chart_for_sound, chart_is_closed, gm_for_chart, pipe_for_chart};
        if self.s.keep_sound {
            return;
        }
        let picked = self.chart_sound_pick(c);
        if let (Some(pi), None) = (pipe_for_chart(c), picked) {
            if self.s.drone_mode != 1 {
                self.pipe_auto = true;
                self.s.drone_mode = 1; // chanter on; the drones wait for STRIKE IN
            }
            if self.pipe_auto || self.s.pipe_idx != pi {
                let keep = (self.s.fing_idx, self.s.fing_tr);
                if self.s.pipe_idx != pi {
                    self.select_pipe(pi);
                }
                self.s.fing_idx = keep.0;
                self.s.fing_tr = keep.1;
            }
            self.s.pipe_closed = chart_is_closed(c);
            return;
        }
        if self.s.drone_mode == 1 {
            if !self.pipe_auto {
                return; // your own bagpipe session: leave it alone
            }
            self.set_drone_mode(0);
            self.pipe_auto = false;
        }
        let bp = match picked {
            Some(bp) => bp,
            None => {
                if chart_for_sound(&self.preset_name(self.s.main)) == Some((c, t)) {
                    return; // already on a sound for this very instrument and key
                }
                // a recording made for this very instrument and key (your low D whistle) comes first
                let own = self.presets.iter().find(|p| p.bank == sounds::SAMPLE_BANK && p.name.contains("(recorded)") && chart_for_sound(&p.name) == Some((c, t))).map(|p| (p.bank, p.prog));
                match own {
                    Some(bp) => bp,
                    None => self.best_sound(gm_for_chart(c, t)),
                }
            }
        };
        if bp != self.s.main {
            self.set_preset(false, bp);
        }
    }

    /// Under the chart: the sounds for this instrument, one click each, plus "keep my own sound".
    pub(super) fn chart_sound_row(&mut self, ui: &mut egui::Ui, idx: usize) {
        use crate::fingering::{chart_for_sound, gm_for_chart, pipe_for_chart};
        let gm = gm_for_chart(idx, self.s.fing_tr);
        let mut opts: Vec<(i32, i32)> = self.presets.iter().filter(|p| chart_for_sound(&p.name).map(|x| x.0) == Some(idx)).map(|p| (p.bank, p.prog)).collect();
        if !opts.contains(&(0, gm)) && self.presets.iter().any(|p| (p.bank, p.prog) == (0, gm)) {
            opts.insert(0, (0, gm));
        }
        let pipe = pipe_for_chart(idx);
        let on_pipe = pipe.is_some() && self.s.drone_mode == 1 && Some(self.s.pipe_idx) == pipe;
        let cur = self.s.main;
        // None = the modelled pipe
        let mut pick: Option<Option<(i32, i32)>> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Sound").size(12.0).color(text_dim()));
            let label = if on_pipe && self.p.pipe_rec.load(Relaxed) {
                {
                    let n = self.preset_name(self.s.main);
                    if n.contains("chanter") { n } else { format!("{n} (chanter)") }
                }
            } else if on_pipe {
                format!("Modelled {}", crate::pipes::PIPES[self.s.pipe_idx].name)
            } else if opts.contains(&cur) {
                self.preset_name(cur)
            } else {
                format!("{} (your own)", self.preset_name(cur))
            };
            egui::ComboBox::from_id_salt("chart_sound").selected_text(label).width(220.0).show_ui(ui, |ui| {
                let rec_pk = pipe.and_then(Self::rec_pack);
                if let (Some(pi), Some(pk)) = (pipe, rec_pk) {
                    let have = crate::packs::installed(&pk);
                    let on = on_pipe && self.rec_wanted(pi) && have && !self.s.pipe_sounds.iter().any(|x| x.0 == pi);
                    let label = if have { format!("★ {}", pk.name.replace(" (recorded)", ", recorded")) } else { format!("⬇ {} (download)", pk.name) };
                    if ui.selectable_label(on, label).on_hover_text(pk.credit).clicked() {
                        if !have {
                            self.dl.start(pk, ui.ctx().clone());
                        }
                        self.set_rec_wanted(pi, true);
                        self.s.pipe_sounds.retain(|x| x.0 != pi);
                        pick = Some(None);
                    }
                }
                if let Some(pi) = pipe {
                    let modelled_on = on_pipe && !self.p.pipe_rec.load(Relaxed);
                    if ui
                        .selectable_label(modelled_on, format!("{}Modelled {}", if Self::rec_pack(pi).is_some() { "" } else { "★ " }, crate::pipes::PIPES[pi].name))
                        .on_hover_text("This pipe's own chanter, built from measurements of real ones; drones from the Drone panel (STRIKE IN)")
                        .clicked()
                    {
                        self.set_rec_wanted(pi, false);
                        self.s.pipe_sounds.retain(|x| x.0 != pi);
                        pick = Some(None);
                    }
                }
                let rec_bp = rec_pk.map(|pk| (sounds::SAMPLE_BANK, sounds::inst_id(&crate::packs::installed_path(&pk))));
                if let Some(pi) = pipe {
                    // any bagpipe in your banks can be this pipe's chanter (one note at a time, over the drones)
                    let cands: Vec<(i32, i32, String)> = self
                        .presets
                        .iter()
                        .filter(|p| Some((p.bank, p.prog)) != rec_bp)
                        // the recorded chanters are listed above as themselves
                        .filter(|p| !p.name.contains("chanter (recorded)"))
                        .filter(|p| {
                            let n = p.name.to_lowercase();
                            (p.bank < 128 && p.prog == 109) || ((n.contains("pipe") || n.contains("chanter") || n.contains("uilleann")) && !n.contains("pan") && !n.contains("organ"))
                        })
                        .map(|p| (p.bank, p.prog, p.name.clone()))
                        .collect();
                    if !cands.is_empty() {
                        ui.separator();
                        ui.label(RichText::new(format!("As the chanter — from {}", self.bank_label())).size(11.5).color(text_dim()));
                    }
                    let chosen = self.s.pipe_sounds.iter().find(|x| x.0 == pi).map(|x| (x.1, x.2));
                    for (b, pr, name) in cands {
                        if ui.selectable_label(on_pipe && chosen == Some((b, pr)), format!("{name} (chanter)")).on_hover_text("Played one note at a time over Noodle's drones. If this sound has its own drones built in, turn Noodle's off.").clicked() {
                            self.s.pipe_sounds.retain(|x| x.0 != pi);
                            self.s.pipe_sounds.push((pi, b, pr));
                            pick = Some(None);
                        }
                    }
                    ui.separator();
                }
                for bp in opts.iter().filter(|bp| Some(**bp) != rec_bp) {
                    let rec = bp.0 >= sounds::SAMPLE_BANK;
                    let name = format!("{}{}", if rec { "★ " } else { "" }, self.preset_name(*bp));
                    if ui.selectable_label(!on_pipe && *bp == cur, name).on_hover_text(if rec { "Recorded instrument" } else { "From the sound bank" }).clicked() {
                        pick = Some(Some(*bp));
                    }
                }
                if opts.is_empty() && pipe.is_none() {
                    ui.label(RichText::new("No sound named for this instrument").color(text_dim()));
                }
                ui.separator();
                ui.label(RichText::new("Whatever you pick here sticks to this instrument").size(11.5).color(text_dim()));
            });
            let mut keep = self.s.keep_sound;
            if ui.checkbox(&mut keep, "Keep my own sound").on_hover_text("Picking a chart leaves the sound alone").changed() {
                self.s.keep_sound = keep;
            }
        });
        if let Some(p) = pick {
            // locks this instrument's sound: next time you pick the chart, this is what you get
            match p {
                None => self.remember_chart_sound(idx, None),
                Some(bp) => {
                    if pipe.is_some() || Some(bp) != Some(self.best_sound(gm)) {
                        self.remember_chart_sound(idx, Some(bp));
                    } else {
                        self.remember_chart_sound(idx, None);
                    }
                }
            }
            let keep = self.s.keep_sound;
            self.s.keep_sound = false;
            self.apply_chart_sound(idx, self.s.fing_tr);
            self.s.keep_sound = keep;
            self.fing_auto_key = format!("{:?}{:?}", self.s.main, chart_for_sound(&self.preset_name(self.s.main)));
        }
    }

    /// Computer keys: start A on the C at or below the instrument's lowest note, so they all land in its range.
    pub(super) fn kb_keys_on_chart(&mut self, c: usize) {
        let (lo, _) = self.chart_range(c);
        self.s.kb_octave = (lo as i32 / 12 - 1).clamp(0, 8);
    }

    /// Keyboard mode: free play (None) or play a real instrument (chart, transposition).
    pub(super) fn play_as(&mut self, pick: Option<(usize, usize)>) {
        use crate::fingering::CHARTS;
        match pick {
            Some((c, t)) => {
                let c = c.min(CHARTS.len() - 1);
                if self.s.kb_inst.is_none() {
                    self.play_prev = Some(self.s.main);
                }
                self.s.kb_inst = Some(CHARTS[c].name.to_string());
                self.s.kb_inst_tr = t;
                self.s.fing_idx = c;
                self.s.fing_tr = t;
                self.s.fing_any = false;
                self.s.fing_pane = true;
                self.play_seen = (c, t);
                self.kb_keys_on_chart(c);
                self.play_sound();
            }
            None => {
                self.s.kb_inst = None;
                self.s.fing_any = true;
                self.fing_auto_key.clear();
                if self.pipe_auto && self.s.drone_mode == 1 {
                    self.set_drone_mode(0);
                    self.pipe_auto = false;
                }
                // put back the sound you had, unless you've picked another since
                if let (Some(prev), Some(set)) = (self.play_prev, self.play_set) {
                    if self.s.main == set {
                        self.set_preset(false, prev);
                    }
                }
                self.play_prev = None;
                self.play_set = None;
            }
        }
    }

    /// Switch to the instrument's own sound (unless "keep my sound", or your own bagpipe session).
    pub(super) fn play_sound(&mut self) {
        let (c, t) = self.play_seen;
        self.apply_chart_sound(c, t);
        self.play_set = Some(self.s.main);
    }

    /// The chart or its key changed somewhere else (fingering pane, bagpipe module): follow it.
    pub(super) fn sync_play_as(&mut self) {
        if self.s.kb_inst.is_none() {
            return;
        }
        let now = (self.s.fing_idx.min(crate::fingering::CHARTS.len() - 1), self.s.fing_tr);
        if now != self.play_seen {
            let sound_changes = crate::fingering::gm_for_chart(now.0, now.1) != crate::fingering::gm_for_chart(self.play_seen.0, self.play_seen.1)
                || crate::fingering::pipe_for_chart(now.0) != crate::fingering::pipe_for_chart(self.play_seen.0)
                || self.chart_sound_pick(now.0).is_some();
            self.play_seen = now;
            self.s.kb_inst = Some(crate::fingering::CHARTS[now.0].name.to_string());
            self.s.kb_inst_tr = now.1;
            if sound_changes {
                self.play_sound();
            }
        }
    }

    /// One place to choose: free play like a synth, or a real instrument's range with live fingerings.
    pub(super) fn play_as_row(&mut self, ui: &mut egui::Ui) {
        use crate::fingering::CHARTS;
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Your keys play").size(13.0).strong().color(text_dim()));
            let inst = self.s.kb_inst.is_some();
            let mut want = inst;
            egui::Frame::new().fill(card_bg()).corner_radius(8.0).inner_margin(egui::Margin::same(3)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (v, n, tip) in [
                    (false, "Any sound, every key", "Every key sounds, any sound you like: a regular keyboard"),
                    (true, "Like a real instrument", "Pick a whistle, flute, sax, pipes…: only the notes it really has, its sound, and its fingering shown live as you play"),
                ] {
                    let on = inst == v;
                    let b = egui::Button::new(RichText::new(n).size(14.0).strong().color(if on { Color32::BLACK } else { fg() })).fill(if on { YOURS } else { Color32::TRANSPARENT }).min_size(Vec2::new(0.0, 24.0));
                    if ui.add(b).on_hover_text(tip).clicked() {
                        want = v;
                    }
                }
            });
            if want != inst {
                if want {
                    // start from what the sound already is, if it has a chart
                    let guess = crate::fingering::chart_for_sound(&self.preset_name(self.s.main)).unwrap_or((self.s.fing_idx.min(CHARTS.len() - 1), 0));
                    self.play_as(Some(guess));
                } else {
                    self.play_as(None);
                }
            }
            if let Some(_) = self.s.kb_inst {
                let (c, t) = self.play_seen;
                let mut pick = (c, t);
                egui::ComboBox::from_id_salt("play_as").selected_text(CHARTS[c].name).width(230.0).show_ui(ui, |ui| {
                    for (i, ch) in CHARTS.iter().enumerate() {
                        if ui.selectable_label(i == c, ch.name).on_hover_text(format!("From: {}", ch.source)).clicked() {
                            pick = (i, 0);
                        }
                    }
                });
                let tr = CHARTS[c].trans;
                if !tr.is_empty() {
                    let ti = t.min(tr.len() - 1);
                    egui::ComboBox::from_id_salt("play_as_tr").selected_text(tr[ti].0).width(150.0).show_ui(ui, |ui| {
                        for (i, x) in tr.iter().enumerate() {
                            if ui.selectable_label(i == ti, x.0).on_hover_text("Use this tuning").clicked() {
                                pick = (c, i);
                            }
                        }
                    });
                }
                if pick != (c, t) {
                    self.play_as(Some(pick));
                }
                let (lo, hi) = self.chart_range(c);
                ui.label(RichText::new(format!("{}–{} · fingering live on the right · other keys flash red", theory::note_name_oct(lo), theory::note_name_oct(hi))).size(12.5).color(fg()));
                let mut keep = self.s.keep_sound;
                if ui.checkbox(&mut keep, "Keep my own sound").on_hover_text("Leave the sound alone when you pick an instrument (off: it switches to the instrument's sound, the recorded one if you have it)").changed() {
                    self.s.keep_sound = keep;
                    if !keep {
                        self.play_sound();
                    }
                }
            } else {
                let hint = if self.s.drone_mode == 1 && !self.acc_mode {
                    if self.p.pipe_rec.load(Relaxed) {
                        format!("Keys play {} as the {} chanter, one note at a time. Drones: STRIKE IN on the Drone panel.", self.preset_name(self.s.main), crate::pipes::PIPES[self.s.pipe_idx.min(crate::pipes::PIPES.len() - 1)].name)
                    } else {
                        format!("Keys play the modelled {} chanter (the sound box above is resting). Drones: STRIKE IN on the Drone panel.", crate::pipes::PIPES[self.s.pipe_idx.min(crate::pipes::PIPES.len() - 1)].name)
                    }
                } else { match crate::fingering::chart_for_sound(&self.preset_name(self.s.main)) {
                    Some((c, _)) => format!("Every key sounds. This sound has a {} chart: fingerings show, an octave in where needed.", CHARTS[c].name.split(" (").next().unwrap_or("").to_lowercase()),
                    None => "Pick \"Like a real instrument\" to play a whistle, sax, flute, pipes… with only the notes it has and its fingering shown as you play.".into(),
                } };
                ui.label(RichText::new(hint).size(12.5).color(text_dim()));
            }
        });
    }
}
