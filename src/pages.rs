// Noodle — the pages: Tunes, Learn, Setup (Play is the main screen in ui.rs).
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`. Some pages show what used to be a floating window (the tune
// library, the ornament how-to, the fingering chart, Get sounds) pinned over the page.

use super::*;

/// A row of sub-tabs; returns the picked one.
pub(super) fn sub_tabs(ui: &mut egui::Ui, cur: u8, tabs: &[(u8, &str, &str)]) -> u8 {
    let mut pick = cur;
    ui.horizontal_wrapped(|ui| {
        for (i, n, tip) in tabs {
            let on = cur == *i;
            let b = egui::Button::new(RichText::new(*n).size(14.0).color(if on { Color32::BLACK } else { fg() })).fill(if on { LIVE } else { card_bg() }).corner_radius(6.0);
            if ui.add(b).on_hover_text(*tip).clicked() {
                pick = *i;
            }
        }
    });
    pick
}

impl App {
    pub(super) fn tunes_page(&mut self, ui: &mut egui::Ui) {
        // a tune picked in the library: show it
        let now = self.song.as_ref().map(|s| Arc::as_ptr(s) as usize).unwrap_or(0);
        if self.s.tunes_lib && now != 0 && self.lib_song != usize::MAX && now != self.lib_song {
            self.s.tunes_lib = false;
        }
        self.lib_song = now;
        let cur = if self.s.tunes_lib { 0 } else { 1 };
        let pick = sub_tabs(
            ui,
            cur,
            &[(0, "📚 Library", "Your files, The Session, the klezmer collection, sets, or paste ABC"), (1, "🎼 Tune", "The loaded tune: score, transport, Feel, ornaments, Arrange, mix")],
        );
        if pick != cur {
            self.s.tunes_lib = pick == 0;
        }
        ui.add_space(2.0);
        if self.s.tunes_lib || self.song.is_none() && self.score_pending.is_none() {
            let r = ui.available_rect_before_wrap();
            ui.allocate_rect(r, Sense::hover());
            self.dock = Some((1, r));
            return;
        }
        self.tune_bar(ui);
        self.view_bar(ui);
        ui.add_space(4.0);
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::hover());
        self.views(ui, rect);
    }

    pub(super) fn learn_page(&mut self, ui: &mut egui::Ui) {
        let cur = self.s.learn_tab;
        let pick = sub_tabs(
            ui,
            cur,
            &[
                (0, "🎮 Game", "Notes fall, you hit them on time"),
                (1, "✦ Ornaments", "Cuts, taps, rolls, cranns, gracenotes, krekhtsn: on a staff, slowed down"),
                (2, "🖐 Fingering charts", "Every note of the instrument's chart"),
            ],
        );
        if pick != cur {
            self.s.learn_tab = pick;
            if pick == 0 && !self.game_mode {
                self.set_mode(2);
            } else if pick != 0 && self.game_mode {
                let v = self.s.play_view as usize;
                self.set_mode(v);
            }
        }
        let r = ui.available_rect_before_wrap();
        ui.allocate_rect(r, Sense::hover());
        match self.s.learn_tab {
            0 => {
                if !self.game_mode {
                    self.set_mode(2);
                }
                self.game_screen(ui, r);
            }
            1 => self.dock = Some((2, r)),
            _ => self.dock = Some((3, r)),
        }
    }

    pub(super) fn setup_page(&mut self, ui: &mut egui::Ui) {
        let cur = self.s.setup_tab;
        let pick = sub_tabs(
            ui,
            cur,
            &[
                (0, "🎷 Sounds", "Free recorded instruments to download, and the General MIDI bank"),
                (1, "🔊 Audio & MIDI", "Output, latency, MIDI keyboards in and out"),
                (2, "🎛 Controllers", "Wind controllers (Aerophone, EWI), MiniLab and other keyboards"),
            ],
        );
        self.s.setup_tab = pick;
        ui.add_space(4.0);
        match pick {
            0 => {
                self.bank_row(ui);
                let r = ui.available_rect_before_wrap();
                ui.allocate_rect(r, Sense::hover());
                self.dock = Some((4, r));
            }
            1 => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.audio_midi_setup(ui));
            }
            _ => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.controllers_setup(ui));
            }
        }
    }

    /// The General MIDI bank (the 128 standard sounds).
    fn bank_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("General MIDI bank").color(text_dim()));
            let cur = self.sf_current.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string());
            let txt = self.loading.clone().map(|l| format!("Loading {l}…")).or(cur).unwrap_or_else(|| "none".into());
            let mut pick = None;
            egui::ComboBox::from_id_salt("sf_setup").selected_text(txt).width(220.0).show_ui(ui, |ui| {
                for p in &self.sf_paths {
                    let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let mb = std::fs::metadata(p).map(|m| m.len() / 1_000_000).unwrap_or(0);
                    if ui.selectable_label(Some(p) == self.sf_current.as_ref(), RichText::new(format!("{n}  ({mb} MB)")).strong()).clicked() {
                        pick = Some(p.clone());
                    }
                    ui.label(RichText::new(format!("   {}", sounds::bank_blurb(p))).size(11.0).color(text_dim()));
                }
            });
            if let Some(p) = pick {
                self.load_sf(p);
            }
            ui.label(RichText::new("The 128 standard sounds; recorded instruments below work with any bank. Drop an .sf2 or .sfz on the window to add your own.").size(11.5).color(text_dim()));
        });
    }

    fn audio_midi_setup(&mut self, ui: &mut egui::Ui) {
        let sr = self.p.sample_rate.load(Relaxed).max(1);
        let frames = self.p.audio_frames.load(Relaxed);
        ui.heading("Audio output");
        match &self.audio_info {
            Ok(a) => ui.label(format!("{a} · {:.1} ms buffer", frames as f32 * 1000.0 / sr as f32)),
            Err(e) => ui.label(RichText::new(e).color(BAD)),
        };
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Latency").color(text_dim()));
            if ui.selectable_label(self.s.latency == 0, "System (recommended)").on_hover_text("Use the buffer your sound system already runs; never changes your sound card's setup").clicked() {
                pick = Some(0);
            }
            for f in [32u32, 64, 128, 256, 512, 1024] {
                if ui.selectable_label(self.s.latency == f, format!("{f} ≈ {:.1} ms", f as f32 * 1000.0 / sr as f32)).clicked() {
                    pick = Some(f);
                }
            }
            if ui.button("↻ Reconnect").clicked() {
                pick = Some(self.s.latency);
            }
        });
        if let Some(f) = pick {
            self.restart_audio(f);
        }
        ui.add_space(12.0);
        ui.heading("MIDI in");
        let all = self.devices.lock().map(|d| d.clone()).unwrap_or_default();
        if all.is_empty() {
            ui.label(RichText::new("Nothing plugged in yet.").color(text_dim()));
        }
        let mut toggled = None;
        for n in &all {
            let name = n.trim_start_matches('-').to_string();
            let mut enabled = !n.starts_with('-');
            if ui.checkbox(&mut enabled, &name).changed() {
                toggled = Some((name, enabled));
            }
        }
        if let Some((name, enabled)) = toggled {
            self.s.midi_off.retain(|x| *x != name);
            if !enabled {
                self.s.midi_off.push(name);
            }
            if let Ok(mut b) = self.blocked.lock() {
                *b = self.s.midi_off.clone();
            }
        }
        ui.add_space(12.0);
        ui.heading("MIDI out");
        let mut out = self.s.midi_out;
        if ui.checkbox(&mut out, "Send what I play to other apps (a MIDI port called \"Noodle\")").changed() {
            self.s.midi_out = out;
            self.p.midi_out.store(out, Relaxed);
        }
        let st = self.midi_out_status.lock().map(|s| s.clone()).unwrap_or_default();
        if self.s.midi_out && !st.is_empty() {
            ui.label(RichText::new(st).size(11.0).color(text_dim()));
        }
        ui.add_space(12.0);
        ui.heading("Noodle");
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Theme").color(text_dim()));
            for (i, n) in ["Dark", "Light", "Follow system"].iter().enumerate() {
                if ui.selectable_label(self.s.theme == i as u8, *n).clicked() {
                    self.s.theme = i as u8;
                }
            }
        });
        ui.checkbox(&mut self.s.check_updates, "Check for updates when Noodle starts");
        if ui.button(format!("Noodle {} · check for updates now", crate::VERSION)).clicked() {
            self.updater.check(ui.ctx().clone());
            self.update_open = true;
        }
    }

    fn controllers_setup(&mut self, ui: &mut egui::Ui) {
        ui.heading("Wind controller");
        ui.label(RichText::new("Aerophone, EWI and other breath controllers: Noodle reads breath and shapes the sound with it. Blow and watch the meter.").color(text_dim()));
        self.wind_card(ui);
    }
}
