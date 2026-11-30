// Noodle — Arrange, in the app: pick a band (Irish trio, uilleann solo, smallpipes, klezmer
// duo) and the tune you're on is played by it, on the recorded instruments, with turns,
// harmonies, variations, ornaments, feel and an ending. The staff keeps showing the tune.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`, so it can use App's fields and the ui helpers.

use super::*;
use crate::arrange::{self, ArrStyle, Part, STYLES};

pub(super) struct ArrState {
    pub style: ArrStyle,
    pub seed: u32,
    /// the tune it was made from (when the tune changes, it's made again)
    pub base: Arc<Song>,
    pub song: Arc<Song>,
    pub parts: Vec<Part>,
    /// each part as written, alone on channel 0, for its staff (by song channel)
    pub staves: std::collections::HashMap<u8, Arc<Song>>,
    /// each part's ornaments, on its staff (by song channel)
    pub marks: std::collections::HashMap<u8, Vec<(f64, f64, u8, crate::ornament::Mark)>>,
    /// sounds being loaded (off the UI thread); None once they're in the engine
    pub loading: Option<std::sync::mpsc::Receiver<Vec<(u8, Option<Arc<crate::native::InstDef>>)>>>,
    pub play_when_ready: bool,
    /// one time through the tune, in the arrangement's time (the staff's cursor goes round)
    pub pass: f64,
    /// the sounds in the engine (kept for exporting)
    pub insts: Vec<(u8, Option<Arc<crate::native::InstDef>>)>,
}

/// An export running in the background: what, where, how far (per mille), and how it ended.
pub(super) struct ExportJob {
    pub path: std::path::PathBuf,
    pub progress: Arc<std::sync::atomic::AtomicU32>,
    pub done: Arc<Mutex<Option<Result<(), String>>>>,
}

impl App {
    /// The tune bar's Arrange control.
    pub(super) fn arrange_ui(&mut self, ui: &mut egui::Ui) {
        let cur = self.arr.as_ref().map(|a| a.style);
        let label = cur.and_then(|s| STYLES.iter().find(|x| x.0 == s)).map(|x| x.1).unwrap_or("Off");
        let waiting = self.arr.as_ref().map(|a| a.loading.is_some()).unwrap_or(false);
        let missing: Vec<&'static str> = self.arr.as_ref().map(|a| a.parts.iter().filter(|p| !Self::part_ready(p)).map(|p| p.pack).collect()).unwrap_or_default();
        ui.label(RichText::new("Arrange").color(text_dim())).on_hover_text("Have a band play the tune: the instruments take turns at it, add a harmony, vary each repeat, ornament it their own way, and finish together");
        let mut pick: Option<Option<ArrStyle>> = None;
        egui::ComboBox::from_id_salt("arrange")
            .selected_text(if waiting || !missing.is_empty() { format!("{label} ⏳") } else { label.to_string() })
            .width(130.0)
            .show_ui(ui, |ui| {
                if ui.selectable_label(cur.is_none(), "Off").on_hover_text("Just the tune, on your sound").clicked() {
                    pick = Some(None);
                }
                for (s, name, tip) in STYLES.iter() {
                    if ui.selectable_label(cur == Some(*s), *name).on_hover_text(*tip).clicked() {
                        pick = Some(Some(*s));
                    }
                }
            });
        if cur.is_some() {
            if ui.button("↻ Another take").on_hover_text("Another take: different variations, harmonies and ornaments").clicked() {
                if let Some(a) = self.arr.as_mut() {
                    a.seed = a.seed.wrapping_mul(1103515245).wrapping_add(12345);
                }
                self.arr_rebuild(true);
            }
            if let Some(a) = &self.arr {
                let tip: Vec<String> = a.parts.iter().map(|p| format!("{} — {}{}", p.role, p.pack, if Self::part_ready(p) { "" } else { " (downloading)" })).collect();
                ui.label(RichText::new(format!("{} parts", a.parts.len())).color(text_dim()).size(11.5)).on_hover_text(tip.join("\n"));
            }
            self.export_ui(ui);
        }
        if let Some(p) = pick {
            match p {
                None => self.arr_off(),
                Some(s) => {
                    let seed = self.arr.as_ref().map(|a| a.seed).unwrap_or(5);
                    self.arr_start(s, seed, ui.ctx().clone());
                }
            }
        }
    }

    /// Each part alone on channel 0, at the pitch it's written at (a D whistle reads an octave
    /// below where it sounds), with its ornaments.
    fn part_staves(
        written: &Song,
        parts: &[Part],
        marks: Vec<(u8, Vec<(f64, f64, u8, crate::ornament::Mark)>)>,
    ) -> (std::collections::HashMap<u8, Arc<Song>>, std::collections::HashMap<u8, Vec<(f64, f64, u8, crate::ornament::Mark)>>) {
        let shift = |p: &Part| -> i32 { if p.pack == "Whistle in D (recorded)" { -12 } else { 0 } };
        let mv = |k: u8, by: i32| (k as i32 + by).clamp(0, 127) as u8;
        let staves = parts
            .iter()
            .map(|p| {
                let by = shift(p);
                let mut s = written.clone();
                s.notes = written.notes.iter().filter(|n| n.ch == p.ch).map(|n| crate::song::SongNote { ch: 0, key: mv(n.key, by), ..*n }).collect();
                s.evs = written.evs.iter().filter(|e| e.ch == p.ch).map(|e| crate::song::SongEv { ch: 0, d1: if e.st & 0xE0 == 0x80 { mv(e.d1, by) } else { e.d1 }, ..*e }).collect();
                s.channels = 1;
                s.notes_per_ch = [0; 16];
                s.notes_per_ch[0] = s.notes.len() as u32;
                (p.ch, Arc::new(s))
            })
            .collect();
        let marks = marks
            .into_iter()
            .map(|(ch, v)| {
                let by = parts.iter().find(|p| p.ch == ch).map(shift).unwrap_or(0);
                let v = v
                    .into_iter()
                    .map(|(a, b, k, mut m)| {
                        for g in m.graces.iter_mut() {
                            *g = mv(*g, by);
                        }
                        for g in m.inside.iter_mut() {
                            g.0 = mv(g.0, by);
                        }
                        (a, b, mv(k, by), m)
                    })
                    .collect();
                (ch, v)
            })
            .collect();
        (staves, marks)
    }

    /// A level for each part of the arrangement (and a mute), in a row under the tune bar.
    pub(super) fn arrange_mixer(&mut self, ui: &mut egui::Ui) {
        let Some(a) = &self.arr else { return };
        let parts: Vec<(u8, &'static str)> = a.parts.iter().map(|p| (p.ch, p.role)).collect();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Mix").color(text_dim()));
            for (ch, role) in parts {
                let i = ch as usize & 15;
                let mut v = self.s.part_vol.get(role).copied().unwrap_or(1.0);
                let muted = v <= 0.001;
                if ui.selectable_label(!muted, role).on_hover_text("Click to mute or unmute this part").clicked() {
                    v = if muted { self.s.part_vol_last.get(role).copied().unwrap_or(1.0).max(0.1) } else { 0.0 };
                    if !muted {
                        let last = self.s.part_vol.get(role).copied().unwrap_or(1.0);
                        self.s.part_vol_last.insert(role.to_string(), last);
                    }
                }
                ui.add(egui::Slider::new(&mut v, 0.0..=2.0).show_value(false)).on_hover_text(format!("{role}: {:.0}%", v * 100.0));
                self.s.part_vol.insert(role.to_string(), v);
                self.p.part_vol[i].set(v);
                ui.add_space(6.0);
            }
        });
    }

    /// Save the arrangement: a WAV to listen to anywhere, a MIDI file for a DAW or notation.
    fn export_ui(&mut self, ui: &mut egui::Ui) {
        // a finished export: say where it went
        if let Some(j) = &self.export {
            let fin = j.done.lock().ok().and_then(|mut d| d.take());
            if let Some(r) = fin {
                self.export_msg = Some(match r {
                    Ok(()) => format!("✓ Saved {}", j.path.display()),
                    Err(e) => format!("✕ Couldn't save: {e}"),
                });
                self.export = None;
            }
        }
        if let Some(j) = &self.export {
            let pm = j.progress.load(std::sync::atomic::Ordering::Relaxed);
            ui.label(RichText::new(format!("Saving WAV… {}%", pm / 10)).color(LIVE));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            return;
        }
        let ready = self.arr_loaded;
        if ui.add_enabled(ready, egui::Button::new("⤓ WAV")).on_hover_text("Save the arrangement as a WAV (24-bit, 48 kHz), as you hear it, into Music › Noodle").clicked() {
            self.start_wav_export(ui.ctx().clone());
        }
        if ui.add_enabled(ready, egui::Button::new("⤓ MIDI")).on_hover_text("Save the arrangement as a MIDI file — a track per player, with feel and ornaments — into Music › Noodle").clicked() {
            self.save_midi();
        }
        if let Some(m) = &self.export_msg {
            let ok = m.starts_with('✓');
            let r = ui.add(egui::Label::new(RichText::new(m).size(11.5).color(if ok { GOOD } else { BAD })).sense(Sense::click()));
            if ok && r.on_hover_text("Click to open the folder").clicked() {
                let opener = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
                let _ = std::process::Command::new(opener).arg(crate::export::out_dir()).spawn();
            }
        }
    }

    fn start_wav_export(&mut self, ctx: egui::Context) {
        let Some(a) = &self.arr else { return };
        let mut st = self.s.clone();
        st.pull_from(&self.p);
        let mut vols = [1.0f32; 16];
        for (i, v) in vols.iter_mut().enumerate() {
            *v = self.p.part_vol[i].get();
        }
        let path = crate::export::file_for(&a.song.name, "wav");
        let progress = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let done = Arc::new(Mutex::new(None));
        let (song, insts, sf) = (a.song.clone(), a.insts.clone(), self.sf_current.clone());
        let (pp, dd, out) = (progress.clone(), done.clone(), path.clone());
        std::thread::spawn(move || {
            let r = crate::export::render_wav(song, insts, vols, st, sf, &out, pp);
            if let Ok(mut d) = dd.lock() {
                *d = Some(r);
            }
            ctx.request_repaint();
        });
        self.export_msg = None;
        self.export = Some(ExportJob { path, progress, done });
    }

    fn save_midi(&mut self) {
        let Some(a) = &self.arr else { return };
        let path = crate::export::file_for(&a.song.name, "mid");
        let parts: Vec<(u8, String, u8)> = a.parts.iter().map(|p| (p.ch, p.role.to_string(), crate::export::gm_program(p.pack))).collect();
        self.export_msg = Some(match crate::export::write_midi(&a.song, &parts, &path) {
            Ok(()) => format!("✓ Saved {}", path.display()),
            Err(e) => format!("✕ Couldn't save: {e}"),
        });
    }

    fn part_ready(p: &Part) -> bool {
        crate::packs::PACKS.iter().find(|x| x.name == p.pack).map(crate::packs::installed).unwrap_or(true)
    }

    pub(super) fn arr_start(&mut self, style: ArrStyle, seed: u32, ctx: egui::Context) {
        let Some(base) = self.song.clone() else { return };
        let arr = arrange::arrange(&base, style, seed);
        let (song, parts) = (arr.song, arr.parts);
        let (staves, marks) = Self::part_staves(&arr.written, &parts, arr.marks);
        // fetch the sounds it needs
        for p in &parts {
            if let Some(pk) = crate::packs::PACKS.iter().find(|x| x.name == p.pack) {
                if !crate::packs::installed(pk) {
                    // fetched for the band, not for you: don't switch your sound to it
                    self.dl_bulk.insert(pk.name);
                    self.dl.start(pk.clone(), ctx.clone());
                }
            }
        }
        self.clear_parts();
        let pass = base.dur;
        self.arr = Some(ArrState { style, seed, base, song: Arc::new(song), parts, staves, marks, loading: None, play_when_ready: true, pass, insts: Vec::new() });
    }

    /// The same band on the tune as it is now (another take, or the tune moved key).
    fn arr_rebuild(&mut self, play: bool) {
        let Some(a) = self.arr.as_ref() else { return };
        let (style, seed) = (a.style, a.seed);
        let Some(base) = self.song.clone() else {
            self.arr_off();
            return;
        };
        let arr = arrange::arrange(&base, style, seed);
        let (song, parts) = (arr.song, arr.parts);
        let (staves, marks) = Self::part_staves(&arr.written, &parts, arr.marks);
        let playing = self.p.song_playing.load(Relaxed);
        let pos = self.p.song_pos.get();
        let pass = base.dur;
        let same_parts = a.parts.iter().map(|p| (p.ch, p.pack)).eq(parts.iter().map(|p| (p.ch, p.pack)));
        let ready = a.loading.is_none() && same_parts && self.arr_loaded;
        let old_insts = if ready { a.insts.clone() } else { Vec::new() };
        self.arr = Some(ArrState { style, seed, base, song: Arc::new(song.clone()), parts, staves, marks, loading: None, play_when_ready: play || playing, pass, insts: old_insts });
        if ready {
            // sounds already in: just the new notes, from where it was
            let _ = self.tx.send(Cmd::LoadSong(Some(Arc::new(song))));
            let _ = self.tx.send(Cmd::SongSeek(pos.min(self.arr.as_ref().unwrap().song.dur - 0.5).max(0.0)));
            if play || playing {
                let _ = self.tx.send(Cmd::SongPlay(true));
            }
        } else {
            self.clear_parts();
        }
    }

    fn clear_parts(&mut self) {
        if self.arr_loaded {
            if let Some(a) = &self.arr {
                for p in &a.parts {
                    let _ = self.tx.send(Cmd::SongPart { ch: p.ch, inst: None });
                }
            }
            for ch in 0..16u8 {
                let _ = self.tx.send(Cmd::SongPart { ch, inst: None });
            }
        }
        self.arr_loaded = false;
    }

    pub(super) fn arr_off(&mut self) {
        if self.arr.is_none() {
            return;
        }
        self.clear_parts();
        self.arr = None;
        // the tune back as it was, on your sound
        let playing = self.p.song_playing.load(Relaxed);
        let _ = self.tx.send(Cmd::SongPlay(false));
        let _ = self.tx.send(Cmd::LoadSong(self.song.clone()));
        self.orn_sent.clear();
        let _ = playing;
    }

    /// Each frame: once the sounds are downloaded, load them (off the UI thread), hand them to
    /// the engine with the arranged song, and play. A new tune (or the tune moved) is arranged again.
    pub(super) fn arr_poll(&mut self, ctx: &egui::Context) {
        let Some(a) = self.arr.as_ref() else { return };
        match &self.song {
            None => {
                self.arr_off();
                return;
            }
            Some(s) if !Arc::ptr_eq(s, &a.base) => {
                self.arr_rebuild(false);
                return;
            }
            _ => {}
        }
        if self.arr_loaded {
            return;
        }
        let a = self.arr.as_mut().unwrap();
        if let Some(rx) = &a.loading {
            if let Ok(insts) = rx.try_recv() {
                for (ch, inst) in insts.iter().cloned() {
                    let _ = self.tx.send(Cmd::SongPart { ch, inst });
                }
                a.insts = insts;
                let _ = self.tx.send(Cmd::LoadSong(Some(a.song.clone())));
                if a.play_when_ready {
                    let _ = self.tx.send(Cmd::SongPlay(true));
                }
                a.loading = None;
                self.arr_loaded = true;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            return;
        }
        // waiting on downloads (a failed one plays on the tune's GM sound instead)
        let pending = a.parts.iter().any(|p| {
            crate::packs::PACKS.iter().find(|x| x.name == p.pack).map(|pk| !crate::packs::installed(pk) && matches!(self.dl.status(pk.name), Some(crate::packs::Status::Working(..)))).unwrap_or(false)
        });
        if pending {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            return;
        }
        let want: Vec<(u8, Option<std::path::PathBuf>)> = a
            .parts
            .iter()
            .map(|p| (p.ch, crate::packs::PACKS.iter().find(|x| x.name == p.pack).filter(|pk| crate::packs::installed(pk)).map(crate::packs::installed_path)))
            .collect();
        let (tx, rx) = std::sync::mpsc::channel();
        let c = ctx.clone();
        std::thread::spawn(move || {
            let v: Vec<(u8, Option<Arc<crate::native::InstDef>>)> = want
                .into_iter()
                .map(|(ch, p)| (ch, p.and_then(|p| crate::sampler::load(&p).ok()).map(|i| Arc::new(crate::native::InstDef::Sampler(Arc::new(i))))))
                .collect();
            let _ = tx.send(v);
            c.request_repaint();
        });
        a.loading = Some(rx);
    }

    /// Where the staff's cursor is: one time through the tune, round again for each pass.
    pub(super) fn view_pos(&self) -> f64 {
        let pos = self.p.song_pos.get();
        match &self.arr {
            Some(a) if self.arr_loaded && a.pass > 0.5 => {
                let x = pos % a.pass;
                x.min(a.pass - 0.01)
            }
            _ => pos,
        }
    }

    /// The length the transport shows: the arrangement's when one is playing.
    pub(super) fn play_dur(&self, song: &Song) -> f64 {
        match &self.arr {
            Some(a) if self.arr_loaded => a.song.dur,
            _ => song.dur,
        }
    }
}
