// Noodle — Pocket: the phone-sized Noodle. Big tabs of things to play with your fingers —
// keyboard, chord pads, the arpeggiator, the accordion, the stylophone — and the recorder,
// with the sound, the note and the chord you're playing up top. Opens by itself on phones;
// "Full Noodle" goes to the whole thing (and back from Setup).
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;
use std::collections::HashMap;

const TABS: [&str; 10] = ["Keys", "Pads", "Arp", "Accordion", "Stylo", "Record", "Hex", "Tunes", "Ear", "Wave"];
// (the Stylophone tab is labelled Stylo: ten tabs share a phone's width)
const WHITE: [u8; 8] = [0, 2, 4, 5, 7, 9, 11, 12];
const KEYS12: [&str; 12] = ["C", "D♭", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];

const SHARPS12: [&str; 12] = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];

/// Note names for a scale: sharps or flats, whichever gives a seven-note scale each letter once
/// (D Freygish: E♭ and B♭, not D♯ and A♯); otherwise sharps in the sharp keys.
pub(super) fn pc_names(root: u8, steps: &[u8]) -> [&'static str; 12] {
    let once = |tab: &[&str; 12]| {
        let mut l: Vec<char> = steps.iter().filter_map(|s| tab[((root + s) % 12) as usize].chars().next()).collect();
        l.sort();
        l.dedup();
        l.len() == steps.len()
    };
    if steps.len() == 7 && once(&KEYS12) && !once(&SHARPS12) {
        KEYS12
    } else if steps.len() == 7 && once(&SHARPS12) && !once(&KEYS12) {
        SHARPS12
    } else if matches!(root % 12, 2 | 4 | 6 | 7 | 9 | 11) {
        SHARPS12
    } else {
        KEYS12
    }
}

/// What a scale degree does, by how far it is above the root: home (the root), rest (the 3rd and
/// 6th: home's relatives), away (the 2nd and 4th, and a ♭2: they lead off), tension (the 5th, the
/// 7ths and a ♯4: they pull back home). (key fill, button fill)
pub(super) fn degree_colour(iv: u8) -> (Color32, Color32, &'static str) {
    match iv % 12 {
        0 => (Color32::from_rgb(0xff, 0xc8, 0x8a), Color32::from_rgb(0xff, 0x8c, 0x2a), "Home"),
        3 | 4 | 8 | 9 => (Color32::from_rgb(0xf6, 0xe7, 0x9a), Color32::from_rgb(0xd8, 0xb8, 0x30), "Rest"),
        1 | 2 | 5 => (Color32::from_rgb(0xb4, 0xd4, 0xf4), Color32::from_rgb(0x3c, 0x86, 0xd8), "Away"),
        _ => (Color32::from_rgb(0xf4, 0xb4, 0xb8), Color32::from_rgb(0xd8, 0x44, 0x50), "Tension"),
    }
}

#[derive(Default)]
pub(super) struct Pocket {
    /// what each touch area is holding down now (so a slide moves the note, a lift ends it)
    down: HashMap<&'static str, Vec<u8>>,
    /// chord areas held (by area)
    zdown: HashMap<&'static str, Vec<usize>>,
    sustain: bool,
    acc_was: bool,
    /// the MIDI card (Bluetooth, MIDI out, the computer) is open
    pub(super) midi_open: bool,
    /// the Shape screen (the synth in plain words) is open
    pub(super) shape_open: bool,
}

impl App {
    /// Is Pocket the screen right now? Auto: on a phone-sized screen (Android).
    pub(super) fn pocket_on(&self, ctx: &egui::Context) -> bool {
        match self.s.pocket {
            1 => true,
            2 => false,
            _ => {
                if !cfg!(target_os = "android") {
                    return false;
                }
                // the screen's real width in density points (the density-free size): phones
                // are well under 1000 across even lying down, tablets well over
                let (w, native) = ctx.input(|i| (i.content_rect().width() * i.pixels_per_point(), i.viewport().native_pixels_per_point.unwrap_or(1.0)));
                w / native.max(0.5) < 1000.0
            }
        }
    }

    /// Fingers on the screen right now (their positions), and whether this screen is touch.
    pub(super) fn fingers(&self, ui: &egui::Ui) -> Vec<Pos2> {
        if self.touch_seen {
            self.touches.values().copied().collect()
        } else {
            // a mouse (testing on the desktop): the pointer, while pressed
            ui.input(|i| if i.pointer.primary_down() { i.pointer.interact_pos().into_iter().collect() } else { Vec::new() })
        }
    }

    /// Play whatever the fingers are on: `zones` are (area, note), earlier ones win (black keys
    /// over white). Notes start and stop as fingers land, slide and lift.
    pub(super) fn touch_play(&mut self, ui: &egui::Ui, id: &'static str, zones: &[(Rect, u8)]) -> Vec<u8> {
        let mut now: Vec<u8> = Vec::new();
        for f in self.fingers(ui) {
            if let Some((_, k)) = zones.iter().find(|(r, _)| r.contains(f)) {
                if !now.contains(k) {
                    now.push(*k);
                }
            }
        }
        let was = self.pocket.down.remove(id).unwrap_or_default();
        for k in was.iter().filter(|k| !now.contains(k)) {
            self.send_note(*k, false);
        }
        for k in now.iter().filter(|k| !was.contains(k)) {
            self.send_note(*k, true);
        }
        if !now.is_empty() {
            ui.ctx().request_repaint();
        }
        self.pocket.down.insert(id, now.clone());
        now
    }

    /// Like `touch_play`, but each area plays several notes (a chord); returns the areas held.
    fn touch_chords(&mut self, ui: &egui::Ui, id: &'static str, zones: &[(Rect, Vec<u8>)]) -> Vec<usize> {
        let mut now: Vec<usize> = Vec::new();
        for f in self.fingers(ui) {
            if let Some(i) = zones.iter().position(|(r, _)| r.contains(f)) {
                if !now.contains(&i) {
                    now.push(i);
                }
            }
        }
        let was = self.pocket.zdown.remove(id).unwrap_or_default();
        for i in was.iter().filter(|i| !now.contains(i)) {
            for k in &zones.get(*i).map(|z| z.1.clone()).unwrap_or_default() {
                self.send_note(*k, false);
            }
        }
        for i in now.iter().filter(|i| !was.contains(i)) {
            for k in &zones[*i].1 {
                self.send_note(*k, true);
            }
        }
        if !now.is_empty() {
            ui.ctx().request_repaint();
        }
        self.pocket.zdown.insert(id, now.clone());
        now
    }

    /// Let go of everything a touch area holds (when its tab closes).
    pub(super) fn pocket_release_all(&mut self) {
        let all: Vec<u8> = self.pocket.down.drain().flat_map(|(_, v)| v).collect();
        for k in all {
            self.send_note(k, false);
        }
        // chord areas: everything they could have been holding, off
        if !self.pocket.zdown.is_empty() {
            self.pocket.zdown.clear();
            for k in 0..128u8 {
                self.send_note(k, false);
            }
        }
    }

    pub(super) fn pocket(&mut self, ctx: &egui::Context) {
        self.dock = None;
        // ---- the top: sound, note, chord, sustain, MIDI, the way out --------------------------
        egui::TopBottomPanel::top("pocket_top").frame(egui::Frame::new().fill(panel()).inner_margin(egui::Margin::symmetric(8, 6))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("NOODLE").size(18.0).color(Color32::from_rgb(0xff, 0x8c, 0x2a)).strong());
                let name = self.preset_name(self.s.main);
                if ui.add(egui::Button::new(RichText::new(format!("{name}  ▾")).size(16.0)).min_size(Vec2::new(170.0, 34.0))).on_hover_text("Pick a sound").clicked() {
                    self.browser = Some(false);
                }
                let so = self.pocket.shape_open;
                if ui.add(egui::Button::new(RichText::new("◑ Shape").size(15.0)).selected(so).min_size(Vec2::new(0.0, 34.0))).on_hover_text("The sound in plain words: Character, Movement, Pedals, Save as mine").clicked() {
                    self.pocket.shape_open = !so;
                    self.pocket.midi_open = false;
                }
                ui.separator();
                // the last note and the chord you're holding
                let held: Vec<u8> = (0..128u8).filter(|k| self.held.iter().any(|h| h[*k as usize] > 0)).collect();
                let last = self.bars.iter().rev().find(|b| b.src == src::LIVE).map(|b| theory::note_name_oct(b.key)).unwrap_or_else(|| "—".into());
                ui.vertical(|ui| {
                    ui.label(RichText::new("NOTE").size(9.0).color(text_dim()));
                    ui.label(RichText::new(last).size(17.0).strong());
                });
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("CHORD").size(9.0).color(text_dim()));
                    let c = crate::chord_id::name(&held).unwrap_or_else(|| "—".into());
                    ui.label(RichText::new(c).size(17.0).strong().color(Color32::from_rgb(0xd0, 0x7c, 0xff)));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("⛶ Full Noodle").size(13.0)).min_size(Vec2::new(0.0, 34.0))).on_hover_text("The whole app (Setup → Pocket brings this back)").clicked() {
                        self.pocket_release_all();
                        if self.acc_mode {
                            self.exit_accordion();
                        }
                        self.s.pocket = 2;
                    }
                    // MIDI: what's playing Noodle, and where Noodle's notes go — tap for the card
                    let devs = self.devices.lock().map(|d| d.clone()).unwrap_or_default();
                    let mut txt = if devs.is_empty() { "MIDI".to_string() } else { devs[0].clone() };
                    if txt.chars().count() > 14 {
                        txt = txt.chars().take(13).collect::<String>() + "…";
                    }
                    let out = if let Some(n) = self.s.midi_out_to.strip_prefix("dev:") {
                        format!(" → {}", n.chars().take(10).collect::<String>())
                    } else if let Some((_, n)) = crate::link::parse_net(&self.s.midi_out_to) {
                        format!(" → 💻 {}", n.chars().take(10).collect::<String>())
                    } else {
                        String::new()
                    };
                    let dot = if devs.is_empty() && out.is_empty() { text_dim() } else { GOOD };
                    let label = RichText::new(format!("● {txt}{out}  ▾")).size(13.0).color(if self.pocket.midi_open { Color32::BLACK } else { dot });
                    let b = egui::Button::new(label).min_size(Vec2::new(0.0, 34.0)).fill(if self.pocket.midi_open { Color32::from_rgb(0xff, 0x8c, 0x2a) } else { card_hi() });
                    if ui.add(b).on_hover_text("MIDI: Bluetooth pads and keyboards, and sending what you play to other gear or your computer").clicked() {
                        self.pocket.midi_open = !self.pocket.midi_open;
                    }
                    let on = self.pocket.sustain;
                    if big_toggle(ui, on, "Sustain", Color32::from_rgb(0xe8, 0xb4, 0x3c), Vec2::new(96.0, 34.0)).clicked() {
                        self.pocket.sustain = !on;
                        let _ = self.tx.send(Cmd::Midi([0xB0, 64, if self.pocket.sustain { 127 } else { 0 }]));
                    }
                });
            });
        });
        if self.pocket.shape_open {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin::same(12))).show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("Shape the sound");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new(RichText::new("Done").size(15.0)).min_size(Vec2::new(90.0, 36.0))).clicked() {
                                self.pocket.shape_open = false;
                            }
                        });
                    });
                    self.shape_page(ui);
                });
            });
            return;
        }
        if self.pocket.midi_open {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin::same(12))).show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("MIDI");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new(RichText::new("Done").size(15.0)).min_size(Vec2::new(90.0, 36.0))).clicked() {
                                self.pocket.midi_open = false;
                            }
                        });
                    });
                    ui.add_space(6.0);
                    self.midi_link(ui);
                });
            });
            return;
        }
        // ---- the tabs ------------------------------------------------------------------------
        egui::TopBottomPanel::top("pocket_tabs").frame(egui::Frame::new().fill(panel()).inner_margin(egui::Margin { left: 6, right: 6, top: 0, bottom: 4 })).show(ctx, |ui| {
            ui.columns(TABS.len(), |cols| {
                for (i, t) in TABS.iter().enumerate() {
                    let on = self.s.pocket_tab == i as u8;
                    let b = egui::Button::new(RichText::new(*t).size(15.0).color(if on { Color32::BLACK } else { fg() }))
                        .fill(if on { Color32::from_rgb(0xff, 0x8c, 0x2a) } else { card_hi() })
                        .min_size(Vec2::new(cols[i].available_width(), 36.0));
                    if cols[i].add(b).clicked() && !on {
                        self.pocket_tab(i as u8);
                    }
                }
            });
        });
        // the tab's own state, kept right whichever way we got here
        let tab = self.s.pocket_tab;
        // the scale picked here is the arp's mode for Mode chord / Mode run too
        if self.s.pocket_scale > 0 || self.p.arp_notes.load(Relaxed) > 0 {
            let ri = self.s.scale_root.min(ROOTS.len() - 1);
            let m = theory::scale_mask(ROOTS[ri].1 % 12, &SCALES[self.s.scale_idx.min(SCALES.len() - 1)]);
            self.p.scale_mask.store(m, Relaxed);
        }
        self.s.pads_on = tab == 1;
        // the arpeggiator belongs to the Arp tab: on the other tabs your fingers play plain notes
        let arp_want = tab == 2 && self.s.pocket_arp;
        if self.p.arp_on.load(Relaxed) != arp_want {
            self.p.arp_on.store(arp_want, Relaxed);
        }
        if tab == 3 && !self.acc_mode {
            self.enter_accordion();
            self.pocket.acc_was = true;
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(bg()).inner_margin(egui::Margin::symmetric(6, 4))).show(ctx, |ui| match tab {
            1 => self.pocket_pads(ui),
            2 => {
                self.pocket_arp(ui);
                ui.add_space(4.0);
                let rect = ui.available_rect_before_wrap();
                if self.s.pocket_scale > 0 {
                    self.pocket_scale_keys(ui, rect, 1);
                } else {
                    self.pocket_keys(ui, rect, 1);
                }
            }
            3 => {
                let rect = ui.available_rect_before_wrap();
                ui.allocate_rect(rect, Sense::hover());
                self.acc_screen(ui, rect);
            }
            4 => {
                self.stylo_pocket(ui);
            }
            6 => self.pocket_hex(ui),
            8 => {
                egui::ScrollArea::vertical().show(ui, |ui| self.ear_page(ui));
            }
            9 => self.pocket_wave(ui),
            7 => {
                // tunes: the library, the loaded tune on a staff with its transport, reading
                // music off a page (or a photo of one)
                ui.horizontal_wrapped(|ui| {
                    let b = |s: &str| egui::Button::new(RichText::new(s).size(15.0)).min_size(Vec2::new(0.0, 36.0));
                    if crate::platform::HAS_CAMERA && ui.add(b("📸 Scan music")).on_hover_text("Photograph a page of jianpu: Noodle reads it into a tune you can play, arrange and see on a staff").clicked() {
                        self.s.tunes_lib = true;
                        self.tunes_prac = false;
                        self.tune_tab = 1;
                        crate::pick::camera();
                self.notice("Opening the camera…".into(), YOURS, 3.0);
                    }
                    if ui.add(b("📄 Read a page (photo, scan, PDF)")).clicked() {
                        self.s.tunes_lib = true;
                        self.tunes_prac = false;
                        self.tune_tab = 1;
                        crate::pick::request(crate::pick::Kind::JianpuPage, "A page of jianpu", "Page", &["pdf", "png", "jpg", "jpeg", "gif"], false);
                    }
                    ui.label(RichText::new("Jianpu (numbered notation) for now; staff notation is coming.").size(12.0).color(text_dim()));
                });
                self.tunes_page(ui);
            }
            5 => {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.groove_card(ui);
                    ui.add_space(6.0);
                    self.loop_card(ui);
                });
            }
            _ => {
                ui.horizontal_wrapped(|ui| self.pocket_oct_row(ui));
                if self.s.pocket_scale > 0 {
                    ui.horizontal_wrapped(|ui| self.pocket_scale_row(ui, true));
                }
                let rect = ui.available_rect_before_wrap();
                if self.s.pocket_scale > 0 {
                    self.pocket_scale_keys(ui, rect, self.s.pocket_rows);
                } else {
                    self.pocket_keys(ui, rect, self.s.pocket_rows);
                }
            }
        });
        if tab == 7 {
            // the library is a window pinned over the tab's area (as on the Tunes page)
            self.tunes_window(ctx);
        }
    }

    /// The arpeggiator's controls, as rows of big buttons.
    fn pocket_arp(&mut self, ui: &mut egui::Ui) {
        let col = Color32::from_rgb(0x4f, 0xc8, 0xff);
        let p = self.p.clone();
        let pick = |ui: &mut egui::Ui, on: bool, l: &str| ui.add(egui::Button::new(RichText::new(l).size(14.0)).selected(on).min_size(Vec2::new(0.0, 32.0))).clicked();
        ui.horizontal_wrapped(|ui| {
            let on = self.s.pocket_arp;
            if big_toggle(ui, on, if on { "ARP ON" } else { "ARP OFF" }, col, Vec2::new(100.0, 32.0)).on_hover_text("The arpeggiator plays here, on the Arp tab only; the other tabs play plain notes").clicked() {
                self.s.pocket_arp = !on;
                p.arp_on.store(!on, Relaxed);
            }
            let l = p.arp_latch.load(Relaxed);
            if pick(ui, l, "Latch") {
                p.arp_latch.store(!l, Relaxed);
            }
            ui.separator();
            let m = p.arp_mode.load(Relaxed);
            for (i, n) in ["Up", "Down", "Up-Down", "Random", "Chord"].iter().enumerate() {
                if pick(ui, m == i as u8, n) {
                    p.arp_mode.store(i as u8, Relaxed);
                }
            }
            ui.separator();
            let nn = p.arp_notes.load(Relaxed);
            for (i, n) in ["Keys held", "Mode chord", "Mode run"].iter().enumerate() {
                if pick(ui, nn == i as u8, n) {
                    p.arp_notes.store(i as u8, Relaxed);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            let r = p.arp_rate.load(Relaxed);
            for (i, (n, _)) in crate::engine::ARP_RATES.iter().enumerate() {
                if pick(ui, r == i as u8, n) {
                    p.arp_rate.store(i as u8, Relaxed);
                }
            }
            ui.separator();
            ui.label(RichText::new("Octaves").size(14.0).color(text_dim()));
            let o = p.arp_oct.load(Relaxed);
            for i in 1..=4u8 {
                if pick(ui, o == i, &i.to_string()) {
                    p.arp_oct.store(i, Relaxed);
                }
            }
            ui.separator();
            ui.label(RichText::new("Gate").size(14.0).color(text_dim()));
            let mut g = p.arp_gate.get();
            if ui.add(egui::Slider::new(&mut g, 0.05..=1.0).show_value(false)).changed() {
                p.arp_gate.set(g);
            }
            ui.separator();
            ui.label(RichText::new(format!("{:.0} bpm", p.bpm.get())).size(14.0));
            if pick(ui, false, "−") {
                p.bpm.set((p.bpm.get() - 5.0).max(40.0));
            }
            if pick(ui, false, "+") {
                p.bpm.set((p.bpm.get() + 5.0).min(260.0));
            }
        });
        let tip = if p.arp_notes.load(Relaxed) > 0 {
            "The arp plays on this tab only. Mode chord / Mode run use the scale picked on Keys → Scale notes."
        } else {
            "The arp plays on this tab only; the other tabs play plain notes."
        };
        ui.label(RichText::new(tip).size(11.5).color(text_dim()));
    }

    fn pocket_tab(&mut self, t: u8) {
        self.pocket_release_all();
        if self.s.pocket_tab == 3 && self.acc_mode {
            self.exit_accordion();
        }
        self.s.pocket_tab = t;
    }

    fn pocket_oct_row(&mut self, ui: &mut egui::Ui) {
        let b = |s: &str| egui::Button::new(RichText::new(s).size(18.0)).min_size(Vec2::new(46.0, 34.0));
        if ui.add(b("−")).clicked() {
            self.s.pocket_base = self.s.pocket_base.saturating_sub(12).max(24);
        }
        ui.label(RichText::new(theory::note_name_oct(self.s.pocket_base)).size(18.0).strong());
        if ui.add(b("+")).clicked() {
            self.s.pocket_base = (self.s.pocket_base + 12).min(96);
        }
        ui.separator();
        for (r, l) in [(1u8, "One row"), (2, "Two rows")] {
            if ui.add(egui::Button::new(RichText::new(l).size(14.0)).selected(self.s.pocket_rows == r).min_size(Vec2::new(0.0, 34.0))).clicked() {
                self.s.pocket_rows = r;
            }
        }
        ui.separator();
        // all the keys, or only the scale's notes (or the chords built on them) — accompaniment in any mode
        for (v, l) in [(0u8, "All keys"), (1, "Scale notes"), (2, "Scale chords")] {
            if ui.add(egui::Button::new(RichText::new(l).size(14.0)).selected(self.s.pocket_scale == v).min_size(Vec2::new(0.0, 34.0))).clicked() && self.s.pocket_scale != v {
                self.pocket_release_all();
                self.s.pocket_scale = v;
            }
        }
        if self.s.pocket_scale > 0 {
            ui.separator();
            for (v, l) in [(0u8, "🎹 Keys"), (1, "◯ Buttons")] {
                if ui.add(egui::Button::new(RichText::new(l).size(14.0)).selected(self.s.pocket_scale_look == v).min_size(Vec2::new(0.0, 34.0))).clicked() && self.s.pocket_scale_look != v {
                    self.pocket_release_all();
                    self.s.pocket_scale_look = v;
                }
            }
        }
    }

    pub(super) fn pocket_scale_row(&mut self, ui: &mut egui::Ui, notes: bool) {
        ui.label(RichText::new("Root").size(14.0).color(text_dim()));
        let ri = self.s.scale_root.min(ROOTS.len() - 1);
        egui::ComboBox::from_id_salt("pk_root").selected_text(RichText::new(ROOTS[ri].0).size(16.0)).width(60.0).show_ui(ui, |ui| {
            for (i, r) in ROOTS.iter().enumerate() {
                ui.selectable_value(&mut self.s.scale_root, i, RichText::new(r.0).size(16.0));
            }
        });
        let si = self.s.scale_idx.min(SCALES.len() - 1);
        egui::ComboBox::from_id_salt("pk_scale").selected_text(RichText::new(SCALES[si].name).size(16.0)).width(200.0).height(460.0).show_ui(ui, |ui| {
            let mut group = "";
            for (i, sc) in SCALES.iter().enumerate() {
                if sc.group != group {
                    group = sc.group;
                    ui.label(RichText::new(group).size(12.0).strong().color(text_dim()));
                }
                let label = if sc.aka.is_empty() { sc.name.to_string() } else { format!("{} · {}", sc.name, sc.aka.split(',').next().unwrap_or("").trim()) };
                ui.selectable_value(&mut self.s.scale_idx, i, RichText::new(label).size(15.0));
            }
        });
        let sc = &SCALES[si];
        let tab = pc_names(ROOTS[ri].1 % 12, sc.steps);
        let names: Vec<&str> = sc.steps.iter().map(|s| tab[((ROOTS[ri].1 + s) % 12) as usize]).collect();
        if notes {
            ui.label(RichText::new(names.join(" ")).size(13.0).color(text_dim()));
        }
        if self.s.pocket_scale > 0 && notes {
            ui.separator();
            for iv in [0u8, 4, 2, 7] {
                let (_, c, l) = degree_colour(iv);
                ui.label(RichText::new("●").color(c));
                ui.label(RichText::new(l).size(13.0).color(text_dim()));
            }
        }
    }

    /// Only the scale's notes, as big even keys — every key fits the mode, so anything you
    /// touch goes with the tune. "Scale chords": each key plays the chord the scale builds on
    /// that note (stacked thirds inside the scale: in D minor, D → Dm, E → E°, F → F…).
    fn pocket_scale_keys(&mut self, ui: &mut egui::Ui, rect: Rect, rows: u8) {
        ui.allocate_rect(rect, Sense::click_and_drag());
        let ri = self.s.scale_root.min(ROOTS.len() - 1);
        let sc = &SCALES[self.s.scale_idx.min(SCALES.len() - 1)];
        let root = ROOTS[ri].1 % 12;
        let steps: Vec<u8> = sc.steps.iter().map(|s| s % 12).collect();
        let n = steps.len().max(1);
        // the scale's notes upward from the root nearest the base note
        let start = (self.s.pocket_base / 12) * 12 + root;
        let note_at = |i: usize| -> u8 { (start as usize + 12 * (i / n) + steps[i % n] as usize).min(127) as u8 };
        let chords = self.s.pocket_scale == 2;
        let buttons = self.s.pocket_scale_look == 1;
        let rows = rows.clamp(1, 2) as usize;
        let gap = 6.0;
        let mut zones: Vec<(Rect, Vec<u8>)> = Vec::new();
        let mut info: Vec<(usize, u8)> = Vec::new();
        let mut rh = (rect.height() - gap * (rows as f32 - 1.0)) / rows as f32;
        if buttons {
            // round buttons, as big as fit: rows of them (staggered, like a button box), lowest
            // notes at the bottom left, going up along each row and then up a row
            let target = if chords { 104.0 } else { 88.0 };
            let nrows = ((rect.height() / target).floor() as usize).max(1);
            let d = (rect.height() / nrows as f32).min(rect.width() / 5.5);
            let per = (((rect.width() - d * 0.5) / d).floor() as usize).max(4);
            let spare = rect.width() - d * 0.5 - per as f32 * d;
            for row in 0..nrows {
                let top = rect.bottom() - (row + 1) as f32 * d;
                let off = spare / 2.0 + if row % 2 == 1 { d * 0.5 } else { 0.0 };
                for c in 0..per {
                    let i = row * per + c;
                    let k = note_at(i);
                    let r = Rect::from_min_size(Pos2::new(rect.left() + off + c as f32 * d, top), Vec2::splat(d)).shrink(d * 0.05);
                    let notes = if chords { vec![k, note_at(i + 2), note_at(i + 4)] } else { vec![k] };
                    zones.push((r, notes));
                    info.push((i % n, k));
                }
            }
            rh = d;
        } else {
            let per = ((rect.width() / if chords { 88.0 } else { 64.0 }).floor() as usize).clamp(5, 16);
            for row in 0..rows {
                let top = rect.top() + (rows - 1 - row) as f32 * (rh + gap);
                let w = rect.width() / per as f32;
                for c in 0..per {
                    let i = row * per + c;
                    let k = note_at(i);
                    let r = Rect::from_min_size(Pos2::new(rect.left() + c as f32 * w, top), Vec2::new(w - 3.0, rh));
                    let notes = if chords { vec![k, note_at(i + 2), note_at(i + 4)] } else { vec![k] };
                    zones.push((r, notes));
                    info.push((i % n, k));
                }
            }
        }
        let held = self.touch_chords(ui, "scale", &zones);
        let p = ui.painter_at(rect);
        let names12 = pc_names(root, &steps);
        const DEG: [&str; 12] = ["1", "♭2", "2", "♭3", "3", "4", "♯4", "5", "♭6", "6", "♭7", "7"];
        for (zi, ((r, notes), (deg, k))) in zones.iter().zip(&info).enumerate() {
            let on = held.contains(&zi);
            let is_root = *deg == 0;
            let orange = Color32::from_rgb(0xff, 0x8c, 0x2a);
            let ink = if buttons {
                // a round button: shadow, cap, sheen; the root in orange
                let c = r.center();
                let rad = r.width().min(r.height()) * 0.5;
                let iv = steps[*deg] % 12;
                let fill = if on { YOURS } else { degree_colour(iv).1 };
                p.circle_filled(c + Vec2::new(0.0, rad * 0.06), rad, Color32::from_black_alpha(110));
                p.circle_filled(c, rad, fill);
                p.circle_stroke(c, rad, Stroke::new(1.5_f32, Color32::from_black_alpha(90)));
                p.circle_filled(c - Vec2::new(rad * 0.3, rad * 0.35), rad * 0.22, Color32::from_white_alpha(30));
                Color32::BLACK
            } else {
                // a piano key: ivory, square at the top, rounded at the front; the root marked orange
                let iv = steps[*deg] % 12;
                let fill = if on { YOURS } else { degree_colour(iv).0 };
                p.rect_filled(*r, egui::CornerRadius { nw: 0, ne: 0, sw: 8, se: 8 }, fill);
                p.rect_stroke(*r, egui::CornerRadius { nw: 0, ne: 0, sw: 8, se: 8 }, Stroke::new(1.0_f32, Color32::from_gray(60)), egui::StrokeKind::Inside);
                if is_root && !on {
                    p.rect_filled(Rect::from_min_size(r.min, Vec2::new(r.width(), (rh * 0.06).max(6.0))), 0.0, orange);
                }
                Color32::from_rgb(0x20, 0x22, 0x28)
            };
            let big = if chords { crate::chord_id::name(notes).unwrap_or_else(|| KEYS12[(k % 12) as usize].into()) } else { KEYS12[(k % 12) as usize].to_string() };
            let fs = (rh * 0.22).min(r.width() * 0.4 * if big.chars().count() > 2 { 2.4 / big.chars().count() as f32 } else { 1.0 }).clamp(12.0, 34.0);
            p.text(r.center() - Vec2::new(0.0, rh * 0.06), Align2::CENTER_CENTER, big, FontId::proportional(fs), ink);
            let iv = (steps[*deg] as usize) % 12;
            p.text(Pos2::new(r.center().x, r.bottom() - rh * 0.12), Align2::CENTER_CENTER, format!("{}  ·  {}{}", DEG[iv], names12[(*k % 12) as usize], *k as i32 / 12 - 1), FontId::proportional((rh * 0.09).clamp(10.0, 15.0)), ink.gamma_multiply(0.7));
        }
    }

    /// A keyboard to play with fingers: one row, or two (the top an octave up).
    fn pocket_keys(&mut self, ui: &mut egui::Ui, rect: Rect, rows: u8) {
        ui.allocate_rect(rect, Sense::click_and_drag());
        let rows = rows.clamp(1, 2) as usize;
        let gap = 6.0;
        let rh = (rect.height() - gap * (rows as f32 - 1.0)) / rows as f32;
        // ~56 points a white key: a finger's width
        let nwhite = ((rect.width() / 56.0).floor() as usize).clamp(7, 22);
        let mut zones: Vec<(Rect, u8)> = Vec::new();
        let mut draws: Vec<(Rect, u8, bool)> = Vec::new();
        for row in 0..rows {
            // the bottom row is the base octave; the top one an octave higher
            let top = rect.top() + (rows - 1 - row) as f32 * (rh + gap);
            let r = Rect::from_min_size(Pos2::new(rect.left(), top), Vec2::new(rect.width(), rh));
            let base = self.s.pocket_base + 12 * row as u8;
            let ww = r.width() / nwhite as f32;
            let mut whites: Vec<(Rect, u8)> = Vec::new();
            let mut blacks: Vec<(Rect, u8)> = Vec::new();
            let mut k = base;
            for i in 0..nwhite {
                while is_black_key(k) {
                    k += 1;
                }
                let wr = Rect::from_min_size(Pos2::new(r.left() + i as f32 * ww, r.top()), Vec2::new(ww - 2.0, r.height()));
                whites.push((wr, k));
                if i + 1 < nwhite && k < 127 && is_black_key(k + 1) {
                    let bw = ww * 0.62;
                    blacks.push((Rect::from_min_size(Pos2::new(wr.right() - bw / 2.0 + 1.0, r.top()), Vec2::new(bw, r.height() * 0.6)), k + 1));
                }
                k += 1;
            }
            zones.extend(blacks.iter().copied());
            zones.extend(whites.iter().copied());
            draws.extend(whites.into_iter().map(|(r, k)| (r, k, false)));
            draws.extend(blacks.into_iter().map(|(r, k)| (r, k, true)));
        }
        let pressed = self.touch_play(ui, "keys", &zones);
        let p = ui.painter_at(rect);
        for (r, k, black) in draws {
            let on = pressed.contains(&k) || self.held[0][k as usize] > 0 || self.held[1][k as usize] > 0 || self.held[2][k as usize] > 0;
            let (fill, ink) = match (black, on) {
                (false, false) => (Color32::from_rgb(0xf4, 0xf1, 0xea), Color32::from_gray(90)),
                (true, false) => (Color32::from_rgb(0x1a, 0x1a, 0x1e), Color32::from_gray(160)),
                (_, true) => (YOURS, Color32::BLACK),
            };
            p.rect_filled(r, 6.0, fill);
            if !black {
                p.rect_stroke(r, 6.0, Stroke::new(1.0_f32, Color32::from_gray(60)), StrokeKind::Inside);
                if k % 12 == 0 || r.width() > 40.0 {
                    p.text(r.center_bottom() - Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, if k % 12 == 0 { theory::note_name_oct(k) } else { KEYS12[(k % 12) as usize].to_string() }, FontId::proportional(13.0), ink);
                }
            }
        }
    }

    /// Chord pads, big: the key's chords (or a genre's progression), held to sound, rolled
    /// up when "Broken chords" is on, arpeggiated when the arp is on.
    fn pocket_pads(&mut self, ui: &mut egui::Ui) {
        let purple = Color32::from_rgb(0xd0, 0x7c, 0xff);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Key").size(14.0).color(text_dim()));
            egui::ComboBox::from_id_salt("pk_key").selected_text(RichText::new(KEYS12[self.s.pads_key as usize % 12]).size(16.0)).width(60.0).show_ui(ui, |ui| {
                for (i, n) in KEYS12.iter().enumerate() {
                    ui.selectable_value(&mut self.s.pads_key, i as u8, RichText::new(*n).size(16.0));
                }
            });
            for (m, l) in [(false, "Major"), (true, "Minor")] {
                if ui.add(egui::Button::new(RichText::new(l).size(15.0)).selected(self.s.pads_src == 0 && self.s.pads_minor == m).min_size(Vec2::new(0.0, 34.0))).clicked() {
                    self.s.pads_minor = m;
                    self.s.pads_src = 0;
                }
            }
            if ui.add(egui::Button::new(RichText::new("7ths").size(15.0)).selected(self.s.pads_sevenths).min_size(Vec2::new(0.0, 34.0))).clicked() {
                self.s.pads_sevenths = !self.s.pads_sevenths;
            }
            ui.separator();
            let broken = self.s.pads_strum > 0;
            if big_toggle(ui, broken, "Broken chords", purple, Vec2::new(130.0, 34.0)).on_hover_text("Roll each chord up, a note at a time, instead of all at once").clicked() {
                self.s.pads_strum = if broken { 0 } else { 45 };
            }
            ui.separator();
            ui.label(RichText::new("Octave").size(14.0).color(text_dim()));
            for (z, l) in [(36u8, "low"), (48, "mid"), (60, "high")] {
                if ui.add(egui::Button::new(RichText::new(l).size(14.0)).selected(self.s.pads_zone == z).min_size(Vec2::new(0.0, 34.0))).clicked() {
                    self.s.pads_zone = z;
                }
            }
        });
        self.p.pads_strum.store(self.s.pads_strum, Relaxed);
        ui.add_space(6.0);
        let pads = self.pad_chords();
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::click_and_drag());
        let gap = 8.0;
        let (cols, rows) = (4, 2);
        let pw = (rect.width() - gap * (cols as f32 - 1.0)) / cols as f32;
        let ph = (rect.height() - gap) / rows as f32;
        let zone = self.s.pads_zone;
        let zones: Vec<(Rect, u8)> = (0..8)
            .map(|i| {
                let (c, r) = (i % cols, i / cols);
                (Rect::from_min_size(Pos2::new(rect.left() + c as f32 * (pw + gap), rect.top() + r as f32 * (ph + gap)), Vec2::new(pw, ph)), zone + WHITE[i])
            })
            .collect();
        let pressed = self.touch_play(ui, "pads", &zones);
        let p = ui.painter_at(rect.expand(2.0));
        for (i, (r, k)) in zones.iter().enumerate() {
            let lit = pressed.contains(k) || self.cpads.lit[i];
            p.rect_filled(*r, 14.0, if lit { purple } else { Color32::from_rgb(0x3a, 0x2c, 0x44) });
            p.rect_stroke(*r, 14.0, Stroke::new(1.5_f32, purple.gamma_multiply(if lit { 1.0 } else { 0.5 })), StrokeKind::Inside);
            let ink = if lit { Color32::BLACK } else { Color32::from_rgb(0xf0, 0xe0, 0xf6) };
            if let Some((name, num, _)) = pads.get(i) {
                p.text(r.center() - Vec2::new(0.0, ph * 0.08), Align2::CENTER_CENTER, name, FontId::proportional((ph * 0.32).clamp(18.0, 44.0)), ink);
                p.text(Pos2::new(r.center().x, r.bottom() - ph * 0.16), Align2::CENTER_CENTER, num, FontId::proportional((ph * 0.15).clamp(11.0, 20.0)), ink.gamma_multiply(0.7));
            }
        }
    }
}

fn is_black_key(k: u8) -> bool {
    matches!(k % 12, 1 | 3 | 6 | 8 | 10)
}
