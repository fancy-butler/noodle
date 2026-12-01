// Noodle — audio output via cpal (ALSA/PipeWire/JACK on Linux, WASAPI on Windows).
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// The engine lives behind a mutex that only the audio callback normally touches
// (try_lock, never blocks). A watchdog thread checks that the sound card is
// actually pulling audio; if it stalls or never starts, the watchdog drives the
// engine itself in real time so MIDI, visuals and the controller panel keep
// working — you just don't hear anything — and it says so on screen.

use crate::engine::{Engine, Params};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CHUNK: usize = 2048;

pub type SharedEngine = Arc<Mutex<Engine>>;

pub struct Audio {
    pub _stream: cpal::Stream,
    pub sample_rate: u32,
    pub device: String,
}

pub fn default_rate() -> u32 {
    cpal::default_host()
        .default_output_device()
        .and_then(|d| d.default_output_config().ok())
        .map(|c| c.sample_rate().0)
        .unwrap_or(48000)
}

/// Open an output and prove it keeps running (the callback keeps firing).
/// On Linux we try PipeWire / Pulse directly before ALSA's "default", and for
/// each device a small low-latency buffer first, then the device's default.
/// The rate PipeWire's graph is running at right now (forced rate first), so
/// Noodle can match it and never make PipeWire reclock the sound card.
pub fn pipewire_rate() -> Option<u32> {
    let out = std::process::Command::new("pw-metadata").args(["-n", "settings", "0"]).output().ok()?;
    parse_pw_rate(&String::from_utf8_lossy(&out.stdout))
}

fn parse_pw_rate(text: &str) -> Option<u32> {
    let get = |key: &str| -> Option<u32> {
        text.lines().find(|l| l.contains(&format!("key:'{key}'"))).and_then(|l| l.split("value:'").nth(1)).and_then(|v| v.split('\'').next()).and_then(|v| v.parse().ok())
    };
    get("clock.force-rate").filter(|r| *r > 0).or_else(|| get("clock.rate")).filter(|r| (8000..=384_000).contains(r))
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_pipewire_rate() {
        let t = "Found \"settings\" metadata 31\nupdate: id:0 key:'log.level' value:'2' type:''\nupdate: id:0 key:'clock.rate' value:'48000' type:''\nupdate: id:0 key:'clock.force-rate' value:'0' type:''\n";
        assert_eq!(super::parse_pw_rate(t), Some(48000));
        let forced = t.replace("force-rate' value:'0'", "force-rate' value:'44100'");
        assert_eq!(super::parse_pw_rate(&forced), Some(44100));
        assert_eq!(super::parse_pw_rate(""), None);
    }
}

/// `frames` = 0: use the buffer the system is already running (never change it).
pub fn start(engine: SharedEngine, p: Arc<Params>, frames: u32) -> Result<Audio, String> {
    // Leave PipeWire's quantum alone unless the user asked for a specific buffer:
    // a quantum change applies to every app and can make PipeWire reopen the card.
    if frames > 0 {
        std::env::set_var("PIPEWIRE_LATENCY", format!("{frames}/48000"));
    } else {
        std::env::remove_var("PIPEWIRE_LATENCY");
    }
    std::env::set_var("PIPEWIRE_PROPS", "{ media.role = Music application.name = Noodle node.description = Noodle }");
    let graph_rate = if cfg!(target_os = "linux") { pipewire_rate() } else { None };
    if let Some(r) = graph_rate {
        eprintln!("noodle: PipeWire runs at {r} Hz; matching it");
    }
    let host = cpal::default_host();
    eprintln!("noodle: audio host = {:?}", host.id());
    let mut candidates: Vec<cpal::Device> = Vec::new();
    if cfg!(target_os = "linux") {
        if let Ok(devs) = host.output_devices() {
            let devs: Vec<cpal::Device> = devs.collect();
            for want in ["pipewire", "pulse"] {
                if let Some(d) = devs.iter().find(|d| d.name().map(|n| n == want).unwrap_or(false)) {
                    candidates.push(d.clone());
                }
            }
        }
    }
    if let Some(d) = host.default_output_device() {
        candidates.push(d);
    }
    if candidates.is_empty() {
        return Err("no audio output device found".into());
    }
    let mut last_err = String::from("audio stream never started");
    for device in candidates {
        let name = device.name().unwrap_or_else(|_| "default".into());
        let sup = match device.default_output_config() {
            Ok(s) => s,
            Err(e) => {
                eprintln!("noodle: audio device {name}: no usable config ({e})");
                last_err = e.to_string();
                continue;
            }
        };
        // on PipeWire, open at the graph's rate so nothing gets reclocked
        let is_pw = name == "pipewire" || name == "pulse";
        let rate = match graph_rate {
            Some(r) if is_pw => r,
            _ => sup.sample_rate().0,
        };
        let fmt = sup.sample_format();
        eprintln!("noodle: trying audio device {name}: {rate} Hz, {} ch, {fmt:?}", sup.channels());
        engine.lock().unwrap_or_else(|x| x.into_inner()).set_sample_rate(rate as f32);
        let small = format!("{frames} frames");
        let sizes: Vec<(&str, cpal::BufferSize)> = if frames > 0 { vec![(small.as_str(), cpal::BufferSize::Fixed(frames)), ("device default", cpal::BufferSize::Default)] } else { vec![("system buffer", cpal::BufferSize::Default)] };
        for (label, size) in sizes {
            let mut cfg: cpal::StreamConfig = sup.config();
            cfg.sample_rate = cpal::SampleRate(rate);
            cfg.buffer_size = size;
            let built = match fmt {
                cpal::SampleFormat::F32 => build::<f32>(&device, &cfg, engine.clone(), p.clone()),
                cpal::SampleFormat::I16 => build::<i16>(&device, &cfg, engine.clone(), p.clone()),
                cpal::SampleFormat::U16 => build::<u16>(&device, &cfg, engine.clone(), p.clone()),
                cpal::SampleFormat::I32 => build::<i32>(&device, &cfg, engine.clone(), p.clone()),
                other => Err(format!("unsupported sample format {other:?}")),
            };
            let stream = match built {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("noodle:   {label}: couldn't open ({e})");
                    last_err = e;
                    continue;
                }
            };
            if let Err(e) = stream.play() {
                eprintln!("noodle:   {label}: couldn't start ({e})");
                last_err = e.to_string();
                continue;
            }
            // proof of life: callbacks must keep coming for most of a second, not just a first burst
            std::thread::sleep(Duration::from_millis(300));
            let a = p.audio_beats.load(Relaxed);
            std::thread::sleep(Duration::from_millis(600));
            let b = p.audio_beats.load(Relaxed);
            // 600 ms of audio at this rate, in callbacks of at most ~4096 frames
            let expected_min = ((rate as f64 * 0.6) / 4096.0).floor().max(2.0) as u64;
            if b.saturating_sub(a) >= expected_min {
                eprintln!("noodle: audio running on {name} ({label}, {} callbacks in 0.6 s)", b - a);
                return Ok(Audio { _stream: stream, sample_rate: rate, device: name });
            }
            eprintln!("noodle:   {label}: stream started but stalled ({} callbacks in 0.6 s)", b - a);
            last_err = format!("{name} stalled");
            drop(stream);
        }
    }
    Err(last_err)
}

/// Keeps the engine ticking whenever the sound card isn't (no device, stalled
/// stream, device unplugged). Sets `p.audio_ok` for the UI.
pub fn spawn_watchdog(engine: SharedEngine, p: Arc<Params>, rate: u32) {
    std::thread::Builder::new()
        .name("noodle-watchdog".into())
        .spawn(move || {
            let n = 256usize;
            let mut l = vec![0.0f32; n];
            let mut r = vec![0.0f32; n];
            let dur = Duration::from_secs_f64(n as f64 / rate as f64);
            let mut last = p.audio_beats.load(Relaxed);
            let mut last_change = Instant::now();
            let mut silent = false;
            let mut next = Instant::now();
            loop {
                let beats = p.audio_beats.load(Relaxed);
                if beats != last {
                    last = beats;
                    last_change = Instant::now();
                    if silent {
                        eprintln!("noodle: audio is back");
                        silent = false;
                    }
                    p.audio_ok.store(true, Relaxed);
                } else if !silent && last_change.elapsed() > Duration::from_millis(400) {
                    eprintln!("noodle: audio isn't running — keeping the engine going silently so the screen still responds");
                    silent = true;
                    p.audio_ok.store(false, Relaxed);
                    next = Instant::now();
                }
                if silent {
                    {
                        let mut e = engine.lock().unwrap_or_else(|x| x.into_inner());
                        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| e.process(&mut l, &mut r))).is_err() {
                            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| e.recover()));
                            p.engine_panics.fetch_add(1, Relaxed);
                        }
                    }
                    engine.clear_poison();
                    next += dur;
                    let now = Instant::now();
                    if next > now {
                        std::thread::sleep(next - now);
                    } else {
                        next = now;
                    }
                } else {
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        })
        .expect("spawn watchdog");
}

fn build<T>(device: &cpal::Device, cfg: &cpal::StreamConfig, engine: SharedEngine, p: Arc<Params>) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = cfg.channels as usize;
    let p_err = p.clone();
    let mut l = vec![0.0f32; CHUNK];
    let mut r = vec![0.0f32; CHUNK];
    device
        .build_output_stream(
            cfg,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                p.audio_beats.fetch_add(1, Relaxed);
                p.audio_frames.store((data.len() / channels.max(1)) as u32, Relaxed);
                let mut e = match engine.try_lock() {
                    Ok(e) => e,
                    // a panic once left the lock poisoned: take it back rather than go silent for good
                    Err(std::sync::TryLockError::Poisoned(g)) => {
                        engine.clear_poison();
                        g.into_inner()
                    }
                    Err(std::sync::TryLockError::WouldBlock) => {
                        for s in data.iter_mut() {
                            *s = T::from_sample(0.0);
                        }
                        return;
                    }
                };
                let frames = data.len() / channels.max(1);
                // a bug in the engine must not take the sound down: catch it, log it (the panic
                // hook writes noodle-errors.log), silence this buffer, reset the notes, carry on
                let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut done = 0;
                    while done < frames {
                        let n = (frames - done).min(CHUNK);
                        e.process(&mut l[..n], &mut r[..n]);
                        for i in 0..n {
                            let base = (done + i) * channels;
                            for c in 0..channels {
                                let v = if c % 2 == 0 { l[i] } else { r[i] };
                                data[base + c] = T::from_sample(v);
                            }
                        }
                        done += n;
                    }
                }));
                if ok.is_err() {
                    for s in data.iter_mut() {
                        *s = T::from_sample(0.0);
                    }
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| e.recover()));
                    p.engine_panics.fetch_add(1, Relaxed);
                }
            },
            move |err| {
                eprintln!("noodle: audio error: {err}");
                p_err.audio_err.store(true, Relaxed);
            },
            None,
        )
        .map_err(|e| e.to_string())
}
