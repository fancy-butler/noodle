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
use gilrs::{Axis, Button, EventType, Gilrs};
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
}

pub struct Shared {
    pub cfg: Mutex<Cfg>,
    pub status: Mutex<Status>,
}

const ALL: [Button; 17] = [
    Button::South, Button::East, Button::West, Button::North, Button::LeftTrigger, Button::RightTrigger, Button::LeftTrigger2, Button::RightTrigger2,
    Button::Select, Button::Start, Button::Mode, Button::LeftThumb, Button::RightThumb, Button::DPadUp, Button::DPadDown, Button::DPadLeft, Button::DPadRight,
];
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

pub fn start(tx: Sender<Cmd>, p: Arc<Params>) -> Arc<Shared> {
    let shared = Arc::new(Shared { cfg: Mutex::new(Cfg::default()), status: Mutex::new(Status::default()) });
    let sh = shared.clone();
    std::thread::Builder::new()
        .name("gamepads".into())
        .spawn(move || run(tx, p, sh))
        .ok();
    shared
}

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
    let midi = |m: [u8; 3]| {
        let _ = tx.send(Cmd::Midi(m));
    };
    let mut note: Option<u8> = None;
    let mut chord_on: Option<[u8; 3]> = None;
    let mut oct: i8 = 0;
    let mut l = (0.0f32, 0.0f32);
    let mut r = (0.0f32, 0.0f32);
    let mut saved_cut: Option<f32> = None;
    let mut arp_was: Option<bool> = None;
    let mut sustain = false;
    // a stick or trigger only counts once it's been seen at rest: a pad that reports one as pushed
    // while nobody's touching it (some modes of some pads do) must not set off notes
    let mut rested = [false; 6];
    loop {
        let Some(ev) = g.next_event_blocking(Some(std::time::Duration::from_millis(100))) else { continue };
        // the input monitor
        let line = match ev.event {
            EventType::ButtonPressed(b, c) => Some(format!("{b:?} pressed  (code {c})")),
            EventType::ButtonReleased(b, c) => Some(format!("{b:?} released  (code {c})")),
            EventType::ButtonChanged(b, v, c) => Some(format!("{b:?} = {v:.2}  (code {c})")),
            EventType::AxisChanged(a, v, c) => Some(format!("{a:?} = {v:+.2}  (code {c})")),
            EventType::Connected => Some(format!("connected: {}", g.gamepad(ev.id).name())),
            EventType::Disconnected => Some("disconnected".into()),
            _ => None,
        };
        if let (Some(line), Ok(mut s)) = (line, sh.status.lock()) {
            // a stick sends a stream: only the newest of a run of the same control is kept
            let key = line.split(' ').next().unwrap_or("").to_string();
            if s.log.back().is_some_and(|l| l.split(' ').next() == Some(key.as_str()) && line.contains('=')) {
                s.log.pop_back();
            }
            s.log.push_back(line);
            while s.log.len() > 14 {
                s.log.pop_front();
            }
        }
        let cfg = sh.cfg.lock().map(|c| c.clone()).unwrap_or_default();
        if !cfg.on {
            continue;
        }
        let base = 12 * (cfg.octave as i32 + 1) + cfg.key as i32 + 12 * oct as i32;
        match ev.event {
            EventType::Connected | EventType::Disconnected => {
                let list = names(&g);
                if let Ok(mut s) = sh.status.lock() {
                    if matches!(ev.event, EventType::Connected) {
                        s.hello = Some(g.gamepad(ev.id).name().to_string());
                    }
                    s.pads = list;
                    s.ids = ids(&g);
                }
                rested = [false; 6];
                if matches!(ev.event, EventType::Disconnected) {
                    // nothing left hanging
                    if let Some(n) = note.take() {
                        midi([0x80, n, 0]);
                    }
                    if let Some(c) = chord_on.take() {
                        for n in c {
                            midi([0x80, n, 0]);
                        }
                    }
                }
            }
            EventType::ButtonPressed(b, _) => {
                if let Some((_, n)) = DRUMS.iter().find(|d| d.0 == b) {
                    midi([0x99, *n, 110]);
                }
                match b {
                    Button::LeftTrigger => oct = (oct - 1).max(-3),
                    Button::RightTrigger => oct = (oct + 1).min(3),
                    Button::DPadUp | Button::DPadLeft | Button::DPadRight | Button::DPadDown => {
                        let n = match b {
                            Button::DPadUp => 0,
                            Button::DPadLeft => 3,
                            Button::DPadRight => 4,
                            _ => 5,
                        };
                        if let Some(c) = chord_on.take() {
                            for k in c {
                                midi([0x80, k, 0]);
                            }
                        }
                        let c = chord(base - 12, &cfg.scale, n);
                        for k in c {
                            midi([0x90, k, 96]);
                        }
                        chord_on = Some(c);
                    }
                    Button::Start => {
                        let on = !p.drums_on.load(Relaxed);
                        p.drums_on.store(on, Relaxed);
                    }
                    Button::Select => {
                        // stop everything: an easy button to hit, so it only ever makes things quieter
                        let _ = tx.send(Cmd::Panic);
                        note = None;
                        chord_on = None;
                        if let Some(w) = arp_was.take() {
                            p.arp_on.store(w, Relaxed);
                        }
                        p.arp_on.store(false, Relaxed);
                        if sustain {
                            sustain = false;
                            midi([0xB0, 64, 0]);
                        }
                    }
                    _ => {}
                }
            }
            EventType::ButtonReleased(b, _) => {
                if let Some((_, n)) = DRUMS.iter().find(|d| d.0 == b) {
                    midi([0x89, *n, 0]);
                }
                if matches!(b, Button::DPadUp | Button::DPadLeft | Button::DPadRight | Button::DPadDown) {
                    if let Some(c) = chord_on.take() {
                        for k in c {
                            midi([0x80, k, 0]);
                        }
                    }
                }
            }
            EventType::ButtonChanged(b, v, _) => match b {
                // the analog triggers: LT sustains, RT (held) turns the arpeggiator on
                Button::LeftTrigger2 => {
                    if v < 0.1 {
                        rested[4] = true;
                    }
                    let on = v > 0.35 && rested[4];
                    if on != sustain {
                        sustain = on;
                        midi([0xB0, 64, if on { 127 } else { 0 }]);
                    }
                    if let Ok(mut s) = sh.status.lock() {
                        s.lt = v;
                    }
                }
                Button::RightTrigger2 => {
                    if v < 0.1 {
                        rested[5] = true;
                    }
                    if v > 0.35 && rested[5] && arp_was.is_none() {
                        arp_was = Some(p.arp_on.load(Relaxed));
                        p.arp_on.store(true, Relaxed);
                    } else if v < 0.2 {
                        if let Some(w) = arp_was.take() {
                            p.arp_on.store(w, Relaxed);
                        }
                    }
                    if let Ok(mut s) = sh.status.lock() {
                        s.rt = v;
                    }
                }
                _ => {}
            },
            EventType::AxisChanged(a, v, _) => {
                let i = match a {
                    Axis::LeftStickX => 0,
                    Axis::LeftStickY => 1,
                    Axis::RightStickX => 2,
                    Axis::RightStickY => 3,
                    _ => 9,
                };
                if i < 4 && v.abs() < 0.2 {
                    rested[i] = true;
                }
                // not seen at rest yet: as if centred
                let v = if i < 4 && !rested[i] { 0.0 } else { v };
                match a {
                    Axis::LeftStickX => l.0 = v,
                    Axis::LeftStickY => l.1 = v,
                    Axis::RightStickX => r.0 = v,
                    Axis::RightStickY => r.1 = v,
                    _ => {}
                }
                if matches!(a, Axis::LeftStickX | Axis::LeftStickY) {
                    // push past half way to play; back near the middle to stop
                    let mag = (l.0 * l.0 + l.1 * l.1).sqrt();
                    if mag > 0.55 {
                        let n = stick_note(l.0, l.1, base, &cfg.scale);
                        if note != Some(n) {
                            // the new note first, then the old one off: a smooth change
                            midi([0x90, n, 100]);
                            if let Some(o) = note {
                                midi([0x80, o, 0]);
                            }
                            note = Some(n);
                        }
                    } else if mag < 0.35 {
                        if let Some(o) = note.take() {
                            midi([0x80, o, 0]);
                        }
                    }
                }
                if matches!(a, Axis::RightStickX | Axis::RightStickY) {
                    // up/down the filter (back where it was when the stick's let go), sideways vibrato
                    if r.1.abs() > 0.15 {
                        if saved_cut.is_none() {
                            saved_cut = Some(p.cutoff.get());
                        }
                        p.cutoff.set(0.62 + r.1 * 0.38);
                    } else if let Some(c) = saved_cut.take() {
                        p.cutoff.set(c);
                    }
                    midi([0xB0, 1, (r.0.abs().min(1.0) * 127.0) as u8]);
                }
            }
            _ => {}
        }
        if let Ok(mut s) = sh.status.lock() {
            let gp = g.gamepad(ev.id);
            s.held = ALL.iter().copied().filter(|b| gp.is_pressed(*b)).collect();
            s.lstick = l;
            s.rstick = r;
            s.note = note;
            s.octave_shift = oct;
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
}
