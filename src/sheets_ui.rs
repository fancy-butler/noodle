// Noodle — Tunes › Chord sheets: a song's words with its chords over them, clean (no ads, no
// paywall), from anything you paste in (a chord site's page, a ChordPro file). Transpose, capo,
// chord boxes for your instrument (guitar, mandolin, bouzouki, banjos, ukes…) or a piano, and
// Noodle playing the changes for you to play along with.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;
use crate::chordsheet::{self, Chord, Line, Sheet};
use crate::fretboard::{shape_notes, tuned, tunings, INSTRUMENTS, QUALITIES};

/// The chord sheets' state (not saved between runs: the sheets themselves are files).
#[derive(Default)]
pub(super) struct Sheets {
    pub sheet: Option<Sheet>,
    pub path: Option<std::path::PathBuf>,
    pub paste: String,
    pub editing: bool,
    /// transposed this many semitones from how it's written
    pub by: i32,
    pub list: Vec<std::path::PathBuf>,
    pub listed: bool,
    /// the chord last clicked (its box lit)
    pub sel: Option<Chord>,
    /// playing along: which change, and when the next one comes
    pub play: Option<(usize, f64)>,
    pub scrolled: Option<usize>,
}

/// Piano, in the instrument picker.
const PIANO: u8 = 255;

/// A song in the public domain, to show what a sheet looks like.
pub(super) const EXAMPLE: &str = "Amazing Grace - John Newton (1779)\n\n[Verse 1]\nG              G7          C        G\nAmazing grace, how sweet the sound\n    G                   D\nThat saved a wretch like me\n   G          G7        C         G\nI once was lost, but now am found\n    Em       D       G\nWas blind, but now I see\n\n[Verse 2]\nG                 G7           C        G\n'Twas grace that taught my heart to fear\n    G                   D\nAnd grace my fears relieved\n   G             G7           C       G\nHow precious did that grace appear\n    Em       D        G\nThe hour I first believed\n";

fn sheets_dir() -> std::path::PathBuf {
    crate::sounds::user_dir().join("chords")
}

impl App {
    fn sheets_list(&mut self) {
        let mut v: Vec<std::path::PathBuf> = std::fs::read_dir(sheets_dir()).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect()).unwrap_or_default();
        v.sort();
        self.cs.list = v;
        self.cs.listed = true;
    }

    /// Open a chord sheet file (ChordPro or plain text).
    pub(super) fn sheet_open(&mut self, f: &std::path::Path) {
        match std::fs::read(f) {
            Ok(b) => {
                let text = String::from_utf8_lossy(&b).to_string();
                let mut s = chordsheet::parse(&text);
                if s.title.is_empty() {
                    s.title = crate::jp_read::file_title(f).unwrap_or_default();
                }
                self.cs.paste = text;
                self.cs.sheet = Some(s);
                self.cs.path = Some(f.to_path_buf());
                self.cs.by = 0;
                self.cs.editing = false;
                self.cs.play = None;
            }
            Err(e) => self.notice(format!("Couldn't open {}: {e}", f.display()), YOURS, 6.0),
        }
    }

    fn sheet_save(&mut self) {
        let Some(s) = &self.cs.sheet else { return };
        let _ = std::fs::create_dir_all(sheets_dir());
        let name: String = if s.title.trim().is_empty() { "Untitled".into() } else { s.title.chars().filter(|c| !"/\\:*?\"<>|".contains(*c)).collect() };
        let f = sheets_dir().join(format!("{}.cho", name.trim()));
        match std::fs::write(&f, chordsheet::to_chordpro(s, self.cs.by)) {
            Ok(()) => {
                self.notice(format!("Saved {}", f.file_name().unwrap_or_default().to_string_lossy()), YOURS, 3.0);
                self.cs.path = Some(f);
                self.sheets_list();
            }
            Err(e) => self.notice(format!("Couldn't save: {e}"), YOURS, 6.0),
        }
    }

    /// The instrument whose boxes are drawn (None = piano).
    fn sheet_inst(&self) -> Option<&'static crate::fretboard::Strung> {
        if self.s.chord_inst == PIANO {
            return None;
        }
        let ii = (self.s.chord_inst as usize).min(INSTRUMENTS.len() - 1);
        let t = tunings(ii);
        Some(match t.get(self.s.chord_tuning as usize) {
            Some(x) => tuned(ii, x.1),
            None => &INSTRUMENTS[ii],
        })
    }

    /// The notes Noodle plays for a chord as it sounds: the instrument's shape (with the capo),
    /// or a piano voicing.
    fn sheet_voicing(&self, sounding: &Chord) -> Vec<u8> {
        let capo = self.cs.sheet.as_ref().map(|s| s.capo).unwrap_or(0);
        let tones = QUALITIES.iter().find(|q| q.0 == sounding.quality()).map(|q| q.1).unwrap_or(&[0, 4, 7]);
        if let Some(inst) = self.sheet_inst() {
            let shape = sounding.transposed(-capo);
            if let Some(sh) = super::strings_ui::shapes_for(inst, shape.root, shape.quality(), 1).into_iter().next() {
                let mut n: Vec<u8> = shape_notes(inst, &sh).into_iter().map(|k| (k as i32 + capo).clamp(0, 127) as u8).collect();
                n.sort();
                return n;
            }
        }
        let root = 48 + sounding.root;
        let mut v: Vec<u8> = Vec::new();
        if let Some(b) = sounding.bass {
            v.push(36 + b);
        } else {
            v.push(36 + sounding.root);
        }
        v.extend(tones.iter().map(|t| (root as i32 + t) as u8));
        v
    }

    fn sheet_strum(&mut self, sounding: &Chord) {
        let n = self.sheet_voicing(sounding);
        self.strum(n);
    }

    /// Each frame: the play-along moves on to the next change when its time comes.
    pub(super) fn sheets_tick(&mut self) {
        let Some((i, next)) = self.cs.play else { return };
        let now = now_s(&self.t0);
        if now < next {
            return;
        }
        let seq = self.cs.sheet.as_ref().map(|s| chordsheet::sequence(s)).unwrap_or_default();
        if i >= seq.len() {
            self.cs.play = None;
            return;
        }
        let c = seq[i].transposed(self.cs.by);
        self.sheet_strum(&c);
        let beat = 60.0 / self.s.chord_bpm.max(20) as f64;
        self.cs.play = Some((i + 1, next.max(now - 0.05) + beat * self.s.chord_beats.max(1) as f64));
    }

    pub(super) fn sheets_page(&mut self, ui: &mut egui::Ui) {
        if !self.cs.listed {
            self.sheets_list();
        }
        if let Some(f) = crate::pick::take(crate::pick::Kind::Chords).and_then(|v| v.into_iter().next()) {
            self.sheet_open(&f);
        }
        let b = |s: &str| egui::Button::new(RichText::new(s).size(14.0)).min_size(Vec2::new(0.0, 30.0));
        ui.horizontal_wrapped(|ui| {
            if ui.add(b("📋 New / paste")).on_hover_text("Paste a chord sheet: copy it from any chord site, or type one").clicked() {
                self.cs.editing = true;
                self.cs.paste.clear();
                self.cs.play = None;
            }
            if ui.add(b("📂 Open…")).on_hover_text("A ChordPro file (.cho, .chopro, .chordpro, .crd) or a text file").clicked() {
                crate::pick::request(crate::pick::Kind::Chords, "A chord sheet", "Chord sheet", &["cho", "chopro", "chordpro", "crd", "pro", "txt"], false);
            }
            if self.cs.sheet.is_some() {
                if ui.add(b("✎ Edit")).on_hover_text("Change the chord sheet").clicked() {
                    if let Some(s) = &self.cs.sheet {
                        self.cs.paste = chordsheet::to_chordpro(s, self.cs.by);
                    }
                    self.cs.editing = true;
                    self.cs.play = None;
                }
                if ui.add(b("💾 Save")).on_hover_text("Into your chord sheets, as ChordPro (in the key it's in now)").clicked() {
                    self.sheet_save();
                }
            }
            if !self.cs.list.is_empty() {
                let cur = self.cs.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "My sheets".into());
                let mut open: Option<std::path::PathBuf> = None;
                egui::ComboBox::from_id_salt("sheets_list").selected_text(cur).width(180.0).show_ui(ui, |ui| {
                    for p in &self.cs.list {
                        let n = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        if ui.selectable_label(self.cs.path.as_ref() == Some(p), n).on_hover_text("Open this chord sheet").clicked() {
                            open = Some(p.clone());
                        }
                    }
                });
                if let Some(p) = open {
                    self.sheet_open(&p);
                }
            }
        });
        if self.cs.editing || self.cs.sheet.is_none() {
            self.sheet_editor(ui);
            return;
        }
        self.sheet_controls(ui);
        ui.separator();
        if self.s.sheet_boxes {
            self.sheet_boxes(ui);
            ui.separator();
        }
        self.sheet_view(ui);
    }

    fn sheet_editor(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Paste a song's chord sheet: chords on the line over the words (as chord sites show them), or ChordPro ([G]words with [C]chords in them, {title: …}). Section names like [Verse] or Chorus: are kept; \"Capo 2\" is read.").size(12.5).color(text_dim()));
        ui.horizontal(|ui| {
            let ready = !self.cs.paste.trim().is_empty();
            if ui.add_enabled(ready, egui::Button::new(RichText::new("✔ Show it").size(15.0)).min_size(Vec2::new(0.0, 32.0))).clicked() {
                let s = chordsheet::parse(&self.cs.paste);
                if chordsheet::sequence(&s).is_empty() {
                    self.notice("No chords found in that: chords go on their own line over the words, or in [brackets].".into(), YOURS, 6.0);
                } else {
                    self.cs.sheet = Some(s);
                    self.cs.by = 0;
                    self.cs.editing = false;
                    self.cs.path = None;
                }
            }
            if self.cs.sheet.is_some() && ui.button("Cancel").on_hover_text("Stop editing without saving").clicked() {
                self.cs.editing = false;
            }
            if ui.button("Show me an example").on_hover_text("Amazing Grace (1779, public domain)").clicked() {
                self.cs.paste = EXAMPLE.to_string();
            }
        });
        egui::ScrollArea::vertical().id_salt("sheet_paste").show(ui, |ui| {
            ui.add(egui::TextEdit::multiline(&mut self.cs.paste).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY).desired_rows(18).hint_text("G              C        G\nAmazing grace, how sweet the sound"));
        });
    }

    fn sheet_controls(&mut self, ui: &mut egui::Ui) {
        let Some(s) = self.cs.sheet.as_ref() else { return };
        let title = if s.title.is_empty() { "Untitled".to_string() } else { s.title.clone() };
        let artist = s.artist.clone();
        let capo = s.capo;
        let flats = chordsheet::wants_flats(s, self.cs.by);
        let key = s.key.clone().or_else(|| chordsheet::sequence(s).first().cloned()).map(|k| k.transposed(self.cs.by).name(flats)).unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(title).size(20.0).strong());
            if !artist.is_empty() {
                ui.label(RichText::new(artist).size(14.0).color(text_dim()));
            }
        });
        ui.horizontal_wrapped(|ui| {
            let sb = |s: &str| egui::Button::new(RichText::new(s).size(16.0)).min_size(Vec2::new(30.0, 28.0));
            ui.label("Key");
            if ui.add(sb("−")).on_hover_text("Down a semitone").clicked() {
                self.cs.by -= 1;
            }
            ui.label(RichText::new(format!("{key}{}", if self.cs.by != 0 { format!(" ({:+})", self.cs.by) } else { String::new() })).size(15.0).strong());
            if ui.add(sb("+")).on_hover_text("Up a semitone").clicked() {
                self.cs.by += 1;
            }
            ui.separator();
            ui.label("Capo");
            let mut c = capo;
            if ui.add(sb("−")).on_hover_text("Down a semitone").clicked() {
                c = (c - 1).max(0);
            }
            ui.label(RichText::new(if c == 0 { "none".to_string() } else { format!("{c}") }).size(15.0).strong()).on_hover_text("The chords over the words become the shapes you play with the capo on; they still sound the same");
            if ui.add(sb("+")).clicked() {
                c = (c + 1).min(9);
            }
            if c != capo {
                if let Some(s) = self.cs.sheet.as_mut() {
                    s.capo = c;
                }
            }
            ui.separator();
            // the instrument the boxes are drawn for
            let name = |i: u8| if i == PIANO { "Piano".to_string() } else { INSTRUMENTS[(i as usize).min(INSTRUMENTS.len() - 1)].name.to_string() };
            let mut inst = self.s.chord_inst;
            egui::ComboBox::from_id_salt("sheet_inst").selected_text(name(inst)).width(200.0).show_ui(ui, |ui| {
                for (i, s) in INSTRUMENTS.iter().enumerate().filter(|(_, s)| s.chords) {
                    ui.selectable_value(&mut inst, i as u8, s.name);
                }
                ui.selectable_value(&mut inst, PIANO, "Piano");
            });
            if inst != self.s.chord_inst {
                self.s.chord_inst = inst;
                self.s.chord_tuning = 0;
            }
            if inst != PIANO {
                let t = tunings(inst as usize);
                if t.len() > 1 {
                    let ti = (self.s.chord_tuning as usize).min(t.len() - 1);
                    egui::ComboBox::from_id_salt("sheet_tuning").selected_text(t[ti].0).width(150.0).show_ui(ui, |ui| {
                        for (k, tn) in t.iter().enumerate() {
                            ui.selectable_value(&mut self.s.chord_tuning, k as u8, tn.0);
                        }
                    });
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            let playing = self.cs.play.is_some();
            if ui.add(egui::Button::new(RichText::new(if playing { "⏹ Stop" } else { "▶ Play along" }).size(15.0)).min_size(Vec2::new(0.0, 30.0))).on_hover_text("Noodle plays the changes in order, a chord every few beats, and follows along on the sheet").clicked() {
                self.cs.play = if playing { None } else { Some((0, now_s(&self.t0))) };
                self.cs.scrolled = None;
            }
            ui.add(egui::DragValue::new(&mut self.s.chord_bpm).range(30..=240).suffix(" bpm"));
            ui.add(egui::DragValue::new(&mut self.s.chord_beats).range(1..=16).prefix("a chord every ").suffix(" beats"));
            ui.separator();
            ui.toggle_value(&mut self.s.sheet_boxes, "▦ Chord boxes").on_hover_text("Show or hide the chord boxes (more room for the words)");
            if ui.small_button("A−").clicked() {
                self.s.sheet_font = (self.s.sheet_font - 1.0).max(10.0);
            }
            if ui.small_button("A+").on_hover_text("Bigger text").clicked() {
                self.s.sheet_font = (self.s.sheet_font + 1.0).min(36.0);
            }
        });
    }

    /// A box for each of the song's chords, as you'd play them (with the capo: the shapes).
    fn sheet_boxes(&mut self, ui: &mut egui::Ui) {
        let Some(s) = self.cs.sheet.as_ref() else { return };
        let capo = s.capo;
        let by = self.cs.by;
        let flats = chordsheet::wants_flats(s, by - capo);
        let chords: Vec<Chord> = chordsheet::distinct(s).into_iter().map(|c| c.transposed(by)).collect();
        let dark = self.s.score_dark;
        let inst = self.sheet_inst();
        let mut strum: Option<Chord> = None;
        egui::ScrollArea::horizontal().id_salt("sheet_boxes").show(ui, |ui| {
            ui.horizontal(|ui| {
                for c in &chords {
                    let shape = c.transposed(-capo);
                    let name = shape.name(flats);
                    let lit = self.cs.sel.as_ref() == Some(c);
                    let size = if inst.is_some() { Vec2::new(96.0, 120.0) } else { Vec2::new(150.0, 90.0) };
                    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
                    match inst {
                        Some(inst) => match super::strings_ui::shapes_for(inst, shape.root, shape.quality(), 1).into_iter().next() {
                            Some(sh) => super::strings_ui::draw_box(ui.painter(), r, &sh, &name, lit, dark),
                            None => {
                                ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0_f32, text_dim()), egui::StrokeKind::Inside);
                                ui.painter().text(r.center(), Align2::CENTER_CENTER, format!("{name}\n(no shape)"), FontId::proportional(13.0), text_dim());
                            }
                        },
                        None => draw_keys(ui.painter(), r, &self.sheet_voicing(c).into_iter().filter(|n| *n >= 48).collect::<Vec<_>>(), &name, lit, dark),
                    }
                    if resp.on_hover_text("Hear it").clicked() {
                        strum = Some(c.clone());
                    }
                }
            });
        });
        if let Some(c) = strum {
            self.cs.sel = Some(c.clone());
            self.sheet_strum(&c);
        }
    }

    /// The words with the chords over them (as shapes, with a capo), in a fixed-width font so
    /// each chord sits over its syllable. Click a chord to hear it; while playing along, the
    /// chord sounding is lit and the sheet follows it.
    fn sheet_view(&mut self, ui: &mut egui::Ui) {
        let Some(s) = self.cs.sheet.clone() else { return };
        let by = self.cs.by;
        let flats = chordsheet::wants_flats(&s, by - s.capo);
        let size = self.s.sheet_font;
        let mono = FontId::monospace(size);
        // (one character's width, in the fixed-width font)
        let cw = ui.painter().layout_no_wrap("MMMMMMMMMM".into(), mono.clone(), Color32::WHITE).size().x / 10.0;
        let row = size * 1.35;
        let now = self.cs.play.map(|p| p.0.saturating_sub(1));
        let chord_col = Color32::from_rgb(0xd9, 0x5f, 0x0e);
        let ink = ui.visuals().text_color();
        let mut k = 0usize; // this chord's place in the whole song
        let mut strum: Option<Chord> = None;
        egui::ScrollArea::both().id_salt("sheet_text").auto_shrink([false, false]).show(ui, |ui| {
            for l in &s.lines {
                match l {
                    Line::Blank => ui.add_space(row * 0.6),
                    Line::Section(n) => {
                        ui.add_space(4.0);
                        ui.label(RichText::new(n).size(size * 0.9).strong().color(text_dim()));
                    }
                    Line::Comment(c) => {
                        ui.label(RichText::new(c).size(size * 0.8).italics().color(text_dim()));
                    }
                    Line::Lyric { chords, text } => {
                        if !chords.is_empty() {
                            let width = chords.last().map(|c| c.0 as f32 * cw + 80.0).unwrap_or(0.0).max(text.chars().count() as f32 * cw);
                            let (r, _) = ui.allocate_exact_size(Vec2::new(width, row), Sense::hover());
                            let mut end = r.left() - cw;
                            for (col, c) in chords {
                                let sounding = c.transposed(by);
                                let name = sounding.transposed(-s.capo).name(flats);
                                let x = (r.left() + *col as f32 * cw).max(end + cw * 0.6);
                                let w = name.chars().count() as f32 * cw;
                                let cr = Rect::from_min_size(Pos2::new(x, r.top()), Vec2::new(w, row));
                                let playing = now == Some(k);
                                if playing {
                                    ui.painter().rect_filled(cr.expand(2.0), 4.0, chord_col.gamma_multiply(0.25));
                                    if self.cs.scrolled != Some(k) {
                                        ui.scroll_to_rect(cr, Some(egui::Align::Center));
                                        self.cs.scrolled = Some(k);
                                    }
                                }
                                ui.painter().text(cr.left_center(), Align2::LEFT_CENTER, &name, FontId::new(size, egui::FontFamily::Monospace), chord_col);
                                if ui.interact(cr, ui.id().with(("sheet_chord", k)), Sense::click()).clicked() {
                                    strum = Some(sounding.clone());
                                }
                                end = x + w;
                                k += 1;
                            }
                        }
                        if !text.is_empty() {
                            // (never wrapped: the chords would drift off their syllables)
                            ui.add(egui::Label::new(RichText::new(text).font(mono.clone()).color(ink)).extend());
                        }
                    }
                }
            }
            ui.add_space(row * 4.0);
        });
        if let Some(c) = strum {
            self.cs.sel = Some(c.clone());
            self.sheet_strum(&c);
        }
    }
}

/// A chord on a piano: two octaves from C, its notes lit.
fn draw_keys(p: &egui::Painter, r: Rect, notes: &[u8], name: &str, lit: bool, dark: bool) {
    let p = p.with_clip_rect(r);
    let ink = if dark { Color32::from_gray(225) } else { Color32::from_gray(30) };
    let col = if lit { Color32::from_rgb(0xd9, 0x5f, 0x0e) } else { Color32::from_rgb(0x3a, 0x86, 0xc8) };
    let bg = if dark { Color32::from_rgb(0x16, 0x18, 0x1d) } else { Color32::from_rgb(0xf6, 0xf2, 0xe8) };
    p.rect_filled(r, 6.0, bg);
    p.text(Pos2::new(r.center().x, r.top() + 4.0), Align2::CENTER_TOP, name, FontId::proportional(15.0), ink);
    let kb = Rect::from_min_max(Pos2::new(r.left() + 6.0, r.top() + 26.0), Pos2::new(r.right() - 6.0, r.bottom() - 6.0));
    let lo = notes.iter().min().copied().unwrap_or(48) / 12 * 12;
    let whites: Vec<u8> = (0..24u8).filter(|n| matches!(n % 12, 0 | 2 | 4 | 5 | 7 | 9 | 11)).collect();
    let ww = kb.width() / whites.len() as f32;
    let on = |n: u8| notes.contains(&(lo + n));
    for (i, n) in whites.iter().enumerate() {
        let kr = Rect::from_min_size(Pos2::new(kb.left() + i as f32 * ww, kb.top()), Vec2::new(ww - 1.0, kb.height()));
        p.rect_filled(kr, 2.0, if on(*n) { col } else { Color32::WHITE });
        p.rect_stroke(kr, 2.0, Stroke::new(0.8_f32, Color32::from_gray(90)), egui::StrokeKind::Inside);
    }
    for n in 0..24u8 {
        if matches!(n % 12, 1 | 3 | 6 | 8 | 10) {
            let wi = whites.iter().filter(|w| **w < n).count() as f32;
            let kr = Rect::from_min_size(Pos2::new(kb.left() + wi * ww - ww * 0.3, kb.top()), Vec2::new(ww * 0.6, kb.height() * 0.6));
            p.rect_filled(kr, 1.5, if on(n) { col } else { Color32::from_gray(25) });
        }
    }
}
