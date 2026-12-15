// Noodle — Tunes › Practice: learn a tune from a recording. Open an audio file (or paste a
// link, if yt-dlp is installed), slow it down without the pitch dropping, loop the bar you're
// stuck on, and play along on top.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;
use crate::engine::Prac;
use crate::stretch::Track;

/// What the loading thread hands back.
pub(super) type PracInbox = Arc<std::sync::Mutex<Option<Result<(Arc<Track>, Vec<f32>), String>>>>;

#[derive(Default)]
pub(super) struct PracUi {
    pub track: Option<Arc<Track>>,
    /// the waveform overview: peak per column
    pub peaks: Vec<f32>,
    pub inbox: PracInbox,
    pub loading: Option<String>,
    pub err: Option<String>,
    pub a: Option<f64>,
    pub b: Option<f64>,
    pub looping: bool,
    pub link: String,
    pub drag_from: Option<f64>,
    pub ytdlp: Option<bool>,
}

fn has_ytdlp() -> bool {
    std::process::Command::new("yt-dlp").arg("--version").output().map(|o| o.status.success()).unwrap_or(false)
}

fn fmt_t(s: f64) -> String {
    let s = s.max(0.0);
    format!("{}:{:04.1}", (s / 60.0) as u32, s % 60.0)
}

impl App {
    /// Decode (and, for a link, fetch first) on a thread.
    fn prac_load(&mut self, path: Option<std::path::PathBuf>, link: Option<String>) {
        let inbox = self.prac.inbox.clone();
        let sr = self.p.sample_rate.load(Relaxed).max(8000) as f32;
        let ctx = self.egui_ctx.clone();
        self.prac.err = None;
        self.prac.loading = Some(path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).or(link.clone()).unwrap_or_default());
        std::thread::spawn(move || {
            let res = (|| -> Result<(Arc<Track>, Vec<f32>), String> {
                let path = match (path, link) {
                    (Some(p), _) => p,
                    (None, Some(url)) => {
                        let dir = crate::sounds::user_dir().join("practice");
                        let _ = std::fs::create_dir_all(&dir);
                        // m4a needs no converting (and Noodle reads it)
                        let out = std::process::Command::new("yt-dlp")
                            .args(["-f", "bestaudio[ext=m4a]/bestaudio", "--no-playlist", "--print", "after_move:filepath", "-o"])
                            .arg(dir.join("%(title)s.%(ext)s"))
                            .arg(&url)
                            .output()
                            .map_err(|e| format!("yt-dlp didn't run: {e}"))?;
                        if !out.status.success() {
                            return Err(format!("yt-dlp couldn't fetch it: {}", String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("")));
                        }
                        let p = String::from_utf8_lossy(&out.stdout).lines().last().unwrap_or("").trim().to_string();
                        if p.is_empty() {
                            return Err("yt-dlp didn't say where it put the file".into());
                        }
                        std::path::PathBuf::from(p)
                    }
                    _ => return Err("nothing to open".into()),
                };
                let (l, r, rate) = crate::rec_build::decode(&path)?;
                let name = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let t = Track::new(l, r, rate as f32, sr, name);
                // the overview: 1600 columns of peaks
                let cols = 1600usize;
                let per = (t.l.len() / cols).max(1);
                let peaks = (0..cols).map(|c| t.l.iter().zip(&t.r).skip(c * per).take(per).fold(0.0f32, |m, (a, b)| m.max(a.abs()).max(b.abs()))).collect();
                Ok((Arc::new(t), peaks))
            })();
            if let Ok(mut b) = inbox.lock() {
                *b = Some(res);
            }
            ctx.request_repaint();
        });
    }

    fn prac_send_loop(&self) {
        let ab = match (self.prac.looping, self.prac.a, self.prac.b) {
            (true, Some(a), Some(b)) if b > a + 0.05 => Some((a, b)),
            _ => None,
        };
        let _ = self.tx.send(Cmd::Practice(Prac::Loop(ab)));
    }

    /// Screenshots/tests: open this file on start (NOODLE_PRACTICE).
    pub(super) fn prac_open(&mut self, path: std::path::PathBuf) {
        self.tunes_prac = true;
        self.prac_load(Some(path), None);
    }

    pub(super) fn practice_page(&mut self, ui: &mut egui::Ui) {
        // a finished load
        let got = self.prac.inbox.lock().ok().and_then(|mut b| b.take());
        if let Some(res) = got {
            self.prac.loading = None;
            match res {
                Ok((t, peaks)) => {
                    let _ = self.tx.send(Cmd::Practice(Prac::Load(t.clone())));
                    let _ = self.tx.send(Cmd::Practice(Prac::Speed(self.s.prac_speed)));
                    self.prac.track = Some(t);
                    self.prac.peaks = peaks;
                    self.prac.a = None;
                    self.prac.b = None;
                    self.prac.looping = false;
                }
                Err(e) => self.prac.err = Some(e),
            }
        }
        if self.prac.ytdlp.is_none() {
            self.prac.ytdlp = Some(has_ytdlp());
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button(RichText::new("📂 Open a recording…").size(15.0)).clicked() {
                if let Some(f) = rfd::FileDialog::new().add_filter("Audio", &["mp3", "wav", "flac", "ogg", "m4a", "mp4", "aac"]).pick_file() {
                    self.prac_load(Some(f), None);
                }
            }
            ui.separator();
            if self.prac.ytdlp == Some(true) {
                ui.label(RichText::new("or a link").color(text_dim()));
                ui.add(egui::TextEdit::singleline(&mut self.prac.link).hint_text("https://…").desired_width(360.0));
                if ui.button("⬇ Fetch").on_hover_text("Fetches the audio with yt-dlp into your Noodle folder (practice/). Whether that's allowed depends on the site's terms — your call.").clicked() && !self.prac.link.trim().is_empty() {
                    let l = self.prac.link.trim().to_string();
                    self.prac_load(None, Some(l));
                }
            } else {
                ui.label(RichText::new("To fetch from a link, install yt-dlp (it's free) and restart Noodle.").size(12.0).color(text_dim()));
            }
            if let Some(l) = &self.prac.loading {
                ui.spinner();
                ui.label(format!("Loading {l}…"));
            }
        });
        if let Some(e) = &self.prac.err {
            ui.label(RichText::new(e).color(BAD));
        }
        let Some(t) = self.prac.track.clone() else {
            ui.add_space(30.0);
            ui.label(RichText::new("Open an MP3, WAV, FLAC, OGG or M4A. Slow it down (the pitch stays put), drag across the waveform to loop the bit you're learning, and play along on top.").size(15.0).color(text_dim()));
            return;
        };
        ui.add_space(6.0);
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(&t.name).size(18.0).strong());
            close = ui.small_button("✕ Close").clicked();
        });
        if close {
            let _ = self.tx.send(Cmd::Practice(Prac::Unload));
            self.prac.track = None;
            self.prac.peaks.clear();
            return;
        }
        let pos = self.p.prac_pos.get() as f64;
        let playing = self.p.prac_playing.load(Relaxed);
        let total = t.secs().max(0.01);
        // the waveform: click to jump, drag to loop
        let w = ui.available_width();
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 140.0), Sense::click_and_drag());
        let p = ui.painter_at(r);
        p.rect_filled(r, 8.0, card_hi());
        let x_of = |s: f64| r.left() + (s / total) as f32 * r.width();
        let s_of = |x: f32| (((x - r.left()) / r.width()) as f64 * total).clamp(0.0, total);
        if let (Some(a), Some(b)) = (self.prac.a, self.prac.b) {
            let c = if self.prac.looping { GOOD.gamma_multiply(0.25) } else { gray(90).gamma_multiply(0.4) };
            p.rect_filled(Rect::from_x_y_ranges(x_of(a)..=x_of(b), r.y_range()), 0.0, c);
        }
        let n = self.prac.peaks.len().max(1);
        for (i, pk) in self.prac.peaks.iter().enumerate() {
            let x = r.left() + r.width() * i as f32 / n as f32;
            let h = pk.min(1.0) * r.height() * 0.46;
            let played = (i as f64 / n as f64) * total < pos;
            p.line_segment([Pos2::new(x, r.center().y - h), Pos2::new(x, r.center().y + h)], Stroke::new(1.0_f32, if played { LIVE } else { fg().gamma_multiply(0.55) }));
        }
        for (v, l) in [(self.prac.a, "A"), (self.prac.b, "B")] {
            if let Some(v) = v {
                let x = x_of(v);
                p.line_segment([Pos2::new(x, r.top()), Pos2::new(x, r.bottom())], Stroke::new(2.0_f32, GOOD));
                p.text(Pos2::new(x + 3.0, r.top() + 2.0), Align2::LEFT_TOP, l, FontId::proportional(12.0), GOOD);
            }
        }
        let px = x_of(pos);
        p.line_segment([Pos2::new(px, r.top()), Pos2::new(px, r.bottom())], Stroke::new(2.0_f32, YOURS));
        if resp.drag_started() {
            self.prac.drag_from = resp.interact_pointer_pos().map(|q| s_of(q.x));
        }
        if resp.dragged() {
            if let (Some(a), Some(q)) = (self.prac.drag_from, resp.interact_pointer_pos()) {
                let b = s_of(q.x);
                if (b - a).abs() > 0.2 {
                    self.prac.a = Some(a.min(b));
                    self.prac.b = Some(a.max(b));
                }
            }
        }
        if resp.drag_stopped() {
            if self.prac.a.is_some() && self.prac.b.is_some() && self.prac.drag_from.is_some() {
                self.prac.looping = true;
                self.prac_send_loop();
                let _ = self.tx.send(Cmd::Practice(Prac::Seek(self.prac.a.unwrap_or(0.0))));
            }
            self.prac.drag_from = None;
        } else if resp.clicked() {
            if let Some(q) = resp.interact_pointer_pos() {
                let _ = self.tx.send(Cmd::Practice(Prac::Seek(s_of(q.x))));
            }
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} / {}", fmt_t(pos), fmt_t(total))).monospace().size(14.0));
            ui.label(RichText::new("Click to jump · drag across to loop that stretch").size(11.5).color(text_dim()));
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let back_to = if self.prac.looping { self.prac.a.unwrap_or(0.0) } else { 0.0 };
            if ui.button(RichText::new("⏮").size(18.0)).on_hover_text("Back to the start (of the loop)").clicked() {
                let _ = self.tx.send(Cmd::Practice(Prac::Seek(back_to)));
            }
            if ui.button(RichText::new("−5 s").size(14.0)).clicked() {
                let _ = self.tx.send(Cmd::Practice(Prac::Seek((pos - 5.0).max(0.0))));
            }
            if big_toggle(ui, playing, if playing { "⏸ PAUSE" } else { "▶ PLAY" }, GOOD, Vec2::new(110.0, 34.0)).clicked() {
                let _ = self.tx.send(Cmd::Practice(Prac::Play(!playing)));
            }
            if ui.button(RichText::new("+5 s").size(14.0)).clicked() {
                let _ = self.tx.send(Cmd::Practice(Prac::Seek((pos + 5.0).min(total))));
            }
            ui.separator();
            if ui.button("Set A").on_hover_text("The loop starts here").clicked() {
                self.prac.a = Some(pos);
                if self.prac.b.map(|b| b <= pos).unwrap_or(false) {
                    self.prac.b = None;
                }
                self.prac_send_loop();
            }
            if ui.button("Set B").on_hover_text("The loop ends here").clicked() && self.prac.a.map(|a| pos > a).unwrap_or(false) {
                self.prac.b = Some(pos);
                self.prac.looping = true;
                self.prac_send_loop();
            }
            let can = self.prac.a.is_some() && self.prac.b.is_some();
            if ui.add_enabled(can, egui::Button::selectable(self.prac.looping, "🔁 Loop A–B")).clicked() {
                self.prac.looping = !self.prac.looping;
                self.prac_send_loop();
            }
            if ui.add_enabled(can, egui::Button::new("Clear")).clicked() {
                self.prac.a = None;
                self.prac.b = None;
                self.prac.looping = false;
                self.prac_send_loop();
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Speed").color(text_dim()));
            let mut changed = false;
            for v in [0.5f32, 0.6, 0.7, 0.75, 0.8, 0.9, 1.0] {
                if ui.selectable_label((self.s.prac_speed - v).abs() < 0.001, format!("{:.0}%", v * 100.0)).clicked() {
                    self.s.prac_speed = v;
                    changed = true;
                }
            }
            ui.spacing_mut().slider_width = 220.0;
            if ui.add(egui::Slider::new(&mut self.s.prac_speed, 0.25..=1.5).step_by(0.01).custom_formatter(|v, _| format!("{:.0}%", v * 100.0))).changed() {
                changed = true;
            }
            if changed {
                let _ = self.tx.send(Cmd::Practice(Prac::Speed(self.s.prac_speed)));
            }
            ui.label(RichText::new("the pitch stays where it is").size(11.5).color(text_dim()));
            ui.separator();
            ui.label(RichText::new("Level").color(text_dim()));
            let mut v = self.p.prac_vol.get();
            if ui.add(egui::Slider::new(&mut v, 0.0..=1.5).show_value(false)).changed() {
                self.p.prac_vol.set(v);
            }
        });
        ui.add_space(6.0);
        ui.label(RichText::new("Play along on your keyboard or instrument: it mixes with the recording. 🎤 Listen in Learn › Fingering charts shows the note you're playing while this runs.").size(12.0).color(text_dim()));
        self.write_panel(ui);
        if playing {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
        }
    }
}
