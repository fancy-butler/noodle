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

impl App {
    pub(super) fn orn_help_window(&mut self, ctx: &egui::Context) {
        if !self.orn_help {
            return;
        }
        let mut open = true;
        // the example's D: a low whistle or the uilleann chanter sound an octave below a D whistle
        let name = self.preset_name(self.s.main).to_lowercase();
        let d = if name.contains("low") || name.contains("uilleann") || self.s.drone_mode == 1 { 62u8 } else { 74 };
        let dark = self.s.score_dark;
        egui::Window::new("☘ Irish ornaments").open(&mut open).resizable(true).default_size([640.0, 600.0]).show(ctx, |ui| {
            ui.label(RichText::new("Ornaments are rhythm as much as decoration: a roll is three pulses on one note. Tunes from thesession.org come bare — pick Ornaments: Irish in the tune bar and Noodle adds them, shown on the staff in these colours. ▶ plays the example on the sound you're on.").size(12.5).color(text_dim()));
            ui.add_space(6.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                for h in HELP {
                    let col = orn_colour(h.colour, true);
                    egui::Frame::new().fill(card_hi()).corner_radius(8.0).inner_margin(10.0).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                            ui.painter().rect_filled(r, 3.0, col);
                            ui.label(RichText::new(h.name).size(16.0).strong());
                            if ui.button("▶ Hear it").clicked() {
                                let tx = self.tx.clone();
                                let seq: Vec<(Option<u8>, u32)> = h.play.iter().map(|(k, ms)| (k.map(|k| d + k), *ms)).collect();
                                std::thread::spawn(move || {
                                    let mut last: Option<u8> = None;
                                    for (k, ms) in seq {
                                        // the next note on before the last one off: legato, as a piper plays it
                                        if let Some(k) = k {
                                            let _ = tx.send(Cmd::RawNote { key: k, vel: 96 });
                                        }
                                        if let Some(l) = last {
                                            if Some(l) != k {
                                                let _ = tx.send(Cmd::RawNote { key: l, vel: 0 });
                                            }
                                        }
                                        last = k;
                                        std::thread::sleep(std::time::Duration::from_millis(ms as u64));
                                    }
                                    if let Some(l) = last {
                                        let _ = tx.send(Cmd::RawNote { key: l, vel: 0 });
                                    }
                                });
                            }
                        });
                        ui.horizontal_top(|ui| {
                            // the example as a picture: time across, pitch up; graces thin and coloured
                            let (r, _) = ui.allocate_exact_size(Vec2::new(190.0, 74.0), Sense::hover());
                            let p = ui.painter_at(r);
                            p.rect_filled(r, 4.0, if dark { deep() } else { Color32::from_rgb(0xf3, 0xef, 0xe6) });
                            let ink = if dark { fg() } else { Color32::from_rgb(0x1c, 0x1c, 0x22) };
                            let total: u32 = h.play.iter().map(|x| x.1).sum();
                            let names = ["D", "", "E", "", "F♯", "G", "", "A", "", "B"];
                            let y_of = |k: u8| r.bottom() - 10.0 - k as f32 * 5.6;
                            for k in [0u8, 2, 4, 5, 7] {
                                p.line_segment([Pos2::new(r.left() + 16.0, y_of(k)), Pos2::new(r.right() - 4.0, y_of(k))], Stroke::new(0.5_f32, ink.gamma_multiply(0.18)));
                                p.text(Pos2::new(r.left() + 3.0, y_of(k)), Align2::LEFT_CENTER, names[k as usize], FontId::proportional(9.0), ink.gamma_multiply(0.5));
                            }
                            let w = r.width() - 24.0;
                            let mut t = 0u32;
                            for (i, (k, ms)) in h.play.iter().enumerate() {
                                let x0 = r.left() + 18.0 + w * t as f32 / total as f32;
                                let x1 = r.left() + 18.0 + w * (t + ms) as f32 / total as f32;
                                if let Some(k) = k {
                                    let main = h.main.contains(&i);
                                    let rr = Rect::from_min_max(Pos2::new(x0, y_of(*k) - if main { 3.5 } else { 2.5 }), Pos2::new((x1 - 1.0).max(x0 + 3.0), y_of(*k) + if main { 3.5 } else { 2.5 }));
                                    p.rect_filled(rr, 2.0, if main { ink.gamma_multiply(0.8) } else { col });
                                }
                                t += ms;
                            }
                            ui.vertical(|ui| {
                                ui.label(RichText::new(h.what).size(13.0));
                                ui.label(RichText::new(format!("How: {}", h.how)).size(12.5).color(text_dim()));
                            });
                        });
                    });
                    ui.add_space(4.0);
                }
                ui.add_space(4.0);
                ui.label(RichText::new("Highland pipes have their own set (gracenotes, doublings, grips, taorluaths, throws, birls) — pick Ornaments: Highland.").size(12.0).color(text_dim()));
            });
        });
        if !open {
            self.orn_help = false;
        }
    }
}
