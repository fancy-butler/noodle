// Noodle — the Synth view's instruments, as rack devices: the analog synth (oscillators,
// filter, two envelopes, LFO, glide, chorus, echo) and the FM synth (algorithm, feedback,
// six operators), every control live while you play.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;
use crate::analog::{plain, Patch, Wave};

/// 0..1 ↔ a value on a log scale between lo and hi.
fn to_log(v: f32, lo: f32, hi: f32) -> f32 {
    ((v.max(lo) / lo).ln() / (hi / lo).ln()).clamp(0.0, 1.0)
}
fn from_log(k: f32, lo: f32, hi: f32) -> f32 {
    lo * (hi / lo).powf(k.clamp(0.0, 1.0))
}
fn secs(v: f32) -> String {
    if v < 1.0 {
        format!("{:.0} ms", v * 1000.0)
    } else {
        format!("{v:.2} s")
    }
}

/// A knob on a log scale.
fn knob_log(ui: &mut egui::Ui, label: &str, v: &mut f32, lo: f32, hi: f32, default: f32, col: Color32, fmt: impl Fn(f32) -> String) -> bool {
    let mut k = to_log(*v, lo, hi);
    let d = to_log(default, lo, hi);
    if knob(ui, label, &mut k, d, col, |x| fmt(from_log(x, lo, hi))) {
        *v = from_log(k, lo, hi);
        true
    } else {
        false
    }
}

/// A knob over a linear range.
fn knob_lin(ui: &mut egui::Ui, label: &str, v: &mut f32, lo: f32, hi: f32, default: f32, col: Color32, fmt: impl Fn(f32) -> String) -> bool {
    let mut k = ((*v - lo) / (hi - lo)).clamp(0.0, 1.0);
    let d = ((default - lo) / (hi - lo)).clamp(0.0, 1.0);
    if knob(ui, label, &mut k, d, col, |x| fmt(lo + x * (hi - lo))) {
        *v = lo + k * (hi - lo);
        true
    } else {
        false
    }
}

/// A section of a device: a small heading over its controls.
fn section<R>(ui: &mut egui::Ui, name: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.label(RichText::new(name).monospace().size(11.0 * knob_k().powf(0.8)).color(text_dim()));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            add(ui)
        })
        .inner
    })
    .inner
}

/// Segmented switch (LCD-ish buttons).
fn seg<T: PartialEq + Copy>(ui: &mut egui::Ui, cur: &mut T, opts: &[(T, &str)]) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        for (v, n) in opts {
            let on = *cur == *v;
            let b = egui::Button::new(RichText::new(*n).monospace().size(11.0 * knob_k().powf(0.8)).color(if on { Color32::from_rgb(0x6c, 0xff, 0x8c) } else { Color32::from_gray(150) })).fill(if on { Color32::from_rgb(0x0c, 0x1a, 0x10) } else { Color32::from_gray(22) }).min_size(Vec2::new(0.0, 20.0 * knob_k()));
            if ui.add(b).clicked() && !on {
                *cur = *v;
                ch = true;
            }
        }
    });
    ch
}

const WAVES: [(Wave, &str); 6] = [(Wave::Saw, "SAW"), (Wave::Square, "SQR"), (Wave::Pwm, "PWM"), (Wave::Tri, "TRI"), (Wave::Super, "SUPER"), (Wave::Off, "OFF")];

/// The synth families, in the order the picker shows them.
const SYNTH_FAMILIES: [(i32, &str, usize); 8] = [(sounds::SYNTH_BANK, "SYNTHWAVE", 18), (sounds::EURO_BANK, "EURODANCE", 19), (sounds::HOUSE_BANK, "90s HOUSE", 22), (sounds::ITALO_BANK, "ITALO DISCO", 20), (sounds::CHIP_BANK, "CHIPTUNE", 17), (sounds::FM_BANK, "FM (DX7)", 21), (sounds::BALKAN_BANK, "BALKAN", 23), (sounds::LOFI_BANK, "LO-FI", 24)];

impl App {
    /// Pick the synth's sound right on the device: ◀ the patch's name ▶, or click the name for
    /// every synth sound by family.
    fn synth_picker(&mut self, ui: &mut egui::Ui, name: &str) {
        let list: Vec<(i32, i32, String)> = SYNTH_FAMILIES
            .iter()
            .flat_map(|(b, _, _)| self.presets.iter().filter(move |p| p.bank == *b).map(|p| (p.bank, p.prog, p.name.clone())))
            .collect();
        let cur = list.iter().position(|x| (x.0, x.1) == self.s.main);
        let mut pick: Option<(i32, i32)> = None;
        ui.horizontal(|ui| {
            if ui.button("◀").on_hover_text("Previous synth sound").clicked() && !list.is_empty() {
                let i = cur.map(|c| (c + list.len() - 1) % list.len()).unwrap_or(0);
                pick = Some((list[i].0, list[i].1));
            }
            let r = {
                let before = ui.cursor().min;
                lcd(ui, name, 260.0);
                Rect::from_min_size(before, Vec2::new(260.0, 24.0) * knob_k().powf(0.8))
            };
            let resp = ui.interact(r, ui.id().with("synth_lcd"), Sense::click()).on_hover_text("Choose a synth sound");
            let popup = ui.id().with("synth_list");
            egui::Popup::from_toggle_button_response(&resp).id(popup).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_min_width(300.0);
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for (b, fam, f) in SYNTH_FAMILIES {
                        // each family in its own colours, the way the sound browser shows them
                        let style = App::family_style(f).unwrap_or((Color32::from_gray(40), Color32::from_gray(70), Color32::WHITE));
                        ui.add_space(6.0);
                        ui.label(RichText::new(fam).monospace().strong().size(12.0).color(style.1.lerp_to_gamma(Color32::WHITE, 0.25)));
                        for x in list.iter().filter(|x| x.0 == b) {
                            if App::styled_row(ui, &x.2, (x.0, x.1) == self.s.main, style) {
                                pick = Some((x.0, x.1));
                                egui::Popup::close_id(ui.ctx(), popup);
                            }
                        }
                        ui.add_space(4.0);
                    }
                });
            });
            if ui.button("▶").on_hover_text("Next synth sound").clicked() && !list.is_empty() {
                let i = cur.map(|c| (c + 1) % list.len()).unwrap_or(0);
                pick = Some((list[i].0, list[i].1));
            }
        });
        if let Some(bp) = pick {
            self.set_preset(false, bp);
            self.s.synth_main = Some(bp);
        }
    }

    /// The synth that's playing, as a rack device you can tweak: shown first in the Synth view.
    pub(super) fn synth_device(&mut self, ui: &mut egui::Ui) {
        match self.s.main.0 {
            sounds::SYNTH_BANK | sounds::EURO_BANK | sounds::ITALO_BANK | sounds::HOUSE_BANK | sounds::BALKAN_BANK | sounds::LOFI_BANK | sounds::MY_BANK => {
                card(ui, "SHAPE", 560.0, |ui| self.shape_page(ui));
                self.analog_device(ui)
            }
            sounds::FM_BANK => self.fm_device(ui),
            b => {
                let name = self.preset_name(self.s.main);
                let chip = b == sounds::CHIP_BANK;
                card(ui, if chip { "CHIP" } else { "SYNTH" }, 300.0, |ui| {
                    self.synth_picker(ui, if chip { &name } else { "NO SYNTH LOADED" });
                    ui.add_space(6.0);
                    ui.label(if chip { "A game console's sound chip, with its real voice count: hold a chord and it arpeggiates the way the console had to." } else { "The sound playing isn't one of Noodle's synths: pick one above (click the name for the list)." });
                });
            }
        }
    }

    /// The analog synth's patch for the main sound, as it stands (edits kept while it's loaded).
    fn analog_patch(&self) -> Option<Patch> {
        let base = self.shape_base()?;
        if let Some((src, pt)) = &self.synth_edit {
            if *src == self.s.main {
                return Some(*pt);
            }
        }
        Some(base)
    }

    fn analog_device(&mut self, ui: &mut egui::Ui) {
        let Some(mut pt) = self.analog_patch() else { return };
        let Some(orig) = self.shape_base() else { return };
        let mut ch = false;
        card(ui, "ANALOG SYNTH", 300.0, |ui| {
            ui.horizontal(|ui| {
                self.synth_picker(ui, pt.name);
                if ui.button("↺ Reset").on_hover_text("Back to the patch as it came").clicked() {
                    pt = orig;
                    ch = true;
                }
                ui.label(RichText::new("Every control is live while you play.").size(11.0 * knob_k().powf(0.8)).color(text_dim()));
            });
            ui.add_space(4.0);
            // three rows: sound sources, then shape over time, then playing and effects (egui
            // can't wrap groups by itself)
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                section(ui, "OSC 1", |ui| {
                    ui.vertical(|ui| {
                        ch |= seg(ui, &mut pt.w1, &WAVES[..5]);
                        ui.horizontal(|ui| {
                            ch |= knob_lin(ui, "Spread", &mut pt.spread, 0.0, 1.0, 0.3, LIVE, pct);
                            ch |= knob_lin(ui, "Sub", &mut pt.sub, 0.0, 1.0, 0.0, LIVE, pct);
                            ch |= knob_lin(ui, "Noise", &mut pt.noise, 0.0, 0.5, 0.0, LIVE, pct);
                        });
                    });
                });
                section(ui, "OSC 2", |ui| {
                    ui.vertical(|ui| {
                        ch |= seg(ui, &mut pt.w2, &WAVES);
                        ui.horizontal(|ui| {
                            ch |= knob_lin(ui, "Semi", &mut pt.semi2, -24.0, 24.0, 0.0, LIVE, |v| format!("{:+.0} st", v.round()));
                            pt.semi2 = pt.semi2.round();
                            ch |= knob_lin(ui, "Detune", &mut pt.det2, 0.0, 30.0, 0.0, LIVE, |v| format!("{v:.0} ct"));
                            ch |= knob_lin(ui, "Mix", &mut pt.mix2, 0.0, 1.0, 0.0, LIVE, pct);
                            let mut sync = pt.sync;
                            if ui.checkbox(&mut sync, "Sync").on_hover_text("Osc 2 hard-synced to osc 1: sweep its pitch (the pitch envelope) for the classic sync lead").changed() {
                                pt.sync = sync;
                                ch = true;
                            }
                        });
                    });
                });
                section(ui, "FILTER", |ui| {
                    ch |= knob_log(ui, "Cutoff", &mut pt.cutoff, 60.0, 16000.0, 2000.0, ARP, |v| format!("{v:.0} Hz"));
                    ch |= knob_lin(ui, "Reso", &mut pt.res, 0.0, 0.95, 0.2, ARP, pct);
                    ch |= knob_lin(ui, "Env", &mut pt.env_amt, 0.0, 5.0, 2.0, ARP, |v| format!("{v:.1} oct"));
                    ch |= knob_lin(ui, "Key", &mut pt.keytrack, 0.0, 1.0, 0.5, ARP, pct);
                    ch |= knob_lin(ui, "Vel", &mut pt.vel_filter, 0.0, 1.0, 0.5, ARP, pct);
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                for (name, env, col) in [("FILTER ENV", 0, ARP), ("AMP ENV", 1, YOURS)] {
                    section(ui, name, |ui| {
                        let e = if env == 0 { &mut pt.f_adsr } else { &mut pt.a_adsr };
                        ch |= knob_log(ui, "A", &mut e.0, 0.001, 5.0, 0.005, col, secs);
                        ch |= knob_log(ui, "D", &mut e.1, 0.01, 5.0, 0.4, col, secs);
                        ch |= knob_lin(ui, "S", &mut e.2, 0.0, 1.0, 0.6, col, pct);
                        ch |= knob_log(ui, "R", &mut e.3, 0.01, 6.0, 0.3, col, secs);
                    });
                }
                section(ui, "LFO", |ui| {
                    ch |= knob_log(ui, "Rate", &mut pt.lfo.0, 0.05, 20.0, 5.0, GOOD, |v| format!("{v:.2} Hz"));
                    ch |= knob_lin(ui, "Vibrato", &mut pt.lfo.1, 0.0, 1.0, 0.0, GOOD, |v| format!("{v:.2} st"));
                    ch |= knob_lin(ui, "PWM", &mut pt.lfo.2, 0.0, 1.0, 0.0, GOOD, pct);
                    ch |= knob_lin(ui, "Filter", &mut pt.lfo.3, 0.0, 2.0, 0.0, GOOD, |v| format!("{v:.1} oct"));
                    ch |= knob_lin(ui, "Delay", &mut pt.lfo.4, 0.0, 2.0, 0.0, GOOD, secs);
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                section(ui, "VOICE", |ui| {
                    ch |= knob_log(ui, "Glide", &mut pt.glide, 0.001, 1.0, 0.001, LOOPC, |v| if v < 0.002 { "off".into() } else { secs(v) });
                    ch |= knob_lin(ui, "Bend in", &mut pt.pitch_env.0, -24.0, 24.0, 0.0, LOOPC, |v| format!("{:+.0} st", v.round()));
                    ch |= knob_log(ui, "Bend time", &mut pt.pitch_env.1, 0.01, 2.0, 0.1, LOOPC, secs);
                    ui.vertical(|ui| {
                        let mut mono = pt.mono;
                        if ui.checkbox(&mut mono, "Mono").on_hover_text("One note at a time, gliding between them").changed() {
                            pt.mono = mono;
                            ch = true;
                        }
                    });
                });
                section(ui, "FX", |ui| {
                    ch |= knob_lin(ui, "Chorus", &mut pt.chorus, 0.0, 1.0, 0.0, YOURS, pct);
                    ch |= knob_log(ui, "Echo", &mut pt.echo.0, 0.05, 1.0, 0.3, YOURS, secs);
                    ch |= knob_lin(ui, "Feedback", &mut pt.echo.1, 0.0, 0.85, 0.3, YOURS, pct);
                    ch |= knob_lin(ui, "Echo mix", &mut pt.echo.2, 0.0, 0.6, 0.0, YOURS, pct);
                    ch |= knob_log(ui, "Level", &mut pt.level, 0.03, 1.0, 0.3, YOURS, pct);
                });
            });
        });
        if ch {
            self.synth_edit = Some((self.s.main, pt));
            let _ = self.tx.send(Cmd::SynthEdit(pt));
        }
    }

    fn fm_patch(&self) -> Option<(crate::fm::FmPatch, crate::fm::FmPatch)> {
        if self.s.main.0 != sounds::FM_BANK {
            return None;
        }
        let orig = crate::fm::patches().get(self.s.main.1 as usize)?.clone();
        let cur = match &self.fm_edit {
            Some((src, p)) if *src == self.s.main => p.clone(),
            _ => orig.clone(),
        };
        Some((orig, cur))
    }

    fn fm_device(&mut self, ui: &mut egui::Ui) {
        let Some((orig, mut cur)) = self.fm_patch() else { return };
        let mut ch = false;
        card(ui, "FM SYNTH", 300.0, |ui| {
            ui.horizontal(|ui| {
                self.synth_picker(ui, &cur.name.clone());
                if ui.button("↺ Reset").on_hover_text("Back to how the sound started").clicked() {
                    cur = orig.clone();
                    ch = true;
                }
            });
            ui.add_space(4.0);
            ui.horizontal_top(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                section(ui, "ALGORITHM", |ui| {
                    ui.vertical(|ui| {
                        let mut a = cur.patch.algorithm as i32 + 1;
                        ui.horizontal(|ui| {
                            if ui.button("◀").on_hover_text("The sound before").clicked() {
                                a = (a - 2).rem_euclid(32) + 1;
                            }
                            lcd(ui, &format!("ALG {a:02}"), 70.0);
                            if ui.button("▶").on_hover_text("The next sound").clicked() {
                                a = a % 32 + 1;
                            }
                        });
                        if a - 1 != cur.patch.algorithm as i32 {
                            cur.patch.algorithm = (a - 1) as u8;
                            ch = true;
                        }
                        let mut fb = cur.patch.feedback as f32;
                        if knob_lin(ui, "Feedback", &mut fb, 0.0, 7.0, 0.0, ARP, |v| format!("{:.0}", v.round())) {
                            cur.patch.feedback = fb.round() as u8;
                            ch = true;
                        }
                    });
                });
            });
            // the patch stores the operators 6 down to 1 (the DX7's own order): show them 1..6,
            // each in its own box, marked carrier (you hear it) or modulator (it shapes another)
            ui.add_space(10.0);
            ui.vertical(|ui| {
            let alg = cur.patch.algorithm as usize;
            let k = knob_k();
            for row in [[5usize, 4, 3], [2, 1, 0]] {
                ui.add_space(6.0 * k);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0 * k;
                    for i in row {
                        let carrier = !fm_is_modulator(alg, i);
                        let edge = if carrier { Color32::from_rgb(0x6c, 0xff, 0x8c) } else { Color32::from_gray(110) };
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(0, 0, 0, if carrier { 70 } else { 45 }))
                            .stroke(Stroke::new(1.0_f32, edge.gamma_multiply(0.6)))
                            .corner_radius(5.0)
                            .inner_margin(egui::Margin::same((6.0 * k) as i8))
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(format!("OP {}", 6 - i)).monospace().strong().size(12.0 * k.powf(0.8)).color(text_dim()));
                                        ui.label(RichText::new(if carrier { "CARRIER" } else { "MOD" }).monospace().size(10.0 * k.powf(0.8)).color(edge))
                                            .on_hover_text(if carrier { "You hear this operator: its level is how loud it is" } else { "This operator shapes another one: its level is how bright it makes it" });
                                    });
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        let o = &mut cur.patch.op[i];
                                        let mut lv = o.level as f32;
                                        if knob_lin(ui, "Level", &mut lv, 0.0, 99.0, 0.0, LIVE, |v| format!("{:.0}", v.round())) {
                                            o.level = lv.round() as u8;
                                            ch = true;
                                        }
                                        let mut c = o.coarse as f32;
                                        if knob_lin(ui, "Ratio", &mut c, 0.0, 31.0, 1.0, ARP, |v| if v < 0.5 { "×0.5".into() } else { format!("×{:.0}", v.round()) }) {
                                            o.coarse = c.round() as u8;
                                            ch = true;
                                        }
                                        let mut f = o.fine as f32;
                                        if knob_lin(ui, "Fine", &mut f, 0.0, 99.0, 0.0, ARP, |v| format!("+{:.0}%", v.round())) {
                                            o.fine = f.round() as u8;
                                            ch = true;
                                        }
                                        let mut d = o.envelope.rate[1] as f32;
                                        if knob_lin(ui, "Decay", &mut d, 0.0, 99.0, 50.0, YOURS, |v| format!("rate {:.0}", v.round())) {
                                            o.envelope.rate[1] = d.round() as u8;
                                            ch = true;
                                        }
                                    });
                                });
                            });
                    }
                });
            }
            });
            });
            ui.label(RichText::new("Carriers (green) make the sound you hear; modulators shape them: more level, brighter tone. The algorithm decides which is which. Decay is each operator's second envelope rate.").size(11.0 * knob_k().powf(0.8)).color(Color32::from_gray(140)));
            self.fm_share_row(ui, &cur);
        });
        if ch {
            self.fm_edit = Some((self.s.main, cur.clone()));
            let _ = self.tx.send(Cmd::FmEdit(cur.patch, cur.gain));
        }
    }
}

impl App {
    /// DX7 banks in and out, and the patch to a hardware FM synth (an FM-1, a DX7, Dexed).
    fn fm_share_row(&mut self, ui: &mut egui::Ui, cur: &crate::fm::FmPatch) {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("DX7 · FM-1").strong().color(Color32::from_gray(150)));
            if ui.button("⬇ Bring in a .syx").on_hover_text("A DX7 bank (32 voices) or one voice: it joins the FM sounds").clicked() {
                crate::pick::request(crate::pick::Kind::Syx, "A DX7 bank or voice", "DX7 SysEx", &["syx"], true);
            }
            if ui.button("💾 Save as .syx").on_hover_text("This sound as a DX7 bank file (it's voice 1; Noodle's own fill the rest), in Noodle's dx7 folder: an FM-1, a DX7 or Dexed can load it").clicked() {
                let name: String = cur.patch.name().chars().filter(|c| c.is_ascii_alphanumeric() || *c == ' ' || *c == '-').collect::<String>().trim().to_string();
                let name = if name.is_empty() { "noodle".to_string() } else { name };
                if let Some(dir) = crate::fm::bank_dirs().into_iter().next() {
                    let _ = std::fs::create_dir_all(&dir);
                    let to = dir.join(format!("{name}.syx"));
                    match std::fs::write(&to, crate::fm::bank_syx(&[cur.patch])) {
                        Ok(()) => self.notice(format!("Saved {}", to.display()), GOOD, 5.0),
                        Err(e) => self.notice(format!("Couldn't save: {e}"), BAD, 5.0),
                    }
                    #[cfg(feature = "desktop")]
                    {
                        let opener = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
                        let _ = std::process::Command::new(opener).arg(&dir).spawn();
                    }
                }
            }
            ui.separator();
            #[cfg(feature = "desktop")]
            let outs = crate::midi::out_ports();
            #[cfg(not(feature = "desktop"))]
            let outs = crate::platform::midi_outs();
            if outs.is_empty() {
                ui.label(RichText::new("Plug in an FM-1 (USB, or Bluetooth MIDI) to send it this sound").size(11.5).color(text_dim()));
            } else {
                if !outs.contains(&self.s.fm_send_to) {
                    // an FM-1 if there is one, else the first
                    self.s.fm_send_to = outs.iter().find(|n| n.to_lowercase().contains("fm")).cloned().unwrap_or_else(|| outs[0].clone());
                }
                egui::ComboBox::from_id_salt("fm_send_to").selected_text(self.s.fm_send_to.clone()).width(170.0).show_ui(ui, |ui| {
                    for n in &outs {
                        ui.selectable_value(&mut self.s.fm_send_to, n.clone(), n);
                    }
                });
                if ui.button("➜ Send this sound").on_hover_text("As a DX7 single-voice dump: the synth puts it in its edit buffer, ready to play (store it there to keep it)").clicked() {
                    let bytes = crate::fm::voice_syx(&cur.patch, 0);
                    #[cfg(feature = "desktop")]
                    crate::midi::send_to(self.s.fm_send_to.clone(), bytes);
                    #[cfg(not(feature = "desktop"))]
                    crate::platform::midi_send(&self.s.fm_send_to, &bytes);
                    self.notice(format!("Sent {} to {}", cur.patch.name(), self.s.fm_send_to), GOOD, 4.0);
                }
            }
        });
        if let Some(files) = crate::pick::take(crate::pick::Kind::Syx) {
            let mut got = 0;
            let mut err = None;
            for f in files {
                match crate::fm::import(&f) {
                    Ok(n) => got += n,
                    Err(e) => err = Some(e),
                }
            }
            if got > 0 {
                self.add_native_presets();
                self.notice(format!("{got} FM voices brought in: they're in the FM sounds"), GOOD, 5.0);
            } else if let Some(e) = err {
                self.notice(format!("Couldn't bring it in: {e}"), BAD, 6.0);
            }
        }
    }
}

/// Whether operator `op` (in the patch's order, OP6 first) only modulates another in an algorithm.
fn fm_is_modulator(alg: usize, op: usize) -> bool {
    static ALGS: std::sync::OnceLock<dx7::fm::algorithms::Algorithms> = std::sync::OnceLock::new();
    ALGS.get_or_init(dx7::fm::algorithms::Algorithms::new).is_modulator(alg.min(31), op.min(5))
}

/// A synth lesson: what a control does, and a demonstration on the synth that's playing.
pub(super) struct Lesson {
    pub title: &'static str,
    pub what: &'static str,
    pub try_it: &'static str,
    /// the patch to start from
    pub patch: fn() -> Patch,
    /// notes: (key, start s, length s)
    pub notes: &'static [(u8, f32, f32)],
    /// a sweep while it plays: (which control, from, to) — cutoff in Hz
    pub sweep: Option<(&'static str, f32, f32)>,
    /// a drum pattern to load and start (its name in the drum machine's list)
    pub beat: Option<&'static str>,
}

const RIFF: &[(u8, f32, f32)] = &[(48, 0.0, 0.2), (55, 0.25, 0.2), (60, 0.5, 0.2), (55, 0.75, 0.2), (51, 1.0, 0.2), (58, 1.25, 0.2), (63, 1.5, 0.2), (58, 1.75, 0.2)];
const HELD: &[(u8, f32, f32)] = &[(48, 0.0, 3.0), (55, 0.0, 3.0), (60, 0.0, 3.0), (63, 0.0, 3.0)];
const TUNE: &[(u8, f32, f32)] = &[(67, 0.0, 0.45), (70, 0.4, 0.45), (72, 0.8, 0.45), (75, 1.2, 0.9), (72, 2.0, 0.45), (70, 2.4, 0.9)];
const LONG: &[(u8, f32, f32)] = &[(64, 0.0, 2.8)];

pub(super) const LESSONS: &[Lesson] = &[
    Lesson {
        title: "1 · Oscillators: the raw tone",
        what: "Every synth sound starts as a simple wave. SAW is bright and buzzy (strings, brass, the 80s), SQR is hollow (clarinet-ish, 8-bit), TRI is soft (flutes, bells), SUPER is seven saws slightly out of tune (the 90s trance and eurodance lead). OSC 2 adds a second wave: an octave up, or a few cents out of tune for a fat, moving sound.",
        try_it: "Hear the saw riff, then click SQR, TRI and SUPER on OSC 1 and play it again.",
        patch: || Patch { cutoff: 5000.0, env_amt: 0.5, ..plain("LESSON: OSC") },
        notes: RIFF,
        sweep: None,
        beat: None,
    },
    Lesson {
        title: "2 · Filter: brightness",
        what: "The filter takes the top off the sound. Cutoff is where it starts cutting: low is dark and muffled, high is bright and open. Turning it while you play is the oldest synth move there is.",
        try_it: "Listen as the cutoff sweeps open over a held chord. Then turn CUTOFF yourself while you play.",
        patch: || Patch { cutoff: 150.0, res: 0.2, env_amt: 0.0, a_adsr: (0.01, 0.3, 1.0, 0.4), ..plain("LESSON: FILTER") },
        notes: HELD,
        sweep: Some(("cutoff", 150.0, 8000.0)),
        beat: None,
    },
    Lesson {
        title: "3 · Resonance: the squelch",
        what: "Resonance boosts the frequencies right at the cutoff, so a moving filter sings and squelches (acid house, every 'wow' in a 90s dance track).",
        try_it: "The same sweep with resonance turned up. Try RESO between 0.4 and 0.9.",
        patch: || Patch { cutoff: 150.0, res: 0.85, env_amt: 0.0, a_adsr: (0.01, 0.3, 1.0, 0.4), ..plain("LESSON: RESO") },
        notes: HELD,
        sweep: Some(("cutoff", 150.0, 6000.0)),
        beat: None,
    },
    Lesson {
        title: "4 · Envelopes: pluck or pad",
        what: "An envelope shapes a sound over time: Attack (how fast it comes in), Decay (how fast it falls), Sustain (the level while you hold), Release (how long it rings after). Short decay and no sustain is a pluck; slow attack and long release is a pad. The filter has its own envelope (ENV sets how much it opens).",
        try_it: "This is a pluck. Now set the AMP ENV's A to ~500 ms, S to 100% and R to 2 s: the same riff becomes a pad.",
        patch: || Patch { cutoff: 500.0, res: 0.4, env_amt: 3.0, f_adsr: (0.001, 0.15, 0.0, 0.1), a_adsr: (0.001, 0.25, 0.0, 0.2), ..plain("LESSON: PLUCK") },
        notes: RIFF,
        sweep: None,
        beat: None,
    },
    Lesson {
        title: "5 · LFO: vibrato and wobble",
        what: "An LFO is a slow, wobbling control. Sent to pitch it's vibrato; to the filter, a wah; to PWM, the shimmering 80s pad. Delay lets a note start straight and wobble later, like a singer.",
        try_it: "A held note with delayed vibrato. Try LFO › Filter instead of Vibrato, and change Rate.",
        patch: || Patch { w1: Wave::Square, cutoff: 2500.0, lfo: (5.5, 0.35, 0.0, 0.0, 0.5), ..plain("LESSON: LFO") },
        notes: LONG,
        sweep: None,
        beat: None,
    },
    Lesson {
        title: "6 · Mono and glide: the lead",
        what: "Mono plays one note at a time; Glide slides between them instead of jumping. That's the Italo and synthwave lead sound.",
        try_it: "A tune with glide. Turn GLIDE up for more slide, or untick Mono to hear the difference.",
        patch: || Patch { w1: Wave::Saw, w2: Wave::Square, semi2: 12.0, mix2: 0.3, cutoff: 2200.0, res: 0.25, mono: true, glide: 0.12, lfo: (5.6, 0.15, 0.0, 0.0, 0.4), echo: (0.3, 0.3, 0.2), ..plain("LESSON: GLIDE") },
        notes: TUNE,
        sweep: None,
        beat: None,
    },
    Lesson {
        title: "7 · Supersaw, chorus and echo: the 90s",
        what: "Seven detuned saws (SUPER) through chorus and an echo in time with the beat: the big mid-90s dance lead. Spread sets how far out of tune the saws are.",
        try_it: "The riff on a supersaw. Turn SPREAD and CHORUS; set ECHO to 250 ms or 375 ms to land on the beat at 120 bpm.",
        patch: || Patch { w1: Wave::Super, spread: 0.5, cutoff: 4500.0, env_amt: 0.6, chorus: 0.8, echo: (0.25, 0.35, 0.25), level: 0.25, ..plain("LESSON: SUPERSAW") },
        notes: RIFF,
        sweep: None,
        beat: None,
    },
    Lesson {
        title: "8 · Drums: four on the floor",
        what: "Dance music sits on a kick on every beat (steps 1, 5, 9, 13 of 16), a clap on 2 and 4, and an open hi-hat on the off-beats in between. Each row of the drum machine is one drum; each square is a 16th note.",
        try_it: "Loads the Eurodance beat into the drum machine and starts it. Play the riff over it; then try moving one kick.",
        patch: || Patch { w1: Wave::Super, spread: 0.45, cutoff: 3500.0, chorus: 0.6, echo: (0.25, 0.3, 0.2), level: 0.25, ..plain("LESSON: DANCE") },
        notes: RIFF,
        sweep: None,
        beat: Some("Eurodance"),
    },
];

impl App {
    /// Learn › Synth basics: a lesson per control, each with a demonstration on the synth.
    pub(super) fn synth_lessons(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(RichText::new("How a synth makes its sound, one control at a time. Each lesson sets up the synth, plays a short demonstration, and leaves it ready for you to try on Play › Synth.").color(text_dim()));
            ui.add_space(6.0);
            for (i, l) in LESSONS.iter().enumerate() {
                egui::Frame::new().fill(card_bg()).corner_radius(10.0).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    ui.set_width(ui.available_width().min(900.0));
                    ui.label(RichText::new(l.title).size(16.0).strong());
                    ui.label(l.what);
                    ui.horizontal_wrapped(|ui| {
                        if ui.add(egui::Button::new(RichText::new("▶ Try it").strong().color(Color32::BLACK)).fill(LIVE)).on_hover_text("Hear it").clicked() {
                            self.play_lesson(i);
                        }
                        ui.label(RichText::new(l.try_it).color(text_dim()));
                        if ui.button("Open the synth →").on_hover_text("Open it in the synth to change it").clicked() {
                            self.s.page = 0;
                            if self.s.play_view != 5 {
                                self.s.play_view = 5;
                                self.set_mode(5);
                            }
                        }
                    });
                });
                ui.add_space(6.0);
            }
        });
    }

    fn play_lesson(&mut self, i: usize) {
        let l = &LESSONS[i];
        let pt = (l.patch)();
        // the lesson plays on the analog synth, as the main sound
        if !(sounds::SYNTH_BANK..=sounds::LOFI_BANK).contains(&self.s.main.0) {
            self.set_preset(false, (sounds::SYNTH_BANK, 0));
        }
        self.synth_edit = Some((self.s.main, pt));
        let _ = self.tx.send(Cmd::SynthEdit(pt));
        if let Some(b) = l.beat {
            if let Some((n, rows, len)) = PATTERNS.iter().find(|x| x.0 == b).copied() {
                let sel = self.s.drum_sel.min(DRUM_SLOTS - 1);
                for r in 0..DRUM_ROWS {
                    self.p.drum_bank[sel][r].store(rows[r], Relaxed);
                }
                self.p.drum_bank_len[sel].store(len, Relaxed);
                if let Some(name) = self.s.drum_slot_names.get_mut(sel) {
                    *name = n.to_string();
                }
                self.p.drums_on.store(true, Relaxed);
            }
        }
        let tx = self.tx.clone();
        let notes = l.notes;
        let sweep = l.sweep;
        std::thread::spawn(move || {
            let t0 = std::time::Instant::now();
            // events in time order: (time, on?, key)
            let mut ev: Vec<(f32, bool, u8)> = notes.iter().flat_map(|(k, s, d)| [(*s, true, *k), (*s + *d, false, *k)]).collect();
            ev.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap().then(a.1.cmp(&b.1)));
            let end = ev.last().map(|e| e.0).unwrap_or(1.0);
            let mut next = 0;
            loop {
                let t = t0.elapsed().as_secs_f32();
                while next < ev.len() && ev[next].0 <= t {
                    let (_, on, k) = ev[next];
                    let _ = tx.send(Cmd::Midi(if on { [0x90, k, 100] } else { [0x80, k, 0] }));
                    next += 1;
                }
                if let Some((_, a, b)) = sweep {
                    let x = (t / end).clamp(0.0, 1.0);
                    let mut p = pt;
                    p.cutoff = a * (b / a).powf(x);
                    let _ = tx.send(Cmd::SynthEdit(p));
                }
                if next >= ev.len() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            if sweep.is_some() {
                let _ = tx.send(Cmd::SynthEdit(pt));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dx7_carriers_by_algorithm() {
        // the patch is OP6 first: index 5 is OP1. Algorithm 1: OP1 and OP3 carry; 32: all six
        let carriers = |a: usize| (0..6).filter(|&i| !super::fm_is_modulator(a, i)).map(|i| 6 - i).collect::<Vec<_>>();
        let mut c = carriers(0);
        c.sort();
        assert_eq!(c, vec![1, 3]);
        assert_eq!(carriers(31).len(), 6);
    }
}
