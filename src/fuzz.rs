// Noodle — shake the engine: thousands of random things a player does at once (the arpeggiator
// in every mode, XY-pad legato, drums in odd meters, pad recording, kit and sound changes, the
// tape, the tracker, odd audio block sizes) — and the engine must never panic.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

#[cfg(test)]
mod tests {
    use crate::engine::{Cmd, Engine, Params, UiEvt, DRUM_SLOTS};
    use std::sync::atomic::Ordering::Relaxed;
    use std::sync::Arc;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n.max(1)
        }
        fn f(&mut self) -> f32 {
            (self.next() % 10_000) as f32 / 10_000.0
        }
    }

    fn run(seed: u64, steps: usize) {
        let p = Arc::new(Params::new());
        let (tx, rx) = crossbeam_channel::bounded::<Cmd>(1 << 16);
        let (utx, urx) = crossbeam_channel::bounded::<UiEvt>(1 << 16);
        let mut eng = Engine::new(p.clone(), rx, utx, 48000.0, 8192);
        if let Some(sf) = ["/tmp/gu/GU.sf2", "/usr/share/sounds/sf2/TimGM6mb.sf2", "/usr/share/sounds/sf2/FluidR3_GM.sf2"].iter().find(|f| std::path::Path::new(f).exists()) {
            let l = crate::sounds::load_soundfont(std::path::Path::new(sf), 48000).unwrap();
            tx.send(Cmd::Synths(l.synths)).unwrap();
        } else {
            return;
        }
        let mut r = Rng(seed | 1);
        let mut held: Vec<u8> = Vec::new();
        let mut xy: Option<u8> = None;
        let (mut l, mut rr) = (vec![0.0f32; 8192], vec![0.0f32; 8192]);
        let mut worst = (0.0f64, 0usize);
        // a practice recording to throw around too
        let prac = {
            let n = 48000 * 3;
            let l: Vec<f32> = (0..n).map(|i| (i as f32 * 0.03).sin() * 0.3).collect();
            Arc::new(crate::stretch::Track::new(l.clone(), l, 44100.0, 48000.0, "fuzz".into()))
        };
        for step in 0..steps {
            if r.below(40) == 0 {
                use crate::engine::Prac;
                let m = match r.below(7) {
                    0 => Prac::Load(prac.clone()),
                    1 => Prac::Play(r.below(3) != 0),
                    2 => Prac::Seek(r.f() as f64 * 4.0 - 0.5),
                    3 => Prac::Speed(0.1 + r.f() * 2.2),
                    4 => Prac::Loop(Some((r.f() as f64 * 3.0, r.f() as f64 * 3.5))),
                    5 => Prac::Loop(None),
                    _ => Prac::Unload,
                };
                let _ = tx.send(Cmd::Practice(m));
            }
            match r.below(30) {
                0 => {
                    // a sound: analog / chip / FM / SoundFont
                    let banks = crate::analog::BANKS;
                    let inst = match r.below(4) {
                        0 => {
                            let b = &banks[r.below(banks.len() as u64) as usize];
                            Some(Arc::new(crate::native::InstDef::Analog(b[r.below(b.len() as u64) as usize])))
                        }
                        1 => Some(Arc::new(crate::native::InstDef::Chip(crate::chip::PATCHES[r.below(crate::chip::PATCHES.len() as u64) as usize]))),
                        2 => {
                            let f = crate::fm::patches();
                            f.get(r.below(f.len() as u64) as usize).map(|x| Arc::new(crate::native::InstDef::Fm(x.patch.clone(), x.gain)))
                        }
                        _ => None,
                    };
                    let _ = tx.send(Cmd::Program { layer: r.below(4) == 0, bank: 0, prog: r.below(128) as i32, inst });
                }
                1 => {
                    let kit = match r.below(4) {
                        0 => None,
                        1 => Some(Arc::new(crate::native::InstDef::ChipDrums(r.below(6) as usize))),
                        _ => Some(Arc::new(crate::native::InstDef::TrDrums(r.below(crate::tr::MODELS.len() as u64) as usize))),
                    };
                    let _ = tx.send(Cmd::DrumInst(kit));
                }
                2 => p.arp_on.store(r.below(3) != 0, Relaxed),
                3 => {
                    p.arp_mode.store(r.below(5) as u8, Relaxed);
                    p.arp_rate.store(r.below(8) as u8, Relaxed);
                    p.arp_oct.store(1 + r.below(4) as u8, Relaxed);
                    p.arp_latch.store(r.below(3) == 0, Relaxed);
                    p.arp_notes.store(r.below(3) as u8, Relaxed);
                    p.arp_gate.set(r.f());
                }
                4 => p.drums_on.store(r.below(4) != 0, Relaxed),
                5 => {
                    // a drum slot: random pattern, length, grid
                    let s = r.below(DRUM_SLOTS as u64) as usize;
                    for row in 0..crate::engine::DRUM_ROWS {
                        p.drum_bank[s][row].store(r.next() as u16, Relaxed);
                    }
                    p.drum_bank_len[s].store(1 + r.below(16) as u8, Relaxed);
                    p.drum_eighth[s].store(r.below(2) == 0, Relaxed);
                    p.drum_accent[s].store(r.next() as u16, Relaxed);
                    p.drum_queue.store(s as u8, Relaxed);
                }
                6 => p.bpm.set(40.0 + r.f() * 220.0),
                7 => p.swing.set(r.f()),
                8 => p.cutoff.set(r.f()),
                9 => p.tape_on.store(r.below(2) == 0, Relaxed),
                10 => {
                    for i in 0..5 {
                        p.tape[i].set(r.f());
                    }
                    p.tape_drums.store(r.below(2) == 0, Relaxed);
                    p.drum_filter.set(r.f());
                }
                11 => p.drum_rec.store(r.below(2) == 0, Relaxed),
                12 => p.drum_fill.store(true, Relaxed),
                13 => p.scale_mask.store(r.next() as u16 & 0xFFF, Relaxed),
                14 => {
                    let _ = tx.send(Cmd::Tracker(crate::tracker::Msg::Song(Arc::new(crate::tracker::demo()))));
                    let _ = tx.send(Cmd::Tracker(if r.below(2) == 0 { crate::tracker::Msg::Play { order: r.below(4) as usize, row: 0, one: r.below(2) == 0 } } else { crate::tracker::Msg::Stop }));
                }
                15 => {
                    let _ = tx.send(Cmd::Midi([0x99, 35 + r.below(25) as u8, r.below(128) as u8]));
                }
                16 => {
                    let _ = tx.send(Cmd::Midi([0xB0, r.below(128) as u8, r.below(128) as u8]));
                }
                17 => {
                    let v = r.below(16384) as u16;
                    let _ = tx.send(Cmd::Midi([0xE0, (v & 127) as u8, (v >> 7) as u8]));
                }
                18 => {
                    let _ = tx.send(Cmd::Panic);
                    held.clear();
                    xy = None;
                }
                19 => p.mode.store(r.below(3) as u8, Relaxed),
                20 => p.transpose.store(r.below(73) as i32 - 36, Relaxed),
                21..=24 => {
                    // the XY pad: the new note, then the old one off
                    let n = 20 + r.below(100) as u8;
                    let _ = tx.send(Cmd::Midi([0x90, n, 100]));
                    if let Some(o) = xy.replace(n) {
                        let _ = tx.send(Cmd::Midi([0x80, o, 0]));
                    }
                }
                25 => {
                    if let Some(o) = xy.take() {
                        let _ = tx.send(Cmd::Midi([0x80, o, 0]));
                    }
                }
                26 | 27 => {
                    let n = r.below(128) as u8;
                    let _ = tx.send(Cmd::Midi([0x90, n, 1 + r.below(127) as u8]));
                    held.push(n);
                }
                _ => {
                    if !held.is_empty() {
                        let i = r.below(held.len() as u64) as usize;
                        let n = held.swap_remove(i);
                        let _ = tx.send(Cmd::Midi([0x80, n, 0]));
                    }
                }
            }
            // audio: odd block sizes, as sound cards really ask
            let n = [1usize, 7, 64, 128, 256, 441, 512, 1024, 4096][r.below(9) as usize];
            let t0 = std::time::Instant::now();
            eng.process(&mut l[..n], &mut rr[..n]);
            if n >= 256 {
                let load = t0.elapsed().as_secs_f64() / (n as f64 / 48000.0);
                if load > worst.0 {
                    worst = (load, step);
                }
            }
            for x in l[..n].iter().chain(rr[..n].iter()) {
                assert!(x.is_finite(), "seed {seed} step {step}: not a number in the output");
            }
            while urx.try_recv().is_ok() {}
        }
        // how close the busiest moment came to not keeping up (1.0 = just in time)
        println!("seed {seed:x}: worst block used {:.0}% of its time (step {})", worst.0 * 100.0, worst.1);
    }

    #[test]
    fn the_engine_survives_a_storm() {
        for seed in 1..=6u64 {
            run(seed * 0x9E37_79B9_7F4A_7C15, 6000);
        }
    }

    /// longer: `cargo test --release engine_storm_long -- --ignored`
    #[test]
    #[ignore]
    fn engine_storm_long() {
        for seed in 1..=60u64 {
            run(seed * 0x2545_F491_4F6C_DD1D, 20_000);
        }
    }

    /// Delete the loop while one of its synth notes is sounding: nothing may hang on.
    /// (The synth patches are Noodle's own engines, not SoundFont voices.)
    #[test]
    fn clearing_the_loop_mid_note_leaves_silence() {
        for cmd in [Cmd::LoopClear, Cmd::LoopStop, Cmd::LoopUndo] {
            let p = Arc::new(Params::new());
            let (tx, rx) = crossbeam_channel::bounded::<Cmd>(1 << 12);
            let (utx, _urx) = crossbeam_channel::bounded::<UiEvt>(1 << 12);
            let mut eng = Engine::new(p.clone(), rx, utx, 48000.0, 1024);
            let Some(sf) = ["/tmp/gu/GU.sf2", "/usr/share/sounds/sf2/TimGM6mb.sf2"].iter().find(|f| std::path::Path::new(f).exists()) else { return };
            let l = crate::sounds::load_soundfont(std::path::Path::new(sf), 48000).unwrap();
            tx.send(Cmd::Synths(l.synths)).unwrap();
            p.bpm.set(120.0);
            let pad = crate::analog::PATCHES[0];
            tx.send(Cmd::Program { layer: false, bank: 0, prog: 0, inst: Some(Arc::new(crate::native::InstDef::Analog(pad))) }).unwrap();
            let (mut a, mut b) = (vec![0.0f32; 480], vec![0.0f32; 480]);
            let mut run = |eng: &mut Engine, blocks: usize| -> f32 {
                let mut peak = 0.0f32;
                for _ in 0..blocks {
                    a.fill(0.0);
                    b.fill(0.0);
                    eng.process(&mut a, &mut b);
                    peak = a.iter().chain(b.iter()).fold(peak, |m, &x| m.max(x.abs()));
                }
                peak
            };
            run(&mut eng, 10);
            // record a 4-beat loop (2 s at 120): a note held for most of it
            tx.send(Cmd::LoopButton).unwrap();
            run(&mut eng, 5);
            tx.send(Cmd::Midi([0x90, 60, 110])).unwrap();
            run(&mut eng, 150); // 1.5 s
            tx.send(Cmd::Midi([0x80, 60, 0])).unwrap();
            run(&mut eng, 45);
            tx.send(Cmd::LoopButton).unwrap();
            // the loop plays round: its note comes back on, and mid-note, delete
            run(&mut eng, 60);
            let sounding = run(&mut eng, 5);
            assert!(sounding > 0.01, "the loop is playing its note ({sounding})");
            tx.send(cmd).unwrap();
            run(&mut eng, 300); // 3 s for the release to finish
            let tail = run(&mut eng, 50);
            assert!(tail < 1e-3, "a note hung on after the loop was deleted: {tail}");
        }
    }
}

#[cfg(test)]
mod mod_wheel_probe {
    use crate::engine::{Cmd, Engine, Params, UiEvt};
    use std::sync::Arc;

    /// How much the pitch wobbles: spread of zero-crossing periods over a held note.
    fn wobble(cc1_first: Option<u8>) -> f32 {
        wobble2(cc1_first, None)
    }

    fn wobble2(cc1_first: Option<u8>, cc1_after: Option<u8>) -> f32 {
        let sf = "/usr/share/sounds/sf2/FluidR3_GM.sf2";
        if !std::path::Path::new(sf).exists() {
            return -1.0;
        }
        let p = Arc::new(Params::new());
        let (tx, rx) = crossbeam_channel::bounded::<Cmd>(1 << 12);
        let (utx, _urx) = crossbeam_channel::bounded::<UiEvt>(1 << 14);
        let mut eng = Engine::new(p, rx, utx, 48000.0, 1024);
        let (mut a, mut b) = (vec![0.0f32; 480], vec![0.0f32; 480]);
        // launch order: the saved wheel first, then the bank arrives, then the sound
        if let Some(v) = cc1_first {
            tx.send(Cmd::Midi([0xB0, 1, v])).unwrap();
        }
        eng.process(&mut a, &mut b);
        let l = crate::sounds::load_soundfont(std::path::Path::new(sf), 48000).unwrap();
        tx.send(Cmd::Synths(l.synths)).unwrap();
        tx.send(Cmd::Program { layer: false, bank: 0, prog: 0, inst: None }).unwrap();
        if let Some(v) = cc1_after {
            tx.send(Cmd::Midi([0xB0, 1, v])).unwrap();
        }
        eng.process(&mut a, &mut b);
        tx.send(Cmd::Midi([0x90, 57, 100])).unwrap();
        let mut out = Vec::new();
        for _ in 0..150 {
            a.fill(0.0);
            b.fill(0.0);
            eng.process(&mut a, &mut b);
            out.extend_from_slice(&a);
        }
        // low-pass hard (keep the fundamental, 220 Hz), then periods between zero crossings
        let mut y = 0.0f32;
        let mut lp = Vec::with_capacity(out.len());
        for v in &out {
            y += 0.03 * (v - y);
            lp.push(y);
        }
        let mut y2 = 0.0f32;
        let lp: Vec<f32> = lp.iter().map(|v| { y2 += 0.03 * (v - y2); y2 }).collect();
        let x = &lp[14400..];
        let mut last = None;
        let mut per = Vec::new();
        for i in 1..x.len() {
            if x[i - 1] <= 0.0 && x[i] > 0.0 {
                if let Some(l) = last {
                    per.push((i - l) as f32);
                }
                last = Some(i);
            }
        }
        let m = per.iter().sum::<f32>() / per.len().max(1) as f32;
        (per.iter().map(|v| (v - m).powi(2)).sum::<f32>() / per.len().max(1) as f32).sqrt() / m
    }

    #[test]
    #[ignore]
    fn the_saved_mod_wheel_reaches_the_piano() {
        println!("mod 0: {:.4}   mod 127 at launch: {:.4}   mod 127 after the bank: {:.4}", wobble(Some(0)), wobble(Some(127)), wobble2(None, Some(127)));
    }
}

#[cfg(test)]
mod cozy_engine_probe {
    use crate::engine::{Cmd, Engine, Params, UiEvt};
    use std::sync::atomic::Ordering::Relaxed;
    use std::sync::Arc;

    /// RMS and peak of 4 bars of cozy groove: drums only, or keys only, through the real engine.
    fn run(drums: bool, dv: f32, df: f32) -> (f32, f32, f32) {
        let p = Arc::new(Params::new());
        let (tx, rx) = crossbeam_channel::bounded::<Cmd>(1 << 12);
        let (utx, _urx) = crossbeam_channel::bounded::<UiEvt>(1 << 14);
        let mut eng = Engine::new(p.clone(), rx, utx, 48000.0, 1024);
        let sf = std::env::var("COZY_SF").unwrap_or("/usr/share/sounds/sf2/FluidR3_GM.sf2".into());
        let l = crate::sounds::load_soundfont(std::path::Path::new(&sf), 48000).unwrap();
        tx.send(Cmd::Synths(l.synths)).unwrap();
        let chord = crate::analog::LOFI.iter().find(|x| x.name == "Jazzy chord (min 9)").unwrap();
        tx.send(Cmd::Program { layer: false, bank: 0, prog: 0, inst: Some(Arc::new(crate::native::InstDef::Analog(*chord))) }).unwrap();
        // COZY_KIT=path.sfz: the recorded kit; else the dusty synth kit cozy plays until that's downloaded
        let kit = match std::env::var("COZY_KIT") {
            Ok(k) => crate::native::InstDef::Sampler(Arc::new(crate::sampler::load(std::path::Path::new(&k)).unwrap())),
            Err(_) => crate::native::InstDef::TrDrums(3),
        };
        tx.send(Cmd::DrumInst(Some(Arc::new(kit)))).unwrap();
        p.bpm.set(78.0);
        p.swing.set(0.5);
        p.reverb.set(0.3);
        let (_, rows, len) = crate::drums::PATTERNS.iter().find(|x| x.0 == "Boom bap (lazy)").unwrap();
        for (r, v) in rows.iter().enumerate() {
            p.drum_bank[0][r].store(*v, Relaxed);
        }
        p.drum_bank_len[0].store(*len, Relaxed);
        p.drum_vol.set(dv);
        p.drum_filter.set(df);
        p.tape_on.store(true, Relaxed);
        p.tape_drums.store(true, Relaxed);
        let k = crate::lofi::cozy(0.6);
        for (i, v) in [k.wow, k.noise * 0.0, k.crunch, k.warmth, k.pump].iter().enumerate() {
            p.tape[i].set(*v);
        }
        let (mut a, mut b) = (vec![0.0f32; 480], vec![0.0f32; 480]);
        eng.process(&mut a, &mut b);
        if drums {
            p.drums_on.store(true, Relaxed);
        }
        // COZY_MIX: the keys under the drums too (to listen to); never when measuring the drums alone
        if !drums || std::env::var("COZY_MIX").is_ok() {
            tx.send(Cmd::Midi([0x90, 57, 90])).unwrap();
        }
        let mut out = Vec::new();
        for _ in 0..(12.3 * 100.0) as usize {
            a.fill(0.0);
            b.fill(0.0);
            eng.process(&mut a, &mut b);
            out.extend(a.iter().zip(&b).map(|(x, y)| 0.5 * (x + y)));
        }
        let x = &out[48000..];
        if drums {
            if let Ok(f) = std::env::var("COZY_WAV") {
                let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
                let mut w = hound::WavWriter::create(f, spec).unwrap();
                for v in x {
                    w.write_sample((v * 3.0).clamp(-1.0, 1.0).mul_add(32767.0, 0.0) as i16).unwrap();
                }
                w.finalize().unwrap();
            }
        }
        let rms = (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let mut hp = 0.0f32;
        let mut prev = 0.0f32;
        // above 1 kHz: where a drum's crack and a saturator's grit live
        let c = (-std::f32::consts::TAU * 1000.0 / 48000.0).exp();
        let hf = (x.iter().map(|v| { hp = c * (hp + v - prev); prev = *v; hp * hp }).sum::<f32>() / x.len() as f32).sqrt();
        (rms, peak, (hf / rms).powi(2) * 100.0)
    }

    #[test]
    #[ignore]
    fn cozy_in_the_engine() {
        if !std::path::Path::new("/usr/share/sounds/sf2/FluidR3_GM.sf2").exists() && std::env::var("COZY_SF").is_err() {
            return;
        }
        let (kr, kp, _) = run(false, 0.55, 0.5);
        println!("keys: rms {kr:.4} peak {kp:.3}");
        let args: Vec<(f32, f32)> = std::env::var("COZY").ok().map(|v| v.split(';').map(|t| { let mut q = t.split(','); (q.next().unwrap().parse().unwrap(), q.next().unwrap().parse().unwrap()) }).collect()).unwrap_or(vec![(0.55, 0.5)]);
        for (dv, df) in args {
            let (dr, dp, h) = run(true, dv, df);
            println!("drum_vol {dv} filter {df}: drums {:+.1} dB vs keys, hits {:+.1} dB over keys' level, {h:.1}% above 1 kHz, crest {:.1} dB", 20.0 * (dr / kr).log10(), 20.0 * (dp / kr).log10(), 20.0 * (dp / dr).log10());
        }
    }
}

#[cfg(test)]
mod groove_probe {
    use crate::engine::{Cmd, Engine, Params, UiEvt, MIX_BASS};
    use std::sync::atomic::Ordering::Relaxed;
    use std::sync::Arc;

    /// Four bars of drums + the bass sequencer (+ a held pad pumped by the kick) through the real
    /// engine. Returns the mono mix; GROOVE_WAV=path writes it.
    fn run(bass: bool, mute_bass: bool, pump: f32, pad: bool) -> Vec<f32> {
        let p = Arc::new(Params::new());
        let (tx, rx) = crossbeam_channel::bounded::<Cmd>(1 << 12);
        let (utx, _urx) = crossbeam_channel::bounded::<UiEvt>(1 << 14);
        let mut eng = Engine::new(p.clone(), rx, utx, 48000.0, 1024);
        let l = crate::sounds::load_soundfont(std::path::Path::new("/usr/share/sounds/sf2/FluidR3_GM.sf2"), 48000).unwrap();
        tx.send(Cmd::Synths(l.synths)).unwrap();
        let padp = crate::analog::PATCHES.iter().find(|x| x.name == "Juno pad").unwrap();
        tx.send(Cmd::Program { layer: false, bank: 0, prog: 0, inst: Some(Arc::new(crate::native::InstDef::Analog(*padp))) }).unwrap();
        p.bpm.set(124.0);
        let (_, rows, len) = *crate::drums::PATTERNS.iter().find(|x| x.0 == "Four on the floor").unwrap();
        for (r, v) in rows.iter().enumerate() {
            p.drum_bank[0][r].store(*v, Relaxed);
        }
        p.drum_bank_len[0].store(len, Relaxed);
        let s = crate::settings::Settings::default();
        for i in 0..16 {
            p.bass_steps[i].store(s.bass_steps[i].pack(), Relaxed);
        }
        p.bass_on.store(bass, Relaxed);
        p.pump.set(pump);
        if mute_bass {
            p.mix_mute.store(MIX_BASS, Relaxed);
        }
        let (mut a, mut b) = (vec![0.0f32; 480], vec![0.0f32; 480]);
        eng.process(&mut a, &mut b);
        p.drums_on.store(true, Relaxed);
        if pad {
            for k in [48, 55, 63] {
                tx.send(Cmd::Midi([0x90, k, 80])).unwrap();
            }
        }
        let mut out = Vec::new();
        for _ in 0..(8.0 * 100.0) as usize {
            a.fill(0.0);
            b.fill(0.0);
            eng.process(&mut a, &mut b);
            out.extend(a.iter().zip(&b).map(|(x, y)| 0.5 * (x + y)));
        }
        if let Ok(f) = std::env::var("GROOVE_WAV") {
            if bass && pad && !mute_bass {
                let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
                let mut w = hound::WavWriter::create(f, spec).unwrap();
                for v in &out {
                    w.write_sample((v * 1.4).clamp(-1.0, 1.0).mul_add(32767.0, 0.0) as i16).unwrap();
                }
            }
        }
        out
    }

    /// Energy below ~150 Hz (a crude one-pole low-pass), where the bass lives.
    fn low(x: &[f32]) -> f32 {
        let mut s = 0.0f32;
        let mut acc = 0.0f64;
        for v in x {
            s += (v - s) * 0.02;
            acc += (s * s) as f64;
        }
        (acc / x.len() as f64).sqrt() as f32
    }

    #[test]
    #[ignore]
    fn bass_plays_mutes_and_pumps() {
        let with = run(true, false, 0.0, false);
        let without = run(false, false, 0.0, false);
        let muted = run(true, true, 0.0, false);
        let (lw, lo, lm) = (low(&with), low(&without), low(&muted));
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        eprintln!("rms: bass {:.4} none {:.4}", rms(&with), rms(&without));
        eprintln!("low end: bass {lw:.4} · none {lo:.4} · muted {lm:.4}");
        assert!(lw > lo * 1.5, "the bass adds low end");
        assert!((lm - lo).abs() < lo * 0.1 + 1e-4, "muted = not there");
        // the pump: the pad's level swings more with it on
        let swing = |x: &[f32]| {
            let blocks: Vec<f32> = x[48000..].chunks(480).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
            let mx = blocks.iter().cloned().fold(0.0, f32::max);
            let mn = blocks.iter().cloned().fold(f32::MAX, f32::min);
            mx / mn.max(1e-6)
        };
        let flat = run(false, false, 0.0, true);
        let pumped = run(false, false, 0.9, true);
        eprintln!("pad swing: {:.2} → {:.2}", swing(&flat), swing(&pumped));
        assert!(swing(&pumped) > swing(&flat) * 1.08, "the pump moves the pad");
        let _ = run(true, false, 0.6, true);
    }
}

#[cfg(test)]
mod pads_probe {
    use crate::engine::{Cmd, Engine, Params, UiEvt};
    use std::sync::atomic::Ordering::Relaxed;
    use std::sync::Arc;

    /// A key in the pad zone plays the pad's chord and lets all of it go; a key outside plays itself.
    #[test]
    fn a_pad_key_plays_its_chord() {
        let p = Arc::new(Params::new());
        let (tx, rx) = crossbeam_channel::bounded::<Cmd>(1 << 12);
        let (utx, urx) = crossbeam_channel::bounded::<UiEvt>(1 << 14);
        let mut eng = Engine::new(p.clone(), rx, utx, 48000.0, 1024);
        p.pads_on.store(true, Relaxed);
        p.pads_zone.store(48, Relaxed);
        for (j, n) in [57u8, 60, 64, 255].iter().enumerate() {
            p.pad_notes[5][j].store(*n, Relaxed); // pad 6 = A (the 6th white key)
        }
        let (mut a, mut b) = (vec![0.0f32; 256], vec![0.0f32; 256]);
        let mut run = |m: [u8; 3]| {
            tx.send(Cmd::Midi(m)).unwrap();
            eng.process(&mut a, &mut b);
            let mut on = vec![];
            let mut pad = None;
            while let Ok(e) = urx.try_recv() {
                match e {
                    UiEvt::Note { key, vel, .. } if vel > 0 => on.push(key),
                    UiEvt::ChordPad(i, s) => pad = Some((i, s)),
                    _ => {}
                }
            }
            on.sort();
            (on, pad)
        };
        let (on, pad) = run([0x90, 57, 100]);
        assert_eq!(pad, Some((5, true)));
        assert!(on.contains(&60) && on.contains(&64), "{on:?}");
        let (_, pad) = run([0x80, 57, 0]);
        assert_eq!(pad, Some((5, false)));
        let (on, pad) = run([0x90, 62, 100]); // D4: outside the zone
        assert_eq!(pad, None);
        assert_eq!(on, vec![62]);
    }
}

#[cfg(test)]
mod bounce_probe {
    use crate::engine::{Cmd, Engine, Params, UiEvt};
    use std::sync::Arc;

    /// The bounce records what comes out, never past the buffer it was given, and comes back.
    #[test]
    fn the_bounce_records_and_comes_back() {
        let p = Arc::new(Params::new());
        let (tx, rx) = crossbeam_channel::bounded::<Cmd>(1 << 12);
        let (utx, urx) = crossbeam_channel::bounded::<UiEvt>(1 << 14);
        let mut eng = Engine::new(p.clone(), rx, utx, 48000.0, 1024);
        // the engine only plays once it has its sounds
        let sf = std::path::Path::new("/usr/share/sounds/sf2/FluidR3_GM.sf2");
        if !sf.exists() {
            return;
        }
        let l = crate::sounds::load_soundfont(sf, 48000).unwrap();
        tx.send(Cmd::Synths(l.synths)).unwrap();
        tx.send(Cmd::Bounce(Some(Vec::with_capacity(48000 * 2)))).unwrap();
        let (mut a, mut b) = (vec![0.0f32; 480], vec![0.0f32; 480]);
        for _ in 0..150 {
            eng.process(&mut a, &mut b);
        }
        tx.send(Cmd::Bounce(None)).unwrap();
        eng.process(&mut a, &mut b);
        let mut got = None;
        while let Ok(e) = urx.try_recv() {
            if let UiEvt::Bounce(v, sr) = e {
                got = Some((v.len(), v.capacity(), sr));
            }
        }
        let (len, cap, sr) = got.expect("the bounce came back");
        assert_eq!(sr, 48000);
        assert_eq!(cap, 48000 * 2, "never reallocated");
        assert_eq!(len, 48000 * 2, "one second, full");
    }
}

#[cfg(test)]
mod jam_probe {
    use crate::engine::{Cmd, Engine, Params, UiEvt};
    use std::sync::atomic::Ordering::Relaxed;
    use std::sync::Arc;

    /// "Wait for me" waits at your first note, and a note heard through the mic lets it go on.
    #[test]
    fn a_heard_note_releases_the_wait() {
        let sf = std::path::Path::new("/usr/share/sounds/sf2/FluidR3_GM.sf2");
        if !sf.exists() {
            return;
        }
        let p = Arc::new(Params::new());
        let (tx, rx) = crossbeam_channel::bounded::<Cmd>(1 << 12);
        let (utx, _urx) = crossbeam_channel::bounded::<UiEvt>(1 << 14);
        let mut eng = Engine::new(p.clone(), rx, utx, 48000.0, 1024);
        let l = crate::sounds::load_soundfont(sf, 48000).unwrap();
        tx.send(Cmd::Synths(l.synths)).unwrap();
        let abc = "X:1\nT:t\nM:4/4\nL:1/4\nK:D\nD E F G|A4|\n";
        let (song, _) = crate::abc::to_song_opts(abc, 0, 0, crate::abc::Opts { feel: false, backing: true, backing_prog: 25, guess: true, drums: true, swing: None, style: 0 }).unwrap();
        tx.send(Cmd::LoadSong(Some(Arc::new(song)))).unwrap();
        p.song_user.store(1, Relaxed);
        p.song_wait.store(true, Relaxed);
        tx.send(Cmd::SongPlay(true)).unwrap();
        let (mut a, mut b) = (vec![0.0f32; 480], vec![0.0f32; 480]);
        for _ in 0..20 {
            eng.process(&mut a, &mut b);
        }
        assert!(p.song_waiting.load(Relaxed), "waiting at the first note");
        let stuck = p.song_pos.get();
        for _ in 0..20 {
            eng.process(&mut a, &mut b);
        }
        assert!((p.song_pos.get() - stuck).abs() < 1e-9, "still waiting without the note");
        tx.send(Cmd::Heard(62)).unwrap(); // the D
        for _ in 0..20 {
            eng.process(&mut a, &mut b);
        }
        assert!(p.song_pos.get() > stuck + 0.05, "the heard D let it go on");
        tx.send(Cmd::Heard(70)).unwrap(); // a wrong note does nothing
    }
}

#[cfg(test)]
mod jam_render {
    use crate::engine::{Cmd, Engine, Params, UiEvt};
    use std::sync::atomic::Ordering::Relaxed;
    use std::sync::Arc;

    /// The Kesh with its worked-out backing, melody on a whistle, to /tmp/jam.wav.
    #[test]
    #[ignore]
    fn render_a_jam() {
        let p = Arc::new(Params::new());
        let (tx, rx) = crossbeam_channel::bounded::<Cmd>(1 << 12);
        let (utx, _urx) = crossbeam_channel::bounded::<UiEvt>(1 << 14);
        let mut eng = Engine::new(p.clone(), rx, utx, 48000.0, 1024);
        let l = crate::sounds::load_soundfont(std::path::Path::new("/usr/share/sounds/sf2/FluidR3_GM.sf2"), 48000).unwrap();
        tx.send(Cmd::Synths(l.synths)).unwrap();
        let abc = std::env::var("JAM_ABC").ok().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_else(|| "X:1\nT:The Kesh\nR:jig\nM:6/8\nL:1/8\nQ:3/8=110\nK:G\n|:G3 GAB|A3 ABd|edd gdd|edB dBA|GAG GAB|A3 ABd|edd gdB|AGF G3:|\n".to_string());
        let abc = abc.as_str();
        let (song, info) = crate::abc::to_song_opts(abc, 0, std::env::var("JAM_PROG").ok().and_then(|x| x.parse().ok()).unwrap_or(78), {
            let band = std::env::var_os("JAM_SOLO").is_none();
            crate::abc::Opts { feel: true, backing: band, backing_prog: 25, guess: band, drums: band, swing: None, style: 0 }
        }).unwrap();
        eprintln!("{:?}", info.chords);
        let dur = song.dur;
        tx.send(Cmd::LoadSong(Some(Arc::new(song)))).unwrap();
        p.song_user.store(0, Relaxed);
        tx.send(Cmd::SongPlay(true)).unwrap();
        let (mut a, mut b) = (vec![0.0f32; 480], vec![0.0f32; 480]);
        let spec = hound::WavSpec { channels: 2, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create("/tmp/jam.wav", spec).unwrap();
        for _ in 0..((dur + 1.0) * 100.0) as usize {
            a.fill(0.0);
            b.fill(0.0);
            eng.process(&mut a, &mut b);
            for i in 0..480 {
                w.write_sample((a[i] * 32767.0) as i16).unwrap();
                w.write_sample((b[i] * 32767.0) as i16).unwrap();
            }
        }
        w.finalize().unwrap();
    }
}

#[cfg(test)]
mod key_tune_probe {
    use crate::engine::{Cmd, Engine, Params, UiEvt};
    use std::sync::Arc;

    /// The pitch of a held note (Hz), by autocorrelation over half a second of it.
    fn pitch_of(key: u8, tune: Option<Box<[f32; 128]>>, native: bool) -> Option<f32> {
        let sf = ["/usr/share/sounds/sf2/TimGM6mb.sf2", "/usr/share/sounds/sf2/FluidR3_GM.sf2"].into_iter().find(|f| std::path::Path::new(f).exists())?;
        let p = Arc::new(Params::new());
        let (tx, rx) = crossbeam_channel::bounded::<Cmd>(1 << 12);
        let (utx, _urx) = crossbeam_channel::bounded::<UiEvt>(1 << 12);
        let mut eng = Engine::new(p.clone(), rx, utx, 48000.0, 1024);
        let l = crate::sounds::load_soundfont(std::path::Path::new(sf), 48000).unwrap();
        tx.send(Cmd::Synths(l.synths)).unwrap();
        if native {
            tx.send(Cmd::Program { layer: false, bank: 0, prog: 0, inst: Some(Arc::new(crate::native::InstDef::Analog(crate::analog::PATCHES[0]))) }).unwrap();
        } else {
            // a flute: a plain, steady tone
            tx.send(Cmd::Program { layer: false, bank: 0, prog: 73, inst: None }).unwrap();
        }
        tx.send(Cmd::KeyTune(tune)).unwrap();
        let (mut a, mut b) = (vec![0.0f32; 480], vec![0.0f32; 480]);
        for _ in 0..10 {
            eng.process(&mut a, &mut b);
        }
        tx.send(Cmd::Midi([0x90, key, 100])).unwrap();
        let mut s = Vec::new();
        for i in 0..80 {
            a.fill(0.0);
            b.fill(0.0);
            eng.process(&mut a, &mut b);
            if i >= 30 {
                s.extend_from_slice(&a);
            }
        }
        // the best lag between 2 ms and 20 ms (50-500 Hz), refined between samples
        let corr = |lag: usize| -> f32 { (0..s.len() - lag).map(|i| s[i] * s[i + lag]).sum::<f32>() / (s.len() - lag) as f32 };
        let lags: Vec<f32> = (96..=960).map(corr).collect();
        let best = (1..lags.len() - 1).max_by(|&x, &y| lags[x].total_cmp(&lags[y]))?;
        let (y0, y1, y2) = (lags[best - 1], lags[best], lags[best + 1]);
        let shift = 0.5 * (y0 - y2) / (y0 - 2.0 * y1 + y2);
        Some(48000.0 / (96.0 + best as f32 + shift))
    }

    #[test]
    fn tuned_keys_sound_at_their_pitch() {
        for native in [false, true] {
            let Some(plain) = pitch_of(57, None, native) else { return };
            // A3 raised a quarter tone
            let q: Box<[f32; 128]> = Box::new(std::array::from_fn(|k| if k == 57 { 0.5 } else { 0.0 }));
            let up = pitch_of(57, Some(q), native).unwrap();
            let ratio = up / plain;
            eprintln!("native {native}: A3 {plain:.2} Hz, a quarter tone up {up:.2} Hz");
            let want = 2f32.powf(0.5 / 12.0);
            assert!((ratio / want - 1.0).abs() < 0.004, "native {native}: {plain} Hz → {up} Hz, ratio {ratio}, wanted {want}");
        }
    }
}

#[cfg(test)]
mod stylo_probe {
    use crate::engine::{Cmd, Engine, Params, UiEvt};
    use std::sync::Arc;

    /// The pen sounds on the stylophone's own channel even with no other sound loaded, and
    /// lifting it stops the sound: your keyboard's instrument isn't involved.
    #[test]
    fn the_pen_has_its_own_voice() {
        let p = Arc::new(Params::new());
        let (tx, rx) = crossbeam_channel::bounded::<Cmd>(1 << 12);
        let (utx, _urx) = crossbeam_channel::bounded::<UiEvt>(1 << 14);
        let mut eng = Engine::new(p.clone(), rx, utx, 48000.0, 1024);
        // the engine only plays once it has its sounds
        let sf = std::path::Path::new("/usr/share/sounds/sf2/FluidR3_GM.sf2");
        if !sf.exists() {
            return;
        }
        let l = crate::sounds::load_soundfont(sf, 48000).unwrap();
        tx.send(Cmd::Synths(l.synths)).unwrap();
        let pt = crate::analog::BANKS[0][12];
        tx.send(Cmd::StyloVoice(Some(Arc::new(crate::native::InstDef::Analog(pt))))).unwrap();
        let (mut a, mut b) = (vec![0.0f32; 512], vec![0.0f32; 512]);
        let mut level = |eng: &mut Engine| {
            let mut e = 0.0f32;
            for _ in 0..20 {
                eng.process(&mut a, &mut b);
                e += a.iter().map(|x| x * x).sum::<f32>();
            }
            e
        };
        assert!(level(&mut eng) < 1e-6, "silent before the pen");
        tx.send(Cmd::StyloNote { key: 57, vel: 100 }).unwrap();
        let on = level(&mut eng);
        assert!(on > 1e-3, "the pen sounds");
        tx.send(Cmd::StyloNote { key: 57, vel: 0 }).unwrap();
        // the release and the room take a moment; after that, next to nothing
        for _ in 0..4 {
            let _ = level(&mut eng);
        }
        let off = level(&mut eng);
        eprintln!("pen on {on:.4}, a second after lifting {off:.6}");
        assert!(off < on * 0.01, "and stops when lifted");
    }
}

#[cfg(test)]
mod grid_probe {
    use crate::engine::{Cmd, Engine, Params, UiEvt};
    use std::sync::atomic::Ordering::Relaxed;
    use std::sync::Arc;

    fn engine() -> Option<(Arc<Params>, crossbeam_channel::Sender<Cmd>, Engine)> {
        let sf = std::path::Path::new("/usr/share/sounds/sf2/TimGM6mb.sf2");
        if !sf.exists() {
            return None;
        }
        let p = Arc::new(Params::new());
        let (tx, rx) = crossbeam_channel::bounded::<Cmd>(1 << 12);
        let (utx, urx) = crossbeam_channel::bounded::<UiEvt>(1 << 16);
        std::mem::forget(urx);
        let mut eng = Engine::new(p.clone(), rx, utx, 48000.0, 1024);
        tx.send(Cmd::Synths(crate::sounds::load_soundfont(sf, 48000).unwrap().synths)).unwrap();
        p.bpm.set(120.0);
        let (mut a, mut b) = (vec![0.0f32; 480], vec![0.0f32; 480]);
        eng.process(&mut a, &mut b);
        Some((p, tx, eng))
    }

    /// Run until `beat`; the beat the drums' first step lit on, if they did.
    fn run_to(p: &Params, eng: &mut Engine, beat: f64) -> Option<f64> {
        let (mut a, mut b) = (vec![0.0f32; 48], vec![0.0f32; 48]);
        let mut first = None;
        while p.beat.get() < beat {
            eng.process(&mut a, &mut b);
            if first.is_none() && p.drum_step.load(Relaxed) != 255 {
                first = Some(p.beat.get());
            }
        }
        first
    }

    /// Whatever starts first sets the downbeat; whatever starts next waits for its next bar.
    #[test]
    fn everything_joins_the_same_bar() {
        let Some((p, tx, mut eng)) = engine() else { return };
        // the tracker goes first, a little after beat 0
        run_to(&p, &mut eng, 0.37);
        tx.send(Cmd::Tracker(crate::tracker::Msg::Play { order: 0, row: 0, one: false })).unwrap();
        run_to(&p, &mut eng, 1.0);
        let o = p.grid_origin.get();
        assert!(o > 0.36 && o < 0.4, "the tracker's start is the downbeat: {o}");
        // the drums come in partway through the bar: they wait for the next one
        run_to(&p, &mut eng, 2.2);
        p.drums_on.store(true, Relaxed);
        let first = run_to(&p, &mut eng, 6.0).expect("the drums played");
        assert!((first - (o + 4.0)).abs() < 0.02, "drums came in on the bar at {:.3}, first step at {first:.3}", o + 4.0);
        // everything stops: the grid goes; a count-in then makes a new one and starts on its downbeat
        p.drums_on.store(false, Relaxed);
        tx.send(Cmd::Tracker(crate::tracker::Msg::Stop)).unwrap();
        run_to(&p, &mut eng, 6.5);
        assert!(p.grid_origin.get().is_nan(), "no grid once nothing's running");
        tx.send(Cmd::Transport { count_in: true, drums: true, tracker: false, looper: false }).unwrap();
        run_to(&p, &mut eng, 7.2);
        assert!(p.count_in_left.load(Relaxed) > 0, "counting in");
        assert!(!p.drums_on.load(Relaxed));
        let first = run_to(&p, &mut eng, 13.0).expect("the drums came in after the count");
        assert!((first - 11.0).abs() < 0.02, "a bar of clicks from beat 7, then the drums on 11: {first:.3}");
    }
}
