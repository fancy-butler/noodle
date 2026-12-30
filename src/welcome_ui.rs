// Noodle — the welcome: the first time Noodle opens, "what do you play?" takes you straight to
// the place for it, and offers the real recorded instruments in one click.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;

impl App {
    pub(super) fn welcome(&mut self, ctx: &egui::Context) {
        if self.s.welcomed {
            return;
        }
        let mut close = false;
        egui::Window::new("Welcome to Noodle")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(720.0)
            .show(ctx, |ui| {
                ui.label(RichText::new("Plug in a keyboard and play — or use your computer keys (A S D F G H J K are the white notes).").size(15.0));
                ui.add_space(10.0);
                ui.label(RichText::new("What do you play? Noodle takes you to the place for it.").size(17.0).strong());
                ui.add_space(6.0);
                // (label, what it says, where it goes)
                let tiles: [(&str, &str, u8); 9] = [
                    ("🎹 Piano / keys", "Your keyboard, any sound, a staff", 0),
                    ("♪ Whistle, flute, recorder, sopilka", "Fingering charts that light up as you play", 1),
                    ("🎶 Bagpipes", "Highland, smallpipes, uilleann, gaitas…", 2),
                    ("▦ Accordion", "Button boxes on your computer keyboard", 3),
                    ("🎵 Harmonica", "Every hole, bend and key", 4),
                    ("🎸 Guitar, bass, uke, fiddle", "Notes on the neck, chord shapes", 5),
                    ("🕹 Synths & beats", "Drums, bass, chord pads, arpeggiator", 6),
                    ("◉ Ocarina", "Which holes, for every note", 7),
                    ("🎼 Learn tunes", "The Session, klezmer, your own files", 8),
                ];
                egui::Grid::new("welcome_tiles").num_columns(3).spacing([8.0, 8.0]).show(ui, |ui| {
                    for (i, (l, d, to)) in tiles.iter().enumerate() {
                        let b = egui::Button::new(RichText::new(format!("{l}\n")).size(15.0).strong()).min_size(Vec2::new(225.0, 62.0)).corner_radius(10.0);
                        let r = ui.add(b).on_hover_text(*d);
                        let r2 = r.rect;
                        ui.painter().text(Pos2::new(r2.center().x, r2.bottom() - 15.0), Align2::CENTER_CENTER, *d, FontId::proportional(11.5), text_dim());
                        if r.clicked() {
                            self.welcome_go(*to);
                            close = true;
                        }
                        if i % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
                ui.add_space(12.0);
                ui.separator();
                ui.label(RichText::new("Real recorded instruments").size(15.0).strong());
                ui.label(RichText::new("Noodle starts with a General MIDI bank. Free recordings of real whistles, pipes, harmonicas, flutes, reeds, strings and pianos download in the background — get them all now, or one at a time from 🎷 Get sounds.").size(12.5).color(text_dim()));
                ui.horizontal(|ui| {
                    let missing: Vec<&'static crate::packs::Pack> = crate::packs::PACKS.iter().filter(|p| !crate::packs::installed(p)).collect();
                    if !missing.is_empty()
                        && ui.add(egui::Button::new(RichText::new(format!("⬇ Download them all ({} sounds, several GB)", missing.len())).strong().color(Color32::BLACK)).fill(YOURS)).on_hover_text("Download every instrument recording (big: several GB)").clicked()
                    {
                        for p in missing {
                            self.dl_bulk.insert(p.name);
                            self.dl_queue.push_back(p);
                        }
                    }
                    if ui.button("Pick some").on_hover_text("Choose which instruments to download").clicked() {
                        self.packs_open = true;
                        close = true;
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("Just play").size(15.0)).on_hover_text("Skip downloads and start playing").clicked() {
                        close = true;
                    }
                    ui.label(RichText::new("This comes back from ? › Welcome.").size(11.5).color(text_dim()));
                });
            });
        if close {
            self.s.welcomed = true;
        }
    }

    fn welcome_go(&mut self, to: u8) {
        match to {
            0 | 2 | 3 | 6 | 7 => {
                self.s.page = 0;
                let v = match to {
                    2 => 4,
                    3 => 1,
                    6 => 5,
                    7 => 3,
                    _ => 0,
                };
                self.switch_play_view(v);
            }
            1 => {
                self.s.page = 2;
                self.s.learn_tab = 2;
            }
            4 => {
                self.s.page = 2;
                self.s.learn_tab = 8;
            }
            5 => {
                self.s.page = 2;
                self.s.learn_tab = 6;
            }
            _ => {
                self.s.page = 1;
                self.s.tunes_lib = true;
            }
        }
    }
}
