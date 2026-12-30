// Noodle — Accordion mode: the whole window becomes a button accordion.
// Computer keys are the buttons, Space is the bellows, F-keys the registers.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// A child module of `ui`, so it can use App's fields and the ui helpers.

use super::*;
use crate::accordion::{self as acc, Bass, Instrument, Kind};
use crate::engine::AccMsg;

pub struct AccState {
    pub insts: Vec<Instrument>,
    /// computer key → (engine id, what it plays) while held
    down: HashMap<Key, Held>,
    /// buttons held by the mouse or fingers on the screen
    mouse: Vec<Held>,
    pub push: bool,
    /// Pocket: the full header (sound, look, tremolo…) is showing
    pub more: bool,
    /// Stradella window centre (pitch class)
    pub center: u8,
    /// the recorded reeds, loaded once
    reeds: Option<Arc<crate::sampler::Instrument>>,
    reeds_tried: bool,
    /// which recording the loaded reeds came from
    reeds_src: u8,
    /// bellows shake: where the fingers turned last, and which way they're going
    shake_at: Option<f32>,
    shake_dir: i8,
    /// the gallery of boxes is open, and a demo playing (time, engine id, note, on)
    pub gallery: bool,
    demo: Vec<(f64, u16, u8, bool)>,
    /// laying out the buttons: pinch to size, drag to move (nothing plays meanwhile)
    pub edit: bool,
    edit_last: Option<Pos2>,
}

#[derive(Clone, Copy, PartialEq)]
enum Held {
    Treble { r: usize, i: usize },
    DiaBass { r: usize, i: usize },
    Strad { col: u8, row: usize },
}

impl AccState {
    pub fn new() -> Self {
        AccState { insts: acc::instruments(), down: HashMap::new(), mouse: Vec::new(), push: false, more: false, center: 0, reeds: None, reeds_tried: false, reeds_src: 0, shake_at: None, shake_dir: 0, gallery: false, demo: Vec::new(), edit: false, edit_last: None }
    }
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

const PUSH_COL: Color32 = Color32::from_rgb(0xff, 0x9f, 0x1c);
const PULL_COL: Color32 = Color32::from_rgb(0x2e, 0xc4, 0xb6);


/// Note names on the buttons. 0 = how players write them (C♯ E♭ F♯ A♭ B♭), 1 = the row's
/// key (a B row gets D♯ G♯ A♯), 2 = all sharps, 3 = all flats.
fn spell(n: u8, row_home: u8, how: u8) -> &'static str {
    let i = (n % 12) as usize;
    match how {
        1 if matches!(row_home % 12, 5 | 10 | 3 | 8) => acc::NAMES_FLAT[i],
        1 | 2 => acc::NAMES_SHARP[i],
        3 => acc::NAMES_FLAT[i],
        _ => acc::NAMES[i],
    }
}

fn is_black(n: u8) -> bool {
    matches!(n % 12, 1 | 3 | 6 | 8 | 10)
}


impl App {
    fn acc_inst(&self) -> &Instrument {
        let a = self.acc.as_ref().unwrap();
        &a.insts[self.s.acc_inst.min(a.insts.len() - 1)]
    }

    pub(super) fn enter_accordion(&mut self) {
        if self.acc.is_none() {
            self.acc = Some(AccState::new());
        }
        self.acc_mode = true;
        if self.game_mode {
            self.exit_game();
        }
        self.acc_setup();
    }

    pub(super) fn exit_accordion(&mut self) {
        self.acc_release_all();
        self.acc_mode = false;
        let _ = self.tx.send(Cmd::Acc(AccMsg::Setup(None)));
    }

    /// The recorded reeds (Hohner Super 64 chromatic harmonica, VCSL, CC0), if downloaded.
    fn acc_reeds(&mut self) -> Option<Arc<crate::sampler::Instrument>> {
        if !self.s.acc_real {
            return None;
        }
        let src = self.s.acc_reed_src;
        let pack = Self::acc_reed_pack(src);
        let a = self.acc.as_mut()?;
        if a.reeds_src != src {
            a.reeds = None;
            a.reeds_tried = false;
            a.reeds_src = src;
        }
        if a.reeds.is_none() && !a.reeds_tried {
            let path = crate::packs::installed_path(pack);
            if path.exists() {
                a.reeds_tried = true;
                match crate::sampler::load(&path) {
                    Ok(mut inst) => {
                        crate::sampler::loop_sustains(&mut inst);
                        if src != 0 {
                            // a chanter as accordion reeds: chords need polyphony, and the bass and
                            // the top need notes past the chanter's two octaves (stretched recordings)
                            inst.mono = false;
                            if let Some(lo) = inst.regions.iter().map(|r| r.lokey).min() {
                                inst.regions.iter_mut().filter(|r| r.lokey == lo).for_each(|r| r.lokey = 0);
                            }
                            if let Some(hi) = inst.regions.iter().map(|r| r.hikey).max() {
                                inst.regions.iter_mut().filter(|r| r.hikey == hi).for_each(|r| r.hikey = 127);
                            }
                        }
                        a.reeds = Some(Arc::new(inst));
                    }
                    Err(e) => eprintln!("accordion reeds: {e}"),
                }
            }
        }
        a.reeds.clone()
    }

    /// The recording the real reeds are built from.
    fn acc_reed_pack(src: u8) -> &'static crate::packs::Pack {
        let name = match src {
            1 => "Uilleann chanter (recorded)",
            2 => "Great Highland chanter (recorded)",
            _ => return crate::packs::reed_pack(),
        };
        crate::packs::PACKS.iter().find(|p| p.name == name).unwrap_or_else(crate::packs::reed_pack)
    }

    fn acc_setup(&mut self) {
        let (reg, bass, tuning) = {
            let i = self.acc_inst();
            (i.registers[self.s.acc_reg.min(i.registers.len() - 1)], i.bass_ranks, i.tuning)
        };
        // a tremolo preset in cents → the beat it makes at A4
        let mut tuning = tuning;
        if self.s.acc_trem >= 0 {
            tuning.beat_a4 = 440.0 * (2f32.powf(self.s.acc_trem as f32 / 1200.0) - 1.0);
        }
        self.acc_release_all();
        let reeds = self.acc_reeds();
        let _ = self.tx.send(Cmd::Acc(AccMsg::Setup(Some((reg, bass, tuning, reeds)))));
        let push = self.acc.as_ref().map(|a| a.push).unwrap_or(false);
        let _ = self.tx.send(Cmd::Acc(AccMsg::Bellows(push)));
        let _ = self.tx.send(Cmd::Acc(AccMsg::Auto { style: self.s.acc_auto, latch: self.s.acc_auto_latch }));
    }

    /// Automatic basses: the style (off, waltz, polka…), one touch, and the tempo.
    fn acc_auto_row(&mut self, ui: &mut egui::Ui, big: bool) {
        let sz = if big { 15.0 } else { 13.0 };
        let h = if big { 36.0 } else { 0.0 };
        let cur = self.s.acc_auto;
        let name = if cur == 0 { "Basses: by hand".to_string() } else { format!("Basses: {}", crate::engine::AUTO_STYLES[(cur as usize - 1).min(crate::engine::AUTO_STYLES.len() - 1)].0) };
        let mut pick = cur;
        egui::ComboBox::from_id_salt("acc_auto").selected_text(RichText::new(name).size(sz)).width(if big { 150.0 } else { 140.0 }).show_ui(ui, |ui| {
            ui.selectable_value(&mut pick, 0, "By hand").on_hover_text("The bass buttons play when you press them");
            for (i, (n, pat)) in crate::engine::AUTO_STYLES.iter().enumerate() {
                let shown: String = pat.chars().map(|c| match c { 'B' => '●', 'A' => '○', 'C' => '♪', _ => '·' }).collect();
                ui.selectable_value(&mut pick, i as u8 + 1, format!("{n}   {shown}")).on_hover_text("Press a bass or a chord button: the pattern plays it in time (● bass, ○ its fifth, ♪ the chord)");
            }
        }).response.on_hover_text("Automatic basses: press a bass or chord button and it plays a waltz, polka, march… in time");
        let mut latch = self.s.acc_auto_latch;
        if cur > 0 && ui.add(egui::Button::new(RichText::new("One touch").size(sz)).selected(latch).min_size(Vec2::new(0.0, h))).on_hover_text("On: a press keeps the pattern going until the next press (or Stop). Off: it plays while you hold").clicked() {
            latch = !latch;
        }
        if cur > 0 && latch && ui.add(egui::Button::new(RichText::new("■ Stop").size(sz)).min_size(Vec2::new(0.0, h))).on_hover_text("Stop the accompaniment").clicked() {
            // re-sending the style stops what's playing
            let _ = self.tx.send(Cmd::Acc(AccMsg::Auto { style: cur, latch }));
        }
        if cur > 0 {
            let p = self.p.clone();
            if ui.add(egui::Button::new(RichText::new("−").size(sz)).min_size(Vec2::new(28.0, h))).on_hover_text("Slower (5 bpm)").clicked() {
                p.bpm.set((p.bpm.get() - 5.0).max(40.0));
            }
            ui.label(RichText::new(format!("{:.0} bpm", p.bpm.get())).size(sz));
            if ui.add(egui::Button::new(RichText::new("+").size(sz)).min_size(Vec2::new(28.0, h))).on_hover_text("Faster (5 bpm)").clicked() {
                p.bpm.set((p.bpm.get() + 5.0).min(260.0));
            }
        }
        if pick != cur || latch != self.s.acc_auto_latch {
            self.s.acc_auto = pick;
            self.s.acc_auto_latch = latch;
            let _ = self.tx.send(Cmd::Acc(AccMsg::Auto { style: pick, latch }));
        }
    }

    /// The demo's notes whose time has come.
    fn acc_demo_tick(&mut self) {
        let now = now_s(&self.t0);
        let Some(a) = self.acc.as_mut() else { return };
        if a.demo.is_empty() {
            return;
        }
        let due: Vec<(u16, u8, bool)> = a.demo.iter().filter(|d| d.0 <= now).map(|d| (d.1, d.2, d.3)).collect();
        a.demo.retain(|d| d.0 > now);
        for (id, note, on) in due {
            let _ = self.tx.send(Cmd::Acc(AccMsg::Treble { id, note, on }));
        }
    }

    /// A box's demo: up its main row on the push, a few back down on the pull, then a chord.
    fn acc_demo(&mut self, k: usize) {
        let now = now_s(&self.t0) + 0.15;
        let Some(a) = self.acc.as_mut() else { return };
        // stop a demo already playing
        for d in a.demo.drain(..).filter(|d| !d.3) {
            let _ = self.tx.send(Cmd::Acc(AccMsg::Treble { id: d.1, note: d.2, on: false }));
        }
        let inst = &a.insts[k.min(a.insts.len() - 1)];
        let row = inst.rows.iter().max_by_key(|r| r.len()).cloned().unwrap_or_default();
        let mut t = now;
        let step = 0.19;
        let mut notes: Vec<u8> = row.iter().skip(2).take(7).map(|b| b.push).collect();
        notes.extend(row.iter().skip(3).take(4).rev().map(|b| b.pull));
        let mut id = 9000u16;
        for n in notes {
            a.demo.push((t, id, n, true));
            a.demo.push((t + step * 0.92, id, n, false));
            t += step;
            id += 1;
        }
        // and a chord to end on
        if let Some(r0) = row.get(2) {
            for (j, iv) in [0u8, 4, 7].iter().enumerate() {
                a.demo.push((t, 9100 + j as u16, r0.push + iv, true));
                a.demo.push((t + 0.9, 9100 + j as u16, r0.push + iv, false));
            }
        }
    }

    /// Every box as a card: its name and family, a little picture of its buttons in its own
    /// colours, what it is, ▶ to hear it, and a tap to play it.
    fn acc_gallery(&mut self, ui: &mut egui::Ui, area: Rect) {
        let n = self.acc.as_ref().map(|a| a.insts.len()).unwrap_or(0);
        let cols = ((area.width() / 300.0).floor() as usize).clamp(2, 5);
        let gap = 8.0;
        let cw = (area.width() - 12.0 - gap * (cols - 1) as f32) / cols as f32;
        let ch = 150.0;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let mut pick = None;
        let mut hear = None;
        let mut close = false;
        child.horizontal(|ui| {
            ui.heading("The boxes");
            ui.label(RichText::new("tap one to play it · ▶ to hear it").color(text_dim()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(RichText::new("Close").size(15.0)).min_size(Vec2::new(90.0, 34.0))).on_hover_text("Close this panel").clicked() {
                    close = true;
                }
            });
        });
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut child, |ui| {
            let rows = n.div_ceil(cols);
            let (all, _) = ui.allocate_exact_size(Vec2::new(area.width() - 12.0, rows as f32 * (ch + gap)), Sense::hover());
            let a = self.acc.as_ref().unwrap();
            for k in 0..n {
                let inst = &a.insts[k];
                let r = Rect::from_min_size(Pos2::new(all.left() + (k % cols) as f32 * (cw + gap), all.top() + (k / cols) as f32 * (ch + gap)), Vec2::new(cw, ch));
                if !ui.is_rect_visible(r) {
                    continue;
                }
                let resp = ui.interact(r, ui.id().with(("accbox", k)), Sense::click());
                let on = k == self.s.acc_inst;
                let p = ui.painter();
                p.rect_filled(r, 10.0, if resp.hovered() { card_hi() } else { panel() });
                if on {
                    p.rect_stroke(r, 10.0, Stroke::new(2.5_f32, YOURS), egui::StrokeKind::Inside);
                }
                // the picture: the box's body, its rows of buttons, a strip of bellows
                let pic = Rect::from_min_size(r.min + Vec2::new(10.0, 30.0), Vec2::new(cw - 20.0, 70.0));
                let l = inst.look;
                let c = |x: [u8; 3]| Color32::from_rgb(x[0], x[1], x[2]);
                p.rect_filled(pic, 6.0, c(l.body));
                let bel = Rect::from_min_size(Pos2::new(pic.left(), pic.bottom() - 10.0), Vec2::new(pic.width(), 10.0));
                p.rect_filled(bel, 0.0, c(l.bellows));
                for i in 0..((bel.width() / 7.0) as usize) {
                    let x = bel.left() + i as f32 * 7.0;
                    p.line_segment([Pos2::new(x, bel.top()), Pos2::new(x, bel.bottom())], Stroke::new(1.0_f32, Color32::from_black_alpha(80)));
                }
                let nr = inst.rows.len().max(1);
                let rh = (pic.height() - 16.0) / nr as f32;
                let most = inst.rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
                let d = (pic.width() - 12.0) / most as f32;
                let rad = (rh.min(d) * 0.4).max(2.0);
                for (ri, row) in inst.rows.iter().enumerate() {
                    let off = if ri % 2 == 1 { d * 0.5 } else { 0.0 };
                    for bi in 0..row.len() {
                        let cx = pic.left() + 6.0 + off + (bi as f32 + 0.5) * d;
                        if cx + rad > pic.right() - 2.0 {
                            break;
                        }
                        p.circle_filled(Pos2::new(cx, pic.top() + 4.0 + (ri as f32 + 0.5) * rh), rad, if ri >= nr - inst.dup_rows { c(l.button).gamma_multiply(0.6) } else { c(l.button) });
                    }
                }
                p.text(r.min + Vec2::new(10.0, 8.0), Align2::LEFT_TOP, inst.name, FontId::proportional(15.0), if on { YOURS } else { fg() });
                let info = format!("{} · {} row{}", inst.family, nr, if nr == 1 { "" } else { "s" });
                p.text(Pos2::new(r.left() + 10.0, pic.bottom() + 6.0), Align2::LEFT_TOP, info, FontId::proportional(11.5), text_dim());
                let g = p.layout(inst.blurb.to_string(), FontId::proportional(10.5), text_dim(), cw - 70.0);
                let rows_shown = g.rows.len();
                if rows_shown <= 2 {
                    p.galley(Pos2::new(r.left() + 10.0, pic.bottom() + 22.0), g, text_dim());
                }
                // ▶
                let pr = Rect::from_min_size(Pos2::new(r.right() - 52.0, r.bottom() - 44.0), Vec2::new(42.0, 34.0));
                let presp = ui.interact(pr, ui.id().with(("accplay", k)), Sense::click());
                p.rect_filled(pr, 8.0, if presp.hovered() { GOOD } else { GOOD.gamma_multiply(0.75) });
                let pc = pr.center();
                p.add(egui::Shape::convex_polygon(vec![pc + Vec2::new(-5.0, -8.0), pc + Vec2::new(9.0, 0.0), pc + Vec2::new(-5.0, 8.0)], Color32::BLACK, Stroke::NONE));
                if presp.on_hover_text("Hear it (it becomes the box you're playing)").clicked() {
                    hear = Some(k);
                } else if resp.clicked() {
                    pick = Some(k);
                }
            }
        });
        if let Some(k) = hear.or(pick) {
            if k != self.s.acc_inst {
                self.acc_release_all();
                self.s.acc_inst = k;
                self.s.acc_reg = 0;
                self.acc_setup();
            }
            if hear.is_some() {
                self.acc_demo(k);
            } else {
                self.acc.as_mut().unwrap().gallery = false;
            }
        }
        if close {
            self.acc.as_mut().unwrap().gallery = false;
        }
        ui.ctx().request_repaint();
    }

    fn acc_release_all(&mut self) {
        let Some(a) = self.acc.as_mut() else { return };
        let held: Vec<Held> = a.down.drain().map(|(_, h)| h).chain(a.mouse.drain(..)).collect();
        for h in held {
            self.acc_play(h, false);
        }
    }

    fn held_id(h: Held) -> u16 {
        match h {
            Held::Treble { r, i } => 1 + (r * 40 + i) as u16,
            Held::DiaBass { r, i } => 300 + (r * 20 + i) as u16,
            Held::Strad { col, row } => 500 + (col as u16) * 8 + row as u16,
        }
    }

    /// Start or stop what a button plays, in the current bellows direction.
    fn acc_play(&mut self, h: Held, on: bool) {
        let push = self.acc.as_ref().map(|a| a.push).unwrap_or(false);
        let id = Self::held_id(h);
        let msg = match h {
            Held::Treble { r, i } => {
                let Some(b) = self.acc_inst().rows.get(r).and_then(|row| row.get(i)).copied() else { return };
                AccMsg::Treble { id, note: if push { b.push } else { b.pull }, on }
            }
            Held::DiaBass { r, i } => {
                let Bass::Diatonic(rows) = &self.acc_inst().bass else { return };
                let Some(&(p, q)) = rows.get(r).and_then(|x| x.get(i)) else { return };
                let (notes, chord) = acc::bass_notes(if push { p } else { q });
                let mut n3 = [0u8; 3];
                for (k, n) in notes.iter().take(3).enumerate() {
                    n3[k] = *n;
                }
                AccMsg::Bass { id, notes: n3, n: notes.len().min(3) as u8, chord, on }
            }
            Held::Strad { col, row } => {
                let (notes, chord) = acc::stradella_notes(col, row);
                let mut n3 = [0u8; 3];
                for (k, n) in notes.iter().take(3).enumerate() {
                    n3[k] = *n;
                }
                AccMsg::Bass { id, notes: n3, n: notes.len().min(3) as u8, chord, on }
            }
        };
        let _ = self.tx.send(Cmd::Acc(msg));
    }

    fn acc_bellows(&mut self, push: bool) {
        let Some(a) = self.acc.as_mut() else { return };
        if a.push == push {
            return;
        }
        // bisonoric buttons change note with the bellows: stop each in the old direction
        // (so the right note ends), then start it in the new one
        let held: Vec<Held> = a.down.values().copied().chain(a.mouse.iter().copied()).collect();
        let diatonic = self.acc_inst().kind == Kind::Diatonic;
        let flips: Vec<Held> = held
            .into_iter()
            .filter(|h| match h {
                Held::Treble { .. } => diatonic,
                Held::DiaBass { .. } => true,
                Held::Strad { .. } => false,
            })
            .collect();
        for h in &flips {
            self.acc_play(*h, false);
        }
        if let Some(a) = self.acc.as_mut() {
            a.push = push;
        }
        let _ = self.tx.send(Cmd::Acc(AccMsg::Bellows(push)));
        for h in flips {
            self.acc_play(h, true);
        }
    }

    fn acc_key_to_held(&self, key: Key, m: egui::Modifiers) -> Option<Held> {
        let inst = self.acc_inst();
        for (r, row) in inst.rows.iter().enumerate() {
            for i in 0..row.len() {
                if acc::treble_key(inst, r, i) == Some(key) {
                    return Some(Held::Treble { r, i });
                }
            }
        }
        let bk = acc::bass_keys(inst);
        let k = bk.iter().position(|x| *x == key)?;
        match &inst.bass {
            Bass::Diatonic(rows) => {
                // first bass row on the first keys, second row after it
                let mut k2 = k;
                for (r, row) in rows.iter().enumerate() {
                    if k2 < row.len() {
                        return Some(Held::DiaBass { r, i: k2 });
                    }
                    k2 -= row.len();
                }
                None
            }
            Bass::Stradella => {
                // pairs of keys per column: bass, chord. Shift = counterbass / minor, Ctrl = 7th, both = dim
                let cols = acc::fifths(self.acc.as_ref()?.center, bk.len() / 2);
                let col = *cols.get(k / 2)?;
                let row = if k % 2 == 0 {
                    if m.shift { 0 } else { 1 }
                } else {
                    match (m.shift, m.ctrl || m.command) {
                        (true, true) => 5,
                        (false, true) => 4,
                        (true, false) => 3,
                        _ => 2,
                    }
                };
                Some(Held::Strad { col, row })
            }
        }
    }

    /// Keyboard in accordion mode. Returns true when it handled the input.
    pub(super) fn acc_keys(&mut self, ctx: &egui::Context) {
        let mut events = std::mem::take(&mut self.acc_events);
        if !ctx.input(|i| i.focused) {
            self.acc_release_all();
            return;
        }
        if ctx.wants_keyboard_input() {
            // typing in a text box (e.g. tune search): let it have the keys
            events.clear();
        }
        // nothing on screen should hold keyboard focus in accordion mode
        if let Some(id) = ctx.memory(|m| m.focused()) {
            if !ctx.wants_keyboard_input() {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
        }
        for ev in events {
            let egui::Event::Key { key, pressed, repeat, modifiers, .. } = ev else { continue };
            if std::env::var("NOODLE_KEYDBG").is_ok() {
                eprintln!("key {key:?} {pressed}");
            }
            if repeat {
                continue;
            }
            if key == Key::Space {
                let push = pressed != self.s.acc_space_pull;
                self.acc_bellows(push);
                continue;
            }
            if pressed {
                let fkeys = [Key::F1, Key::F2, Key::F3, Key::F4, Key::F5, Key::F6, Key::F7, Key::F8, Key::F9, Key::F10, Key::F11, Key::F12];
                // Alt/Option + 1…9 0 - = does the same as F1…F12 (Mac keyboards need fn for real F-keys)
                let alt_keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9, Key::Num0, Key::Minus, Key::Equals];
                let reg_n = fkeys.iter().position(|k| *k == key).or_else(|| if modifiers.alt { alt_keys.iter().position(|k| *k == key) } else { None });
                if let Some(n) = reg_n {
                    if n < self.acc_inst().registers.len() {
                        self.s.acc_reg = n;
                        let r = self.acc_inst().registers[n];
                        let _ = self.tx.send(Cmd::Acc(AccMsg::Register(r)));
                    }
                    continue;
                }
                match key {
                    Key::Backtick => {
                        self.acc_drone_toggle();
                        continue;
                    }
                    Key::Tab => {
                        let n = self.acc_inst().registers.len();
                        self.s.acc_reg = if modifiers.shift { (self.s.acc_reg + n - 1) % n } else { (self.s.acc_reg + 1) % n };
                        let r = self.acc_inst().registers[self.s.acc_reg];
                        let _ = self.tx.send(Cmd::Acc(AccMsg::Register(r)));
                        continue;
                    }
                    Key::Escape => {
                        self.exit_accordion();
                        return;
                    }
                    Key::ArrowLeft | Key::ArrowRight => {
                        let step = if key == Key::ArrowLeft { 5 } else { 7 };
                        if let Some(a) = self.acc.as_mut() {
                            a.center = (a.center + step) % 12;
                        }
                        continue;
                    }
                    Key::PageUp | Key::PageDown => {
                        let n = self.acc.as_ref().map(|a| a.insts.len()).unwrap_or(1);
                        self.s.acc_inst = if key == Key::PageDown { (self.s.acc_inst + 1) % n } else { (self.s.acc_inst + n - 1) % n };
                        self.s.acc_reg = 0;
                        self.acc_setup();
                        continue;
                    }
                    _ => {}
                }
                if self.acc.as_ref().map(|a| a.down.contains_key(&key)).unwrap_or(true) {
                    continue;
                }
                if let Some(h) = self.acc_key_to_held(key, modifiers) {
                    self.acc.as_mut().unwrap().down.insert(key, h);
                    self.acc_play(h, true);
                }
            } else if let Some(h) = self.acc.as_mut().and_then(|a| a.down.remove(&key)) {
                self.acc_play(h, false);
            }
        }
    }

    /// Notes to show as hints: what's sounding in the song (melody) and what comes next.
    fn acc_hints(&self) -> (Vec<u8>, Option<u8>) {
        let Some(song) = self.song.as_ref() else { return (Vec::new(), None) };
        let pos = self.p.song_pos.get();
        let lead = (0..16u8).find(|c| song.notes_per_ch[*c as usize] > 0 && *c != 9).unwrap_or(0);
        let now: Vec<u8> = song.notes.iter().filter(|n| n.ch == lead && n.start <= pos + 0.02 && n.end > pos + 0.02).map(|n| n.key).collect();
        let next = song.notes.iter().filter(|n| n.ch == lead && n.start > pos + 0.03).map(|n| n.key).next();
        (now, next)
    }

    fn acc_drone_toggle(&mut self) {
        if (self.s.drone_mode == 1 || self.s.drone_mode == 2) && self.drone_running {
            self.s.acc_drone_last = self.s.drone_mode;
            self.set_drone_mode(0);
        } else {
            let m = if self.s.acc_drone_last == 1 { 1 } else { 2 };
            self.set_drone_mode(m);
            if m == 2 && self.s.shruti_switches == 0 {
                self.s.shruti_switches = (1 << 0) | (1 << 7);
            }
        }
    }

    /// Drones for accordion mode: big, simple, in the strip above the keys.
    fn acc_drone_panel(&mut self, ui: &mut egui::Ui, strip: Rect) {
        let p = ui.painter_at(strip);
        p.rect_filled(strip, 12.0, card_bg());
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(strip.shrink2(Vec2::new(14.0, 8.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let ui = &mut c;
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
        let mode = self.s.drone_mode;
        let on = (mode == 1 || mode == 2) && self.drone_running;
        // big on/off, also the ` key
        let (txt, col) = if on { ("DRONE ON", GOOD) } else { ("DRONE OFF", card_hi()) };
        let b = egui::Button::new(RichText::new(txt).size(17.0).strong().color(if on { Color32::BLACK } else { fg() })).fill(col).min_size(Vec2::new(130.0, 60.0)).corner_radius(10.0);
        if ui.add(b).on_hover_text("Drone on/off (the ` key, left of 1)").clicked() {
            self.acc_drone_toggle();
        }
        ui.vertical(|ui| {
            ui.label(RichText::new("` key").size(11.0).color(text_dim()));
            ui.horizontal(|ui| {
                for (m, n) in [(1u8, "Pipes"), (2u8, "Shruti")] {
                    let sel = mode == m || (!on && self.s.acc_drone_last == m);
                    if ui.selectable_label(sel, RichText::new(n).size(15.0)).on_hover_text("What the ` key drones: bagpipe drones, or a shruti box").clicked() {
                        self.s.acc_drone_last = m;
                        if on {
                            self.set_drone_mode(m);
                            if m == 2 && self.s.shruti_switches == 0 {
                                self.s.shruti_switches = (1 << 0) | (1 << 7);
                            }
                        }
                    }
                }
            });
        });
        ui.separator();
        // key
        ui.vertical(|ui| {
            ui.label(RichText::new("Key").size(11.0).color(text_dim()));
            egui::ComboBox::from_id_salt("acc_drone_key").selected_text(RichText::new(ROOTS[self.s.scale_root].0).size(20.0).strong()).width(58.0).height(500.0).show_ui(ui, |ui| {
                for (i, r) in ROOTS.iter().enumerate() {
                    ui.selectable_value(&mut self.s.scale_root, i, RichText::new(r.0).size(16.0));
                }
            });
        });
        ui.separator();
        let kind = if on { mode } else if self.s.acc_drone_last == 1 { 1 } else { 2 };
        if kind == 1 {
            // which bagpipe, and each drone on/off
            let pidx = self.s.pipe_idx.min(crate::pipes::PIPES.len() - 1);
            let pp = &crate::pipes::PIPES[pidx];
            ui.vertical(|ui| {
                ui.label(RichText::new("Bagpipe").size(11.0).color(text_dim()));
                let mut pick = None;
                egui::ComboBox::from_id_salt("acc_pipe").selected_text(RichText::new(pp.name).size(15.0)).width(220.0).height(500.0).show_ui(ui, |ui| {
                    for (i, q) in crate::pipes::PIPES.iter().enumerate() {
                        if ui.selectable_label(i == pidx, q.name).on_hover_text(q.note).clicked() {
                            pick = Some(i);
                        }
                    }
                });
                if let Some(i) = pick {
                    self.select_pipe(i);
                }
            });
            if self.s.pipe_drones.len() != pp.drones.len() {
                self.s.pipe_drones = pp.drones.iter().map(|d| d.2).collect();
            }
            let tonic = self.p.pipe_tonic.load(Relaxed);
            ui.vertical(|ui| {
                ui.label(RichText::new("Drones (click to switch on/off)").size(11.0).color(text_dim()));
                ui.horizontal(|ui| {
                    for (i, d) in pp.drones.iter().enumerate() {
                        let don = self.s.pipe_drones[i];
                        let nn = theory::note_name_oct((tonic as i32 + d.0 as i32).clamp(0, 127) as u8);
                        let t = RichText::new(format!("{}\n{}", d.1, nn)).size(14.0).color(if don { Color32::BLACK } else { fg() });
                        if ui.add(egui::Button::new(t).fill(if don { GOOD } else { card_hi() }).min_size(Vec2::new(76.0, 46.0)).corner_radius(8.0)).on_hover_text("Switch this drone on or off").clicked() {
                            self.s.pipe_drones[i] = !don;
                        }
                    }
                });
            });
        } else {
            // shruti: a lever per note of the octave
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Shruti reeds (click to open/close)").size(11.0).color(text_dim()));
                    let mut preset = None;
                    egui::ComboBox::from_id_salt("acc_shruti").selected_text("Presets").width(110.0).show_ui(ui, |ui| {
                        for (i, (n, _)) in crate::pipes::SHRUTI.iter().enumerate() {
                            if ui.selectable_label(false, *n).on_hover_text("Set the shruti's reeds to this preset").clicked() {
                                preset = Some(i);
                            }
                        }
                    });
                    if let Some(i) = preset {
                        self.s.shruti_switches = crate::pipes::SHRUTI[i].1.iter().fold(0u16, |m, r| m | (1 << *r));
                    }
                    ui.selectable_value(&mut self.s.shruti_low, true, "Low");
                    ui.selectable_value(&mut self.s.shruti_low, false, "Mid");
                });
                let sp = self.speller();
                let root = ROOTS[self.s.scale_root].1;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    for semi in 0..=12u8 {
                        let son = self.s.shruti_switches & (1 << semi) != 0;
                        let name = sp.name((root + semi) % 12);
                        let t = RichText::new(if semi == 12 { format!("{name}'") } else { name }).size(14.0).strong().color(if son { Color32::BLACK } else { fg() });
                        if ui.add(egui::Button::new(t).fill(if son { GOOD } else { card_hi() }).min_size(Vec2::new(38.0, 34.0)).corner_radius(6.0)).on_hover_text("Open or close this reed (each sounds that note as a drone)").clicked() {
                            self.s.shruti_switches ^= 1 << semi;
                        }
                    }
                });
            });
        }
        ui.separator();
        ui.vertical(|ui| {
            ui.label(RichText::new("Volume").size(11.0).color(text_dim()));
            let mut lv = self.s.drone_level;
            if ui.add(egui::Slider::new(&mut lv, 0.0..=1.0).show_value(false)).on_hover_text("How loud the drone is").changed() {
                self.s.drone_level = lv;
            }
        });
    }

    pub(super) fn acc_screen(&mut self, ui: &mut egui::Ui, rect: Rect) {
        if self.acc.is_none() {
            self.acc = Some(AccState::new());
        }
        // ---- one header line ----
        let mut new_inst: Option<usize> = None;
        let mut leave = false;
        // Pocket keeps one short header (the box, its registers, ⚙) so the buttons get the screen;
        // ⚙ brings the full header back
        let compact = (self.pocket_now || self.s.acc_full) && !self.acc.as_ref().unwrap().more;
        let top = Rect::from_min_size(rect.min, Vec2::new(rect.width(), if self.pocket_now { 40.0 } else { 34.0 }));
        let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(top).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let mut pocket_reg: Option<usize> = None;
        if compact {
            let ui = &mut bar;
            let (cur_name, regs, cur) = {
                let i = self.acc_inst();
                (i.name, i.registers.iter().map(|r| r.name.split(" · ").next().unwrap_or(r.name).to_string()).collect::<Vec<_>>(), self.s.acc_reg.min(i.registers.len() - 1))
            };
            egui::ComboBox::from_id_salt("acc_inst").selected_text(RichText::new(cur_name).size(17.0).strong()).width(220.0).height(600.0).show_ui(ui, |ui| {
                let a = self.acc.as_ref().unwrap();
                let mut fam = "";
                for (k, inst) in a.insts.iter().enumerate() {
                    if inst.family != fam {
                        fam = inst.family;
                        ui.label(RichText::new(fam).size(12.0).color(text_dim()));
                    }
                    if ui.selectable_label(k == self.s.acc_inst, RichText::new(inst.name).size(16.0)).on_hover_text("Play this instrument").clicked() {
                        new_inst = Some(k);
                    }
                }
            });
            if ui.add(egui::Button::new(RichText::new("▦").size(17.0)).min_size(Vec2::new(40.0, 36.0))).on_hover_text("All the boxes, with a picture of each and ▶ to hear it").clicked() {
                self.acc.as_mut().unwrap().gallery = true;
            }
            if ui.add(egui::Button::new(RichText::new("⛶").size(17.0)).selected(self.s.acc_full).min_size(Vec2::new(40.0, 36.0))).on_hover_text(if self.s.acc_full { "Bring Noodle's bars back" } else { "Full screen: just the accordion, Noodle's bars hidden" }).clicked() {
                self.s.acc_full = !self.s.acc_full;
            }
            let ed = self.acc.as_ref().unwrap().edit;
            if ui.add(egui::Button::new(RichText::new("✥").size(17.0)).selected(ed).min_size(Vec2::new(40.0, 36.0))).on_hover_text("Lay out the buttons: pinch to size, drag to move, spacing").clicked() {
                self.acc.as_mut().unwrap().edit = !ed;
            }
            ui.separator();
            // the registers, as buttons up here (on the desktop they're the F-key row)
            for (n, name) in regs.iter().enumerate() {
                let b = egui::Button::new(RichText::new(name).size(15.0).color(if n == cur { Color32::BLACK } else { fg() }))
                    .fill(if n == cur { YOURS } else { card_hi() })
                    .min_size(Vec2::new(0.0, 36.0));
                if ui.add(b).on_hover_text("This register (on a keyboard: the F-keys)").clicked() {
                    pocket_reg = Some(n);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(RichText::new("⚙").size(18.0)).min_size(Vec2::new(44.0, 36.0))).on_hover_text("Sound, look, names, tremolo, volume").clicked() {
                    self.acc.as_mut().unwrap().more = true;
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| self.acc_auto_row(ui, true));
            });
        } else {
            let ui = &mut bar;
            let (cur_name, verified, source, nint, reg) = {
                let i = self.acc_inst();
                (i.name, i.verified, i.source, self.acc.as_ref().unwrap().insts.len(), i.registers[self.s.acc_reg.min(i.registers.len() - 1)].name)
            };
            egui::ComboBox::from_id_salt("acc_inst").selected_text(RichText::new(cur_name).size(17.0).strong()).width(260.0).show_ui(ui, |ui| {
                let a = self.acc.as_ref().unwrap();
                let mut fam = "";
                for (k, inst) in a.insts.iter().enumerate() {
                    if inst.family != fam {
                        fam = inst.family;
                        ui.label(RichText::new(fam).size(11.0).color(text_dim()));
                    }
                    if ui.selectable_label(k == self.s.acc_inst.min(nint - 1), inst.name).on_hover_text("Play this instrument").clicked() {
                        new_inst = Some(k);
                    }
                }
            });
            if ui.button("▦ All boxes").on_hover_text("All the boxes, with a picture of each and ▶ to hear it").clicked() {
                self.acc.as_mut().unwrap().gallery = true;
            }
            let ed = self.acc.as_ref().unwrap().edit;
            if ui.selectable_label(ed, "✥ Layout").on_hover_text("Lay out the buttons: size, spacing, where they sit (drag them; pinch on a touchscreen)").clicked() {
                self.acc.as_mut().unwrap().edit = !ed;
            }
            ui.label(RichText::new(reg).size(15.0).color(YOURS));
            if verified {
                ui.label(RichText::new("✔").color(GOOD)).on_hover_text(format!("Layout: {source}"));
            } else {
                ui.label(RichText::new("⚠ unverified").color(Color32::from_rgb(0xff, 0xb0, 0x40))).on_hover_text(source);
            }
            ui.separator();
            ui.label(RichText::new("Sound").size(12.0).color(text_dim()));
            let pack = Self::acc_reed_pack(self.s.acc_reed_src);
            let have = crate::packs::installed(pack);
            // (real?, source): harmonica reeds, your recorded chanters, or the synth
            let cur = (self.s.acc_real, self.s.acc_reed_src);
            let mut pick = cur;
            if ui.selectable_label(cur == (true, 0), "Real reeds").on_hover_text("Recorded reeds: a Hohner Super 64 chromatic harmonica (VCSL, CC0), stacked and detuned into accordion registers").clicked() {
                pick = (true, 0);
            }
            for (src, label, tip) in [(1u8, "Uilleann chanter", "Your recorded uilleann chanter as the reeds — every button a chanter, stacked into registers"), (2, "Highland chanter", "The recorded Great Highland chanter as the reeds")] {
                if crate::packs::installed(Self::acc_reed_pack(src)) && ui.selectable_label(cur == (true, src), label).on_hover_text(tip).clicked() {
                    pick = (true, src);
                }
            }
            if ui.selectable_label(!cur.0, "Synth reeds").on_hover_text("Noodle's own synthesised reeds (no download needed)").clicked() {
                pick = (false, cur.1);
            }
            if pick != cur {
                self.s.acc_real = pick.0;
                self.s.acc_reed_src = pick.1;
                self.acc_setup();
            }
            if self.s.acc_real && !have {
                match self.dl.status(pack.name) {
                    Some(crate::packs::Status::Working(n, t)) => {
                        ui.add(egui::ProgressBar::new(n as f32 / t.max(1) as f32).desired_width(120.0).text(format!("{n}/{t}")));
                    }
                    _ => {
                        if ui.add(egui::Button::new(RichText::new("⬇ Get real reeds (15 MB)").color(Color32::BLACK)).fill(YOURS)).on_hover_text("Downloads the Hohner harmonica recordings from VCSL (CC0). Until then you hear the synth.").clicked() {
                            self.dl.start(*pack, ui.ctx().clone());
                        }
                    }
                }
            } else if self.s.acc_real && self.acc.as_ref().map(|a| a.reeds.is_none() && !a.reeds_tried).unwrap_or(false) {
                // just finished downloading: switch to the recordings
                self.acc_setup();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.pocket_now {
                    if ui.add(egui::Button::new(RichText::new("⚙ Done").size(15.0)).min_size(Vec2::new(0.0, 34.0))).on_hover_text("Finished setting up: back to playing").clicked() {
                        self.acc.as_mut().unwrap().more = false;
                    }
                } else if ui.button("✕ Leave (Esc)").on_hover_text("Leave the accordion screen (Esc)").clicked() {
                    leave = true;
                }
            });
        }
        // second row: how it looks and sounds (its own row, so nothing overlaps on a narrow window)
        let top2 = Rect::from_min_size(Pos2::new(rect.left(), top.bottom()), Vec2::new(rect.width(), if compact { 0.0 } else { 30.0 }));
        let mut bar2 = ui.new_child(egui::UiBuilder::new().max_rect(top2).layout(egui::Layout::right_to_left(egui::Align::Center)));
        if !compact {
            let ui = &mut bar2;
            if self.s.acc_round {
                egui::ComboBox::from_id_salt("acc_finish")
                    .selected_text(["Box's own", "Cherry · pearl", "Cherry · chrome"][self.s.acc_finish.min(2) as usize])
                    .width(120.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.s.acc_finish, 0, "Box's own").on_hover_text("This layout's usual colours");
                        ui.selectable_value(&mut self.s.acc_finish, 1, "Cherry · pearl").on_hover_text("Cherry wood, mother-of-pearl and black pearl buttons, dark brown bellows");
                        ui.selectable_value(&mut self.s.acc_finish, 2, "Cherry · chrome").on_hover_text("Cherry wood, chrome buttons in red rings, tan bellows with a brown diamond");
                    })
                    .response
                    .on_hover_text("Finish");
            }
            ui.selectable_value(&mut self.s.acc_round, false, "Keys");
            ui.selectable_value(&mut self.s.acc_round, true, "Buttons");
            ui.label(RichText::new("Look").size(12.0).color(text_dim()));
            ui.separator();
            if ui.button("⛶ Full screen").on_hover_text("Just the accordion: Noodle's bars hidden (⛶ in the accordion's bar brings them back)").clicked() {
                self.s.acc_full = true;
            }
            ui.separator();
            if self.acc_inst().kind == Kind::Diatonic {
                ui.toggle_value(&mut self.s.acc_space_pull, "Space = pull").on_hover_text("Off: hold Space to push, let go to pull. On: the other way round.");
                ui.separator();
            }
            egui::ComboBox::from_id_salt("acc_spell")
                .selected_text(["C♯ E♭ F♯ A♭ B♭", "Row's key", "All ♯", "All ♭"][self.s.acc_spell.min(3) as usize])
                .width(118.0)
                .show_ui(ui, |ui| {
                    for (i, n, tip) in [
                        (0u8, "C♯ E♭ F♯ A♭ B♭", "The way most players write them"),
                        (1, "Row's key", "Each row spelt in its own key: a B row gets D♯ G♯ A♯"),
                        (2, "All ♯", "C♯ D♯ F♯ G♯ A♯"),
                        (3, "All ♭", "D♭ E♭ G♭ A♭ B♭"),
                    ] {
                        ui.selectable_value(&mut self.s.acc_spell, i, n).on_hover_text(tip);
                    }
                })
                .response
                .on_hover_text("How the black-key notes are named on the buttons");
            ui.label(RichText::new("Names").size(12.0).color(text_dim()));
            ui.separator();
            // tremolo presets as Serenellini lists them (cents the musette reeds are tuned apart)
            const TREM: [(i32, &str, &str); 8] = [
                (-1, "This box's own", "What this layout is usually tuned to"),
                (0, "Dry · 0¢", "No beating: one clean reed"),
                (4, "Swing · 4¢", "A slow, gentle wave"),
                (8, "American · 8¢", ""),
                (13, "German · 12–14¢", ""),
                (19, "Italian · 18–20¢", ""),
                (25, "French · 24–26¢", "Paris musette"),
                (30, "Scottish · 30¢", "Wet, fast and bright"),
            ];
            let cur = TREM.iter().find(|t| t.0 == self.s.acc_trem).map(|t| t.1).unwrap_or("This box's own");
            let before = self.s.acc_trem;
            egui::ComboBox::from_id_salt("acc_trem")
                .selected_text(cur)
                .width(130.0)
                .show_ui(ui, |ui| {
                    for (c, n, tip) in TREM {
                        let r = ui.selectable_value(&mut self.s.acc_trem, c, n);
                        if !tip.is_empty() {
                            r.on_hover_text(tip);
                        }
                    }
                })
                .response
                .on_hover_text("Tremolo: how far apart the musette reeds are tuned (needs a register with M− or M+)");
            if self.s.acc_trem != before {
                self.acc_setup();
            }
            ui.label(RichText::new("Tremolo").size(12.0).color(text_dim()));
            ui.separator();
            let mut v = self.s.acc_vol;
            if ui.add(egui::Slider::new(&mut v, 0.25..=4.0).logarithmic(true).show_value(false)).on_hover_text("Accordion volume (the limiter keeps it clean)").changed() {
                self.s.acc_vol = v;
                self.p.acc_vol.set(v);
            }
            ui.label(RichText::new(format!("Volume {:+.0} dB", 20.0 * v.log10())).size(12.0).color(text_dim()));
            ui.checkbox(&mut self.s.acc_shake, "Bellows shake").on_hover_text("Hold buttons and shake your finger up and down: a quick bellows reversal at every turn, the accordion's tremolo");
            if !self.pocket_now {
                ui.separator();
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| self.acc_auto_row(ui, false));
            }
        }
        if leave {
            self.exit_accordion();
            return;
        }
        if let Some(k) = new_inst {
            self.s.acc_inst = k;
            self.s.acc_reg = 0;
            self.acc_setup();
        }

        self.acc_demo_tick();
        if self.acc.as_ref().is_some_and(|a| a.gallery) {
            let area = Rect::from_min_max(Pos2::new(rect.left(), top2.bottom() + 6.0), rect.max);
            self.acc_gallery(ui, area);
            return;
        }
        // ---- the keyboard, exactly as it sits in front of you ----
        // in Pocket (a phone), the buttons get the room: the drone panel stays in Full Noodle
        let strip = if self.pocket_now {
            Rect::from_min_size(Pos2::new(rect.left(), top2.bottom()), Vec2::new(rect.width(), 0.0))
        } else {
            Rect::from_min_size(Pos2::new(rect.left(), top2.bottom() + 6.0), Vec2::new(rect.width(), 92.0))
        };
        if !self.pocket_now {
            self.acc_drone_panel(ui, strip);
        }
        let area = Rect::from_min_max(Pos2::new(rect.left(), strip.bottom() + 8.0), rect.max);
        // fit what is actually drawn: the Buttons look hides the computer-only keys, and a
        // 2-row box has no number row, so that space is closed up and the rest grows
        let round_look = self.s.acc_round;
        let nrows_fit = self.acc_inst().rows.len();
        let shift = if round_look && nrows_fit < 3 { 1.0 } else { 0.0 };
        let (x_min, x_max) = if round_look { (if nrows_fit >= 3 { 0.85 } else { 1.3 }, 13.7) } else { (0.0, 15.3) };
        let width_u = x_max - x_min;
        // Pocket: no F-key row (the registers are in the header) and no keyboard-hint line
        let yoff = if self.pocket_now { 0.9 } else { 0.0 };
        // (and a box with no push and pull has no bellows bar: its row goes to the buttons too)
        let no_bar = if self.acc_inst().kind == Kind::Diatonic { 0.0 } else { 0.95 };
        let height_u = if round_look { 5.45 + 1.0 - shift } else { 6.75 } - if self.pocket_now { yoff + 0.45 } else { 0.0 } - no_bar;
        let u = (area.width() / width_u).min(area.height() / height_u).min(150.0);
        // in Pocket (a short, wide phone) the height sets the button size and the columns spread
        // to the screen's edges: round buttons stay round, just further apart
        let ux = if self.pocket_now { (area.width() / width_u).max(u) } else { u };
        // and on a taller screen (a tablet) the width sets the size and the rows spread down into
        // the room that's left, instead of leaving it empty above and below
        let uy = if self.pocket_now { (area.height() / height_u).clamp(u, u * 1.45) } else { u };
        // your layout: spacing spreads the rows and columns about the middle, size grows the
        // buttons, and the whole thing sits where you dragged it
        let sp = self.s.acc_spread.clamp(0.7, 1.6);
        let (ux, uy) = (ux * sp, uy * sp);
        let ox = area.center().x - (x_min + width_u / 2.0) * ux + self.s.acc_dx * area.width();
        let oy = area.top() + (area.height() - height_u * uy) / 2.0 + self.s.acc_dy * area.height();
        let bz = self.s.acc_zoom.clamp(0.6, 1.6);
        let p = ui.painter_at(rect);
        let push = self.acc.as_ref().unwrap().push;
        let dir_col = if push { PUSH_COL } else { PULL_COL };
        let mods = ui.input(|i| i.modifiers);
        // every finger on the screen (or the mouse, while pressed)
        let mut fingers = self.fingers(ui);
        let mut bar_rect = Rect::NOTHING;
        if self.acc.as_ref().is_some_and(|a| a.edit) {
            // the layout bar, floating at the bottom
            bar_rect = egui::Area::new(egui::Id::new("acc_layout")).order(egui::Order::Foreground).fixed_pos(Pos2::new(area.center().x - 330.0, area.bottom() - 56.0)).show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("✥ Pinch to size · drag to move").strong());
                        ui.separator();
                        ui.label("Size");
                        ui.add_sized(Vec2::new(110.0, 20.0), egui::Slider::new(&mut self.s.acc_zoom, 0.6..=1.6).show_value(false));
                        ui.label("Spacing");
                        ui.add_sized(Vec2::new(110.0, 20.0), egui::Slider::new(&mut self.s.acc_spread, 0.7..=1.6).show_value(false));
                        if ui.button("Reset").on_hover_text("Back to how it was at the start").clicked() {
                            self.s.acc_zoom = 1.0;
                            self.s.acc_spread = 1.0;
                            self.s.acc_dx = 0.0;
                            self.s.acc_dy = 0.0;
                        }
                        if ui.add(egui::Button::new(RichText::new("Done").strong()).fill(YOURS)).on_hover_text("Keep these settings").clicked() {
                            self.acc.as_mut().unwrap().edit = false;
                        }
                    });
                });
            }).response.rect;
        }
        // laying out: pinch sizes the buttons, a drag moves them, a scroll changes the spacing;
        // nothing plays
        if self.acc.as_ref().is_some_and(|a| a.edit) {
            let (zoom, scroll) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta.y));
            if (zoom - 1.0).abs() > 0.001 {
                self.s.acc_zoom = (self.s.acc_zoom * zoom).clamp(0.6, 1.6);
            }
            let a = self.acc.as_mut().unwrap();
            if fingers.len() == 1 && area.contains(fingers[0]) && !bar_rect.contains(fingers[0]) {
                // a drag: from where this finger was last frame (not from where the pointer was
                // before it pressed)
                if let Some(last) = a.edit_last {
                    let d = fingers[0] - last;
                    self.s.acc_dx = (self.s.acc_dx + d.x / area.width()).clamp(-0.4, 0.4);
                    self.s.acc_dy = (self.s.acc_dy + d.y / area.height()).clamp(-0.4, 0.4);
                }
                a.edit_last = Some(fingers[0]);
            } else {
                a.edit_last = None;
            }
            if scroll.abs() > 0.0 && ui.rect_contains_pointer(area) {
                self.s.acc_spread = (self.s.acc_spread * (1.0 + scroll * 0.002)).clamp(0.7, 1.6);
            }
            fingers.clear();
        }
        // bellows shake: fingers holding buttons and moving up and down make a quick bellows
        // reversal at every turn (a dip in the air, the accordion's tremolo); the bellows end up
        // going the way they were, so the push/pull notes don't change
        if self.s.acc_shake {
            let held = self.acc.as_ref().is_some_and(|a| !a.mouse.is_empty());
            let a = self.acc.as_mut().unwrap();
            if held && !fingers.is_empty() {
                let y = fingers.iter().map(|f| f.y).sum::<f32>() / fingers.len() as f32;
                let at = *a.shake_at.get_or_insert(y);
                let moved = y - at;
                let dir = if moved > 9.0 { 1 } else if moved < -9.0 { -1 } else { 0 };
                if dir != 0 {
                    if dir != a.shake_dir && a.shake_dir != 0 {
                        let _ = self.tx.send(Cmd::Acc(AccMsg::Bellows(!push)));
                        let _ = self.tx.send(Cmd::Acc(AccMsg::Bellows(push)));
                    }
                    a.shake_dir = dir;
                    a.shake_at = Some(y);
                } else if (dir == 0) && ((a.shake_dir > 0 && y > at) || (a.shake_dir < 0 && y < at)) {
                    // still going the same way: follow it, so the turn is measured from the far end
                    a.shake_at = Some(y);
                }
            } else {
                a.shake_at = None;
                a.shake_dir = 0;
            }
        }
        let (hint_now, hint_next) = self.acc_hints();
        let live: Vec<u8> = (0..128u8).filter(|k| self.held[0][*k as usize] > 0).collect();
        let (bisonoric, strad, nregs, cur_reg) = {
            let i = self.acc_inst();
            (i.kind == Kind::Diatonic, matches!(i.bass, Bass::Stradella), i.registers.len(), self.s.acc_reg.min(i.registers.len() - 1))
        };
        let cap_col = card_hi();
        let dead_col = card_bg();
        let ink = fg();
        let key_rect = |x: f32, row_y: f32, w: f32, h: f32| {
            let ry = if row_y >= 0.9 { row_y - shift } else { row_y } - yoff;
            // a button keeps its size; wider keys (the bellows bar, the edge keys) stretch with the spread
            let ub = u * bz;
            let ww = w * ub + (w - 1.0).max(0.0) * (ux - ub) - ub * 0.08;
            let cx = ox + (x + w / 2.0) * ux;
            // a button keeps its size in a taller row, centred in it
            Rect::from_min_size(Pos2::new(cx - ww / 2.0, oy + ry * uy + (h * uy - h * ub) / 2.0), Vec2::new(ww, h * ub - ub * 0.08))
        };
        let round = self.s.acc_round;
        // finish: the box's own colours, or one of the wood finishes (after Italian cherry boxes)
        let finish = if round { self.s.acc_finish } else { 0 };
        let mut look = self.acc_inst().look;
        match finish {
            1 => {
                // cherry, mother-of-pearl and black pearl buttons, dark brown bellows
                look.body = [0xa4, 0x5e, 0x36];
                look.body2 = [0x9a, 0x55, 0x30];
                look.button = [0xf3, 0xf1, 0xec];
                look.accent = [0x5e, 0x30, 0x18];
                look.bellows = [0x4a, 0x2c, 0x1e];
            }
            2 => {
                // cherry, chrome buttons in red rings, tan bellows with a brown diamond
                look.body = [0xa8, 0x66, 0x3a];
                look.body2 = [0x9e, 0x5c, 0x33];
                look.button = [0xc4, 0xc8, 0xcc];
                look.accent = [0x5a, 0x30, 0x18];
                look.bellows = [0xbc, 0x92, 0x52];
            }
            _ => {}
        }
        let dead = |r: Rect, label: &str| {
            if !round {
                p.rect_filled(r, u * 0.12, dead_col);
            }
            if !label.is_empty() && !round {
                p.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(u * 0.17), text_dim());
            }
        };
        // a button: round with a shadow and a sheen on the accordion look, a key cap otherwise
        // style: 0 plain, 1 white pearl, 2 black pearl, 3 chrome in a red ring, 4 cream in a red ring
        let cap_s = |r: Rect, fill: Color32, style: u8| {
            if round {
                let rad = r.width().min(r.height()) * 0.47;
                let c = r.center();
                p.circle_filled(c + Vec2::new(0.0, rad * 0.1), rad, Color32::from_black_alpha(110));
                match style {
                    1 | 2 => {
                        // pearl: a soft base with drifting milky bands
                        let base = if style == 1 { fill } else { Color32::from_rgb(0x28, 0x28, 0x2e) };
                        p.circle_filled(c, rad, base);
                        let seed = (c.x * 0.37 + c.y * 0.61) as i32;
                        for k in 0..4 {
                            let a = (seed + k * 47) as f32 * 0.7;
                            let off = Vec2::new(a.cos(), a.sin()) * rad * 0.32;
                            let tint = if style == 1 {
                                [Color32::from_rgba_unmultiplied(200, 220, 255, 30), Color32::from_rgba_unmultiplied(255, 220, 230, 28), Color32::from_rgba_unmultiplied(220, 255, 230, 24), Color32::from_rgba_unmultiplied(255, 255, 255, 60)][k as usize]
                            } else {
                                [Color32::from_rgba_unmultiplied(150, 150, 165, 40), Color32::from_rgba_unmultiplied(90, 90, 105, 60), Color32::from_rgba_unmultiplied(190, 190, 200, 28), Color32::from_rgba_unmultiplied(120, 120, 135, 45)][k as usize]
                            };
                            p.circle_filled(c + off, rad * (0.45 - k as f32 * 0.06), tint);
                        }
                        p.circle_stroke(c, rad, Stroke::new(1.2_f32, Color32::from_black_alpha(90)));
                        p.circle_filled(c - Vec2::new(rad * 0.3, rad * 0.35), rad * 0.2, Color32::from_white_alpha(if style == 1 { 70 } else { 45 }));
                    }
                    3 | 4 => {
                        // a red bushing ring, then a chrome dome (or a cream cap)
                        p.circle_filled(c, rad, Color32::from_rgb(0xc4, 0x1e, 0x1a));
                        let inner = rad * 0.89;
                        if style == 3 {
                            p.circle_filled(c, inner, Color32::from_rgb(0x8a, 0x8e, 0x94));
                            p.circle_filled(c - Vec2::new(inner * 0.06, inner * 0.08), inner * 0.82, fill);
                            p.circle_filled(c - Vec2::new(inner * 0.1, inner * 0.12), inner * 0.55, Color32::from_rgb(0xe8, 0xea, 0xee));
                            p.circle_filled(c - Vec2::new(inner * 0.32, inner * 0.36), inner * 0.18, Color32::from_white_alpha(200));
                        } else {
                            p.circle_filled(c, inner, fill);
                            p.circle_filled(c - Vec2::new(inner * 0.3, inner * 0.35), inner * 0.22, Color32::from_white_alpha(60));
                        }
                        p.circle_stroke(c, rad, Stroke::new(1.0_f32, Color32::from_black_alpha(120)));
                    }
                    _ => {
                        p.circle_filled(c, rad, fill);
                        p.circle_stroke(c, rad, Stroke::new(1.2_f32, Color32::from_black_alpha(90)));
                        p.circle_filled(c - Vec2::new(rad * 0.3, rad * 0.35), rad * 0.22, Color32::from_white_alpha(28));
                    }
                }
            } else {
                p.rect_filled(r, u * 0.12, fill);
            }
        };
        let _cap = |r: Rect, fill: Color32| cap_s(r, fill, 0);
        let ring = |r: Rect, grow: f32, w: f32, col: Color32| {
            if round {
                p.circle_stroke(r.center(), r.width().min(r.height()) * 0.47 + grow, Stroke::new(w, col));
            } else {
                p.rect_stroke(r.expand(grow), u * 0.15, Stroke::new(w, col), egui::StrokeKind::Outside);
            }
        };
        // where the labels sit on a button: big note, the other-direction note, the computer key
        let spots = |kr: Rect| -> (Pos2, Pos2, Pos2, Align2, Align2) {
            if round {
                (kr.center() - Vec2::new(0.0, u * 0.02), kr.center() + Vec2::new(0.0, u * 0.27), kr.center() - Vec2::new(0.0, u * 0.3), Align2::CENTER_CENTER, Align2::CENTER_CENTER)
            } else {
                (kr.center() + Vec2::new(0.0, u * 0.04), kr.right_top() + Vec2::new(-u * 0.1, u * 0.12), kr.left_bottom() + Vec2::new(u * 0.1, -u * 0.12), Align2::RIGHT_CENTER, Align2::LEFT_CENTER)
            }
        };
        if round {
            // the cases: treble board behind the treble rows, bass board behind the Z row
            let nrows = self.acc_inst().rows.len();
            let (top_y, left_x) = if nrows >= 3 { (0.86, 0.9) } else { (1.86, 1.4) };
            let treble = Rect::from_min_max(Pos2::new(ox + left_x * ux, oy + (top_y - shift - yoff) * uy), Pos2::new(ox + 13.6 * ux, oy + (3.96 - shift - yoff) * uy));
            p.rect_filled(treble, u * 0.25, rgb(look.body));
            p.rect_stroke(treble, u * 0.25, Stroke::new(3.0_f32, rgb(look.accent)), egui::StrokeKind::Inside);
            let bass = Rect::from_min_max(Pos2::new(ox + 2.08 * ux, oy + (3.92 - shift - yoff) * uy), Pos2::new(ox + 12.28 * ux, oy + (4.96 - shift - yoff) * uy));
            p.rect_filled(bass, u * 0.25, rgb(look.body2).linear_multiply(0.85));
            p.rect_stroke(bass, u * 0.25, Stroke::new(3.0_f32, rgb(look.accent)), egui::StrokeKind::Inside);
            if finish > 0 {
                // wood: long wavy grain lines along each case
                for (case, n) in [(treble, 22), (bass, 8)] {
                    let inner = case.shrink(u * 0.12);
                    for k in 0..n {
                        let y0 = inner.top() + inner.height() * (k as f32 + 0.5) / n as f32;
                        let ph = k as f32 * 1.7;
                        let amp = inner.height() / n as f32 * 0.35;
                        let pts: Vec<Pos2> = (0..=40)
                            .map(|j| {
                                let x = inner.left() + inner.width() * j as f32 / 40.0;
                                Pos2::new(x, y0 + amp * ((x / u) * 0.9 + ph).sin() + amp * 0.5 * ((x / u) * 2.3 + ph * 0.7).sin())
                            })
                            .collect();
                        let a = if k % 3 == 0 { 34 } else { 18 };
                        p.add(egui::Shape::line(pts, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(60, 25, 8, a))));
                    }
                }
            }
        }
        // helper keys (Esc, Tab, Shift, Ctrl) say what they do here
        let fy = 0.0;
        if !self.pocket_now {
            dead(key_rect(0.0, fy, 1.0, 0.75), "Esc\nexit");
        }
        let mut presses: Vec<Held> = Vec::new();
        let mut reg_click: Option<usize> = pocket_reg;
        // F-row: registers (Pocket has them in its header)
        for n in 0..if self.pocket_now { 0 } else { 12 } {
            let x = 1.4 + n as f32 + (n / 4) as f32 * 0.35;
            let r = key_rect(x, fy, 1.0, 0.75);
            if n >= nregs {
                dead(r, "");
                continue;
            }
            let on = n == cur_reg;
            p.rect_filled(r, u * 0.12, if on { Color32::from_rgb(0xf4, 0xee, 0xe0) } else { cap_col });
            let rr = self.acc_inst().registers[n];
            let c = Pos2::new(r.center().x, r.top() + r.height() * 0.42);
            let ink2 = if on { Color32::BLACK } else { ink };
            let cr = r.height() * 0.26;
            p.circle_stroke(c, cr, Stroke::new(1.2_f32, ink2));
            for rank in rr.ranks {
                let d = match rank {
                    crate::reed::Rank::H => Vec2::new(0.0, -cr * 0.6),
                    crate::reed::Rank::M => Vec2::ZERO,
                    crate::reed::Rank::MFlat => Vec2::new(-cr * 0.5, 0.0),
                    crate::reed::Rank::MSharp => Vec2::new(cr * 0.5, 0.0),
                    crate::reed::Rank::L => Vec2::new(0.0, cr * 0.6),
                };
                p.circle_filled(c + d, (cr * 0.2).max(1.5), ink2);
            }
            let short = rr.name.split(" · ").next().unwrap_or(rr.name);
            p.text(Pos2::new(r.center().x, r.bottom() - r.height() * 0.14), Align2::CENTER_CENTER, format!("F{} {}", n + 1, short), FontId::proportional((u * 0.15).max(9.0)), ink2);
            if fingers.iter().any(|f| r.contains(*f)) {
                reg_click = Some(n);
            }
        }
        // rows: numbers, Q, A, Z — with the keyboard's real stagger
        let rows_y = [0.95, 1.95, 2.95, 3.95];
        dead(key_rect(0.0, rows_y[0], 1.0, 1.0), "`\ndrone");
        dead(key_rect(13.0, rows_y[0], 2.0, 1.0), "");
        dead(key_rect(0.0, rows_y[1], 1.5, 1.0), "Tab\nnext\nregister");
        dead(key_rect(13.5, rows_y[1], 1.5, 1.0), "");
        dead(key_rect(0.0, rows_y[2], 1.75, 1.0), "");
        dead(key_rect(12.75, rows_y[2], 2.25, 1.0), "");
        dead(key_rect(0.0, rows_y[3], 2.25, 1.0), if strad { "Shift\ncounterbass\n/ minor" } else { "" });
        dead(key_rect(12.25, rows_y[3], 2.75, 1.0), "");
        dead(key_rect(0.0, 4.95, 1.4, 1.0), if strad { "Ctrl\n7th\n(+Shift dim)" } else { "" });
        let held_now: Vec<Held> = {
            let a = self.acc.as_ref().unwrap();
            a.down.values().copied().chain(a.mouse.iter().copied()).collect()
        };
        // treble rows
        {
            let inst = self.acc_inst();
            let row_x = [1.75, 1.5, 1.0];
            let row_y = [rows_y[2], rows_y[1], rows_y[0]];
            for (r, row) in inst.rows.iter().enumerate().take(3) {
                let home = if bisonoric { row.get(2).map(|b| b.push).unwrap_or(0) } else { 0 };
                for (i, b) in row.iter().enumerate() {
                    let Some(k) = acc::treble_key(inst, r, i) else { continue };
                    let kr = key_rect(row_x[r] + i as f32, row_y[r], 1.0, 1.0);
                    let held = held_now.contains(&Held::Treble { r, i });
                    let sharp = !bisonoric && is_black(b.push);
                    let fill = if held {
                        dir_col
                    } else if sharp {
                        Color32::from_rgb(0x1a, 0x1a, 0x1e)
                    } else {
                        Color32::from_rgb(0xf2, 0xee, 0xe4)
                    };
                    let fill = if round && !held && !sharp { rgb(look.button) } else { fill };
                    let style = match (finish, held) {
                        (_, true) | (0, _) => 0,
                        (1, _) => if sharp { 2 } else { 1 },
                        _ => 3,
                    };
                    let fill = if style == 3 { rgb(look.button) } else { fill };
                    cap_s(kr, fill, style);
                    let ink3 = if held || !sharp { Color32::from_rgb(0x18, 0x18, 0x18) } else { Color32::WHITE };
                    if bisonoric {
                        let (big, small) = if push { (b.push, b.pull) } else { (b.pull, b.push) };
                        let (m, sm, _, sa, _) = spots(kr);
                        p.text(m, Align2::CENTER_CENTER, spell(big, home, self.s.acc_spell), FontId::proportional(u * if round { 0.36 } else { 0.42 }), ink3);
                        p.text(sm, sa, spell(small, home, self.s.acc_spell), FontId::proportional(u * if round { 0.17 } else { 0.2 }), ink3.linear_multiply(0.5));
                    } else {
                        p.text(spots(kr).0, Align2::CENTER_CENTER, spell(b.push, 0, self.s.acc_spell), FontId::proportional(u * if round { 0.38 } else { 0.42 }), ink3);
                        if b.push % 12 == 0 {
                            ring(kr, -u * 0.06, 2.0, Color32::from_rgb(0xd0, 0x40, 0x40));
                        }
                    }
                    let (_, _, kp, _, ka) = spots(kr);
                    p.text(kp, ka, acc::key_label(k), FontId::monospace(u * if round { 0.13 } else { 0.16 }), ink3.linear_multiply(0.45));
                    if matches!(k, Key::F | Key::J) && !round {
                        p.line_segment([kr.center_bottom() + Vec2::new(-u * 0.12, -u * 0.1), kr.center_bottom() + Vec2::new(u * 0.12, -u * 0.1)], Stroke::new(2.0_f32, ink3.linear_multiply(0.6)));
                    }
                    // hints: song / MIDI notes now (solid ring), next note (dashed)
                    let wants = |n: u8| -> Option<bool> {
                        if b.push == n {
                            Some(true)
                        } else if bisonoric && b.pull == n {
                            Some(false)
                        } else {
                            None
                        }
                    };
                    for &n in hint_now.iter().chain(live.iter()) {
                        if let Some(d) = wants(n) {
                            ring(kr, u * 0.05, 3.0, if d { PUSH_COL } else { PULL_COL });
                        }
                    }
                    if let Some(n) = hint_next {
                        if let Some(d) = wants(n) {
                            let col = if d { PUSH_COL } else { PULL_COL };
                            let e = kr.expand(u * 0.09);
                            if round {
                                let rr = kr.width().min(kr.height()) * 0.47 + u * 0.1;
                                for t in 0..12 {
                                    let a0 = t as f32 / 12.0 * std::f32::consts::TAU;
                                    p.line_segment([kr.center() + Vec2::angled(a0) * rr, kr.center() + Vec2::angled(a0 + 0.28) * rr], Stroke::new(2.5_f32, col));
                                }
                            }
                            for t in 0..(if round { 0 } else { 8 }) {
                                let f0 = t as f32 / 8.0;
                                let f1 = f0 + 0.06;
                                for (a0, a1) in [(e.left_top(), e.right_top()), (e.left_bottom(), e.right_bottom())] {
                                    p.line_segment([a0 + (a1 - a0) * f0, a0 + (a1 - a0) * f1], Stroke::new(2.5_f32, col));
                                }
                            }
                        }
                    }
                    if fingers.iter().any(|f| kr.contains(*f)) {
                        presses.push(Held::Treble { r, i });
                    }
                }
            }
            // unused keys on the number row for 2-row boxes
            for r in inst.rows.len()..3 {
                let n = if r == 2 { 12 } else { 12 };
                for i in 0..n {
                    dead(key_rect(row_x[r] + i as f32, row_y[r], 1.0, 1.0), "");
                }
            }
        }
        // Z row: the left hand
        {
            let inst = self.acc_inst();
            let center = self.acc.as_ref().unwrap().center;
            for (k_i, key) in acc::ZROW.iter().enumerate() {
                let kr = key_rect(2.25 + k_i as f32, rows_y[3], 1.0, 1.0);
                let Some(h) = self.acc_key_to_held(*key, mods) else {
                    dead(kr, "");
                    continue;
                };
                let held = held_now.iter().any(|x| match (x, &h) {
                    (Held::Strad { col: c1, .. }, Held::Strad { col: c2, .. }) => c1 == c2 && self.acc.as_ref().unwrap().down.get(key).is_some(),
                    _ => *x == h,
                });
                let base = Color32::from_rgb(0xd9, 0xc8, 0xa6);
                let style = match (finish, held) {
                    (_, true) | (0, _) => 0,
                    (1, _) => 1,
                    _ => 4,
                };
                let bass_fill = if finish == 2 { Color32::from_rgb(0xf0, 0xe6, 0xcc) } else if round { rgb(look.button) } else { base };
                cap_s(kr, if held { dir_col } else { bass_fill }, style);
                let ink3 = Color32::from_rgb(0x18, 0x18, 0x18);
                let lab = |s: acc::BassSnd| match s {
                    acc::BassSnd::Note(pc) => acc::NAMES[pc as usize].to_string(),
                    acc::BassSnd::Major(pc) => format!("{} maj", acc::NAMES[pc as usize]),
                    acc::BassSnd::Minor(pc) => format!("{} min", acc::NAMES[pc as usize]),
                };
                match (h, &inst.bass) {
                    (Held::DiaBass { r, i }, Bass::Diatonic(rows)) => {
                        let (pu, pl) = rows[r][i];
                        let (big, small) = if push { (pu, pl) } else { (pl, pu) };
                        let (m, sm, _, sa, _) = spots(kr);
                        p.text(m, Align2::CENTER_CENTER, lab(big), FontId::proportional(u * if matches!(big, acc::BassSnd::Note(_)) { 0.38 } else { 0.24 }), ink3);
                        p.text(sm, sa, lab(small), FontId::proportional(u * if round { 0.14 } else { 0.18 }), ink3.linear_multiply(0.5));
                    }
                    (Held::Strad { col, row }, _) => {
                        let (m, sm, _, sa, _) = spots(kr);
                        p.text(m, Align2::CENTER_CENTER, acc::stradella_label(col, row), FontId::proportional(u * if row <= 1 { 0.38 } else { 0.24 }), ink3);
                        p.text(sm, sa, acc::STRADELLA_ROWS[row].to_lowercase(), FontId::proportional(u * 0.13), ink3.linear_multiply(0.5));
                    }
                    _ => {}
                }
                let (_, _, kp, _, ka) = spots(kr);
                p.text(kp, ka, acc::key_label(*key), FontId::monospace(u * if round { 0.13 } else { 0.16 }), ink3.linear_multiply(0.45));
                if fingers.iter().any(|f| kr.contains(*f)) {
                    presses.push(h);
                }
            }
            if strad && !round {
                let r = key_rect(12.25, rows_y[3], 2.75, 1.0);
                p.text(r.center(), Align2::CENTER_CENTER, format!("← → move basses\n(centre {})", acc::NAMES[center as usize]), FontId::proportional(u * 0.15), text_dim());
            }
        }
        // the space bar is the bellows (on a box that plays the same note either way, a chromatic,
        // there's no push and pull to show or to work: no bar)
        let mut bellows_touched = false;
        if bisonoric {
            let r = key_rect(3.6, 4.95, 7.2, 1.0);
            bellows_touched = fingers.iter().any(|f| r.contains(*f));
            if round {
                // bellows: folds in the case colour, edged in the direction colour
                p.rect_filled(r, u * 0.08, rgb(look.bellows));
                if finish == 2 {
                    // a brown diamond across the folds
                    let c = r.center();
                    let (hw, hh) = (r.width() * 0.36, r.height() * 0.42);
                    p.add(egui::Shape::convex_polygon(vec![Pos2::new(c.x - hw, c.y), Pos2::new(c.x, c.y - hh), Pos2::new(c.x + hw, c.y), Pos2::new(c.x, c.y + hh)], Color32::from_rgb(0x4e, 0x2a, 0x18), Stroke::NONE));
                }
                let folds = 16;
                let crease = if finish == 1 { Color32::from_rgb(0xe8, 0xdc, 0xc4) } else { Color32::WHITE };
                for k in 1..folds {
                    let x = r.left() + r.width() * k as f32 / folds as f32;
                    p.line_segment([Pos2::new(x, r.top()), Pos2::new(x, r.bottom())], Stroke::new(if k % 2 == 0 { 2.0_f32 } else { 1.0_f32 }, mix(rgb(look.bellows), crease, if k % 2 == 0 { 0.35 } else { 0.12 })));
                }
                if finish == 2 {
                    // metal corners at the ends, an inlaid band top and bottom
                    for x in [r.left(), r.right() - u * 0.22] {
                        p.rect_filled(Rect::from_min_size(Pos2::new(x, r.top()), Vec2::new(u * 0.22, r.height())), 2.0, Color32::from_rgb(0xc8, 0xcc, 0xd2));
                    }
                    for y in [r.top() + u * 0.05, r.bottom() - u * 0.09] {
                        let mut x = r.left() + u * 0.25;
                        let mut k = 0;
                        while x < r.right() - u * 0.3 {
                            p.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::new(u * 0.09, u * 0.04)), 0.0, if k % 2 == 0 { Color32::from_rgb(0xf0, 0xe8, 0xd8) } else { Color32::from_rgb(0x5a, 0x2c, 0x18) });
                            x += u * 0.1;
                            k += 1;
                        }
                    }
                }
                p.rect_stroke(r, u * 0.08, Stroke::new(4.0_f32, dir_col), egui::StrokeKind::Inside);
                p.rect_filled(Rect::from_center_size(r.center(), Vec2::new(u * 2.6, u * 0.8)), u * 0.12, dir_col);
            } else {
                p.rect_filled(r, u * 0.14, dir_col);
            }
            p.text(r.center(), Align2::CENTER_CENTER, if push { "◀ PUSH ▶" } else { "◀ PULL ▶" }, FontId::proportional(u * 0.4), Color32::from_rgb(0x10, 0x10, 0x10));
            if round && !self.pocket_now {
                let extra = if strad { "   ·   Shift: counterbass / minor   ·   Ctrl: 7th   ·   both: dim   ·   ← → move basses" } else { "" };
                p.text(r.center_bottom() + Vec2::new(0.0, u * 0.3), Align2::CENTER_CENTER, format!("` drone   ·   Tab: next register   ·   {} + 1…9: register   ·   Esc: leave{extra}", if cfg!(target_os = "macos") { "⌥ Option" } else { "Alt" }), FontId::proportional((u * 0.16).max(11.0)), text_dim());
            }
            let hint = if self.s.acc_space_pull { "hold = pull · let go = push" } else { "hold = push · let go = pull" };
            p.text(r.center_bottom() - Vec2::new(0.0, u * 0.14), Align2::CENTER_CENTER, hint, FontId::proportional(u * 0.14), Color32::from_rgb(0x10, 0x10, 0x10));
        }

        if let Some(n) = reg_click {
            if n != self.s.acc_reg {
                self.s.acc_reg = n;
                let r = self.acc_inst().registers[n];
                let _ = self.tx.send(Cmd::Acc(AccMsg::Register(r)));
            }
        }
        // fingers (or the mouse): on a touch screen, a finger on the bellows bar works it like
        // the space bar (hold = push, or pull if that's how it's set)
        if self.touch_seen && bisonoric {
            let push = bellows_touched != self.s.acc_space_pull;
            self.acc_bellows(push);
        }
        let cur = self.acc.as_ref().unwrap().mouse.clone();
        for h in cur.iter().filter(|h| !presses.contains(h)) {
            self.acc_play(*h, false);
        }
        for h in presses.iter().filter(|h| !cur.contains(h)) {
            self.acc_play(*h, true);
        }
        self.acc.as_mut().unwrap().mouse = presses;
    }
}
