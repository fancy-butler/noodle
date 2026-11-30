// Noodle — export: an arrangement (or a tune) as a WAV you can listen to anywhere, and as a
// MIDI file to take into a DAW or notation program.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use crate::engine::{Cmd, Engine, Params, UiEvt};
use crate::song::Song;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Arc;

/// Where exports go: Music/Noodle (or the home folder).
pub fn out_dir() -> PathBuf {
    let d = dirs::audio_dir().or_else(dirs::home_dir).unwrap_or_else(|| PathBuf::from(".")).join("Noodle");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// A file name from the song's name, not clobbering an earlier export.
pub fn file_for(name: &str, ext: &str) -> PathBuf {
    let base: String = name.chars().map(|c| if c.is_alphanumeric() || " -_()".contains(c) { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let base = if base.is_empty() { "Noodle".to_string() } else { base };
    let dir = out_dir();
    let mut p = dir.join(format!("{base}.{ext}"));
    let mut i = 2;
    while p.exists() {
        p = dir.join(format!("{base} ({i}).{ext}"));
        i += 1;
    }
    p
}

/// Render `song` offline with its parts' sounds, the user's settings (reverb, levels…) and
/// the General MIDI bank, into a 24-bit stereo WAV. `progress` counts per-mille.
pub fn render_wav(
    song: Arc<Song>,
    parts: Vec<(u8, Option<Arc<crate::native::InstDef>>)>,
    part_vol: [f32; 16],
    settings: crate::settings::Settings,
    sf: Option<PathBuf>,
    out: &Path,
    progress: Arc<AtomicU32>,
) -> Result<(), String> {
    let sr = 48000u32;
    let p = Arc::new(Params::new());
    settings.push_to(&p);
    for (i, v) in part_vol.iter().enumerate() {
        p.part_vol[i].set(*v);
    }
    let (tx, rx) = crossbeam_channel::bounded::<Cmd>(4096);
    let (utx, _urx) = crossbeam_channel::bounded::<UiEvt>(1 << 16);
    let mut eng = Engine::new(p.clone(), rx, utx, sr as f32, 8192);
    if let Some(sf) = sf.or_else(|| crate::sounds::find_soundfonts().into_iter().next()) {
        if let Ok(l) = crate::sounds::load_soundfont(&sf, sr) {
            let _ = tx.send(Cmd::Synths(l.synths));
        }
    }
    for (ch, inst) in parts {
        let _ = tx.send(Cmd::SongPart { ch, inst });
    }
    let dur = song.dur;
    let _ = tx.send(Cmd::LoadSong(Some(song)));
    let _ = tx.send(Cmd::SongPlay(true));
    let tmp = out.with_extension("part");
    let spec = hound::WavSpec { channels: 2, sample_rate: sr, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
    let mut wav = hound::WavWriter::create(&tmp, spec).map_err(|e| e.to_string())?;
    let block = 256;
    let (mut l, mut r) = (vec![0.0f32; block], vec![0.0f32; block]);
    let total = ((dur + 2.5) * sr as f64) as usize;
    let mut done = 0usize;
    const FULL: f32 = 8_388_607.0;
    while done < total {
        eng.process(&mut l, &mut r);
        for i in 0..block {
            wav.write_sample((l[i].clamp(-1.0, 1.0) * FULL) as i32).map_err(|e| e.to_string())?;
            wav.write_sample((r[i].clamp(-1.0, 1.0) * FULL) as i32).map_err(|e| e.to_string())?;
        }
        done += block;
        progress.store((done * 1000 / total.max(1)).min(1000) as u32, Relaxed);
    }
    wav.finalize().map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, out).map_err(|e| e.to_string())?;
    Ok(())
}

/// The General MIDI program for a part, so the file opens on a sensible sound anywhere.
pub fn gm_program(pack: &str) -> u8 {
    let p = pack.to_lowercase();
    if p.contains("drone") || p.contains("chanter") || p.contains("smallpipes") || p.contains("bagpipe") {
        109
    } else if p.contains("whistle") {
        78
    } else if p.contains("harp") {
        46
    } else if p.contains("violin") || p.contains("fiddle") {
        40
    } else if p.contains("clarinet") {
        71
    } else if p.contains("guitar") {
        24
    } else if p.contains("banjo") {
        105
    } else if p.contains("accordion") {
        21
    } else {
        0
    }
}

/// A standard MIDI file (type 1): a tempo track, then a track per part, named, with its
/// program. Times are the performance's own (feel, ornaments, the ritardando at the end) at the
/// tune's tempo, so it plays back exactly as heard.
pub fn write_midi(song: &Song, parts: &[(u8, String, u8)], out: &Path) -> Result<(), String> {
    use midly::num::{u15, u24, u28, u4, u7};
    use midly::{Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};
    let tpq = 480u16;
    let qpm = song.qpm.max(20.0) as f64;
    let ticks = |t: f64| -> u64 { (t.max(0.0) * qpm / 60.0 * tpq as f64).round() as u64 };
    let mut tracks: Vec<Vec<TrackEvent<'static>>> = Vec::new();
    let us = (60_000_000.0 / qpm) as u32;
    let title: &'static [u8] = Box::leak(song.name.clone().into_bytes().into_boxed_slice());
    tracks.push(vec![
        TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::TrackName(title)) },
        TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::Tempo(u24::new(us))) },
        TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::EndOfTrack) },
    ]);
    let chans: Vec<(u8, String, u8)> = if parts.is_empty() {
        (0..16u8).filter(|c| song.channels & (1 << c) != 0).map(|c| (c, format!("Channel {}", c + 1), song.programs[c as usize].max(0) as u8)).collect()
    } else {
        parts.to_vec()
    };
    for (ch, name, prog) in chans {
        // (tick, order, event): note-offs before note-ons at the same tick
        let mut evs: Vec<(u64, u8, TrackEventKind<'static>)> = Vec::new();
        let nm: &'static [u8] = Box::leak(name.into_bytes().into_boxed_slice());
        evs.push((0, 0, TrackEventKind::Meta(MetaMessage::TrackName(nm))));
        let c = u4::new(ch & 15);
        if ch != 9 {
            evs.push((0, 1, TrackEventKind::Midi { channel: c, message: MidiMessage::ProgramChange { program: u7::new(prog & 127) } }));
        }
        for e in song.evs.iter().filter(|e| e.ch == ch) {
            let t = ticks(e.t);
            let m = match e.st & 0xF0 {
                0x90 if e.d2 > 0 => Some((3, MidiMessage::NoteOn { key: u7::new(e.d1 & 127), vel: u7::new(e.d2 & 127) })),
                0x80 | 0x90 => Some((2, MidiMessage::NoteOff { key: u7::new(e.d1 & 127), vel: u7::new(0) })),
                0xB0 => Some((2, MidiMessage::Controller { controller: u7::new(e.d1 & 127), value: u7::new(e.d2 & 127) })),
                0xE0 => Some((2, MidiMessage::PitchBend { bend: midly::PitchBend(midly::num::u14::new(((e.d2 as u16 & 127) << 7) | (e.d1 as u16 & 127))) })),
                _ => None,
            };
            if let Some((o, m)) = m {
                evs.push((t, o, TrackEventKind::Midi { channel: c, message: m }));
            }
        }
        evs.sort_by_key(|e| (e.0, e.1));
        let mut tr = Vec::with_capacity(evs.len() + 1);
        let mut last = 0u64;
        for (t, _, k) in evs {
            tr.push(TrackEvent { delta: u28::new((t - last) as u32), kind: k });
            last = t;
        }
        tr.push(TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::EndOfTrack) });
        tracks.push(tr);
    }
    let smf = Smf { header: Header::new(Format::Parallel, Timing::Metrical(u15::new(tpq))), tracks };
    let tmp = out.with_extension("part");
    smf.save(&tmp).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, out).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::{SongEv, SongNote};

    #[test]
    fn a_wav_renders_the_whole_song() {
        let evs = vec![SongEv { t: 0.0, ch: 0, st: 0x90, d1: 69, d2: 100 }, SongEv { t: 0.5, ch: 0, st: 0x80, d1: 69, d2: 0 }];
        let notes = vec![SongNote { start: 0.0, end: 0.5, key: 69, vel: 100, ch: 0 }];
        let s = Song { name: "t".into(), notes, evs, dur: 1.0, channels: 1, programs: [-1; 16], notes_per_ch: [0; 16], own_sound: false, qpm: 120.0, bars: vec![], compound: None, rhythm: String::new() };
        let p = std::env::temp_dir().join("noodle_export_test.wav");
        let prog = Arc::new(AtomicU32::new(0));
        render_wav(Arc::new(s), vec![], [1.0; 16], crate::settings::Settings::default(), None, &p, prog.clone()).unwrap();
        let r = hound::WavReader::open(&p).unwrap();
        assert_eq!(r.spec().bits_per_sample, 24);
        let secs = r.duration() as f64 / 48000.0;
        assert!((secs - 3.5).abs() < 0.05, "{secs}");
        assert_eq!(prog.load(Relaxed), 1000);
    }

    #[test]
    fn a_midi_file_reads_back_with_its_notes() {
        let mut evs = Vec::new();
        let mut notes = Vec::new();
        for i in 0..8 {
            let t = i as f64 * 0.5;
            notes.push(SongNote { start: t, end: t + 0.4, key: 62 + i, vel: 90, ch: 1 });
            evs.push(SongEv { t, ch: 1, st: 0x90, d1: 62 + i, d2: 90 });
            evs.push(SongEv { t: t + 0.4, ch: 1, st: 0x80, d1: 62 + i, d2: 0 });
        }
        let s = Song { name: "Test tune".into(), notes, evs, dur: 4.0, channels: 2, programs: [-1; 16], notes_per_ch: [0; 16], own_sound: false, qpm: 120.0, bars: vec![], compound: Some(false), rhythm: String::new() };
        let p = std::env::temp_dir().join("noodle_export_test.mid");
        write_midi(&s, &[(1, "Whistle".into(), 78)], &p).unwrap();
        let back = crate::song::load(&p).unwrap();
        assert_eq!(back.notes.len(), 8);
        assert!((back.notes[3].start - 1.5).abs() < 0.01, "{}", back.notes[3].start);
    }
}
