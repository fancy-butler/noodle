// Noodle — a how-to for Irish ornaments: what each one is, how it's fingered, what it looks
// like on the staff (in the same colours), and a button to hear it on the sound you're on.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`, so it can use App's fields and the ui helpers.

use super::*;

struct Help {
    name: &'static str,
    /// the colour key (matches the staff)
    colour: &'static str,
    what: &'static str,
    how: &'static str,
    /// the example on a D whistle, as played: (semitones above D, ms); None = a breath of silence
    play: &'static [(Option<u8>, u32)],
    /// index in `play` of the written (main) note(s); the rest are graces
    main: &'static [usize],
}

// D=0 E=2 F#=4 G=5 A=7 B=9 (C#=11)
const HELP: &[Help] = &[
    Help {
        name: "Cut",
        colour: "cut",
        what: "A grace note above the main note, so short you hear it as a click rather than a pitch. It splits two notes of the same pitch, or puts a lift on a note.",
        how: "Flick one finger up off its hole, above the note, and straight back down. Usually it's the hole just above the note; many players just use the top-hand G or A finger for everything.",
        play: &[(Some(2), 300), (Some(4), 35), (Some(2), 420)],
        main: &[0, 2],
    },
    Help {
        name: "Tap (strike)",
        colour: "tap",
        what: "A grace note below the main note: a quick slap that lands in the middle of a held note.",
        how: "While holding the note, slap the next finger down onto its hole and lift it right off again. It's a hit, not a held note.",
        play: &[(Some(2), 260), (Some(0), 35), (Some(2), 420)],
        main: &[0, 2],
    },
    Help {
        name: "Long roll",
        colour: "roll",
        what: "The note, a cut, the note, a tap, the note — five pieces in the time of a dotted crotchet (one jig beat, or a long note in a reel). On E: E F♯ E D E. Written as ~ over the note.",
        how: "Play the note; cut; back to the note; tap; back to the note. Keep the three pieces of the main note even — it's rhythm, not decoration.",
        play: &[(Some(2), 150), (Some(4), 35), (Some(2), 130), (Some(0), 35), (Some(2), 260)],
        main: &[0, 2, 4],
    },
    Help {
        name: "Short roll",
        colour: "short roll",
        what: "A long roll without its first note: it starts right on the cut. Fits a crotchet. Also written ~.",
        how: "Arrive on the note with the cut already in it, then the note, tap, note.",
        play: &[(Some(4), 35), (Some(2), 150), (Some(0), 35), (Some(2), 260)],
        main: &[1, 3],
    },
    Help {
        name: "Cran",
        colour: "cran",
        what: "For the bottom notes (D, and E) where there's nothing to tap below: the note broken up by a run of cuts from different fingers. The sound of the pipes; flutes and whistles borrow it.",
        how: "Hold low D; cut with G, then with F♯, then with E, fast and even, landing back on D after each.",
        play: &[(Some(0), 110), (Some(5), 30), (Some(0), 70), (Some(4), 30), (Some(0), 70), (Some(2), 30), (Some(0), 280)],
        main: &[0, 2, 4, 6],
    },
    Help {
        name: "Pop (staccato)",
        colour: "pop",
        what: "On the uilleann pipes the chanter can be closed on the knee for a hair of silence between notes — a crisp break where a whistle would tongue.",
        how: "Pipes: close every hole and seat the chanter on the knee for a split second. Whistle and flute: a light tongue stop.",
        play: &[(Some(7), 200), (None, 55), (Some(7), 200), (None, 55), (Some(5), 380)],
        main: &[0, 2, 4],
    },
    Help {
        name: "Triplet",
        colour: "slide",
        what: "Three quick notes in the time of two, often a run down into the beat (A G F♯) or a 'treble' — the same note three times.",
        how: "Fingered notes, tongued or cut apart. A treble on pipes and flute is often cut-cut rather than tongued.",
        play: &[(Some(7), 110), (Some(5), 110), (Some(4), 110), (Some(2), 400)],
        main: &[0, 1, 2, 3],
    },
];

/// Highland gracings, by their names. Examples are written from Low A (0): Low G = -2, B = 2,
/// C = 4, D = 5, E = 7, F = 9, High G = 10, High A = 12 — the shapes Noodle plays them in.
struct HelpHl {
    name: &'static str,
    colour: &'static str,
    what: &'static str,
    play: &'static [(i8, u32)],
    main: &'static [usize],
}

const HELP_HL: &[HelpHl] = &[
    HelpHl {
        name: "G gracenote",
        colour: "G gracenote",
        what: "A single quick lift of the High G finger before the note: the pipes can't stop or tongue, so gracenotes are how notes are separated and accented. D and E gracenotes do the same job lower down, mostly between two of the same note.",
        play: &[(2, 260), (10, 30), (2, 420)],
        main: &[0, 2],
    },
    HelpHl {
        name: "Doubling",
        colour: "doubling",
        what: "A High G gracenote, the note, then a gracenote on it (here B: G, B, D, B). For weight on a note, often at the start of a phrase.",
        play: &[(10, 30), (2, 35), (5, 30), (2, 420)],
        main: &[1, 3],
    },
    HelpHl {
        name: "Strike",
        colour: "strike",
        what: "A quick slap of a finger onto the note below, and straight off again (here a Low G strike on Low A). Common in marches.",
        play: &[(0, 260), (-2, 35), (0, 420)],
        main: &[0, 2],
    },
    HelpHl {
        name: "Grip",
        colour: "grip",
        what: "Low G, a D gracenote, Low G, then the note: the Low G finger closes and opens. A march essential; it breaks two notes cleanly.",
        play: &[(7, 260), (-2, 40), (5, 30), (-2, 40), (2, 420)],
        main: &[0, 4],
    },
    HelpHl {
        name: "Taorluath",
        colour: "taorluath",
        what: "A grip with an E gracenote on its end (Low G, D, Low G, E, then the note) — here from E down to Low A. Also the heart of piobaireachd variations.",
        play: &[(7, 260), (-2, 40), (5, 30), (-2, 30), (7, 30), (0, 420)],
        main: &[0, 5],
    },
    HelpHl {
        name: "Throw on D",
        colour: "throw on D",
        what: "Low G, a D gracenote to C, then D: the articulation when the tune climbs to D.",
        play: &[(0, 260), (-2, 40), (5, 30), (4, 45), (5, 420)],
        main: &[0, 4],
    },
    HelpHl {
        name: "Birl",
        colour: "birl",
        what: "On Low A: strikes to Low G and back twice, fast, after a High G gracenote — a rolling, triplet-like turn in strathspeys and reels.",
        play: &[(4, 260), (10, 30), (0, 22), (-2, 30), (0, 22), (-2, 30), (0, 420)],
        main: &[0, 6],
    },
];

/// One step of an example as played: a key (None = silence), how long, whether it's a written
/// (main) note or a grace, and the pitch bend through it (semitones).
#[derive(Clone, Copy)]
pub(super) struct Step {
    pub(super) key: Option<u8>,
    pub(super) ms: u32,
    pub(super) main: bool,
    pub(super) bend: f32,
}

/// An example, ready to draw and play.
struct Ex {
    name: &'static str,
    colour: &'static str,
    what: &'static str,
    how: &'static str,
    steps: Vec<Step>,
}

fn irish_examples(d: u8) -> Vec<Ex> {
    HELP.iter()
        .map(|h| Ex {
            name: h.name,
            colour: h.colour,
            what: h.what,
            how: h.how,
            steps: h.play.iter().enumerate().map(|(i, (k, ms))| Step { key: k.map(|k| d + k), ms: *ms, main: h.main.contains(&i), bend: 0.0 }).collect(),
        })
        .collect()
}

fn highland_examples(la: u8) -> Vec<Ex> {
    HELP_HL
        .iter()
        .map(|h| Ex {
            name: h.name,
            colour: h.colour,
            what: h.what,
            how: "",
            steps: h.play.iter().enumerate().map(|(i, (k, ms))| Step { key: Some((la as i32 + *k as i32) as u8), ms: *ms, main: h.main.contains(&i), bend: 0.0 }).collect(),
        })
        .collect()
}

/// Klezmer, around A in D freygish (D E♭ F♯ G A B♭ C), after Svigals and the klezmer fiddle
/// teachers: the krekhts trails its note; trills stand in for vibrato; long notes bend.
fn klezmer_examples(d: u8) -> Vec<Ex> {
    let n = |k: i32, ms: u32, main: bool| Step { key: Some((d as i32 + k) as u8), ms, main, bend: 0.0 };
    let b = |k: i32, ms: u32, bend: f32| Step { key: Some((d as i32 + k) as u8), ms, main: true, bend };
    let mut trill = vec![n(7, 260, true)];
    for _ in 0..6 {
        trill.push(n(8, 45, false));
        trill.push(n(7, 45, false));
    }
    trill.push(n(7, 300, true));
    vec![
        Ex { name: "Krekhts", colour: "krekhts", what: "The sob — called the essence of the klezmer sound. It trails its note instead of leading it: the note gets its full value, then a flick stopped above the pitch of the note that follows, with a tug of the bow (or breath), and on.", how: "Fiddle: at the note's end, drop the third or fourth finger lightly on the string above the next note's pitch as the bow tugs. Clarinet: a quick break of the note upward, as if catching your breath.", steps: vec![n(7, 560, true), n(8, 55, false), n(5, 460, true)] },
        Ex { name: "Trill", colour: "trill", what: "Klezmer avoids a plain vibrato: on a long note it trills instead, narrow and fast, a half or whole step (as the mode has it), starting after the note has sounded.", how: "Let the note speak first, then trill to the next note of the mode — here A to B♭, a half step in freygish.", steps: trill },
        Ex { name: "Bend", colour: "bend", what: "A long note leaned slowly down about a quarter-tone and back up — as gradually as possible, to build tension. Clarinettists do it too.", how: "Fiddle: lean the finger back from its joint, then return. Clarinet: drop the jaw a little, then firm it up.", steps: vec![b(7, 220, 0.0), b(7, 180, -0.15), b(7, 180, -0.3), b(7, 200, -0.5), b(7, 180, -0.3), b(7, 180, -0.15), b(7, 260, 0.0)] },
        Ex { name: "Fall-off", colour: "fall-off", what: "The end of a note slipping down a hair before the next, lower one — a breath of a slide between two separate notes, not a smear.", how: "At the note's end, roll the fingertip a little less than a half step down as the bow slows, then play the next note.", steps: vec![b(7, 420, 0.0), b(7, 70, -0.2), b(7, 70, -0.45), n(5, 460, true)] },
        Ex { name: "Glitsh", colour: "glitsh", what: "A slide up into a note in the middle of a phrase (not a quick scoop into a phrase's first note — that's another music).", how: "Slide the finger up from just below the note into it.", steps: vec![n(2, 380, true), n(6, 50, false), n(7, 480, true)] },
        Ex { name: "Dreydl", colour: "dreydl", what: "A spin: a quick turn from the note to the one above and back as it starts — a trill cut down to its first turn.", how: "Flick the finger above down and up once, as the note begins.", steps: vec![n(7, 45, true), n(8, 40, false), n(7, 480, true)] },
    ]
}

/// What's playing in the how-to: (which example, which step), for the moving highlight;
/// and a generation number so a new ▶ (or Stop) ends the old one.
pub(super) struct HelpPlay {
    pub(super) gen: std::sync::atomic::AtomicU32,
    pub(super) ex: std::sync::atomic::AtomicI32,
    pub(super) step: std::sync::atomic::AtomicI32,
}

impl Default for HelpPlay {
    fn default() -> Self {
        HelpPlay { gen: Default::default(), ex: std::sync::atomic::AtomicI32::new(-1), step: std::sync::atomic::AtomicI32::new(-1) }
    }
}

impl App {
    pub(super) fn orn_help_window(&mut self, ctx: &egui::Context) {
        if !self.orn_help && !self.docked(2) {
            return;
        }
        let mut open = true;
        // the example's D: a low whistle or the uilleann chanter sound an octave below a D whistle
        let name = self.preset_name(self.s.main).to_lowercase();
        let d = if name.contains("low") || name.contains("uilleann") || self.s.drone_mode == 1 { 62u8 } else { 74 };
        let la = if self.s.drone_mode == 1 && self.s.pipe_idx == 1 { 57u8 } else { 69 };
        self.dockable(egui::Window::new("Ornaments: how they're played").open(&mut open).resizable(true).default_size([700.0, 640.0]), 2).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.orn_help_hl, 0, RichText::new("☘ Irish").size(15.0));
                ui.selectable_value(&mut self.orn_help_hl, 1, RichText::new("Highland pipes").size(15.0));
                ui.selectable_value(&mut self.orn_help_hl, 2, RichText::new("Klezmer").size(15.0));
                ui.separator();
                ui.label(RichText::new("Speed").color(text_dim()));
                for (v, l) in [(1.0f32, "100%"), (0.5, "50%"), (0.25, "25%"), (0.125, "12%")] {
                    if ui.selectable_label((self.orn_help_speed - v).abs() < 0.01, l).on_hover_text("Slow it down to hear (and see) each note").clicked() {
                        self.orn_help_speed = v;
                    }
                }
                ui.toggle_value(&mut self.orn_help_loop, "🔁 Loop").on_hover_text("Play it over and over");
                if ui.button("■").on_hover_text("Stop").clicked() {
                    self.orn_play.gen.fetch_add(1, Relaxed);
                    self.orn_play.ex.store(-1, Relaxed);
                }
            });
            ui.separator();
            let (intro, exs, speller, pipe) = match self.orn_help_hl {
                1 => ("Pipers write gracings as small notes, stems up and beamed three deep, before a melody note whose stem points down. Pick Ornaments: Highland in the tune bar to have Noodle add them.", highland_examples(la), theory::Speller::default_sharps(), true),
                2 => ("Klezmer ornaments (dreydlekh) come from the cantor's voice: the instrument sobs, sighs and laughs. They're placed by taste and never played the same way twice. Pick Ornaments: Klezmer (or Auto, for tunes named freylekhs, bulgar, hora, doina…).", klezmer_examples(d), theory::Speller::default_flats(), false),
                _ => ("Ornaments are rhythm as much as decoration: a roll is three pulses on one note. Tunes from The Session come bare — pick Ornaments: Irish in the tune bar and Noodle adds them, in these colours.", irish_examples(d), theory::Speller::default_sharps(), false),
            };
            ui.add(egui::Label::new(RichText::new(format!("{intro} ▶ plays each example on the sound you're on; slow it down and loop it to learn it.")).size(12.5).color(text_dim())).wrap());
            ui.add_space(6.0);
            let tab = self.orn_help_hl as i32;
            egui::ScrollArea::vertical().id_salt(("orn_help", tab)).show(ui, |ui| {
                for (xi, ex) in exs.iter().enumerate() {
                    let id = tab * 100 + xi as i32;
                    let col = orn_colour(ex.colour, true);
                    egui::Frame::new().fill(card_hi()).corner_radius(8.0).inner_margin(10.0).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                            ui.painter().rect_filled(r, 3.0, col);
                            ui.label(RichText::new(ex.name).size(16.0).strong());
                            let playing = self.orn_play.ex.load(Relaxed) == id;
                            if ui.button(if playing { "■ Stop" } else { "▶ Hear it" }).on_hover_text("Hear the ornament").clicked() {
                                if playing {
                                    self.orn_play.gen.fetch_add(1, Relaxed);
                                    self.orn_play.ex.store(-1, Relaxed);
                                } else {
                                    self.orn_help_play(id, ex.steps.clone(), ui.ctx().clone());
                                }
                            }
                        });
                        let w = ui.available_width().min(560.0);
                        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 124.0), Sense::hover());
                        let at = if self.orn_play.ex.load(Relaxed) == id { self.orn_play.step.load(Relaxed) } else { -1 };
                        draw_example(ui.painter(), r, &ex.steps, &speller, col, pipe, at, self.s.score_dark, self.music_font);
                        ui.label(RichText::new(ex.what).size(13.0));
                        if !ex.how.is_empty() {
                            ui.label(RichText::new(format!("How: {}", ex.how)).size(12.5).color(text_dim()));
                        }
                    });
                    ui.add_space(4.0);
                }
                if self.orn_help_hl == 1 {
                    ui.label(RichText::new("Piobaireachd's crunluath and crunluath-a-mach build on the taorluath with more movements; Noodle doesn't add those to light music.").size(12.0).color(text_dim()));
                }
            });
        });
        if !open {
            self.orn_help = false;
            self.orn_play.gen.fetch_add(1, Relaxed);
            self.orn_play.ex.store(-1, Relaxed);
        }
    }

    /// Play an example on the main sound at the chosen speed (looping if asked), moving the
    /// highlight along it; stops when another starts.
    pub(super) fn orn_help_play(&mut self, id: i32, steps: Vec<Step>, ctx: egui::Context) {
        let play = self.orn_play.clone();
        let gen = play.gen.fetch_add(1, Relaxed) + 1;
        play.ex.store(id, Relaxed);
        let tx = self.tx.clone();
        let speed = self.orn_help_speed.max(0.05);
        let looping = self.orn_help_loop;
        let wheel = |semi: f32| -> [u8; 3] {
            let v = (8192.0 + semi / 2.0 * 8191.0).round().clamp(0.0, 16383.0) as u16;
            [0xE0, (v & 0x7F) as u8, (v >> 7) as u8]
        };
        std::thread::spawn(move || {
            'outer: loop {
                let mut last: Option<u8> = None;
                for (i, s) in steps.iter().enumerate() {
                    if play.gen.load(Relaxed) != gen {
                        break 'outer;
                    }
                    play.step.store(i as i32, Relaxed);
                    ctx.request_repaint();
                    let _ = tx.send(Cmd::Midi(wheel(s.bend)));
                    if s.key != last {
                        if let Some(k) = s.key {
                            let _ = tx.send(Cmd::RawNote { key: k, vel: 96 });
                        }
                        if let Some(l) = last {
                            let _ = tx.send(Cmd::RawNote { key: l, vel: 0 });
                        }
                        last = s.key;
                    }
                    std::thread::sleep(std::time::Duration::from_millis((s.ms as f32 / speed) as u64));
                }
                if let Some(l) = last {
                    let _ = tx.send(Cmd::RawNote { key: l, vel: 0 });
                }
                let _ = tx.send(Cmd::Midi(wheel(0.0)));
                if !looping || play.gen.load(Relaxed) != gen {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis((350.0 / speed) as u64));
            }
            if play.gen.load(Relaxed) == gen {
                play.ex.store(-1, Relaxed);
            }
            let _ = tx.send(Cmd::Midi(wheel(0.0)));
            ctx.request_repaint();
        });
    }
}

/// An example on a little treble staff: written notes as full noteheads (stems down when it's
/// pipe music), graces small with stems up, spaced by when they sound; the note playing glows.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_example(p: &egui::Painter, r: Rect, steps: &[Step], speller: &theory::Speller, col: Color32, pipe: bool, at: i32, dark: bool, music_font: bool) {
    let p = p.with_clip_rect(r);
    let bg = if dark { Color32::from_rgb(0x16, 0x18, 0x1d) } else { Color32::from_rgb(0xf6, 0xf2, 0xe8) };
    let ink = if dark { Color32::from_rgb(0xe6, 0xe6, 0xea) } else { Color32::from_rgb(0x1c, 0x1c, 0x22) };
    p.rect_filled(r, 6.0, bg);
    // fit the staff: middle of the examples' range near the middle line
    let keys: Vec<i32> = steps.iter().filter_map(|s| s.key).map(|k| theory::staff_step(speller, k).0).collect();
    let (lo, hi) = (keys.iter().copied().min().unwrap_or(2), keys.iter().copied().max().unwrap_or(10));
    let sp = 9.0f32;
    let half = sp / 2.0;
    let mid_step = 6; // B4, the middle line
    let shift = if hi > 14 { -((hi - 12 + 1) / 2) * 2 } else if lo < -2 { ((-lo) / 2 + 1) * 2 } else { 0 };
    let cy = r.center().y + 4.0;
    let y_of = |st: i32| cy - (st + shift - mid_step) as f32 * half;
    let left = r.left() + 10.0;
    for l in [2, 4, 6, 8, 10] {
        let y = cy - (l - mid_step) as f32 * half;
        p.line_segment([Pos2::new(left, y), Pos2::new(r.right() - 8.0, y)], Stroke::new(1.0_f32, ink.gamma_multiply(0.5)));
    }
    // the G clef from the music font (on the G line), if it's loaded
    if music_font {
        let font = FontId::new(sp * 4.0, FontFamily::Name("music".into()));
        let g = p.layout_no_wrap('\u{E050}'.to_string(), font, ink);
        let base = g.rows.first().map(|r| r.pos.y + r.row.glyphs.first().map(|g| g.pos.y).unwrap_or(0.0)).unwrap_or(0.0);
        p.galley(Pos2::new(left + 2.0, cy - (4 - mid_step) as f32 * half - base), g, ink);
    } else {
        p.text(Pos2::new(left + 2.0, cy - (6 - mid_step) as f32 * half), Align2::LEFT_CENTER, "G", FontId::proportional(sp * 3.0), ink);
    }
    // x by time
    let total: u32 = steps.iter().map(|s| s.ms).sum::<u32>().max(1);
    let x0 = left + sp * 5.0;
    let w = r.right() - 16.0 - x0;
    let mut t = 0u32;
    let mut last_key: Option<u8> = None;
    for (i, s) in steps.iter().enumerate() {
        let x = x0 + w * t as f32 / total as f32 + 6.0;
        t += s.ms;
        let Some(k) = s.key else {
            // a breath: a short rest stroke
            p.line_segment([Pos2::new(x, y_of(7)), Pos2::new(x + sp, y_of(5))], Stroke::new(2.0_f32, ink.gamma_multiply(0.7)));
            last_key = None;
            continue;
        };
        if s.main && last_key == Some(k) && s.bend != 0.0 || (s.main && last_key == Some(k) && i > 0 && steps[i - 1].main) {
            // the same note held on (a bend through it): a line along it, dipping with the bend
            let y = y_of(theory::staff_step(speller, k).0) - s.bend * sp * 2.0;
            let xp = x0 + w * (t - s.ms) as f32 / total as f32;
            p.line_segment([Pos2::new(xp, y), Pos2::new(x0 + w * t as f32 / total as f32, y)], Stroke::new(2.0_f32, if at == i as i32 { YOURS } else { ink.gamma_multiply(0.6) }));
            continue;
        }
        last_key = Some(k);
        let (st, acc) = theory::staff_step(speller, k);
        let y = y_of(st);
        let lit = at == i as i32;
        let c = if lit { YOURS } else if s.main { ink } else { col };
        let (hw, hh) = if s.main { (sp * 0.62, sp * 0.44) } else { (sp * 0.42, sp * 0.3) };
        // ledger lines
        let staff_st = st + shift;
        let mut l = 12;
        while l <= staff_st {
            let ly = cy - (l - mid_step) as f32 * half;
            p.line_segment([Pos2::new(x - hw * 1.8, ly), Pos2::new(x + hw * 1.8, ly)], Stroke::new(1.0_f32, ink.gamma_multiply(0.5)));
            l += 2;
        }
        let mut l = 0;
        while l >= staff_st {
            let ly = cy - (l - mid_step) as f32 * half;
            p.line_segment([Pos2::new(x - hw * 1.8, ly), Pos2::new(x + hw * 1.8, ly)], Stroke::new(1.0_f32, ink.gamma_multiply(0.5)));
            l -= 2;
        }
        if lit {
            p.circle_filled(Pos2::new(x, y), sp * 1.3, Color32::from_rgba_unmultiplied(0xff, 0xc4, 0x5a, 50));
        }
        p.add(egui::Shape::ellipse_filled(Pos2::new(x, y), Vec2::new(hw, hh), c));
        if acc != 0 && !pipe {
            p.text(Pos2::new(x - hw - 2.0, y), Align2::RIGHT_CENTER, theory::acc_str(acc), FontId::proportional(sp * 1.6), c);
        }
        // stems: graces up and short; written notes by position (pipe music: down)
        if s.main {
            let up = !pipe && staff_st < mid_step;
            let (sx, y1) = if up { (x + hw - 0.6, y - sp * 3.3) } else { (x - hw + 0.6, y + sp * 3.3) };
            p.line_segment([Pos2::new(sx, y), Pos2::new(sx, y1)], Stroke::new(1.3_f32, c));
        } else {
            let sx = x + hw - 0.5;
            let top = y - sp * 2.4;
            p.line_segment([Pos2::new(sx, y), Pos2::new(sx, top)], Stroke::new(1.0_f32, c));
            for f in 0..if pipe { 3 } else { 1 } {
                let fy = top + f as f32 * sp * 0.45;
                p.line_segment([Pos2::new(sx, fy), Pos2::new(sx + sp * 0.55, fy + sp * 0.65)], Stroke::new(1.0_f32, c));
            }
        }
    }
}
