#![cfg_attr(not(feature = "desktop"), allow(dead_code))]
// Noodle — game controllers as instruments. Plug in any wired/USB pad (Xbox, PlayStation, 8BitDo,
// generic) and it plays at once: no drivers, no bridge app, no mapping step, unplug and replug
// whenever. A thread of its own reads the pads (gilrs) and sends notes to the engine directly.
//
//   left stick   push a direction: a note (8 directions = an octave of the key and scale)
//   A B X Y      kick, snare, hat, clap (through the drum machine, so REC records them)
//   d-pad        chords: up I, left IV, right V, down vi
//   LB / RB      octave down / up          LT  sustain      RT (hold)  arpeggiator
//   right stick  up/down the filter, sideways vibrato
//   Start        drums play/stop           Back (−)  stop everything (notes off, arp off)
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use crate::engine::{Cmd, Params};
use crossbeam_channel::Sender;
#[cfg(feature = "desktop")]
use gilrs::{Axis, Button, EventType, Gilrs};
/// (no pads here: a stand-in so the status can still be shown)
#[cfg(not(feature = "desktop"))]
pub type Button = u8;
#[cfg(feature = "desktop")]
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};

/// What the UI tells the pad thread: the key and scale to play in (the XY pad's).
#[derive(Clone)]
pub struct Cfg {
    pub key: u8,
    pub octave: u8,
    pub scale: Vec<u8>,
    pub on: bool,
}

impl Default for Cfg {
    fn default() -> Self {
        Cfg { key: 9, octave: 3, scale: vec![0, 3, 5, 7, 10], on: true }
    }
}

/// What the pad thread shows the UI.
#[derive(Clone, Default)]
pub struct Status {
    /// connected pads' names
    pub pads: Vec<String>,
    /// a pad just plugged in (the UI shows a note and clears it)
    pub hello: Option<String>,
    pub held: Vec<Button>,
    pub lstick: (f32, f32),
    pub rstick: (f32, f32),
    pub lt: f32,
    pub rt: f32,
    pub note: Option<u8>,
    pub octave_shift: i8,
    /// gilrs couldn't start (no controller support on this system)
    pub error: Option<String>,
    /// the last few raw inputs, newest last (the input monitor), and how each pad was identified
    pub log: std::collections::VecDeque<String>,
    pub ids: Vec<String>,
    /// the sticks, triggers and d-pad hat as they read right now
    pub raw: String,
}

pub struct Shared {
    pub cfg: Mutex<Cfg>,
    pub status: Mutex<Status>,
}

#[cfg(feature = "desktop")]
const ALL: [Button; 17] = [
    Button::South, Button::East, Button::West, Button::North, Button::LeftTrigger, Button::RightTrigger, Button::LeftTrigger2, Button::RightTrigger2,
    Button::Select, Button::Start, Button::Mode, Button::LeftThumb, Button::RightThumb, Button::DPadUp, Button::DPadDown, Button::DPadLeft, Button::DPadRight,
];
#[cfg(feature = "desktop")]
const DRUMS: [(Button, u8); 4] = [(Button::South, 36), (Button::East, 38), (Button::West, 42), (Button::North, 39)];

/// The note a stick direction plays: up is the root, then clockwise up the scale; an octave of
/// eight directions (the eighth, up-left, the octave above).
pub fn stick_note(x: f32, y: f32, base: i32, scale: &[u8]) -> u8 {
    // angle clockwise from straight up, 0..1
    let a = (x.atan2(y) / std::f32::consts::TAU).rem_euclid(1.0);
    let sector = ((a * 8.0 + 0.5).floor() as usize) % 8;
    degree(base, scale, sector as i32)
}

/// The nth note up the scale from `base` (wrapping into higher octaves).
fn degree(base: i32, scale: &[u8], n: i32) -> u8 {
    let len = scale.len().max(1) as i32;
    let oct = n.div_euclid(len);
    let d = scale.get(n.rem_euclid(len) as usize).copied().unwrap_or(0) as i32;
    (base + oct * 12 + d).clamp(0, 127) as u8
}

/// A chord on scale degree `n`: the degree, a third and a fifth up the scale.
fn chord(base: i32, scale: &[u8], n: i32) -> [u8; 3] {
    // in a pentatonic scale "every other note" isn't a third: use the major/minor scale's
    let s: &[u8] = if scale.len() == 7 { scale } else if scale.contains(&3) { &[0, 2, 3, 5, 7, 8, 10] } else { &[0, 2, 4, 5, 7, 9, 11] };
    [degree(base, s, n), degree(base, s, n + 2), degree(base, s, n + 4)]
}

/// No game-controller library on this platform (yet): the settings stay, nothing reads pads.
#[cfg(not(feature = "desktop"))]
pub fn start(_tx: Sender<Cmd>, _p: Arc<Params>) -> Arc<Shared> {
    Arc::new(Shared { cfg: Mutex::new(Cfg::default()), status: Mutex::new(Status::default()) })
}

#[cfg(feature = "desktop")]
pub fn start(tx: Sender<Cmd>, p: Arc<Params>) -> Arc<Shared> {
    let shared = Arc::new(Shared { cfg: Mutex::new(Cfg::default()), status: Mutex::new(Status::default()) });
    let sh = shared.clone();
    std::thread::Builder::new()
        .name("gamepads".into())
        .spawn(move || run(tx, p, sh))
        .ok();
    shared
}

#[cfg(feature = "desktop")]
/// What the player is doing with the pad right now (read from its state, not from events).
#[derive(Clone, Copy, Default, PartialEq)]
struct Held {
    btn: [bool; ALL.len()],
    l: (f32, f32),
    r: (f32, f32),
    lt: f32,
    rt: f32,
}

#[cfg(feature = "desktop")]
fn idx(b: Button) -> usize {
    ALL.iter().position(|x| *x == b).unwrap_or(0)
}

#[cfg(feature = "desktop")]
/// Read the pad's state as it is now. The d-pad counts whether the pad reports it as buttons or
/// as a hat (an axis); a trigger whether it reports a value or only pressed / not.
fn read(gp: &gilrs::Gamepad) -> Held {
    let mut h = Held::default();
    for (i, b) in ALL.iter().enumerate() {
        h.btn[i] = gp.is_pressed(*b);
    }
    let (hx, hy) = (gp.value(Axis::DPadX), gp.value(Axis::DPadY));
    h.btn[idx(Button::DPadLeft)] |= hx < -0.5;
    h.btn[idx(Button::DPadRight)] |= hx > 0.5;
    h.btn[idx(Button::DPadUp)] |= hy > 0.5;
    h.btn[idx(Button::DPadDown)] |= hy < -0.5;
    h.l = (gp.value(Axis::LeftStickX), gp.value(Axis::LeftStickY));
    h.r = (gp.value(Axis::RightStickX), gp.value(Axis::RightStickY));
    let trig = |b: Button| gp.button_data(b).map(|d| d.value()).unwrap_or(0.0).max(if gp.is_pressed(b) { 1.0 } else { 0.0 });
    h.lt = trig(Button::LeftTrigger2);
    h.rt = trig(Button::RightTrigger2);
    h
}

#[cfg(feature = "desktop")]
/// What comes out of a step: MIDI to play, or "stop everything".
#[derive(Debug, PartialEq, Clone, Copy)]
enum Out {
    Midi([u8; 3]),
    Panic,
}

#[cfg(feature = "desktop")]
/// The pad's brain: given what's held right now, what to play. Kept apart from the reading so the
/// rules can be tested without a controller.
#[derive(Default)]
struct Brain {
    note: Option<u8>,
    chord_on: Option<[u8; 3]>,
    drums_down: [bool; 4],
    sustain: bool,
    arp_was: Option<bool>,
    saved_cut: Option<f32>,
    oct: i8,
    prev: Held,
    rested: [bool; 6],
    /// who's holding each key (the stick, a chord): it sounds while anyone is
    held_by: Vec<u8>,
}

#[cfg(feature = "desktop")]
impl Brain {
    fn key_on(&mut self, k: u8, v: u8, out: &mut Vec<Out>) {
        if self.held_by.len() < 128 {
            self.held_by = vec![0; 128];
        }
        let c = &mut self.held_by[k as usize & 127];
        if *c == 0 {
            out.push(Out::Midi([0x90, k, v]));
        }
        *c = c.saturating_add(1);
    }

    fn key_off(&mut self, k: u8, out: &mut Vec<Out>) {
        if self.held_by.len() < 128 {
            return;
        }
        let c = &mut self.held_by[k as usize & 127];
        if *c == 1 {
            out.push(Out::Midi([0x80, k, 0]));
        }
        *c = c.saturating_sub(1);
    }

    /// Let go of everything the pad is holding.
    fn release_all(&mut self, out: &mut Vec<Out>, p: &Params) {
        self.note = None;
        self.chord_on = None;
        for k in 0..self.held_by.len() {
            if self.held_by[k] > 0 {
                self.held_by[k] = 0;
                out.push(Out::Midi([0x80, k as u8, 0]));
            }
        }
        for (i, d) in DRUMS.iter().enumerate() {
            if self.drums_down[i] {
                out.push(Out::Midi([0x89, d.1, 0]));
                self.drums_down[i] = false;
            }
        }
        if self.sustain {
            self.sustain = false;
            out.push(Out::Midi([0xB0, 64, 0]));
        }
        if let Some(w) = self.arp_was.take() {
            p.arp_on.store(w, Relaxed);
        }
        if let Some(c) = self.saved_cut.take() {
            p.cutoff.set(c);
        }
    }

    /// A new pad (or the same one plugged back in): nothing has been seen at rest yet.
    fn reset(&mut self, out: &mut Vec<Out>, p: &Params) {
        self.release_all(out, p);
        self.prev = Held::default();
        self.rested = [false; 6];
    }

    fn step(&mut self, mut h: Held, cfg: &Cfg, p: &Params) -> Vec<Out> {
        let mut out = Vec::new();
        // a stick or trigger only counts once it's been seen at rest: a pad that reports one as
        // pushed while nobody's touching it must not set off notes
        for (i, v) in [h.l.0, h.l.1, h.r.0, h.r.1].into_iter().enumerate() {
            if v.abs() < 0.2 {
                self.rested[i] = true;
            }
        }
        if h.lt < 0.1 {
            self.rested[4] = true;
        }
        if h.rt < 0.1 {
            self.rested[5] = true;
        }
        let r = self.rested;
        if !r[0] {
            h.l.0 = 0.0;
        }
        if !r[1] {
            h.l.1 = 0.0;
        }
        if !r[2] {
            h.r.0 = 0.0;
        }
        if !r[3] {
            h.r.1 = 0.0;
        }
        if !r[4] {
            h.lt = 0.0;
        }
        if !r[5] {
            h.rt = 0.0;
        }
        let prev = self.prev;
        let down = |b: Button| h.btn[idx(b)] && !prev.btn[idx(b)];
        let up = |b: Button| !h.btn[idx(b)] && prev.btn[idx(b)];
        if down(Button::Select) {
            // stop everything: an easy button to hit, so it only ever makes things quieter
            self.release_all(&mut out, p);
            out.push(Out::Panic);
            p.arp_on.store(false, Relaxed);
            self.prev = h;
            return out;
        }
        if down(Button::LeftTrigger) {
            self.oct = (self.oct - 1).max(-3);
        }
        if down(Button::RightTrigger) {
            self.oct = (self.oct + 1).min(3);
        }
        let base = 12 * (cfg.octave as i32 + 1) + cfg.key as i32 + 12 * self.oct as i32;
        // drums: down plays, up lets go
        for (i, (b, n)) in DRUMS.iter().enumerate() {
            if down(*b) {
                out.push(Out::Midi([0x99, *n, 110]));
                self.drums_down[i] = true;
            } else if up(*b) && self.drums_down[i] {
                out.push(Out::Midi([0x89, *n, 0]));
                self.drums_down[i] = false;
            }
        }
        // d-pad chords: the newest press wins; the chord stops when no direction is held
        for (b, n) in [(Button::DPadUp, 0), (Button::DPadLeft, 3), (Button::DPadRight, 4), (Button::DPadDown, 5)] {
            if down(b) {
                // from one chord to the next: a note the two share keeps sounding (struck twice and
                // let go once, it would ring for ever), the rest change
                let c = chord(base - 12, &cfg.scale, n);
                let old = self.chord_on.replace(c);
                for k in c {
                    self.key_on(k, 96, &mut out);
                }
                for k in old.into_iter().flatten() {
                    self.key_off(k, &mut out);
                }
            }
        }
        let any_dpad = [Button::DPadUp, Button::DPadLeft, Button::DPadRight, Button::DPadDown].iter().any(|b| h.btn[idx(*b)]);
        if !any_dpad {
            if let Some(c) = self.chord_on.take() {
                for k in c {
                    self.key_off(k, &mut out);
                }
            }
        }
        if down(Button::Start) {
            let on = !p.drums_on.load(Relaxed);
            p.drums_on.store(on, Relaxed);
        }
        // triggers: LT sustains, RT (held) turns the arpeggiator on
        let sus = h.lt > 0.35;
        if sus != self.sustain {
            self.sustain = sus;
            out.push(Out::Midi([0xB0, 64, if sus { 127 } else { 0 }]));
        }
        if h.rt > 0.35 && self.arp_was.is_none() {
            self.arp_was = Some(p.arp_on.load(Relaxed));
            p.arp_on.store(true, Relaxed);
        } else if h.rt < 0.2 {
            if let Some(w) = self.arp_was.take() {
                p.arp_on.store(w, Relaxed);
            }
        }
        // left stick: push past half way to play, back near the middle to stop
        let mag = (h.l.0 * h.l.0 + h.l.1 * h.l.1).sqrt();
        if mag > 0.55 {
            let n = stick_note(h.l.0, h.l.1, base, &cfg.scale);
            if self.note != Some(n) {
                // the new note first, then the old one off: a smooth change
                self.key_on(n, 100, &mut out);
                if let Some(o) = self.note {
                    self.key_off(o, &mut out);
                }
                self.note = Some(n);
            }
        } else if mag < 0.35 {
            if let Some(o) = self.note.take() {
                self.key_off(o, &mut out);
            }
        }
        // right stick: up/down the filter (back where it was when let go), sideways vibrato
        if h.r != prev.r {
            if h.r.1.abs() > 0.15 {
                if self.saved_cut.is_none() {
                    self.saved_cut = Some(p.cutoff.get());
                }
                p.cutoff.set(0.62 + h.r.1 * 0.38);
            } else if let Some(c) = self.saved_cut.take() {
                p.cutoff.set(c);
            }
            out.push(Out::Midi([0xB0, 1, (h.r.0.abs().min(1.0) * 127.0) as u8]));
        }
        self.prev = h;
        out
    }
}

#[cfg(feature = "desktop")]
fn run(tx: Sender<Cmd>, p: Arc<Params>, sh: Arc<Shared>) {
    let mut g = match Gilrs::new() {
        Ok(g) => g,
        Err(gilrs::Error::NotImplemented(g)) => g,
        Err(e) => {
            if let Ok(mut s) = sh.status.lock() {
                s.error = Some(e.to_string());
            }
            return;
        }
    };
    let names = |g: &Gilrs| g.gamepads().map(|(_, gp)| gp.name().to_string()).collect::<Vec<_>>();
    let ids = |g: &Gilrs| g.gamepads().map(|(_, gp)| format!("{} · as \"{}\" · mapping: {:?} · {}", gp.name(), gp.os_name(), gp.mapping_source(), gp.uuid().iter().map(|b| format!("{b:02x}")).collect::<String>())).collect::<Vec<_>>();
    if let Ok(mut s) = sh.status.lock() {
        s.pads = names(&g);
        s.ids = ids(&g);
    }
    let send = |out: Vec<Out>| {
        for o in out {
            let _ = tx.send(match o {
                Out::Midi(m) => Cmd::Midi(m),
                Out::Panic => Cmd::Panic,
            });
        }
    };
    let mut brain = Brain::default();
    let mut active: Option<gilrs::GamepadId> = g.gamepads().next().map(|(id, _)| id);
    let mut was_on = true;
    let mut last_shown = Held::default();
    loop {
        // take in what's happened (it keeps the pads' state current), log the buttons
        while let Some(ev) = g.next_event() {
            let btn_line = match ev.event {
                EventType::ButtonPressed(b, c) => Some(format!("{b:?} pressed  (code {c})")),
                EventType::ButtonReleased(b, c) => Some(format!("{b:?} released  (code {c})")),
                EventType::Connected => Some(format!("connected: {}", g.gamepad(ev.id).name())),
                EventType::Disconnected => Some("disconnected".into()),
                _ => None,
            };
            if let (Some(line), Ok(mut s)) = (btn_line, sh.status.lock()) {
                s.log.push_back(line);
                while s.log.len() > 10 {
                    s.log.pop_front();
                }
            }
            match ev.event {
                EventType::Connected => {
                    active = Some(ev.id);
                    let mut out = Vec::new();
                    brain.reset(&mut out, &p);
                    send(out);
                    if let Ok(mut s) = sh.status.lock() {
                        s.hello = Some(g.gamepad(ev.id).name().to_string());
                        s.pads = names(&g);
                        s.ids = ids(&g);
                    }
                }
                EventType::Disconnected => {
                    if let Ok(mut s) = sh.status.lock() {
                        s.pads = names(&g);
                        s.ids = ids(&g);
                    }
                    if active == Some(ev.id) {
                        let mut out = Vec::new();
                        brain.reset(&mut out, &p);
                        send(out);
                        active = g.gamepads().next().map(|(id, _)| id);
                    }
                }
                EventType::ButtonPressed(..) => active = Some(ev.id),
                _ => {}
            }
        }
        // 250 times a second: what's really held, so nothing can be left stuck
        std::thread::sleep(std::time::Duration::from_millis(4));
        let cfg = sh.cfg.lock().map(|c| c.clone()).unwrap_or_default();
        let Some(id) = active.filter(|id| g.connected_gamepad(*id).is_some()) else { continue };
        if !cfg.on {
            if was_on {
                let mut out = Vec::new();
                brain.release_all(&mut out, &p);
                send(out);
                was_on = false;
            }
            continue;
        }
        was_on = true;
        let h = read(&g.gamepad(id));
        send(brain.step(h, &cfg, &p));
        if h != last_shown {
            last_shown = h;
            if let Ok(mut s) = sh.status.lock() {
                s.held = ALL.iter().copied().filter(|b| h.btn[idx(*b)]).collect();
                s.lstick = brain.prev.l;
                s.rstick = brain.prev.r;
                s.lt = brain.prev.lt;
                s.rt = brain.prev.rt;
                s.note = brain.note;
                s.octave_shift = brain.oct;
                let gp = g.gamepad(id);
                s.raw = format!(
                    "left stick {:+.2} {:+.2} · right stick {:+.2} {:+.2} · LT {:.2} · RT {:.2} · d-pad hat {:+.0} {:+.0}",
                    gp.value(Axis::LeftStickX),
                    gp.value(Axis::LeftStickY),
                    gp.value(Axis::RightStickX),
                    gp.value(Axis::RightStickY),
                    gp.button_data(Button::LeftTrigger2).map(|d| d.value()).unwrap_or(0.0),
                    gp.button_data(Button::RightTrigger2).map(|d| d.value()).unwrap_or(0.0),
                    gp.value(Axis::DPadX),
                    gp.value(Axis::DPadY)
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stick_directions_walk_up_the_scale() {
        let s = [0u8, 2, 4, 5, 7, 9, 11];
        // up: the root; right: three steps (an E from C); down: G; up-left: the octave
        assert_eq!(stick_note(0.0, 1.0, 60, &s), 60);
        assert_eq!(stick_note(1.0, 0.0, 60, &s), 64);
        assert_eq!(stick_note(0.0, -1.0, 60, &s), 67);
        assert_eq!(stick_note(-0.7, 0.7, 60, &s), 72);
        // a pentatonic scale wraps into the next octave
        assert_eq!(stick_note(-0.7, 0.7, 57, &[0, 3, 5, 7, 10]), 57 + 12 + 5);
    }

    #[test]
    fn chords_are_triads_in_the_key() {
        // C major: I = C E G, IV = F A C, V = G B D, vi = A C E
        let s = [0u8, 2, 4, 5, 7, 9, 11];
        assert_eq!(chord(48, &s, 0), [48, 52, 55]);
        assert_eq!(chord(48, &s, 3), [53, 57, 60]);
        assert_eq!(chord(48, &s, 4), [55, 59, 62]);
        assert_eq!(chord(48, &s, 5), [57, 60, 64]);
    }

    fn held(btns: &[Button]) -> Held {
        let mut h = Held::default();
        for b in btns {
            h.btn[idx(*b)] = true;
        }
        h
    }

    fn offs_balance(outs: &[Out]) -> i32 {
        // every note on is matched by an off
        let mut n = 0;
        for o in outs {
            if let Out::Midi([st, _, v]) = o {
                match st & 0xF0 {
                    0x90 if *v > 0 => n += 1,
                    0x80 => n -= 1,
                    _ => {}
                }
            }
        }
        n
    }

    #[test]
    fn nothing_is_left_sounding() {
        let p = Params::new();
        let cfg = Cfg { key: 0, octave: 3, scale: vec![0, 2, 4, 5, 7, 9, 11], on: true };
        let mut b = Brain::default();
        let mut all = Vec::new();
        let rest = Held::default();
        all.extend(b.step(rest, &cfg, &p));
        // drums: press and release each face button
        for x in [Button::South, Button::East, Button::West, Button::North] {
            all.extend(b.step(held(&[x]), &cfg, &p));
            all.extend(b.step(rest, &cfg, &p));
        }
        // d-pad: up, slide to right without letting go, let go
        all.extend(b.step(held(&[Button::DPadUp]), &cfg, &p));
        all.extend(b.step(held(&[Button::DPadUp, Button::DPadRight]), &cfg, &p));
        all.extend(b.step(held(&[Button::DPadRight]), &cfg, &p));
        all.extend(b.step(rest, &cfg, &p));
        // stick: push up, sweep round, let go
        for (x, y) in [(0.0, 1.0), (0.7, 0.7), (1.0, 0.0), (0.0, -1.0), (0.1, 0.1)] {
            all.extend(b.step(Held { l: (x, y), ..rest }, &cfg, &p));
        }
        assert_eq!(offs_balance(&all), 0, "{all:?}");
        assert!(b.note.is_none() && b.chord_on.is_none());
        // the stick played up the scale: C, then D (up-right), E (right) … and G (down)
        let ons: Vec<u8> = all.iter().filter_map(|o| if let Out::Midi([0x90, n, v]) = o { (*v == 100).then_some(*n) } else { None }).collect();
        assert_eq!(ons, vec![48, 50, 52, 55]);
    }

    #[test]
    fn a_note_held_by_the_stick_and_a_chord_sounds_once() {
        let p = Params::new();
        let cfg = Cfg { key: 0, octave: 3, scale: vec![0, 2, 4, 5, 7, 9, 11], on: true };
        let mut b = Brain::default();
        let rest = Held::default();
        let mut all = b.step(rest, &cfg, &p);
        // chord I (C E G, an octave down) and the stick on G (down), then the chord let go first
        all.extend(b.step(Held { l: (0.0, -1.0), ..held(&[Button::DPadUp]) }, &cfg, &p));
        all.extend(b.step(Held { l: (0.0, -1.0), ..rest }, &cfg, &p));
        all.extend(b.step(rest, &cfg, &p));
        assert_eq!(offs_balance(&all), 0, "{all:?}");
        // the ledger itself: held twice, one note on; let go twice, one note off — on the second
        let mut out = Vec::new();
        b.key_on(55, 100, &mut out);
        b.key_on(55, 96, &mut out);
        assert_eq!(out, vec![Out::Midi([0x90, 55, 100])]);
        b.key_off(55, &mut out);
        assert_eq!(out.len(), 1);
        b.key_off(55, &mut out);
        assert_eq!(out.last(), Some(&Out::Midi([0x80, 55, 0])));
    }

    #[test]
    fn back_stops_everything() {
        let p = Params::new();
        let cfg = Cfg::default();
        let mut b = Brain::default();
        let rest = Held::default();
        let mut all = b.step(rest, &cfg, &p);
        all.extend(b.step(Held { l: (0.0, 1.0), lt: 1.0, ..held(&[Button::DPadUp, Button::South]) }, &cfg, &p));
        let stop = b.step(Held { l: (0.0, 1.0), lt: 1.0, ..held(&[Button::DPadUp, Button::South, Button::Select]) }, &cfg, &p);
        assert!(stop.contains(&Out::Panic));
        all.extend(stop);
        assert_eq!(offs_balance(&all), 0);
        assert!(!b.sustain);
    }

    #[test]
    fn a_trigger_or_stick_pushed_at_rest_does_nothing() {
        // a pad whose trigger and stick read pressed from the start, untouched
        let p = Params::new();
        let cfg = Cfg::default();
        let mut b = Brain::default();
        for _ in 0..50 {
            let out = b.step(Held { l: (0.0, 1.0), lt: 0.45, rt: 0.6, ..Held::default() }, &cfg, &p);
            assert!(out.is_empty(), "{out:?}");
        }
        assert!(!p.arp_on.load(Relaxed));
    }
}
