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
    /// fetching yt-dlp: (bytes so far, total) while it runs, Err(why) if it failed
    pub ytdlp_get: Option<Arc<std::sync::Mutex<Result<(u64, u64), String>>>>,
}

/// Noodle's own copy of yt-dlp (in the Noodle folder, tools/).
fn own_ytdlp() -> std::path::PathBuf {
    crate::sounds::user_dir().join("tools").join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" })
}

/// The yt-dlp to run: Noodle's own copy if it fetched one, else one installed on the system.
fn ytdlp_cmd() -> Option<std::path::PathBuf> {
    let runs = |p: &std::path::Path| std::process::Command::new(p).arg("--version").output().map(|o| o.status.success()).unwrap_or(false);
    let own = own_ytdlp();
    if own.exists() && runs(&own) {
        return Some(own);
    }
    let sys = std::path::PathBuf::from("yt-dlp");
    runs(&sys).then_some(sys)
}

/// The single-file yt-dlp build for this computer (no Python needed), from yt-dlp's releases.
fn ytdlp_url() -> &'static str {
    if cfg!(windows) {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"
    } else if cfg!(target_os = "macos") {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos"
    } else if cfg!(target_arch = "aarch64") {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux_aarch64"
    } else {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux"
    }
}

/// Download yt-dlp into the Noodle folder. Blocking; reports progress into `st`.
fn fetch_ytdlp(st: &std::sync::Mutex<Result<(u64, u64), String>>, ctx: &egui::Context) -> Result<(), String> {
    use std::io::Read;
    let dest = own_ytdlp();
    std::fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
    let mut resp = ureq::get(ytdlp_url()).call().map_err(|e| format!("Couldn't download yt-dlp: {e}"))?;
    let total: u64 = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok()).unwrap_or(0);
    let part = dest.with_extension("part");
    {
        let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
        let mut rd = resp.body_mut().with_config().limit(200 << 20).reader();
        let mut buf = vec![0u8; 1 << 16];
        let mut got = 0u64;
        loop {
            let n = rd.read(&mut buf).map_err(|e| format!("Download cut off: {e}"))?;
            if n == 0 {
                break;
            }
            std::io::Write::write_all(&mut out, &buf[..n]).map_err(|e| e.to_string())?;
            got += n as u64;
            *st.lock().unwrap() = Ok((got, total));
            ctx.request_repaint();
        }
        if total > 0 && got != total {
            return Err(format!("Download cut off ({got} of {total} bytes). Try again."));
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&part, &dest).map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    {
        // downloaded files are quarantined; this one was fetched on purpose
        let _ = std::process::Command::new("xattr").args(["-d", "com.apple.quarantine"]).arg(&dest).output();
    }
    Ok(())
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
                        let exe = ytdlp_cmd().ok_or("yt-dlp isn't there any more — get it again in Tunes › From a recording.")?;
                        let out = std::process::Command::new(exe)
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
            self.prac.ytdlp = Some(ytdlp_cmd().is_some());
        }
        // a yt-dlp download finishing
        if let Some(g) = self.prac.ytdlp_get.clone() {
            let st = g.lock().unwrap().clone();
            if st == Ok((u64::MAX, u64::MAX)) {
                self.prac.ytdlp_get = None;
                self.prac.ytdlp = Some(ytdlp_cmd().is_some());
                if self.prac.ytdlp != Some(true) {
                    self.prac.err = Some("yt-dlp downloaded but won't run on this computer. Install it yourself from github.com/yt-dlp/yt-dlp.".into());
                }
            } else if let Err(e) = st {
                self.prac.ytdlp_get = None;
                self.prac.err = Some(e);
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button(RichText::new("📂 Open a recording…").size(15.0)).on_hover_text("Open a recording to slow down and loop").clicked() {
                crate::pick::request(crate::pick::Kind::Recording, "A recording", "Audio", &["mp3", "wav", "flac", "ogg", "m4a", "mp4", "aac"], false);
            }
            if let Some(f) = crate::pick::take(crate::pick::Kind::Recording).and_then(|v| v.into_iter().next()) {
                self.prac_load(Some(f), None);
            }
            ui.separator();
            if self.prac.ytdlp == Some(true) {
                ui.label(RichText::new("or a link").color(text_dim()));
                let te = ui.add(egui::TextEdit::singleline(&mut self.prac.link).hint_text("paste a YouTube, Bandcamp, SoundCloud… link").desired_width(360.0));
                let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if enter && !self.prac.link.trim().is_empty() {
                    let l = self.prac.link.trim().to_string();
                    self.prac_load(None, Some(l));
                }
                if ui.button("⬇ Fetch").on_hover_text("Fetches the audio with yt-dlp into your Noodle folder (practice/). Whether that's allowed depends on the site's terms — your call.").clicked() && !self.prac.link.trim().is_empty() {
                    let l = self.prac.link.trim().to_string();
                    self.prac_load(None, Some(l));
                }
            } else if let Some(g) = &self.prac.ytdlp_get {
                ui.spinner();
                let (got, total) = g.lock().unwrap().clone().unwrap_or((0, 0));
                if total > 0 && total != u64::MAX {
                    ui.add(egui::ProgressBar::new(got as f32 / total as f32).desired_width(200.0).text(format!("Getting yt-dlp… {} of {} MB", got >> 20, total >> 20)));
                } else {
                    ui.label(format!("Getting yt-dlp… {} MB", got >> 20));
                }
            } else {
                let b = ui
                    .add(egui::Button::new(RichText::new("⬇ Get yt-dlp — play from YouTube links").size(14.0).strong().color(egui::Color32::BLACK)).fill(YOURS))
                    .on_hover_text("yt-dlp is the free tool that fetches the audio from a YouTube (or Bandcamp, SoundCloud…) link. Noodle downloads its single-file version (about 40 MB, from github.com/yt-dlp/yt-dlp) into your Noodle folder — nothing else on your computer changes.");
                if b.clicked() {
                    let g = Arc::new(std::sync::Mutex::new(Ok((0, 0))));
                    self.prac.ytdlp_get = Some(g.clone());
                    self.prac.err = None;
                    let ctx = ui.ctx().clone();
                    std::thread::spawn(move || {
                        let r = fetch_ytdlp(&g, &ctx);
                        *g.lock().unwrap() = r.map(|_| (u64::MAX, u64::MAX));
                        ctx.request_repaint();
                    });
                }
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
            // nothing open yet: say what this page is for
            ui.add_space(24.0);
            ui.label(RichText::new("Learn a tune from a recording").size(22.0).strong());
            ui.label(RichText::new("Any MP3, WAV, FLAC, OGG or M4A — or a YouTube link once yt-dlp is in.").size(14.0).color(text_dim()));
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                for (title, body) in [
                    ("🐢 Slow it down", "Down to half speed and the pitch stays where it is, so you can still play along in tune."),
                    ("🔁 Loop the hard bit", "Drag across the waveform to loop just the bar you're learning, over and over."),
                    ("🎼 Write it down", "Noodle listens and writes the melody out as notation, finds chords that fit, and says which tune it sounds like."),
                    ("🎻 Jam with it", "Turn what it wrote into a tune with a backing band and drums, and play along with the mic listening."),
                ] {
                    egui::Frame::new().fill(card_bg()).corner_radius(10.0).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(230.0);
                            ui.label(RichText::new(title).size(16.0).strong());
                            ui.add(egui::Label::new(RichText::new(body).size(12.5).color(text_dim())).wrap());
                        });
                    });
                }
            });
            return;
        };
        ui.add_space(6.0);
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(&t.name).size(18.0).strong());
            close = ui.small_button("✕ Close").on_hover_text("Close the recording").clicked();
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
            if ui.button(RichText::new("−5 s").size(14.0)).on_hover_text("Back 5 seconds").clicked() {
                let _ = self.tx.send(Cmd::Practice(Prac::Seek((pos - 5.0).max(0.0))));
            }
            if big_toggle(ui, playing, if playing { "⏸ PAUSE" } else { "▶ PLAY" }, GOOD, Vec2::new(110.0, 34.0)).on_hover_text("Play or pause").clicked() {
                let _ = self.tx.send(Cmd::Practice(Prac::Play(!playing)));
            }
            if ui.button(RichText::new("+5 s").size(14.0)).on_hover_text("On 5 seconds").clicked() {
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
                if ui.selectable_label((self.s.prac_speed - v).abs() < 0.001, format!("{:.0}%", v * 100.0)).on_hover_text("Play at this speed (the pitch stays)").clicked() {
                    self.s.prac_speed = v;
                    changed = true;
                }
            }
            ui.spacing_mut().slider_width = 220.0;
            if ui.add(egui::Slider::new(&mut self.s.prac_speed, 0.25..=1.5).step_by(0.01).custom_formatter(|v, _| format!("{:.0}%", v * 100.0))).on_hover_text("Play speed (the pitch stays)").changed() {
                changed = true;
            }
            if changed {
                let _ = self.tx.send(Cmd::Practice(Prac::Speed(self.s.prac_speed)));
            }
            ui.label(RichText::new("the pitch stays where it is").size(11.5).color(text_dim()));
            ui.separator();
            ui.label(RichText::new("Level").color(text_dim()));
            let mut v = self.p.prac_vol.get();
            if ui.add(egui::Slider::new(&mut v, 0.0..=1.5).show_value(false)).on_hover_text("How loud the recording is").changed() {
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
