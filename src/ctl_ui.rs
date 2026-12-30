// Noodle — your controller, drawn: every pad, knob, fader and button where it sits on the device,
// lit as you use it, each labelled with what it does in Noodle. Start from a layout (the M-Vave
// SMC-PAD's, or an empty one), then teach it: Learn, touch a control on screen and the same one
// on the device; or touch any control on the device and it's added. Move them to match the real
// thing, with a photo of it behind if you like.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`.

use super::*;
use serde::{Deserialize, Serialize};

/// One control: its kind (0 pad, 1 knob, 2 fader, 3 button), where it is (0..1 across and down
/// the drawing), what it sends (0 not taught yet, 1 a note, 2 a CC) and which, and a label.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Ctl {
    pub kind: u8,
    pub x: f32,
    pub y: f32,
    pub msg: u8,
    pub num: u8,
    pub label: String,
}

/// A device: its name, its controls, and a photo of it to draw behind them (a file path).
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
#[serde(default)]
pub struct CtlLayout {
    pub name: String,
    pub controls: Vec<Ctl>,
    pub photo: Option<String>,
}

/// The drawing's shape (width : height), about an SMC-PAD's 227 × 147 mm.
const ASPECT: f32 = 1.55;

/// The M-Vave SMC-PAD: 16 pads (4 × 4, numbered from the bottom left), 8 endless knobs, 5
/// buttons. Where each one sits is near enough to move into place; what each sends is learnt
/// from the device (M-Vave don't publish its defaults).
pub fn smc_pad() -> CtlLayout {
    let mut c = Vec::new();
    for b in 0..5 {
        c.push(Ctl { kind: 3, x: 0.08 + b as f32 * 0.1, y: 0.1, label: ["Shift", "Note rpt", "Oct −", "Oct +", "Mode"][b].into(), ..Default::default() });
    }
    for i in 0..8 {
        c.push(Ctl { kind: 1, x: 0.7 + (i % 2) as f32 * 0.14, y: 0.14 + (i / 2) as f32 * 0.2, label: format!("K{}", i + 1), ..Default::default() });
    }
    for i in 0..16 {
        let (col, row) = (i % 4, i / 4);
        c.push(Ctl { kind: 0, x: 0.1 + col as f32 * 0.14, y: 0.83 - row as f32 * 0.19, label: format!("{}", i + 1), ..Default::default() });
    }
    CtlLayout { name: "M-Vave SMC-PAD".into(), controls: c, photo: None }
}

/// What the Learn / Edit modes are doing.
#[derive(Default)]
pub(super) struct CtlUi {
    /// 0 just looking, 1 learn, 2 move things
    pub mode: u8,
    /// the control picked (to teach, or being moved)
    pub sel: Option<usize>,
    /// when each note and CC was last heard
    pub note_seen: Vec<f64>,
    pub cc_seen_at: f64,
    /// a message waiting to be taken by Learn: (1 note / 2 cc, number, when)
    pub last: Option<(u8, u8, f64)>,
    /// when Learn last took one (a control is only taught by what came after)
    pub armed: f64,
    /// the photo, loaded: its path and its texture
    pub photo: Option<(String, egui::TextureHandle)>,
}

impl App {
    /// Something came in from the device (for the drawing and Learn).
    pub(super) fn ctl_heard(&mut self, msg: u8, num: u8, now: f64) {
        if self.ctl.note_seen.len() < 128 {
            self.ctl.note_seen = vec![-10.0; 128];
        }
        if msg == 1 {
            self.ctl.note_seen[num as usize & 127] = now;
        } else {
            self.ctl.cc_seen_at = now;
        }
        self.ctl.last = Some((msg, num, now));
    }

    pub(super) fn ctl_card(&mut self, ui: &mut egui::Ui) {
        let now = now_s(&self.t0);
        if self.s.ctl_layout.controls.is_empty() && self.s.ctl_layout.name.is_empty() {
            self.s.ctl_layout = smc_pad();
        }
        // Learn takes what came in after it was armed: the picked control, or a new one
        if self.ctl.mode == 1 {
            if let Some((m, n, t)) = self.ctl.last {
                if t > self.ctl.armed {
                    self.ctl.armed = t;
                    let lay = &mut self.s.ctl_layout;
                    let known = lay.controls.iter().position(|c| c.msg == m && c.num == n);
                    match self.ctl.sel {
                        Some(i) if i < lay.controls.len() => {
                            // one control per message
                            if let Some(k) = known.filter(|k| *k != i) {
                                lay.controls[k].msg = 0;
                            }
                            lay.controls[i].msg = m;
                            lay.controls[i].num = n;
                            // on to the next one not taught yet
                            self.ctl.sel = lay.controls.iter().enumerate().skip(i + 1).find(|(_, c)| c.msg == 0).map(|(j, _)| j);
                        }
                        _ if known.is_none() => {
                            // a control the drawing hasn't got: add it, in the next free spot
                            let k = lay.controls.len();
                            lay.controls.push(Ctl { kind: if m == 1 { 0 } else { 1 }, x: 0.1 + (k % 8) as f32 * 0.11, y: 0.12 + ((k / 8) % 5) as f32 * 0.19, msg: m, num: n, label: String::new() });
                        }
                        _ => {}
                    }
                }
            }
        }
        // the photo, loaded once
        if self.ctl.photo.as_ref().map(|p| Some(&p.0)) != Some(self.s.ctl_layout.photo.as_ref()) {
            self.ctl.photo = self.s.ctl_layout.photo.as_ref().and_then(|path| {
                let img = image::open(path).ok()?.to_rgba8();
                let size = [img.width() as usize, img.height() as usize];
                let ci = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                Some((path.clone(), ui.ctx().load_texture("ctl_photo", ci, egui::TextureOptions::LINEAR)))
            });
        }
        if let Some(files) = crate::pick::take(crate::pick::Kind::DevicePhoto) {
            if let Some(f) = files.first() {
                self.s.ctl_layout.photo = Some(f.to_string_lossy().into_owned());
            }
        }
        let title = format!("CONTROLLER · {}", if self.s.ctl_layout.name.is_empty() { "yours" } else { &self.s.ctl_layout.name });
        card(ui, &title, 640.0, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (m, n, tip) in [
                    (0u8, "👁 Look", "Just the drawing: what you touch lights up, with what it does in Noodle"),
                    (1, "🎓 Learn", "Pick a control on the drawing, then move or press the same one on your device. Or touch any control on the device the drawing hasn't got: it's added"),
                    (2, "✋ Move", "Drag the controls to where they sit on your device; right-click one to change its kind or take it out"),
                ] {
                    if ui.selectable_label(self.ctl.mode == m, RichText::new(n).size(13.0)).on_hover_text(tip).clicked() {
                        self.ctl.mode = m;
                        self.ctl.sel = None;
                        self.ctl.armed = now;
                    }
                }
                ui.separator();
                ui.label(RichText::new("Start from").size(11.5).color(text_dim()));
                if ui.small_button("SMC-PAD").on_hover_text("The M-Vave SMC-PAD's 16 pads, 8 knobs and 5 buttons (then Learn what each sends)").clicked() {
                    let photo = self.s.ctl_layout.photo.take();
                    self.s.ctl_layout = smc_pad();
                    self.s.ctl_layout.photo = photo;
                }
                if ui.small_button("Empty").on_hover_text("Nothing: Learn, then touch each control on your device and it's drawn").clicked() {
                    self.s.ctl_layout = CtlLayout { name: "My controller".into(), ..Default::default() };
                    self.ctl.mode = 1;
                    self.ctl.armed = now;
                }
                ui.separator();
                if ui.small_button("🖼 Photo…").on_hover_text("A photo of your device behind the drawing, to line the controls up with").clicked() {
                    crate::pick::request(crate::pick::Kind::DevicePhoto, "A photo of your controller", "Pictures", &["png", "jpg", "jpeg"], false);
                }
                if self.s.ctl_layout.photo.is_some() && ui.small_button("✕ photo").on_hover_text("Take the photo away (the drawing stays)").clicked() {
                    self.s.ctl_layout.photo = None;
                }
                ui.add(egui::TextEdit::singleline(&mut self.s.ctl_layout.name).desired_width(140.0).hint_text("its name"));
            });
            // ---- the drawing ----
            let w = ui.available_width().min(620.0);
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, w / ASPECT), Sense::click_and_drag());
            let pa = ui.painter_at(rect);
            pa.rect_filled(rect, 12.0, Color32::from_rgb(0x1c, 0x1e, 0x22));
            if let Some((_, tex)) = &self.ctl.photo {
                pa.image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::from_white_alpha(120));
            }
            let at = |c: &Ctl| Pos2::new(rect.left() + c.x * rect.width(), rect.top() + c.y * rect.height());
            let unit = rect.width();
            let mut hover_i = None;
            let pointer = resp.hover_pos().or(resp.interact_pointer_pos());
            for (i, c) in self.s.ctl_layout.controls.iter().enumerate() {
                let p0 = at(c);
                let (shape, size) = match c.kind {
                    0 => (0, Vec2::splat(unit * 0.115)),
                    1 => (1, Vec2::splat(unit * 0.075)),
                    2 => (2, Vec2::new(unit * 0.04, unit * 0.2)),
                    _ => (3, Vec2::new(unit * 0.075, unit * 0.04)),
                };
                let r = Rect::from_center_size(p0, size);
                if pointer.is_some_and(|h| r.expand(4.0).contains(h)) {
                    hover_i = Some(i);
                }
                // lit: held now (a note), or just moved (a CC)
                let (lit, val) = match c.msg {
                    1 => {
                        let n = c.num as usize & 127;
                        let held = self.held.iter().any(|h| h[n] > 0) || self.ctl.note_seen.get(n).is_some_and(|t| now - t < 0.18);
                        (held, if held { 1.0 } else { 0.0 })
                    }
                    2 => (now - self.cc_seen[c.num as usize & 127] < 0.4, self.cc_vals[c.num as usize & 127] as f32 / 127.0),
                    _ => (false, 0.0),
                };
                let sel = self.ctl.sel == Some(i);
                let accent = if c.msg == 0 { Color32::from_gray(90) } else { YOURS };
                match shape {
                    0 => {
                        pa.rect_filled(r, unit * 0.012, if lit { accent } else { Color32::from_rgb(0x34, 0x37, 0x3e) });
                    }
                    1 => {
                        pa.circle_filled(p0, size.x / 2.0, Color32::from_rgb(0x2a, 0x2c, 0x31));
                        pa.circle_stroke(p0, size.x / 2.0, Stroke::new(1.0_f32, Color32::from_gray(80)));
                        // its value, as a pointer round the dial
                        let a = std::f32::consts::PI * (0.75 + 1.5 * val);
                        pa.line_segment([p0, p0 + Vec2::new(a.cos(), a.sin()) * size.x * 0.45], Stroke::new(2.5_f32, if lit { accent } else { Color32::from_gray(170) }));
                    }
                    2 => {
                        pa.rect_filled(r, 3.0, Color32::from_rgb(0x14, 0x15, 0x18));
                        let y = r.bottom() - val * r.height();
                        pa.rect_filled(Rect::from_center_size(Pos2::new(r.center().x, y), Vec2::new(size.x * 1.6, size.x * 0.6)), 2.0, if lit { accent } else { Color32::from_gray(170) });
                    }
                    _ => {
                        pa.rect_filled(r, 4.0, if lit { accent } else { Color32::from_rgb(0x3a, 0x3d, 0x44) });
                    }
                }
                if sel {
                    pa.rect_stroke(r.expand(4.0), 6.0, Stroke::new(2.5_f32, YOURS), StrokeKind::Outside);
                }
                // what it does in Noodle
                let doing = match c.msg {
                    1 => theory::note_name_oct(c.num),
                    2 => {
                        let t = self.p.cc_map[c.num as usize & 127].load(Relaxed);
                        if t == target::NONE { format!("CC {}", c.num) } else { target::name(t).to_string() }
                    }
                    _ => "?".to_string(),
                };
                let txt = if c.label.is_empty() { doing } else if c.msg == 0 { c.label.clone() } else { format!("{} · {doing}", c.label) };
                let below = r.bottom() + 8.0;
                pa.text(Pos2::new(p0.x, if shape == 0 { r.center().y } else { below }), Align2::CENTER_CENTER, txt, FontId::proportional((unit * 0.017).clamp(8.5, 12.0)), if shape == 0 && lit { Color32::BLACK } else { Color32::from_gray(200) });
            }
            // ---- touching the drawing ----
            match self.ctl.mode {
                1 => {
                    if resp.clicked() {
                        self.ctl.sel = hover_i;
                        self.ctl.armed = now;
                    }
                }
                2 => {
                    if resp.drag_started() {
                        self.ctl.sel = hover_i;
                    }
                    if let (Some(i), true, Some(pos)) = (self.ctl.sel, resp.dragged(), resp.interact_pointer_pos()) {
                        if let Some(c) = self.s.ctl_layout.controls.get_mut(i) {
                            c.x = ((pos.x - rect.left()) / rect.width()).clamp(0.02, 0.98);
                            c.y = ((pos.y - rect.top()) / rect.height()).clamp(0.03, 0.97);
                        }
                    }
                    if resp.drag_stopped() {
                        self.ctl.sel = None;
                    }
                }
                _ => {}
            }
            if self.ctl.mode == 2 {
                if let Some(i) = hover_i {
                    resp.context_menu(|ui| {
                        for (k, n) in ["Pad", "Knob", "Fader", "Button"].iter().enumerate() {
                            if ui.button(*n).on_hover_text("Draw this control as this kind").clicked() {
                                self.s.ctl_layout.controls[i].kind = k as u8;
                                ui.close();
                            }
                        }
                        ui.text_edit_singleline(&mut self.s.ctl_layout.controls[i].label);
                        if ui.button("Forget what it sends").on_hover_text("Forget the note or knob it was taught (Learn teaches it again)").clicked() {
                            self.s.ctl_layout.controls[i].msg = 0;
                            ui.close();
                        }
                        if ui.button("Take it out").on_hover_text("Remove this control from the drawing").clicked() {
                            self.s.ctl_layout.controls.remove(i);
                            ui.close();
                        }
                    });
                }
            }
            let taught = self.s.ctl_layout.controls.iter().filter(|c| c.msg != 0).count();
            let n = self.s.ctl_layout.controls.len();
            let hint = match self.ctl.mode {
                1 => match self.ctl.sel {
                    Some(i) => format!("Now move or press it on your device: {} ({} of {n} taught).", self.s.ctl_layout.controls.get(i).map(|c| if c.label.is_empty() { "this one".to_string() } else { c.label.clone() }).unwrap_or_default(), taught),
                    None => format!("Click a control on the drawing, then the same one on your device. Or touch one the drawing hasn't got: it's added. {taught} of {n} taught."),
                },
                2 => "Drag the controls into place. Right-click one: its kind, its label, forget it, take it out.".to_string(),
                _ => format!("{taught} of {n} controls taught. Grey ones haven't been: 🎓 Learn to teach them. Knobs show what they're mapped to (right-click a knob in Noodle to map it)."),
            };
            ui.label(RichText::new(hint).size(11.5).color(text_dim()));
        });
        if self.ctl.mode != 0 || now - self.ctl.cc_seen_at < 1.0 {
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The SMC-PAD's drawing: 16 pads, 8 knobs, 5 buttons, all on the drawing and none overlapping.
    #[test]
    fn the_smc_pad_layout() {
        let l = smc_pad();
        let count = |k: u8| l.controls.iter().filter(|c| c.kind == k).count();
        assert_eq!((count(0), count(1), count(3)), (16, 8, 5));
        assert!(l.controls.iter().all(|c| (0.0..=1.0).contains(&c.x) && (0.0..=1.0).contains(&c.y)));
        for (i, a) in l.controls.iter().enumerate() {
            for b in &l.controls[i + 1..] {
                assert!((a.x - b.x).abs() > 0.05 || (a.y - b.y).abs() > 0.05, "{} and {} overlap", a.label, b.label);
            }
        }
        // a layout saved before a field existed still loads
        let back: CtlLayout = serde_json::from_str(r#"{"name":"x","controls":[{"kind":1,"x":0.5,"y":0.5}]}"#).unwrap();
        assert_eq!(back.controls[0].msg, 0);
    }
}
