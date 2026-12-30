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
        let cur = if self.tunes_prac { 2 } else if self.tunes_sheets { 3 } else if self.s.tunes_lib { 0 } else { 1 };
        let pick = sub_tabs(
            ui,
            cur,
            &[
                (0, "📚 Library", "Your files, The Session, the klezmer collection, sets, or paste ABC"),
                (1, "🎼 Tune", "The loaded tune: score, transport, Feel, ornaments, Arrange, mix"),
                (2, "🎧 From a recording", "Learn a tune from a recording or YouTube link: slow it down without changing the pitch, loop a passage, write it down as notation, play along"),
                (3, "🎸 Chord sheets", "A song's words with its chords: paste one from anywhere (or open a ChordPro file), transpose it, capo, chord boxes for guitar, mandolin, bouzouki, banjo, uke or piano, and play along"),
            ],
        );
        if pick != cur {
            self.tunes_prac = pick == 2;
            self.tunes_sheets = pick == 3;
            if pick < 2 {
                self.s.tunes_lib = pick == 0;
            }
        }
        if self.tunes_sheets {
            let r = ui.available_rect_before_wrap();
            ui.allocate_rect(r, Sense::hover());
            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r));
            self.sheets_page(&mut c);
            return;
        }
        ui.add_space(2.0);
        if self.tunes_prac {
            let r = ui.available_rect_before_wrap();
            ui.allocate_rect(r, Sense::hover());
            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r));
            egui::ScrollArea::vertical().id_salt("practice").auto_shrink([false, false]).show(&mut c, |ui| self.practice_page(ui));
            return;
        }
        if self.s.tunes_lib || self.song.is_none() && self.score_pending.is_none() {
            if !self.s.tunes_lib {
                // the Tune tab with nothing loaded: say so, and offer the library under it
                ui.label(RichText::new("No tune loaded yet. Pick one below — or drop a MIDI, ABC, MusicXML or MuseScore file on the window.").size(14.0).color(YOURS));
                ui.add_space(4.0);
            }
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

    /// What a Learn page is for and how to use it: a card at the top until put away (a small
    /// "? How this page works" brings it back). Ear training has its own, with a demonstration.
    fn learn_intro(&mut self, ui: &mut egui::Ui) {
        let tab = self.s.learn_tab;
        let text: &str = match tab {
            0 => "Notes fall towards the keys: play each one as it reaches the line. 🎻 Pick a tune… chooses what to play; Hear the targets plays them for you first; Any octave counts forgives the wrong octave; 🎤 Through the mic lets you play a real instrument instead.",
            9 => "The building blocks, a topic at a time: note lengths and rests, intervals, keys and the circle of fifths, time signatures, dynamics and the signs you'll meet. Every example can be heard.",
            4 => "Pick a scale and a key: it's written on the staff, up and down, with its notes and degrees. ▶ plays it, 🔁 Loop keeps it going to play along with, 🎹 Show on keys lights it on the keyboard, 🖐 Piano fingering shows which fingers, 🎮 Drill it quizzes you on it.",
            5 => "Pick a style and a progression: it's written out in any key you choose. ▶ plays it, 🔁 Loop repeats it to play or improvise over, 🎮 Drill it quizzes you on it.",
            1 => "The ornaments of traditional music — cuts, taps, rolls, cranns, gracenotes, krekhtsn — each on a staff and slowed right down, so you can hear what the fingers do before you try it.",
            2 => "Pick an instrument: every note of its fingering chart. Play a note (on your keyboard or in a tune) and its fingering lights up.",
            8 => "Pick a harmonica, its tuning and key: every hole's blow, draw and bends, lit as you play.",
            6 => "Pick an instrument and its tuning: every note on the neck, lit as you play, and chord shapes to strum (▶ Strum).",
            7 => "Play or sing one note into the mic: the needle shows how far off you are, in cents. Pick an instrument for its strings, or check a whole instrument's tuning note by note.",
            3 => "How a synth makes its sound, an idea at a time: oscillators, the filter, envelopes, the LFO, glide, supersaw, a dance beat. ▶ Try it plays each one; Open the synth → takes you to the real controls.",
            _ => return,
        };
        let bit = 1u32 << (tab as u32).min(31);
        if self.s.learn_intro_hidden & bit != 0 {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("? How this page works").on_hover_text("What this page is for and how to use it").clicked() {
                        self.s.learn_intro_hidden &= !bit;
                    }
                });
            });
            return;
        }
        egui::Frame::new().fill(card_hi()).corner_radius(8.0).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("ℹ").size(18.0).color(YOURS));
                ui.add(egui::Label::new(RichText::new(text).size(14.0)).wrap());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Got it").on_hover_text("Hide this card (? How this page works brings it back)").clicked() {
                        self.s.learn_intro_hidden |= bit;
                    }
                });
            });
        });
        ui.add_space(4.0);
    }

    pub(super) fn learn_page(&mut self, ui: &mut egui::Ui) {
        if self.s.page != 2 {
            return; // left Learn this very frame (its game mustn't switch back on)
        }
        let cur = self.s.learn_tab;
        // five groups, two of them with their own row of pages, so the bar stays short
        const THEORY: [u8; 4] = [9, 4, 5, 1];
        const INSTR: [u8; 3] = [2, 8, 6];
        let group = |t: u8| if THEORY.contains(&t) { 10 } else if INSTR.contains(&t) { 11 } else { t };
        let g = sub_tabs(
            ui,
            group(cur),
            &[
                (0, "🎮 Game", "Notes fall, you hit them on time"),
                (10, "📖 Theory", "The basics (notes, rhythm, intervals, keys, the circle of fifths), scales, chords and ornaments"),
                (11, "♪ Instruments", "Fingering charts for pipes, whistles, flutes and reeds; harmonicas; strings"),
                (12, "👂 Ear", "Ear training: Noodle plays an interval, a chord or a scale and you say which, from easy to hard"),
                (7, "🎯 Tuner", "A tuner on your mic: chromatic to a tenth of a cent, string instruments in standard and alternate tunings, and an intonation check for a whole instrument"),
                (3, "∿ Synth basics", "How a synth makes its sound: oscillators, filter, envelopes, LFO, glide, supersaw, a dance beat — each with a demonstration"),
            ],
        );
        let mut pick = match g {
            10 if !THEORY.contains(&cur) => self.s.learn_theory,
            11 if !INSTR.contains(&cur) => self.s.learn_inst,
            10 | 11 => cur,
            x => x,
        };
        if g == 10 {
            pick = sub_tabs(
                ui,
                pick,
                &[
                    (9, "◔ Basics", "Note lengths, rests, intervals, key signatures, the circle of fifths, time signatures, dynamics and the signs you'll meet — each one you can hear"),
                    (4, "♯ Scales", "Every scale on a staff, up and down, with its notes and degrees — hear it or drill it"),
                    (5, "♫ Chords", "Chord progressions by style — city pop, blues, jazz, bossa, Balkan… — in any key: hear them, see them, drill them"),
                    (1, "✦ Ornaments", "Cuts, taps, rolls, cranns, gracenotes, krekhtsn: on a staff, slowed down"),
                ],
            );
            self.s.learn_theory = pick;
        } else if g == 11 {
            pick = sub_tabs(
                ui,
                pick,
                &[
                    (2, "🖐 Fingering charts", "Every note of each instrument's chart: pipes, whistles, flutes, recorders, sopilkas, xiao, dizi, shakuhachi, reeds, brass, ocarina"),
                    (8, "🎵 Harmonica", "Diatonic and chromatic harmonicas from Brendan Power's tuning charts — Richter, Paddy Richter, PowerBender, PowerDraw and more — in any key: blow, draw and bends, lit as you play"),
                    (6, "🎸 Strings", "Guitar, bass, ukuleles, mandolin, violin family, banjo: where every note is on the neck, lit as you play, and chord shapes"),
                ],
            );
            self.s.learn_inst = pick;
        }
        if pick != cur {
            self.s.learn_tab = pick;
            if pick == 0 && !self.game_mode {
                self.set_mode(2);
            } else if pick != 0 && self.game_mode {
                self.set_mode(0);
            }
        }
        self.learn_intro(ui);
        self.learn_sound();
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
            2 => self.dock = Some((3, r)),
            4 => {
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r));
                self.scales_page(&mut c);
            }
            5 => {
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r));
                self.chords_page(&mut c);
            }
            7 => {
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r));
                egui::ScrollArea::vertical().id_salt("tuner_page").auto_shrink([false, false]).show(&mut c, |ui| self.tuner_page(ui));
            }
            8 => {
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r));
                egui::ScrollArea::vertical().id_salt("harp_page").auto_shrink([false, false]).show(&mut c, |ui| self.harp_page(ui));
            }
            6 => {
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r));
                egui::ScrollArea::vertical().id_salt("strings_page").auto_shrink([false, false]).show(&mut c, |ui| self.strings_page(ui));
            }
            12 => {
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r));
                egui::ScrollArea::vertical().id_salt("ear_page").auto_shrink([false, false]).show(&mut c, |ui| self.ear_page(ui));
            }
            9 => {
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r));
                egui::ScrollArea::vertical().id_salt("theory_page").auto_shrink([false, false]).show(&mut c, |ui| self.theory_basics(ui));
            }
            _ => {
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r));
                self.synth_lessons(&mut c);
            }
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
                (2, "🎮 Controllers", "Game controllers, wind controllers (Aerophone, EWI), MiniLab and other keyboards"),
            ],
        );
        self.s.setup_tab = pick;
        // Pocket, the phone-sized Noodle: back from here
        ui.horizontal(|ui| {
            ui.label(RichText::new("📱 Pocket (the phone-sized Noodle)").color(text_dim()));
            for (v, l) in [(0u8, "On phones"), (1, "Always"), (2, "Never")] {
                if ui.selectable_label(self.s.pocket == v, l).on_hover_text("When Noodle uses the phone layout").clicked() {
                    self.s.pocket = v;
                }
            }
        });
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
                    if ui.selectable_label(Some(p) == self.sf_current.as_ref(), RichText::new(format!("{n}  ({mb} MB)")).strong()).on_hover_text("Use this SoundFont").clicked() {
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
        ui.horizontal_wrapped(|ui| {
            let n = crate::fm::patches().len() - crate::fm::own_patches().len();
            ui.label(RichText::new("DX7 patches").color(text_dim()));
            ui.label(if n == 0 { "Noodle's own 8 FM sounds (Sounds › FM (DX7)). Put DX7 bank files (.syx, 32 voices) in the DX7 folder and restart Noodle to play them.".to_string() } else { format!("{n} from your DX7 banks, plus Noodle's own 8, under Sounds › FM (DX7)") });
            if ui.button("📂 DX7 folder").on_hover_text("Open the folder for DX7 patches (.syx)").clicked() {
                let d = crate::fm::bank_dirs()[0].clone();
                let _ = std::fs::create_dir_all(&d);
                let opener = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
                let _ = std::process::Command::new(opener).arg(d).spawn();
            }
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
                if ui.selectable_label(self.s.latency == f, format!("{f} ≈ {:.1} ms", f as f32 * 1000.0 / sr as f32)).on_hover_text("A smaller buffer is quicker to respond; a bigger one crackles less").clicked() {
                    pick = Some(f);
                }
            }
            if ui.button("↻ Reconnect").on_hover_text("Open the audio output again").clicked() {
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
            if ui.checkbox(&mut enabled, &name).on_hover_text("Listen to this MIDI device (untick to ignore it)").changed() {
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
        if cfg!(target_os = "android") || std::env::var("NOODLE_LINKUI").is_ok() {
            ui.heading("Bluetooth and MIDI out");
            self.midi_link(ui);
        } else {
            self.link_listen_ui(ui);
        }
        ui.add_space(8.0);
        let mut mpe = self.s.mpe_in;
        if ui.checkbox(&mut mpe, "An MPE controller is plugged in (ROLI Seaboard, LinnStrument, Noodle's Wave on a phone…)").on_hover_text("Its notes each come on a channel of their own, with their own bend, slide and pressure. MIDI channels 2–16 become its notes (so channel 10 isn't drums). Noodle switches this on by itself when the controller announces MPE.").changed() {
            self.s.mpe_in = mpe;
            self.p.mpe_in.store(mpe, Relaxed);
        }
        if !cfg!(target_os = "android") {
            ui.add_space(12.0);
            ui.heading("MIDI out");
            let mut out = self.s.midi_out;
            if ui.checkbox(&mut out, "Send what I play to other apps (a MIDI port called \"Noodle\")").on_hover_text("Other music apps can record or play what you play in Noodle").changed() {
                self.s.midi_out = out;
                self.p.midi_out.store(out, Relaxed);
            }
            let st = self.midi_out_status.lock().map(|s| s.clone()).unwrap_or_default();
            if self.s.midi_out && !st.is_empty() {
                ui.label(RichText::new(st).size(11.0).color(text_dim()));
            }
        }
        ui.add_space(12.0);
        ui.heading("Noodle");
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Theme").color(text_dim()));
            for (i, n) in ["Dark", "Light", "Follow system"].iter().enumerate() {
                if ui.selectable_label(self.s.theme == i as u8, *n).on_hover_text("Noodle's colours").clicked() {
                    self.s.theme = i as u8;
                }
            }
        });
        ui.checkbox(&mut self.s.check_updates, "Check for updates when Noodle starts");
        if ui.button(format!("Noodle {} · check for updates now", crate::VERSION)).on_hover_text("See if there's a newer Noodle").clicked() {
            self.updater.check(ui.ctx().clone());
            self.update_open = true;
        }
    }

    fn controllers_setup(&mut self, ui: &mut egui::Ui) {
        self.gamepad_panel(ui);
        let p = self.p.clone();
        let now = now_s(&self.t0);
        ui.heading("Wind controller");
        ui.horizontal_wrapped(|ui| {
            if self.wind_name.is_empty() {
                ui.label(RichText::new("No Aerophone or EWI found by name.").color(text_dim()));
            } else {
                ui.label(RichText::new(format!("● {}", self.wind_name)).color(GOOD).strong());
            }
            let wn = ["Auto-detect", "Off", "On"];
            egui::ComboBox::from_id_salt("wind_setup").selected_text(format!("Wind mode: {}", wn[self.s.wind.min(2) as usize])).width(170.0).show_ui(ui, |ui| {
                for (i, n) in wn.iter().enumerate() {
                    ui.selectable_value(&mut self.s.wind, i as u8, *n);
                }
            });
            if !self.wind_active {
                ui.label(RichText::new("Off: breath is ignored. Turn it On if your controller has another name.").size(11.5).color(text_dim()));
            }
        });
        ui.add_space(8.0);
        ui.horizontal_top(|ui| {
            // live meters: air, bite, bend
            let meter = |ui: &mut egui::Ui, name: &str, v: f32, col: Color32, centred: bool| {
                ui.vertical(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(44.0, 170.0), Sense::hover());
                    let pnt = ui.painter();
                    pnt.rect_filled(r, 8.0, gray(35));
                    if centred {
                        let mid = r.center().y;
                        let y = mid - v.clamp(-1.0, 1.0) * r.height() / 2.0;
                        pnt.rect_filled(Rect::from_min_max(Pos2::new(r.left(), y.min(mid)), Pos2::new(r.right(), y.max(mid))), 4.0, col);
                        pnt.line_segment([Pos2::new(r.left(), mid), Pos2::new(r.right(), mid)], Stroke::new(1.0_f32, fg()));
                    } else {
                        let b = v.clamp(0.0, 1.0);
                        pnt.rect_filled(Rect::from_min_max(Pos2::new(r.left(), r.bottom() - b * r.height()), r.max), 8.0, col);
                    }
                    ui.label(RichText::new(name).size(12.0).color(text_dim()));
                });
            };
            meter(ui, "Air", if self.wind_active { p.breath_val.get() } else { 0.0 }, ARP.lerp_to_gamma(LIVE, p.breath_val.get()), false);
            meter(ui, "Bite", p.wind_bite_val.get(), GOOD, false);
            meter(ui, "Bend", self.bend as f32 / 8192.0, YOURS, true);
            ui.add_space(16.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("Teach Noodle your controls: press Learn, then use the control.").color(text_dim()));
                let locked = p.breath_locked.load(Relaxed);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Breath").strong());
                    let t = match (p.breath_src.load(Relaxed), locked) {
                        (0, 0) => "blow, and Noodle locks on to what your controller sends".to_string(),
                        (0, 200) | (200, _) => "aftertouch".to_string(),
                        (0, c) => format!("CC {c} (found by blowing)"),
                        (c, _) => format!("CC {c}"),
                    };
                    ui.label(t);
                });
                let roles: [(u8, &str, u8, &str); 3] = [
                    (1, "Bite → vibrato", p.wind_bite_cc.load(Relaxed), "Bite the mouthpiece"),
                    (2, "Button → cut on the next note", p.wind_cut_cc.load(Relaxed), "Press the button (S1, a thumb key…)"),
                    (3, "Button → roll on the next note", p.wind_roll_cc.load(Relaxed), "Press the other button"),
                ];
                for (id, name, cc, how) in roles {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(name).strong());
                        let learning = matches!(self.wind_learn, Some((r, _)) if r == id);
                        if learning {
                            ui.label(RichText::new(format!("{how}…")).color(YOURS));
                            if ui.button("Cancel").on_hover_text("Don't learn this").clicked() {
                                self.wind_learn = None;
                            }
                        } else {
                            ui.label(if cc == 0 { RichText::new("not set").color(text_dim()) } else { RichText::new(format!("CC {cc}")) });
                            if ui.button("Learn").on_hover_text("Learn it: move the control on your device next").clicked() {
                                self.wind_learn = Some((id, now));
                            }
                            if cc != 0 && ui.small_button("✕").on_hover_text("Forget it").clicked() {
                                match id {
                                    1 => p.wind_bite_cc.store(0, Relaxed),
                                    2 => p.wind_cut_cc.store(0, Relaxed),
                                    _ => p.wind_roll_cc.store(0, Relaxed),
                                }
                            }
                        }
                    });
                }
                match p.wind_armed.load(Relaxed) {
                    1 => ui.label(RichText::new("Cut ready: it goes on your next note").color(LIVE)),
                    2 => ui.label(RichText::new("Roll ready: it goes on your next note").color(LIVE)),
                    _ => ui.label(""),
                };
                ui.horizontal(|ui| {
                    let mut c = p.breath_curve.get();
                    if knob(ui, "Response", &mut c, 0.5, ARP, |v| if v < 0.4 { "soft".into() } else if v > 0.6 { "hard".into() } else { "linear".into() }) {
                        p.breath_curve.set(c);
                    }
                    let mut f = p.breath_filter.get();
                    if knob(ui, "Air→Tone", &mut f, 0.3, LIVE, pct) {
                        p.breath_filter.set(f);
                    }
                    let mut d = p.wind_bite_depth.get();
                    if knob(ui, "Vibrato", &mut d, 0.6, GOOD, pct) {
                        p.wind_bite_depth.set(d);
                    }
                });
                ui.label(RichText::new("Air→Tone: soft breath sounds darker, harder opens it up. Response: how quickly the sound swells with breath.").size(11.0).color(text_dim()));
            });
        });
        ui.add_space(10.0);
        ui.label(RichText::new("Works already").strong());
        for t in [
            "Slurs and tonguing: on recorded winds (whistles, chanter, flute…), a new note while one's held slurs into it; a new breath starts a fresh tongued attack.",
            "Fingering: the fingering pane shows the whistle or pipe fingering for whatever note you play, so you can finger sax and learn whistle.",
            "Scenes: a Program Change from the controller switches Noodle's sound.",
            "Bagpipes: breath works the bag — drones keep going through a breath and run dry after a few seconds.",
        ] {
            ui.label(RichText::new(format!("• {t}")).size(12.0));
        }
        ui.add_space(6.0);
        ui.label(RichText::new("Aerophone (AE-30 / Pro, AE-20): set the MIDI CONTROL switch on, and 'MIDI Ctrl Sound' Off so only Noodle sounds. USB is steadier than Bluetooth on Windows.").size(11.5).color(text_dim()));
    }
}
