// Noodle — the Wi-Fi link: Noodle on a phone plays Noodle on your computer.
//
// Plain UDP on the local network, port 21928:
//   phone → broadcast  "NOODLE?"              who's there?
//   computer → phone   "NOODLE! <name>"       me (only while "Let phones play" is on)
//   phone → computer   "NM" + 3 MIDI bytes    a note, a pedal, a bend
// The computer plays what arrives like any keyboard's notes.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

#![allow(dead_code)]

use crate::engine::Cmd;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const PORT: u16 = 21928;

/// Where MIDI out goes: "" nothing, "dev:<name>" a device, "net:<ip:port>|<name>" Noodle on a computer.
static OUT_TO: Mutex<String> = Mutex::new(String::new());

pub fn set_out_to(s: &str) {
    *OUT_TO.lock().unwrap() = s.to_string();
}

pub fn out_to() -> String {
    OUT_TO.lock().unwrap().clone()
}

/// The computer's side: is it letting phones play, and who played last (and when).
pub static LISTEN: AtomicBool = AtomicBool::new(true);
static HEARD: Mutex<Option<(Instant, String)>> = Mutex::new(None);
static SERVE_ERR: Mutex<String> = Mutex::new(String::new());

/// A phone playing in the last few seconds: its address.
pub fn heard_recently() -> Option<String> {
    HEARD.lock().unwrap().as_ref().filter(|(t, _)| t.elapsed() < Duration::from_secs(8)).map(|(_, who)| who.clone())
}

pub fn serve_error() -> String {
    SERVE_ERR.lock().unwrap().clone()
}

fn host_name() -> String {
    for v in ["COMPUTERNAME", "HOSTNAME"] {
        if let Ok(h) = std::env::var(v) {
            if !h.trim().is_empty() {
                return h.trim().to_string();
            }
        }
    }
    if let Ok(h) = std::fs::read_to_string("/etc/hostname") {
        if !h.trim().is_empty() {
            return h.trim().to_string();
        }
    }
    if let Ok(o) = std::process::Command::new("hostname").output() {
        let h = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if !h.is_empty() {
            return h;
        }
    }
    "Noodle".into()
}

/// The computer: answer phones looking for Noodle, and play what they send.
pub fn serve(tx: crossbeam_channel::Sender<Cmd>) {
    std::thread::Builder::new()
        .name("noodle-link".into())
        .spawn(move || {
            let sock = match UdpSocket::bind(("0.0.0.0", PORT)) {
                Ok(s) => s,
                Err(e) => {
                    *SERVE_ERR.lock().unwrap() = format!("Phones can't reach this Noodle: port {PORT} is busy ({e}). Is another Noodle open?");
                    return;
                }
            };
            let me = format!("NOODLE! {}", host_name());
            let mut buf = [0u8; 64];
            while let Ok((n, from)) = sock.recv_from(&mut buf) {
                if !LISTEN.load(Relaxed) {
                    continue;
                }
                let msg = &buf[..n];
                if msg == b"NOODLE?" {
                    let _ = sock.send_to(me.as_bytes(), from);
                } else if n >= 5 && &msg[..2] == b"NM" {
                    // a few messages may come in one packet
                    for m in msg[2..].chunks_exact(3) {
                        if m[0] & 0x80 != 0 && m[1] < 0x80 && m[2] < 0x80 {
                            let _ = tx.try_send(Cmd::Midi([m[0], m[1], m[2]]));
                        }
                    }
                    *HEARD.lock().unwrap() = Some((Instant::now(), from.ip().to_string()));
                }
            }
        })
        .expect("spawn link thread");
}

/// The phone: Noodles found on the network (name, address), and whether it's still looking.
static FOUND: Mutex<Vec<(String, SocketAddr)>> = Mutex::new(Vec::new());
static LOOKING: AtomicBool = AtomicBool::new(false);

pub fn found() -> Vec<(String, SocketAddr)> {
    FOUND.lock().unwrap().clone()
}

pub fn looking() -> bool {
    LOOKING.load(Relaxed)
}

/// Ask the network who's running Noodle; answers collect in `found()` over ~2 seconds.
pub fn discover() {
    if LOOKING.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(|| {
        let res = (|| -> std::io::Result<Vec<(String, SocketAddr)>> {
            let sock = UdpSocket::bind("0.0.0.0:0")?;
            sock.set_broadcast(true)?;
            sock.set_read_timeout(Some(Duration::from_millis(200)))?;
            let mut out: Vec<(String, SocketAddr)> = Vec::new();
            let start = Instant::now();
            let mut sent = 0;
            let mut buf = [0u8; 256];
            while start.elapsed() < Duration::from_millis(2200) {
                // three asks, in case one is lost on busy Wi-Fi
                if sent < 3 && start.elapsed() >= Duration::from_millis(sent * 600) {
                    let _ = sock.send_to(b"NOODLE?", ("255.255.255.255", PORT));
                    sent += 1;
                }
                if let Ok((n, from)) = sock.recv_from(&mut buf) {
                    if let Some(name) = buf[..n].strip_prefix(b"NOODLE! ") {
                        let name = String::from_utf8_lossy(name).to_string();
                        if !out.iter().any(|(_, a)| *a == from) {
                            out.push((name, from));
                            *FOUND.lock().unwrap() = out.clone();
                        }
                    }
                }
            }
            Ok(out)
        })();
        if let Ok(v) = res {
            *FOUND.lock().unwrap() = v;
        }
        LOOKING.store(false, Relaxed);
    });
}

/// Where a "net:" target points, and its name.
pub fn parse_net(to: &str) -> Option<(SocketAddr, &str)> {
    let rest = to.strip_prefix("net:")?;
    let (addr, name) = rest.split_once('|').unwrap_or((rest, ""));
    Some((addr.parse().ok()?, name))
}

/// The phone's MIDI-out thread: everything the engine sends out goes where OUT_TO says.
pub fn run_out(rx: crossbeam_channel::Receiver<[u8; 3]>) {
    std::thread::Builder::new()
        .name("noodle-midi-out".into())
        .spawn(move || {
            let sock = UdpSocket::bind("0.0.0.0:0").ok();
            let mut to = String::new();
            let mut net: Option<SocketAddr> = None;
            while let Ok(m) = rx.recv() {
                let now = out_to();
                if now != to {
                    net = parse_net(&now).map(|(a, _)| a);
                    to = now;
                }
                if let Some(name) = to.strip_prefix("dev:") {
                    crate::platform::midi_send(name, &m);
                } else if let (Some(a), Some(s)) = (net, sock.as_ref()) {
                    let _ = s.send_to(&[b'N', b'M', m[0], m[1], m[2]], a);
                }
            }
        })
        .expect("spawn midi out thread");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_finds_and_plays_the_computer() {
        // the computer's side on its own port here, so a running Noodle doesn't get in the way
        let srv = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = srv.local_addr().unwrap();
        let (tx, rx) = crossbeam_channel::bounded::<Cmd>(16);
        std::thread::spawn(move || {
            let mut buf = [0u8; 64];
            while let Ok((n, from)) = srv.recv_from(&mut buf) {
                if &buf[..n] == b"NOODLE?" {
                    let _ = srv.send_to(b"NOODLE! test", from);
                } else if &buf[..2] == b"NM" {
                    let _ = tx.send(Cmd::Midi([buf[2], buf[3], buf[4]]));
                }
            }
        });
        set_out_to(&format!("net:{addr}|test"));
        assert_eq!(parse_net(&out_to()).unwrap(), (addr, "test"));
        let (otx, orx) = crossbeam_channel::bounded::<[u8; 3]>(16);
        run_out(orx);
        otx.send([0x90, 60, 100]).unwrap();
        match rx.recv_timeout(Duration::from_secs(2)).unwrap() {
            Cmd::Midi(m) => assert_eq!(m, [0x90, 60, 100]),
            _ => panic!("not MIDI"),
        }
        set_out_to("");
    }
}
