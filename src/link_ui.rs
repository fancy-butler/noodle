// Noodle — connecting things: Bluetooth MIDI pads and keyboards (find, connect, forget), and
// where what you play goes (MIDI out: a USB/Bluetooth device, or Noodle on your computer over
// Wi-Fi). On a computer: whether phones may play it.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use super::*;

impl App {
    /// Phone: everything about MIDI on one card (Pocket's MIDI button, and Setup).
    pub(super) fn midi_link(&mut self, ui: &mut egui::Ui) {
        let big = |t: &str| egui::Button::new(RichText::new(t).size(15.0)).min_size(Vec2::new(0.0, 38.0));
        // ---- what plays Noodle ----------------------------------------------------------------
        ui.label(RichText::new("PLAYING NOODLE").size(11.0).color(text_dim()));
        let devs = self.devices.lock().map(|d| d.clone()).unwrap_or_default();
        if devs.is_empty() {
            ui.label(RichText::new("Nothing yet. Plug in a USB keyboard or pads, or connect Bluetooth ones below.").color(text_dim()));
        }
        for d in &devs {
            ui.horizontal(|ui| {
                ui.label(RichText::new("●").color(GOOD));
                ui.label(RichText::new(d).size(15.0));
                if crate::platform::HAS_BLE && ui.small_button("Forget").on_hover_text("Disconnect it, and don't reconnect next time (Bluetooth)").clicked() {
                    crate::platform::ble_forget(d);
                }
            });
        }
        if crate::platform::HAS_BLE {
            ui.add_space(6.0);
            let b = crate::platform::ble();
            ui.horizontal(|ui| {
                if ui.add(big("🔵 Find Bluetooth MIDI")).on_hover_text("Pads, keyboards and controllers that speak Bluetooth MIDI").clicked() {
                    crate::platform::ble_scan();
                }
                if !b.status.is_empty() {
                    ui.label(RichText::new(&b.status).color(text_dim()));
                }
            });
            if !b.found.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for (name, addr) in &b.found {
                        if ui.add(big(&format!("Connect {name}"))).on_hover_text(addr).clicked() {
                            crate::platform::ble_connect(addr);
                        }
                    }
                });
            }
            if b.asked && b.found.is_empty() && b.status.is_empty() {
                ui.label(RichText::new("Nothing found. Switch it on (Bluetooth mode, if it has one), and make sure no other phone or app has it.").color(text_dim()));
            }
        }
        ui.add_space(10.0);
        // ---- where what you play goes -----------------------------------------------------------
        ui.label(RichText::new("WHAT YOU PLAY ALSO GOES TO").size(11.0).color(text_dim()));
        let to = self.s.midi_out_to.clone();
        let mut pick: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            if big_toggle(ui, to.is_empty(), "Only this phone", Color32::from_rgb(0xff, 0x8c, 0x2a), Vec2::new(0.0, 38.0)).on_hover_text("Play the sounds on this phone").clicked() {
                pick = Some(String::new());
            }
            let mut outs = crate::platform::midi_outs();
            // a device chosen before and not here now stays on the list, so it's clear why it's quiet
            if let Some(n) = to.strip_prefix("dev:") {
                if !outs.iter().any(|o| o == n) {
                    outs.push(n.to_string());
                }
            }
            for o in outs {
                let t = format!("dev:{o}");
                if big_toggle(ui, to == t, &format!("🎹 {o}"), Color32::from_rgb(0xff, 0x8c, 0x2a), Vec2::new(0.0, 38.0)).on_hover_text("Send what you play to this MIDI device").clicked() {
                    pick = Some(t);
                }
            }
            let mut nets: Vec<(String, String)> = crate::link::found().into_iter().map(|(n, a)| (n.clone(), format!("net:{a}|{n}"))).collect();
            if let Some((_, n)) = crate::link::parse_net(&to) {
                if !nets.iter().any(|(_, t)| *t == to) {
                    nets.push((n.to_string(), to.clone()));
                }
            }
            for (n, t) in nets {
                if big_toggle(ui, to == t, &format!("💻 Noodle on {n}"), Color32::from_rgb(0xff, 0x8c, 0x2a), Vec2::new(0.0, 38.0)).on_hover_text("Play this Noodle from the phone, over Wi-Fi").clicked() {
                    pick = Some(t);
                }
            }
        });
        ui.horizontal(|ui| {
            let looking = crate::link::looking();
            if ui.add_enabled(!looking, big(if looking { "Looking…" } else { "💻 Find Noodle on my computer" })).clicked() {
                crate::link::discover();
            }
            ui.label(RichText::new("Same Wi-Fi, Noodle open on the computer.").size(12.0).color(text_dim()));
        });
        if let Some(t) = pick {
            if t != to {
                // let go of anything still sounding where it was going
                self.pocket_release_all();
                let _ = self.tx.send(Cmd::Midi([0xB0, 64, 0]));
            }
            crate::link::set_out_to(&t);
            self.s.midi_out = !t.is_empty();
            self.p.midi_out.store(self.s.midi_out, Relaxed);
            self.s.midi_out_to = t;
        }
        ui.add_space(8.0);
        if ui.button("📋 Noodle's log").on_hover_text("What Noodle and the phone said lately: send it in with a bug").clicked() {
            self.show_log = true;
        }
        if !self.s.midi_out_to.is_empty() {
            ui.label(RichText::new("Notes, Sustain, bends and the mod wheel go there as you play. This phone still sounds too; turn its volume down to use it as a controller only.").size(12.0).color(text_dim()));
        }
    }

    /// Computer: let Noodle on a phone play this one over Wi-Fi (Setup).
    pub(super) fn link_listen_ui(&mut self, ui: &mut egui::Ui) {
        ui.add_space(12.0);
        ui.heading("Phones");
        let mut on = self.s.link_listen;
        if ui.checkbox(&mut on, "Let Noodle on a phone play this Noodle over Wi-Fi").on_hover_text("Allow a phone running Noodle on the same Wi-Fi to play this one").changed() {
            self.s.link_listen = on;
            crate::link::LISTEN.store(on, Relaxed);
        }
        let err = crate::link::serve_error();
        if !err.is_empty() {
            ui.label(RichText::new(err).size(11.0).color(BAD));
        } else if on {
            let s = match crate::link::heard_recently() {
                Some(who) => format!("📱 A phone ({who}) is playing this Noodle"),
                None => format!("On the phone: MIDI → Find Noodle on my computer. Same Wi-Fi; if it isn't found, let Noodle through the firewall (UDP port {}).", crate::link::PORT),
            };
            ui.label(RichText::new(s).size(11.0).color(text_dim()));
        }
    }
}
