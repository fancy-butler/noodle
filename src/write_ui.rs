// Noodle — Practice › 🎼 Write it down: the recording (or the looped bit) turned into a tune —
// notes, key, rhythm, chords — that opens in Tunes like any other, and a guess at which Session
// tune it is.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;
use std::sync::{Arc, Mutex};

/// The writing-down: running, done (with its matches), or failed.
#[derive(Default)]
pub(super) struct WriteState {
    pub job: Option<Arc<Mutex<Option<Result<Written, String>>>>>,
    pub done: Option<Written>,
    pub err: Option<String>,
}

#[derive(Clone)]
pub(super) struct Written {
    pub res: crate::transcribe::Result,
    /// The Session tunes it sounds like: (tune index, likeness)
    pub like: Vec<(usize, f32)>,
}

/// Every Session tune's run of notes (first setting), worked out once per book.
fn session_index(book: &crate::session::Book) -> Arc<Vec<Vec<i8>>> {
    static CACHE: Mutex<Option<(String, Arc<Vec<Vec<i8>>>)>> = Mutex::new(None);
    if let Some((u, v)) = CACHE.lock().unwrap().as_ref() {
        if *u == book.updated {
            return v.clone();
        }
    }
    let v: Vec<Vec<i8>> = book
        .tunes
        .iter()
        .map(|t| {
            if t.settings.is_empty() {
                return vec![];
            }
            match crate::abc::to_song_opts(&t.abc(0), 0, 0, crate::abc::Opts { feel: false, backing: false, backing_prog: 0, guess: false, drums: false, swing: None, style: 0 }) {
                Ok((s, _)) => {
                    let keys: Vec<i32> = s.notes.iter().filter(|n| n.ch == 0).map(|n| n.key as i32).collect();
                    crate::transcribe::steps_of(&keys)
                }
                Err(_) => vec![],
            }
        })
        .collect();
    let v = Arc::new(v);
    *CACHE.lock().unwrap() = Some((book.updated.clone(), v.clone()));
    v
}

impl App {
    fn write_start(&mut self) {
        let Some(t) = self.prac.track.clone() else { return };
        let (from, to) = match (self.prac.a, self.prac.b) {
            (Some(a), Some(b)) if b > a + 1.0 => (a, b),
            _ => (0.0, t.secs()),
        };
        let title = t.name.rsplit_once('.').map(|x| x.0.to_string()).unwrap_or(t.name.clone());
        let book = self.tunes.book();
        let slot = Arc::new(Mutex::new(None));
        let out = slot.clone();
        let ctx = self.egui_ctx.clone();
        std::thread::spawn(move || {
            let r = crate::transcribe::transcribe(&t.l, &t.r, t.sr, from, to, &title).map(|res| {
                let mut like = Vec::new();
                if let Some(book) = book {
                    let idx = session_index(&book);
                    let keys: Vec<i32> = res.notes.iter().map(|h| h.pitch.round() as i32).collect();
                    let heard = crate::transcribe::steps_of(&keys);
                    let mut scored: Vec<(usize, f32)> = idx.iter().enumerate().map(|(i, s)| (i, crate::transcribe::likeness(&heard, s))).filter(|x| x.1 > 0.2).collect();
                    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
                    scored.truncate(5);
                    like = scored;
                }
                Written { res, like }
            });
            *out.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
        self.write.job = Some(slot);
        self.write.err = None;
    }

    /// The panel under the practice player.
    pub(super) fn write_panel(&mut self, ui: &mut egui::Ui) {
        // screenshots: write the opened track down straight away (NOODLE_WRITE)
        {
            static AUTO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if self.prac.track.is_some() && std::env::var_os("NOODLE_WRITE").is_some() && !AUTO.swap(true, std::sync::atomic::Ordering::Relaxed) {
                self.write_start();
            }
        }
        if let Some(j) = self.write.job.clone() {
            if let Some(r) = j.lock().unwrap().take() {
                self.write.job = None;
                match r {
                    Ok(w) => self.write.done = Some(w),
                    Err(e) => self.write.err = Some(e),
                }
            }
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            let busy = self.write.job.is_some();
            let looped = matches!((self.prac.a, self.prac.b), (Some(a), Some(b)) if b > a + 1.0);
            let label = if looped { "🎼 Write down the looped bit" } else { "🎼 Write it down" };
            if ui.add_enabled(!busy, egui::Button::new(RichText::new(label).size(15.0).strong())).on_hover_text("Noodle listens to the melody and writes it out as a tune: the notes, the rhythm, the key — then you can see it, play it, slow it down, jam with it and get chords for it. Best on one instrument playing the tune; loop a bit first to write down just that.").clicked() {
                self.write_start();
            }
            if busy {
                ui.spinner();
                ui.label("Listening…");
            }
            if let Some(e) = &self.write.err {
                ui.label(RichText::new(e).color(BAD));
            }
        });
        let Some(w) = self.write.done.clone() else { return };
        let r = &w.res;
        const KEYS: [&str; 12] = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];
        let mode = r.mode.split(' ').next().unwrap_or("").to_lowercase();
        let bpm = if r.compound { 60.0 / (r.unit * 3.0) } else { 60.0 / (r.unit * 2.0) };
        egui::Frame::new().fill(card_bg()).corner_radius(10.0).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.label(
                RichText::new(format!(
                    "Heard {} notes · {} in {} {} · about {:.0} bpm{}",
                    r.notes.len(),
                    if r.compound { "6/8, like a jig" } else { "4/4, like a reel" },
                    KEYS[r.tonic as usize],
                    if mode == "major" { "major" } else if mode == "natural" { "minor" } else { &mode },
                    bpm,
                    if r.cents.abs() >= 8.0 { format!(" · the recording is tuned {:+.0} cents from A440", r.cents) } else { String::new() }
                ))
                .size(15.0),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.add(egui::Button::new(RichText::new("Open it as a tune").strong().color(Color32::BLACK)).fill(YOURS)).on_hover_text("On the staff in Tunes: play it, slow it, loop it, change its key").clicked() {
                    self.load_abc(&r.abc);
                    self.s.page = 1;
                    self.s.tunes_lib = false;
                }
                if ui.button("🎻 Jam with it").on_hover_text("Open it, with chords and a hand drum under it, and play along").clicked() {
                    self.load_abc(&r.abc);
                    self.s.page = 1;
                    self.s.tunes_lib = false;
                    self.jam_toggle();
                }
                if ui.button("📋 Copy the ABC").on_hover_text("Copy the tune as ABC notation").clicked() {
                    ui.ctx().copy_text(r.abc.clone());
                }
                if ui.button("💾 Save as .abc").on_hover_text("Save the tune as an .abc file").clicked() {
                    let p = crate::export::file_for(&format!("Noodle - {}", r.abc.lines().find_map(|l| l.strip_prefix("T:")).unwrap_or("tune")), "abc");
                    if std::fs::write(&p, &r.abc).is_ok() {
                        self.notice(format!("Saved {}", p.display()), GOOD, 6.0);
                    }
                }
            });
            // chords for it, worked out the same way Jam does
            if let Ok((_, info)) = crate::abc::to_song_opts(&r.abc, 0, 0, crate::abc::Opts { feel: false, backing: true, backing_prog: 25, guess: true, drums: false, swing: None, style: 0 }) {
                let mut seen: Vec<String> = Vec::new();
                for (_, c) in &info.chords {
                    if !seen.contains(c) {
                        seen.push(c.clone());
                    }
                }
                if !seen.is_empty() {
                    ui.label(RichText::new(format!("Chords that fit: {}", seen.join(" · "))).size(14.0).color(YOURS));
                }
            }
            match self.tunes.book() {
                None => {
                    ui.label(RichText::new("Get The Session's tunes (Tunes › Library) and Noodle will also say which tune it sounds like.").size(12.0).color(text_dim()));
                }
                Some(book) => {
                    if w.like.is_empty() {
                        ui.label(RichText::new("It doesn't sound like any tune on The Session that Noodle can find.").size(12.5).color(text_dim()));
                    } else {
                        ui.label(RichText::new("Sounds like (from The Session):").size(14.0).strong());
                        for (i, score) in &w.like {
                            if let Some(t) = book.tunes.get(*i) {
                                ui.horizontal(|ui| {
                                    if ui.link(format!("{} ({})", crate::session::display_name(&t.name), t.kind)).on_hover_text("Open The Session's setting of it").clicked() {
                                        self.load_abc(&t.abc(0));
                                        self.s.page = 1;
                                        self.s.tunes_lib = false;
                                    }
                                    ui.label(RichText::new(format!("{:.0}% alike", score * 100.0)).size(12.0).color(text_dim()));
                                });
                            }
                        }
                    }
                }
            }
            ui.collapsing("The ABC", |ui| {
                ui.label(RichText::new(&r.abc).monospace().size(11.5));
            });
            ui.label(RichText::new("Written down by ear, so check it: ornaments (cuts, rolls) are left out, fast notes can blur, and a busy band under the tune confuses it.").size(11.5).color(text_dim()));
        });
    }
}
