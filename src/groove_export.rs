// Noodle — the groove out of Noodle: a MIDI file of the patterns (drums, bassline, the chord
// pads' progression) for a DAW, and the bounce — what you heard, recorded as a WAV, with the
// notes you and the arpeggiator played alongside as MIDI.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.

use midly::num::{u15, u24, u28, u4, u7};
use midly::{Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};
use std::path::Path;

pub const PPQ: u32 = 480;

/// One note: start and length in ticks, channel, key, velocity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ev {
    pub at: u32,
    pub len: u32,
    pub ch: u8,
    pub key: u8,
    pub vel: u8,
}

/// The drum pattern as notes, repeated over `bars` (a step = a 16th, or an 8th when `eighth`).
pub fn drum_events(rows: &[u16], accents: u16, len: u8, eighth: bool, notes: &[u8], bars: u32) -> Vec<Ev> {
    let step = if eighth { PPQ / 2 } else { PPQ / 4 };
    let len = len.clamp(1, 16) as u32;
    let total = bars * 4 * PPQ;
    let mut out = Vec::new();
    let mut k = 0u32;
    while k * step < total {
        let s = (k % len) as usize;
        let acc = accents & (1 << s) != 0;
        for (r, m) in rows.iter().enumerate() {
            if m & (1 << s) != 0 {
                out.push(Ev { at: k * step, len: step / 2, ch: 9, key: notes[r], vel: if acc { 127 } else { 96 } });
            }
        }
        k += 1;
    }
    out
}

/// The bassline over `bars`: half-step notes, slides held into the next note, accents louder.
pub fn bass_events(steps: &[crate::bass::Step], len: u8, root: u8, bars: u32) -> Vec<Ev> {
    let step = PPQ / 4;
    let len = len.clamp(1, 16) as usize;
    let total = bars * 4 * PPQ;
    let mut out: Vec<Ev> = Vec::new();
    let mut k = 0u32;
    while k * step < total {
        let s = steps.get(k as usize % len).copied().unwrap_or_default();
        if let Some(n) = s.note {
            let key = (root as i32 + n as i32).clamp(0, 127) as u8;
            let l = if s.slide { step + step / 4 } else { step / 2 };
            out.push(Ev { at: k * step, len: l, ch: 1, key, vel: if s.accent { 120 } else { 90 } });
        }
        k += 1;
    }
    out
}

/// Chords, each `beats` long, round and round until `bars` are full.
pub fn chord_events(chords: &[Vec<u8>], beats: u8, bars: u32) -> Vec<Ev> {
    if chords.is_empty() {
        return vec![];
    }
    let d = beats.max(1) as u32 * PPQ;
    let total = bars * 4 * PPQ;
    let mut out = Vec::new();
    let mut t = 0;
    let mut i = 0;
    while t < total {
        for &k in &chords[i % chords.len()] {
            out.push(Ev { at: t, len: d.min(total - t) - PPQ / 16, ch: 2, key: k, vel: 80 });
        }
        t += d;
        i += 1;
    }
    out
}

/// A type-1 MIDI file: a tempo track, then a track per (name, GM program, notes).
pub fn write(path: &Path, bpm: f32, tracks: &[(&str, u8, Vec<Ev>)]) -> Result<(), String> {
    let mut smf = Smf::new(Header::new(Format::Parallel, Timing::Metrical(u15::new(PPQ as u16))));
    let tempo = (60_000_000.0 / bpm.max(20.0)) as u32;
    smf.tracks.push(vec![
        TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::TrackName(b"Noodle groove")) },
        TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::Tempo(u24::new(tempo))) },
        TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::TimeSignature(4, 2, 24, 8)) },
        TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::EndOfTrack) },
    ]);
    for (name, prog, evs) in tracks {
        if evs.is_empty() {
            continue;
        }
        // (time, off-before-on order, message)
        let mut msgs: Vec<(u32, u8, u8, MidiMessage)> = Vec::new();
        let ch = evs[0].ch;
        for e in evs {
            msgs.push((e.at, 1, e.ch, MidiMessage::NoteOn { key: u7::new(e.key.min(127)), vel: u7::new(e.vel.clamp(1, 127)) }));
            msgs.push((e.at + e.len.max(1), 0, e.ch, MidiMessage::NoteOff { key: u7::new(e.key.min(127)), vel: u7::new(0) }));
        }
        msgs.sort_by_key(|m| (m.0, m.1));
        let mut tr = vec![TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::TrackName(name.as_bytes())) }];
        if ch != 9 {
            tr.push(TrackEvent { delta: u28::new(0), kind: TrackEventKind::Midi { channel: u4::new(ch), message: MidiMessage::ProgramChange { program: u7::new(*prog) } } });
        }
        let mut last = 0;
        for (t, _, c, m) in msgs {
            tr.push(TrackEvent { delta: u28::new(t - last), kind: TrackEventKind::Midi { channel: u4::new(c), message: m } });
            last = t;
        }
        tr.push(TrackEvent { delta: u28::new(0), kind: TrackEventKind::Meta(MetaMessage::EndOfTrack) });
        smf.tracks.push(tr);
    }
    smf.save(path).map_err(|e| format!("Couldn't write {}: {e}", path.display()))
}

/// The bounce: interleaved stereo 16-bit as a WAV.
pub fn write_wav(path: &Path, sr: u32, pcm: &[i16]) -> Result<(), String> {
    let spec = hound::WavSpec { channels: 2, sample_rate: sr, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).map_err(|e| e.to_string())?;
    for s in pcm {
        w.write_sample(*s).map_err(|e| e.to_string())?;
    }
    w.finalize().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_groove_round_trips_through_a_midi_file() {
        let rows = [0x1111u16, 0x1010, 0, 0x5555, 0, 0, 0, 0];
        let d = drum_events(&rows, 0x0001, 16, false, &crate::engine::DRUM_NOTES, 2);
        assert_eq!(d.iter().filter(|e| e.key == 36).count(), 8, "four kicks a bar");
        let s = crate::settings::Settings::default();
        let b = bass_events(&s.bass_steps, 16, 36, 2);
        assert!(!b.is_empty());
        let c = chord_events(&[vec![60, 64, 67], vec![55, 59, 62]], 4, 2);
        assert_eq!(c.len(), 6);
        let path = std::env::temp_dir().join("noodle_groove_test.mid");
        write(&path, 124.0, &[("Drums", 0, d), ("Bass", 38, b), ("Chords", 89, c)]).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let song = crate::song::parse(&bytes, "t".into()).unwrap();
        assert!(song.notes.len() > 20);
        assert!((song.qpm - 124.0).abs() < 0.5);
    }
}
