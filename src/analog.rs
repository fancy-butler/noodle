// Noodle — "Synthwave": an analog-style polysynth for 80s sounds.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// Per voice: two oscillators (saw, square, PWM, triangle, 7-voice supersaw),
// sub oscillator, noise, a 4-pole resonant ladder filter with its own
// envelope, amp envelope, LFO (vibrato / PWM / filter) and glide. Output
// goes through a stereo Juno-style chorus.

#[derive(Clone, Copy, PartialEq)]
pub enum Wave {
    Saw,
    Square,
    /// pulse with PWM from the LFO
    Pwm,
    Tri,
    /// 7 detuned saws
    Super,
    Off,
}

#[derive(Clone, Copy)]
pub struct Patch {
    pub name: &'static str,
    pub w1: Wave,
    pub w2: Wave,
    /// osc 2: semitones and detune (cents)
    pub semi2: f32,
    pub det2: f32,
    pub mix2: f32,
    pub sub: f32,
    pub noise: f32,
    /// supersaw spread (0..1)
    pub spread: f32,
    pub cutoff: f32,
    pub res: f32,
    pub env_amt: f32,
    pub keytrack: f32,
    pub f_adsr: (f32, f32, f32, f32),
    pub a_adsr: (f32, f32, f32, f32),
    pub vel_filter: f32,
    /// LFO rate Hz, vibrato semis, PWM depth, filter depth (octaves), vibrato delay s
    pub lfo: (f32, f32, f32, f32, f32),
    pub glide: f32,
    pub mono: bool,
    pub chorus: f32,
    pub level: f32,
    /// pitch envelope: start offset (semitones) gliding to 0 over time (s)
    pub pitch_env: (f32, f32),
    /// notes stacked on each key (semitones above it), e.g. a rave stab
    pub chord: &'static [i8],
    /// osc 2 hard-synced to osc 1 (the pitch envelope then sweeps osc 2)
    pub sync: bool,
    /// ping-pong echo: time (s), feedback, mix
    pub echo: (f32, f32, f32),
}

/// A plain starting patch (one saw, filter half open): the synth lessons begin from it.
pub fn plain(name: &'static str) -> Patch {
    Patch { level: 0.3, ..base(name) }
}

const fn base(name: &'static str) -> Patch {
    Patch {
        name,
        w1: Wave::Saw,
        w2: Wave::Off,
        semi2: 0.0,
        det2: 0.0,
        mix2: 0.0,
        sub: 0.0,
        noise: 0.0,
        spread: 0.3,
        cutoff: 2000.0,
        res: 0.2,
        env_amt: 2.0,
        keytrack: 0.5,
        f_adsr: (0.005, 0.4, 0.4, 0.3),
        a_adsr: (0.005, 0.3, 0.8, 0.3),
        vel_filter: 0.5,
        lfo: (5.0, 0.0, 0.0, 0.0, 0.0),
        glide: 0.0,
        mono: false,
        chorus: 0.0,
        level: 0.5,
        pitch_env: (0.0, 0.1),
        chord: &[],
        sync: false,
        echo: (0.0, 0.0, 0.0),
    }
}

/// The stylophone's switch-like amp: on when the pen touches, off when it lifts.
const STY_AMP: (f32, f32, f32, f32) = (0.001, 0.05, 1.0, 0.012);
const STY_BASS: Patch = Patch { w1: Wave::Square, sub: 0.9, cutoff: 1300.0, res: 0.35, env_amt: 0.0, keytrack: 0.2, a_adsr: STY_AMP, vel_filter: 0.0, mono: true, level: 0.21, ..base("Stylophone S1 bass") };
const STY_TREBLE: Patch = Patch { w1: Wave::Square, w2: Wave::Square, semi2: 12.0, mix2: 0.6, cutoff: 6500.0, res: 0.3, env_amt: 0.0, keytrack: 0.2, a_adsr: STY_AMP, vel_filter: 0.0, mono: true, level: 0.21, ..base("Stylophone S1 treble") };
const STY_WOOD: Patch = Patch { w1: Wave::Tri, w2: Wave::Square, semi2: 12.0, mix2: 0.15, cutoff: 2200.0, res: 0.1, env_amt: 0.0, keytrack: 0.3, a_adsr: (0.02, 0.05, 1.0, 0.03), vel_filter: 0.0, mono: true, level: 0.3, ..base("Stylophone 350S woodwind") };
const STY_BRASS: Patch = Patch { w1: Wave::Saw, w2: Wave::Saw, det2: 6.0, mix2: 0.6, cutoff: 800.0, res: 0.2, env_amt: 2.0, keytrack: 0.4, f_adsr: (0.03, 0.3, 0.5, 0.05), a_adsr: (0.01, 0.1, 1.0, 0.03), vel_filter: 0.0, mono: true, level: 0.3, ..base("Stylophone 350S brass") };
const STY_STRINGS: Patch = Patch { w1: Wave::Saw, w2: Wave::Saw, det2: 10.0, mix2: 1.0, cutoff: 3000.0, res: 0.05, env_amt: 0.0, a_adsr: (0.08, 0.1, 1.0, 0.15), vel_filter: 0.0, chorus: 0.6, mono: true, level: 0.22, ..base("Stylophone 350S strings") };
const STY_WAA: Patch = Patch { w1: Wave::Square, w2: Wave::Saw, mix2: 0.45, cutoff: 900.0, res: 0.7, env_amt: 0.0, keytrack: 0.3, a_adsr: STY_AMP, vel_filter: 0.0, lfo: (1.3, 0.0, 0.0, 1.6, 0.0), mono: true, level: 0.36, ..base("Stylophone 350S waa-waa") };
const STY_DECAY: Patch = Patch { w1: Wave::Square, w2: Wave::Saw, mix2: 0.45, cutoff: 3400.0, res: 0.5, env_amt: 0.0, keytrack: 0.15, a_adsr: (0.001, 0.05, 1.0, 0.7), vel_filter: 0.0, mono: true, level: 0.34, ..base("Stylophone 350S long decay") };
const STY_GENX: Patch = Patch { w1: Wave::Square, sub: 0.5, cutoff: 1100.0, res: 0.6, env_amt: 1.5, keytrack: 0.4, f_adsr: (0.001, 0.3, 0.4, 0.1), a_adsr: STY_AMP, vel_filter: 0.0, mono: true, echo: (0.28, 0.35, 0.25), level: 0.28, ..base("Stylophone Gen X-1") };

/// The same voice with the stylophone's vibrato switch on.
const fn vib(p: Patch, name: &'static str) -> Patch {
    Patch { lfo: (7.0, 0.3, 0.0, 0.0, 0.0), name, ..p }
}

impl Patch {
    const fn named(self, name: &'static str) -> Patch {
        Patch { name, ..self }
    }
}

pub const PATCHES: [Patch; 30] = [
    Patch { w1: Wave::Super, spread: 0.35, cutoff: 3500.0, res: 0.15, env_amt: 1.0, f_adsr: (0.01, 0.6, 0.6, 0.5), a_adsr: (0.01, 0.4, 0.9, 0.5), chorus: 0.6, level: 0.31, ..base("Sunset supersaw") },
    Patch { w1: Wave::Pwm, w2: Wave::Saw, det2: 7.0, mix2: 0.4, cutoff: 1400.0, res: 0.15, env_amt: 0.8, f_adsr: (0.6, 1.0, 0.7, 1.2), a_adsr: (0.5, 1.0, 0.9, 1.4), lfo: (0.6, 0.0, 0.35, 0.0, 0.0), chorus: 1.0, level: 0.15, ..base("Juno pad") },
    Patch { w1: Wave::Saw, w2: Wave::Saw, det2: 9.0, mix2: 0.9, cutoff: 500.0, res: 0.1, env_amt: 3.2, f_adsr: (0.06, 0.35, 0.55, 0.25), a_adsr: (0.03, 0.2, 0.85, 0.25), vel_filter: 0.7, chorus: 0.4, level: 0.18, ..base("Jupiter brass") },
    Patch { w1: Wave::Saw, w2: Wave::Square, semi2: 12.0, det2: 4.0, mix2: 0.35, cutoff: 1800.0, res: 0.3, env_amt: 1.6, f_adsr: (0.005, 0.3, 0.6, 0.3), a_adsr: (0.005, 0.2, 0.9, 0.3), lfo: (5.6, 0.18, 0.0, 0.0, 0.35), glide: 0.06, mono: true, chorus: 0.3, level: 0.32, ..base("Neon lead") },
    Patch { w1: Wave::Saw, sub: 0.7, cutoff: 260.0, res: 0.35, env_amt: 2.6, keytrack: 0.3, f_adsr: (0.002, 0.18, 0.15, 0.08), a_adsr: (0.002, 0.25, 0.7, 0.08), vel_filter: 0.6, level: 0.2, ..base("Outrun bass") },
    Patch { w1: Wave::Square, w2: Wave::Saw, det2: 5.0, mix2: 0.5, cutoff: 600.0, res: 0.45, env_amt: 3.5, f_adsr: (0.001, 0.15, 0.0, 0.12), a_adsr: (0.001, 0.25, 0.0, 0.2), level: 0.45, chorus: 0.5, ..base("Arp pluck") },
    Patch { w1: Wave::Saw, cutoff: 350.0, res: 0.7, env_amt: 3.0, f_adsr: (0.001, 0.22, 0.1, 0.15), a_adsr: (0.001, 0.3, 0.5, 0.15), level: 0.35, ..base("Upside-down arp") },
    Patch { w1: Wave::Saw, w2: Wave::Saw, det2: 12.0, mix2: 1.0, cutoff: 2600.0, res: 0.05, env_amt: 0.4, f_adsr: (0.4, 1.0, 0.8, 1.0), a_adsr: (0.35, 0.5, 0.9, 1.2), lfo: (5.0, 0.04, 0.0, 0.0, 0.5), chorus: 1.0, level: 0.19, ..base("Analog strings") },
    Patch { w1: Wave::Tri, w2: Wave::Square, semi2: 19.0, mix2: 0.25, cutoff: 5000.0, res: 0.1, env_amt: 0.5, f_adsr: (0.001, 0.8, 0.2, 0.8), a_adsr: (0.001, 1.4, 0.0, 1.0), chorus: 0.7, level: 0.27, ..base("Crystal bells") },
    Patch { w1: Wave::Pwm, cutoff: 900.0, res: 0.25, env_amt: 2.0, f_adsr: (0.002, 0.25, 0.3, 0.2), a_adsr: (0.002, 0.3, 0.7, 0.2), lfo: (3.0, 0.0, 0.3, 0.0, 0.0), chorus: 0.6, level: 0.17, ..base("PWM stab") },
    Patch { w1: Wave::Super, w2: Wave::Square, semi2: -12.0, mix2: 0.4, spread: 0.25, cutoff: 1200.0, res: 0.2, env_amt: 1.5, f_adsr: (1.5, 2.0, 0.8, 1.5), a_adsr: (1.2, 1.0, 0.9, 2.0), lfo: (0.25, 0.0, 0.0, 0.6, 0.0), chorus: 0.8, level: 0.5, ..base("Nightdrive pad") },
    Patch { w1: Wave::Square, sub: 0.5, noise: 0.05, cutoff: 700.0, res: 0.55, env_amt: 2.2, f_adsr: (0.002, 0.3, 0.25, 0.2), a_adsr: (0.002, 0.2, 0.8, 0.2), lfo: (6.0, 0.12, 0.0, 0.0, 0.3), glide: 0.12, mono: true, level: 0.25, ..base("Mono synth lead") },
    // a stylus keyboard: one buzzy oscillator, on and off like a switch, through a tiny speaker
    // (a narrow resonant hump where a little speaker rings); one note at a time, no glide
    Patch { w1: Wave::Square, w2: Wave::Saw, mix2: 0.45, cutoff: 3400.0, res: 0.5, env_amt: 0.0, keytrack: 0.15, f_adsr: (0.001, 0.1, 1.0, 0.01), a_adsr: (0.001, 0.05, 1.0, 0.012), vel_filter: 0.0, mono: true, level: 0.34, ..base("Stylophone") },
    Patch { w1: Wave::Square, w2: Wave::Saw, mix2: 0.45, cutoff: 3400.0, res: 0.5, env_amt: 0.0, keytrack: 0.15, f_adsr: (0.001, 0.1, 1.0, 0.01), a_adsr: (0.001, 0.05, 1.0, 0.012), vel_filter: 0.0, lfo: (7.0, 0.3, 0.0, 0.0, 0.0), mono: true, level: 0.34, ..base("Stylophone (vibrato)") },
    // more stylophones, each with its vibrato twin (14 on, in pairs): the 2007 S1's bass and
    // treble voices, the 1970s 350S's organ-stop voices, waa-waa and long decay, and the Gen X-1's
    // filtered analogue voice with its delay
    STY_BASS, vib(STY_BASS, "Stylophone S1 bass (vibrato)"),
    STY_TREBLE, vib(STY_TREBLE, "Stylophone S1 treble (vibrato)"),
    STY_WOOD, vib(STY_WOOD, "Stylophone 350S woodwind (vibrato)"),
    STY_BRASS, vib(STY_BRASS, "Stylophone 350S brass (vibrato)"),
    STY_STRINGS, vib(STY_STRINGS, "Stylophone 350S strings (vibrato)"),
    STY_WAA, Patch { lfo: (5.5, 0.28, 0.0, 1.1, 0.0), ..STY_WAA.named("Stylophone 350S waa-waa (vibrato)") },
    STY_DECAY, vib(STY_DECAY, "Stylophone 350S long decay (vibrato)"),
    STY_GENX, vib(STY_GENX, "Stylophone Gen X-1 (vibrato)"),
];

const MIN7: &[i8] = &[0, 3, 7, 10];
const POWER: &[i8] = &[0, 7, 12];
const MAJ: &[i8] = &[0, 4, 7];
const MIN: &[i8] = &[0, 3, 7];
const MIN9: &[i8] = &[0, 3, 7, 10, 14];
const MAJ7: &[i8] = &[0, 4, 7, 11];
const MAJ9: &[i8] = &[0, 4, 7, 11, 14];

/// 90s Eurodance
pub const EURO: [Patch; 20] = [
    Patch { w1: Wave::Super, w2: Wave::Saw, semi2: 12.0, mix2: 0.3, spread: 0.55, cutoff: 4500.0, res: 0.1, env_amt: 0.6, f_adsr: (0.002, 0.4, 0.8, 0.3), a_adsr: (0.002, 0.3, 0.9, 0.3), glide: 0.03, chorus: 0.7, echo: (0.33, 0.3, 0.18), level: 0.28, ..base("Euro supersaw lead") },
    Patch { w1: Wave::Pwm, w2: Wave::Saw, semi2: -12.0, det2: 18.0, mix2: 0.8, sub: 0.3, cutoff: 1800.0, res: 0.2, env_amt: 1.0, f_adsr: (0.05, 0.6, 0.7, 0.4), a_adsr: (0.01, 0.3, 0.9, 0.4), lfo: (4.5, 0.25, 0.45, 0.0, 0.0), pitch_env: (-7.0, 0.18), glide: 0.08, chorus: 1.0, level: 0.1, ..base("Hoover") },
    Patch { w1: Wave::Saw, w2: Wave::Square, det2: 8.0, mix2: 0.5, cutoff: 900.0, res: 0.35, env_amt: 3.0, f_adsr: (0.001, 0.2, 0.1, 0.15), a_adsr: (0.001, 0.25, 0.3, 0.2), chord: MIN7, chorus: 0.5, echo: (0.25, 0.25, 0.15), level: 0.1, ..base("Rave stab (minor 7th)") },
    Patch { w1: Wave::Square, w2: Wave::Saw, semi2: 12.0, mix2: 0.45, cutoff: 1500.0, res: 0.15, env_amt: 1.8, f_adsr: (0.001, 0.18, 0.35, 0.1), a_adsr: (0.001, 0.4, 0.45, 0.12), level: 0.18, ..base("Piano-house organ") },
    Patch { w1: Wave::Saw, sub: 0.8, cutoff: 300.0, res: 0.4, env_amt: 2.8, keytrack: 0.3, f_adsr: (0.001, 0.14, 0.1, 0.06), a_adsr: (0.001, 0.18, 0.5, 0.06), vel_filter: 0.6, level: 0.24, ..base("Offbeat bass") },
    Patch { w1: Wave::Super, spread: 0.4, cutoff: 1200.0, res: 0.3, env_amt: 3.0, f_adsr: (0.001, 0.16, 0.05, 0.2), a_adsr: (0.001, 0.3, 0.0, 0.3), chorus: 0.6, echo: (0.375, 0.4, 0.3), level: 0.55, ..base("Trance pluck") },
    Patch { w1: Wave::Saw, w2: Wave::Saw, det2: 10.0, mix2: 0.9, cutoff: 700.0, res: 0.15, env_amt: 2.6, f_adsr: (0.005, 0.25, 0.2, 0.15), a_adsr: (0.003, 0.3, 0.4, 0.15), chord: POWER, chorus: 0.5, level: 0.23, ..base("Euro brass stab") },
    Patch { w1: Wave::Square, cutoff: 2200.0, res: 0.2, env_amt: 1.5, f_adsr: (0.001, 0.08, 0.0, 0.05), a_adsr: (0.001, 0.12, 0.0, 0.08), echo: (0.25, 0.3, 0.2), level: 0.45, ..base("Pizzicato synth") },
    // more of the mid-90s dance-chart sound (Noodle's own patches, after the style)
    Patch { w1: Wave::Saw, w2: Wave::Saw, det2: 14.0, mix2: 0.9, cutoff: 2800.0, res: 0.2, env_amt: 1.2, f_adsr: (0.005, 0.3, 0.7, 0.3), a_adsr: (0.003, 0.2, 0.9, 0.25), chorus: 0.5, echo: (0.25, 0.25, 0.15), level: 0.11, ..base("Euro '93 riff lead") },
    Patch { w1: Wave::Square, w2: Wave::Square, semi2: 12.0, det2: 5.0, mix2: 0.45, cutoff: 2600.0, res: 0.2, env_amt: 1.4, f_adsr: (0.001, 0.15, 0.2, 0.1), a_adsr: (0.001, 0.22, 0.3, 0.15), chorus: 0.3, echo: (0.25, 0.3, 0.2), level: 0.32, ..base("Bubblegum pluck") },
    Patch { w1: Wave::Tri, w2: Wave::Square, semi2: 24.0, mix2: 0.2, cutoff: 6000.0, res: 0.1, env_amt: 0.5, f_adsr: (0.001, 0.5, 0.2, 0.5), a_adsr: (0.001, 0.9, 0.0, 0.6), chorus: 0.4, echo: (0.3, 0.3, 0.2), level: 0.4, ..base("Toy bells") },
    Patch { w1: Wave::Saw, w2: Wave::Saw, det2: 10.0, mix2: 0.9, cutoff: 1400.0, res: 0.25, env_amt: 2.4, f_adsr: (0.001, 0.25, 0.15, 0.2), a_adsr: (0.001, 0.3, 0.25, 0.2), chord: MAJ, chorus: 0.5, echo: (0.25, 0.25, 0.15), level: 0.23, ..base("Big stab (major)") },
    Patch { w1: Wave::Super, w2: Wave::Saw, semi2: -12.0, mix2: 0.3, spread: 0.35, cutoff: 700.0, res: 0.4, env_amt: 0.6, f_adsr: (0.4, 1.0, 0.8, 1.0), a_adsr: (0.4, 1.0, 0.9, 1.2), lfo: (0.15, 0.0, 0.0, 1.5, 0.0), chorus: 0.8, level: 0.3, ..base("Sweep pad") },
    Patch { w1: Wave::Pwm, w2: Wave::Tri, semi2: 12.0, mix2: 0.4, cutoff: 1500.0, res: 0.3, env_amt: 0.4, f_adsr: (0.3, 0.8, 0.8, 1.0), a_adsr: (0.25, 0.6, 0.9, 1.0), lfo: (5.0, 0.04, 0.35, 0.0, 0.5), chorus: 1.0, level: 0.1, ..base("Euro choir pad") },
    Patch { w1: Wave::Square, sub: 0.9, cutoff: 220.0, res: 0.3, env_amt: 2.0, keytrack: 0.3, f_adsr: (0.001, 0.12, 0.2, 0.08), a_adsr: (0.001, 0.2, 0.7, 0.08), level: 0.3, ..base("Euro sub bass") },
    Patch { w1: Wave::Saw, w2: Wave::Square, mix2: 0.3, cutoff: 3000.0, res: 0.3, env_amt: 1.0, f_adsr: (0.001, 0.2, 0.0, 0.2), a_adsr: (0.001, 0.25, 0.0, 0.3), pitch_env: (24.0, 0.12), echo: (0.25, 0.35, 0.25), level: 0.75, ..base("Laser zap") },
    // late-90s / early-2000s trance-pop (Noodle's own patches, after the style)
    Patch { w1: Wave::Saw, w2: Wave::Saw, det2: 16.0, mix2: 1.0, cutoff: 900.0, res: 0.3, env_amt: 2.6, f_adsr: (0.001, 0.12, 0.15, 0.08), a_adsr: (0.001, 0.16, 0.25, 0.1), chorus: 0.6, echo: (0.1875, 0.35, 0.28), level: 0.4, ..base("Trance pluck (gated)") },
    Patch { w1: Wave::Super, w2: Wave::Saw, semi2: 12.0, mix2: 0.35, spread: 0.6, cutoff: 5000.0, res: 0.1, env_amt: 0.5, f_adsr: (0.002, 0.3, 0.8, 0.3), a_adsr: (0.002, 0.2, 0.9, 0.3), chorus: 0.8, echo: (0.375, 0.35, 0.22), level: 0.17, ..base("Hands-up supersaw") },
    Patch { w1: Wave::Saw, w2: Wave::Saw, det2: 8.0, mix2: 0.7, cutoff: 350.0, res: 0.35, env_amt: 2.4, keytrack: 0.3, f_adsr: (0.001, 0.1, 0.1, 0.06), a_adsr: (0.001, 0.14, 0.4, 0.06), level: 0.3, ..base("Offbeat trance bass") },
    Patch { w1: Wave::Super, w2: Wave::Tri, semi2: 12.0, mix2: 0.3, spread: 0.4, cutoff: 2400.0, res: 0.2, env_amt: 0.3, f_adsr: (0.5, 1.0, 0.8, 1.5), a_adsr: (0.6, 1.0, 0.9, 2.0), lfo: (0.3, 0.0, 0.0, 0.4, 0.0), chorus: 1.0, echo: (0.375, 0.4, 0.2), level: 0.24, ..base("Shimmer pad") },
];

/// Italo disco
pub const ITALO: [Patch; 8] = [
    Patch { w1: Wave::Square, w2: Wave::Square, semi2: 12.0, det2: 6.0, mix2: 0.3, cutoff: 2400.0, res: 0.25, env_amt: 1.0, f_adsr: (0.002, 0.3, 0.7, 0.3), a_adsr: (0.002, 0.2, 0.9, 0.3), lfo: (5.8, 0.2, 0.0, 0.0, 0.3), glide: 0.07, mono: true, echo: (0.3, 0.38, 0.28), level: 0.18, ..base("Italo square lead") },
    Patch { w1: Wave::Saw, w2: Wave::Saw, det2: 11.0, mix2: 0.85, cutoff: 2600.0, res: 0.2, env_amt: 1.0, f_adsr: (0.004, 0.4, 0.7, 0.3), a_adsr: (0.004, 0.2, 0.9, 0.3), lfo: (5.5, 0.18, 0.0, 0.0, 0.4), glide: 0.05, mono: true, chorus: 0.5, echo: (0.3, 0.35, 0.25), level: 0.27, ..base("Italo saw lead") },
    Patch { w1: Wave::Saw, w2: Wave::Saw, semi2: 7.0, mix2: 0.0, cutoff: 1200.0, res: 0.3, env_amt: 2.0, f_adsr: (0.002, 0.5, 0.5, 0.3), a_adsr: (0.002, 0.2, 0.9, 0.3), pitch_env: (24.0, 0.35), sync: true, lfo: (5.5, 0.15, 0.0, 0.0, 0.4), mono: true, echo: (0.28, 0.3, 0.2), level: 0.3, ..base("Sync lead") },
    Patch { w1: Wave::Saw, w2: Wave::Pwm, det2: 6.0, mix2: 0.6, cutoff: 600.0, res: 0.15, env_amt: 2.8, f_adsr: (0.03, 0.35, 0.5, 0.25), a_adsr: (0.02, 0.2, 0.85, 0.25), lfo: (2.0, 0.0, 0.25, 0.0, 0.0), chorus: 0.8, level: 0.15, ..base("PolySix brass") },
    Patch { w1: Wave::Saw, w2: Wave::Square, semi2: -12.0, mix2: 0.4, cutoff: 450.0, res: 0.45, env_amt: 2.6, keytrack: 0.4, f_adsr: (0.001, 0.12, 0.15, 0.06), a_adsr: (0.001, 0.16, 0.6, 0.06), level: 0.26, ..base("Octave bass") },
    Patch { w1: Wave::Saw, cutoff: 420.0, res: 0.6, env_amt: 3.2, f_adsr: (0.001, 0.13, 0.08, 0.1), a_adsr: (0.001, 0.2, 0.4, 0.1), echo: (0.1875, 0.25, 0.15), level: 0.36, ..base("Moroder sequence") },
    Patch { w1: Wave::Saw, w2: Wave::Pwm, det2: 8.0, mix2: 0.7, cutoff: 3000.0, res: 0.05, env_amt: 0.3, f_adsr: (0.3, 1.0, 0.8, 1.0), a_adsr: (0.25, 0.5, 0.9, 1.0), lfo: (0.8, 0.0, 0.3, 0.0, 0.0), chorus: 1.0, level: 0.125, ..base("Italo strings") },
    Patch { w1: Wave::Tri, w2: Wave::Square, semi2: 12.0, mix2: 0.15, cutoff: 3500.0, res: 0.1, env_amt: 0.5, f_adsr: (0.005, 0.5, 0.6, 0.4), a_adsr: (0.01, 0.3, 0.85, 0.4), lfo: (6.0, 0.22, 0.0, 0.0, 0.25), glide: 0.06, mono: true, echo: (0.33, 0.4, 0.3), level: 0.25, ..base("Glass whistle lead") },
];

/// 90s house and club (Noodle's own patches, after the style)
pub const HOUSE: [Patch; 14] = [
    Patch { w1: Wave::Saw, cutoff: 420.0, res: 0.82, env_amt: 3.4, keytrack: 0.4, f_adsr: (0.001, 0.18, 0.05, 0.08), a_adsr: (0.001, 0.2, 0.6, 0.05), vel_filter: 0.9, glide: 0.07, mono: true, level: 0.25, ..base("Acid bass (squelch)") },
    Patch { w1: Wave::Square, cutoff: 520.0, res: 0.88, env_amt: 3.0, keytrack: 0.4, f_adsr: (0.001, 0.14, 0.1, 0.06), a_adsr: (0.001, 0.18, 0.6, 0.05), vel_filter: 0.9, glide: 0.06, mono: true, echo: (0.1875, 0.3, 0.2), level: 0.17, ..base("Acid line (square)") },
    Patch { w1: Wave::Square, w2: Wave::Saw, semi2: 12.0, mix2: 0.35, sub: 0.6, cutoff: 900.0, res: 0.15, env_amt: 2.4, keytrack: 0.3, f_adsr: (0.001, 0.12, 0.1, 0.06), a_adsr: (0.001, 0.22, 0.2, 0.08), level: 0.3, ..base("Organ bass (house)") },
    Patch { w1: Wave::Saw, w2: Wave::Saw, det2: 24.0, mix2: 1.0, sub: 0.4, cutoff: 600.0, res: 0.2, env_amt: 0.8, keytrack: 0.3, f_adsr: (0.01, 0.4, 0.8, 0.2), a_adsr: (0.005, 0.2, 0.9, 0.15), lfo: (0.3, 0.0, 0.0, 0.3, 0.0), mono: true, level: 0.12, ..base("Reese bass") },
    Patch { w1: Wave::Saw, sub: 0.6, cutoff: 380.0, res: 0.3, env_amt: 2.6, keytrack: 0.3, f_adsr: (0.001, 0.16, 0.15, 0.08), a_adsr: (0.001, 0.3, 0.3, 0.08), vel_filter: 0.6, level: 0.34, ..base("Plucked house bass") },
    Patch { w1: Wave::Saw, w2: Wave::Square, det2: 6.0, mix2: 0.5, cutoff: 1100.0, res: 0.2, env_amt: 2.0, f_adsr: (0.002, 0.3, 0.3, 0.3), a_adsr: (0.002, 0.4, 0.4, 0.35), chord: MIN9, chorus: 0.8, echo: (0.375, 0.3, 0.2), level: 0.1, ..base("Deep house chord (min 9)") },
    Patch { w1: Wave::Tri, w2: Wave::Saw, semi2: 12.0, mix2: 0.4, cutoff: 2600.0, res: 0.15, env_amt: 1.4, f_adsr: (0.001, 0.2, 0.25, 0.15), a_adsr: (0.001, 0.35, 0.3, 0.2), chord: MAJ7, chorus: 0.4, echo: (0.25, 0.25, 0.15), level: 0.175, ..base("Piano-house stab (maj 7)") },
    Patch { w1: Wave::Square, w2: Wave::Tri, semi2: 19.0, mix2: 0.45, cutoff: 3200.0, res: 0.1, env_amt: 0.5, f_adsr: (0.001, 0.1, 0.8, 0.05), a_adsr: (0.001, 0.05, 1.0, 0.06), lfo: (6.5, 0.05, 0.0, 0.0, 0.2), chorus: 0.7, level: 0.08, ..base("Garage organ") },
    Patch { w1: Wave::Saw, w2: Wave::Saw, det2: 9.0, mix2: 0.9, cutoff: 800.0, res: 0.45, env_amt: 0.5, f_adsr: (0.01, 0.4, 0.8, 0.3), a_adsr: (0.005, 0.3, 0.9, 0.3), lfo: (0.12, 0.0, 0.0, 1.6, 0.0), chord: MIN7, chorus: 0.7, level: 0.065, ..base("Filter-house chord") },
    Patch { w1: Wave::Pwm, w2: Wave::Saw, det2: 6.0, mix2: 0.5, cutoff: 1800.0, res: 0.1, env_amt: 0.4, f_adsr: (0.8, 1.0, 0.8, 1.2), a_adsr: (0.7, 1.0, 0.9, 1.5), lfo: (0.5, 0.0, 0.3, 0.0, 0.0), chorus: 1.0, level: 0.11, ..base("Detroit strings") },
    Patch { w1: Wave::Tri, cutoff: 4000.0, res: 0.1, env_amt: 0.3, a_adsr: (0.02, 0.2, 0.9, 0.2), lfo: (5.5, 0.25, 0.0, 0.0, 0.15), pitch_env: (-2.0, 0.08), glide: 0.05, mono: true, echo: (0.375, 0.4, 0.3), level: 0.115, ..base("House whistle lead") },
    Patch { w1: Wave::Pwm, w2: Wave::Pwm, semi2: 12.0, det2: 10.0, mix2: 0.5, cutoff: 1300.0, res: 0.35, env_amt: 0.6, f_adsr: (0.2, 0.6, 0.7, 0.8), a_adsr: (0.15, 0.5, 0.9, 0.9), lfo: (0.2, 0.0, 0.4, 0.7, 0.0), chorus: 1.0, level: 0.097, ..base("Warehouse pad") },
    Patch { w1: Wave::Super, w2: Wave::Square, semi2: -12.0, mix2: 0.3, spread: 0.5, cutoff: 1600.0, res: 0.3, env_amt: 2.2, f_adsr: (0.001, 0.25, 0.2, 0.2), a_adsr: (0.001, 0.35, 0.2, 0.25), chord: MIN, chorus: 0.6, echo: (0.25, 0.3, 0.2), level: 0.38, ..base("Big-room rave stab (minor)") },
    Patch { w1: Wave::Square, w2: Wave::Square, semi2: 7.0, mix2: 0.6, cutoff: 1900.0, res: 0.25, env_amt: 1.5, f_adsr: (0.001, 0.12, 0.1, 0.1), a_adsr: (0.001, 0.15, 0.1, 0.12), echo: (0.1875, 0.4, 0.3), level: 0.48, ..base("Bleep (bleep techno)") },
];

/// Balkan instruments, synthesized after the style (Noodle's own approximations, not samples)
pub const BALKAN: [Patch; 8] = [
    Patch { w1: Wave::Tri, w2: Wave::Saw, semi2: 12.0, mix2: 0.12, noise: 0.22, cutoff: 3200.0, res: 0.1, env_amt: 0.4, keytrack: 0.6, f_adsr: (0.05, 0.3, 0.8, 0.2), a_adsr: (0.07, 0.2, 0.92, 0.18), lfo: (5.2, 0.12, 0.0, 0.0, 0.35), mono: true, glide: 0.03, echo: (0.3, 0.2, 0.12), level: 0.126, ..base("Kaval (breathy)") },
    Patch { w1: Wave::Tri, noise: 0.35, sub: 0.15, cutoff: 2000.0, res: 0.15, env_amt: 0.5, keytrack: 0.5, f_adsr: (0.08, 0.4, 0.7, 0.3), a_adsr: (0.1, 0.3, 0.9, 0.3), lfo: (4.8, 0.1, 0.0, 0.1, 0.5), mono: true, glide: 0.04, echo: (0.34, 0.25, 0.15), level: 0.128, ..base("Kaval (low, dusky)") },
    Patch { w1: Wave::Pwm, w2: Wave::Saw, det2: 4.0, mix2: 0.5, cutoff: 4800.0, res: 0.35, env_amt: 0.3, keytrack: 0.5, f_adsr: (0.005, 0.2, 0.9, 0.05), a_adsr: (0.008, 0.05, 1.0, 0.04), lfo: (6.5, 0.04, 0.3, 0.0, 0.1), mono: true, glide: 0.015, level: 0.081, ..base("Gaida (chanter)") },
    Patch { w1: Wave::Square, w2: Wave::Saw, mix2: 0.6, cutoff: 6500.0, res: 0.45, env_amt: 0.6, keytrack: 0.5, f_adsr: (0.01, 0.2, 0.85, 0.05), a_adsr: (0.012, 0.1, 0.95, 0.05), lfo: (6.0, 0.06, 0.0, 0.0, 0.15), mono: true, glide: 0.02, level: 0.134, ..base("Zurna (shawm)") },
    Patch { w1: Wave::Saw, w2: Wave::Saw, det2: 7.0, mix2: 0.7, noise: 0.05, cutoff: 2400.0, res: 0.5, env_amt: 0.8, keytrack: 0.6, f_adsr: (0.06, 0.3, 0.75, 0.25), a_adsr: (0.07, 0.3, 0.9, 0.25), lfo: (5.8, 0.15, 0.0, 0.0, 0.3), mono: true, glide: 0.035, level: 0.157, ..base("Gadulka (bowed)") },
    Patch { w1: Wave::Saw, w2: Wave::Saw, semi2: 12.0, det2: 5.0, mix2: 0.6, cutoff: 1500.0, res: 0.3, env_amt: 2.4, keytrack: 0.5, f_adsr: (0.001, 0.25, 0.1, 0.25), a_adsr: (0.001, 0.6, 0.0, 0.4), vel_filter: 0.6, chorus: 0.5, level: 0.585, ..base("Tambura (plucked)") },
    Patch { w1: Wave::Saw, w2: Wave::Square, det2: 3.0, mix2: 0.3, cutoff: 1400.0, res: 0.2, env_amt: 2.2, keytrack: 0.5, f_adsr: (0.03, 0.3, 0.55, 0.1), a_adsr: (0.025, 0.15, 0.9, 0.08), lfo: (5.5, 0.1, 0.0, 0.0, 0.25), vel_filter: 0.7, mono: true, glide: 0.02, level: 0.129, ..base("Balkan brass (trumpet)") },
    Patch { w1: Wave::Square, w2: Wave::Tri, semi2: 12.0, mix2: 0.25, noise: 0.04, cutoff: 2600.0, res: 0.15, env_amt: 0.6, keytrack: 0.6, f_adsr: (0.02, 0.3, 0.8, 0.1), a_adsr: (0.025, 0.15, 0.95, 0.1), lfo: (6.2, 0.14, 0.0, 0.0, 0.2), mono: true, glide: 0.04, level: 0.075, ..base("Balkan clarinet") },
];

/// Lo-fi: soft, dusty, a bit out of focus (they sound their best through the lo-fi tape)
pub const LOFI: [Patch; 10] = [
    Patch { w1: Wave::Tri, w2: Wave::Square, semi2: 12.0, mix2: 0.12, cutoff: 1700.0, res: 0.1, env_amt: 1.3, keytrack: 0.5, f_adsr: (0.001, 0.7, 0.3, 0.5), a_adsr: (0.002, 1.4, 0.35, 0.5), vel_filter: 0.6, lfo: (4.2, 0.03, 0.0, 0.0, 0.0), chorus: 0.7, level: 0.252, ..base("Dusty e-piano") },
    Patch { w1: Wave::Tri, w2: Wave::Tri, semi2: 19.0, mix2: 0.14, cutoff: 2600.0, res: 0.05, env_amt: 1.0, keytrack: 0.5, f_adsr: (0.001, 0.4, 0.4, 0.4), a_adsr: (0.002, 1.8, 0.25, 0.6), vel_filter: 0.5, chorus: 0.5, level: 0.23, ..base("Mellow keys (tine)") },
    Patch { w1: Wave::Tri, cutoff: 1100.0, res: 0.05, env_amt: 1.6, keytrack: 0.6, f_adsr: (0.001, 0.5, 0.15, 0.4), a_adsr: (0.004, 1.2, 0.0, 0.6), vel_filter: 0.8, level: 0.29, ..base("Felt piano") },
    Patch { w1: Wave::Tri, w2: Wave::Saw, det2: 6.0, mix2: 0.25, cutoff: 1200.0, res: 0.1, env_amt: 0.8, f_adsr: (0.01, 0.6, 0.5, 0.5), a_adsr: (0.01, 0.8, 0.5, 0.6), chord: MIN9, chorus: 0.8, level: 0.08, ..base("Jazzy chord (min 9)") },
    Patch { w1: Wave::Tri, w2: Wave::Saw, det2: 6.0, mix2: 0.25, cutoff: 1300.0, res: 0.1, env_amt: 0.8, f_adsr: (0.01, 0.6, 0.5, 0.5), a_adsr: (0.01, 0.8, 0.5, 0.6), chord: MAJ9, chorus: 0.8, level: 0.085, ..base("Jazzy chord (maj 9)") },
    Patch { w1: Wave::Tri, sub: 0.7, cutoff: 520.0, res: 0.1, env_amt: 0.6, keytrack: 0.3, f_adsr: (0.005, 0.3, 0.6, 0.2), a_adsr: (0.008, 0.4, 0.85, 0.15), mono: true, glide: 0.05, level: 0.11, ..base("Warm sub bass") },
    Patch { w1: Wave::Pwm, w2: Wave::Saw, det2: 9.0, mix2: 0.4, cutoff: 850.0, res: 0.1, env_amt: 0.3, f_adsr: (1.2, 1.0, 0.8, 1.5), a_adsr: (1.0, 1.0, 0.9, 2.0), lfo: (0.15, 0.02, 0.3, 0.4, 0.0), chorus: 1.0, echo: (0.5, 0.3, 0.2), level: 0.122, ..base("Sleepy pad") },
    Patch { w1: Wave::Saw, cutoff: 800.0, res: 0.2, env_amt: 2.2, keytrack: 0.5, f_adsr: (0.001, 0.12, 0.0, 0.1), a_adsr: (0.001, 0.22, 0.0, 0.15), vel_filter: 0.6, chorus: 0.4, level: 1.31, ..base("Muted guitar pluck") },
    Patch { w1: Wave::Tri, noise: 0.12, cutoff: 2400.0, res: 0.1, env_amt: 0.3, a_adsr: (0.06, 0.2, 0.9, 0.3), lfo: (4.6, 0.12, 0.0, 0.0, 0.4), mono: true, glide: 0.04, echo: (0.375, 0.3, 0.2), level: 0.115, ..base("Tape flute") },
    Patch { w1: Wave::Tri, w2: Wave::Square, semi2: 24.0, mix2: 0.18, cutoff: 4000.0, res: 0.05, env_amt: 0.5, f_adsr: (0.001, 0.4, 0.2, 0.6), a_adsr: (0.001, 1.1, 0.0, 0.8), echo: (0.33, 0.35, 0.25), level: 0.3, ..base("Music box") },
];

pub const BANKS: [&[Patch]; 6] = [&PATCHES, &EURO, &ITALO, &HOUSE, &BALKAN, &LOFI];

#[derive(Clone, Copy, Default)]
struct Adsr {
    stage: u8,
    v: f32,
}

impl Adsr {
    fn tick(&mut self, (a, d, s, r): (f32, f32, f32, f32), dt: f32) -> f32 {
        match self.stage {
            1 => {
                self.v += dt / a.max(0.001);
                if self.v >= 1.0 {
                    self.v = 1.0;
                    self.stage = 2;
                }
            }
            2 => {
                self.v = s + (self.v - s) * (-dt * 4.0 / d.max(0.001)).exp();
                if (self.v - s).abs() < 1e-4 {
                    self.stage = 3;
                }
            }
            3 => self.v = s,
            4 => {
                self.v *= (-dt * 5.0 / r.max(0.003)).exp();
                if self.v < 1e-4 {
                    self.v = 0.0;
                    self.stage = 0;
                }
            }
            _ => {}
        }
        self.v
    }
}

#[derive(Clone, Copy, Default)]
struct Voice {
    key: i16,
    root: i16,
    vel: f32,
    hz: f32,
    target_hz: f32,
    ph: [f64; 9],
    sub_ph: f64,
    amp: Adsr,
    flt: Adsr,
    lad: [f32; 4],
    t: f32,
    noise: u32,
    /// per-note expression: bend (semitones), filter (octaves), gain, extra vibrato
    xb: f32,
    xf: f32,
    xg: f32,
    xv: f32,
}

#[inline]
fn blep(t: f64, dt: f64) -> f64 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

fn saw(ph: f64, dt: f64) -> f32 {
    (2.0 * ph - 1.0 - blep(ph, dt)) as f32
}

fn square(ph: f64, dt: f64, w: f64) -> f32 {
    let mut v = if ph < w { 1.0 } else { -1.0 };
    v += blep(ph, dt);
    v -= blep((ph + 1.0 - w).fract(), dt);
    v as f32
}

const SUPER_DET: [f64; 7] = [0.0, -0.11, 0.11, -0.06, 0.06, -0.02, 0.02];

pub struct Player {
    pub patch: Patch,
    sr: f32,
    v: Vec<Voice>,
    held: Vec<(u8, u8)>,
    bend: f32,
    modw: f32,
    expr: f32,
    vol: f32,
    sustain: bool,
    lfo_ph: f32,
    // chorus
    cbuf: Vec<f32>,
    cpos: usize,
    cph: f32,
    last_hz: f32,
    echo: [Vec<f32>; 2],
    epos: usize,
    mono_buf: Vec<f32>,
}

impl Player {
    pub fn new(patch: Patch, sr: f32) -> Self {
        let n = if patch.mono { 1 } else if patch.chord.is_empty() { 12 } else { 12 * patch.chord.len().max(1) };
        Player {
            patch,
            sr,
            v: vec![Voice { key: -1, noise: 0x1234_5678, ..Default::default() }; n],
            held: Vec::new(),
            bend: 0.0,
            modw: 0.0,
            expr: 1.0,
            vol: 0.79,
            sustain: false,
            lfo_ph: 0.0,
            cbuf: vec![0.0; (sr * 0.05) as usize],
            cpos: 0,
            cph: 0.0,
            last_hz: 0.0,
            echo: [vec![0.0; (sr * 1.1) as usize], vec![0.0; (sr * 1.1) as usize]],
            epos: 0,
            mono_buf: vec![0.0; 4096],
        }
    }

    /// A new patch while playing (the Synth view's knobs): sounding voices carry on with it;
    /// only a change of mono/poly or of the stacked chord resets the voices.
    pub fn set_patch(&mut self, p: Patch) {
        if p.mono != self.patch.mono || p.chord.len() != self.patch.chord.len() {
            let n = if p.mono { 1 } else if p.chord.is_empty() { 12 } else { 12 * p.chord.len().max(1) };
            self.v = vec![Voice { key: -1, noise: 0x1234_5678, ..Default::default() }; n];
            self.held.clear();
        }
        self.patch = p;
    }

    fn hz(key: u8) -> f32 {
        440.0 * 2f32.powf((key as f32 - 69.0) / 12.0)
    }

    fn trigger(&mut self, key: u8, vel: u8) {
        if !self.patch.mono && !self.patch.chord.is_empty() {
            for &iv in self.patch.chord {
                let k = (key as i16 + iv as i16).clamp(0, 127) as u8;
                self.trigger_one(k, key, vel);
            }
            return;
        }
        self.trigger_one(key, key, vel);
    }

    fn trigger_one(&mut self, key: u8, root: u8, vel: u8) {
        let target = Self::hz(key);
        if self.patch.mono {
            let v = &mut self.v[0];
            let legato = v.amp.stage != 0 && v.amp.stage != 4 && self.held.len() > 1;
            v.key = key as i16;
            v.root = root as i16;
            v.vel = vel as f32 / 127.0;
            v.target_hz = target;
            (v.xb, v.xf, v.xg, v.xv) = (0.0, 0.0, 1.0, 0.0);
            if self.patch.glide <= 0.0 || v.hz <= 0.0 {
                v.hz = target;
            }
            if !legato {
                v.amp.stage = 1;
                v.flt.stage = 1;
                v.t = 0.0;
            }
            return;
        }
        // free voice, else the quietest releasing one, else the oldest
        let i = self.v.iter().position(|v| v.amp.stage == 0).or_else(|| self.v.iter().enumerate().filter(|(_, v)| v.amp.stage == 4).min_by(|a, b| a.1.amp.v.partial_cmp(&b.1.amp.v).unwrap()).map(|x| x.0)).unwrap_or_else(|| self.v.iter().enumerate().max_by(|a, b| a.1.t.partial_cmp(&b.1.t).unwrap()).map(|x| x.0).unwrap_or(0));
        let v = &mut self.v[i];
        v.key = key as i16;
        v.root = root as i16;
        v.vel = vel as f32 / 127.0;
        v.target_hz = target;
        v.hz = if self.patch.glide > 0.0 && self.last_hz > 0.0 { self.last_hz } else { target };
        v.amp.stage = 1;
        v.flt.stage = 1;
        v.flt.v = 0.0;
        v.t = 0.0;
        (v.xb, v.xf, v.xg, v.xv) = (0.0, 0.0, 1.0, 0.0);
        // random start phases: the analog "life"
        for (k, p) in v.ph.iter_mut().enumerate() {
            v.noise = v.noise.wrapping_mul(1664525).wrapping_add(1013904223 + k as u32);
            *p = (v.noise >> 8) as f64 / (1u32 << 24) as f64;
        }
        self.last_hz = target;
    }

    pub fn note_on(&mut self, key: u8, vel: u8) {
        if vel == 0 {
            return self.note_off(key);
        }
        self.held.retain(|h| h.0 != key);
        self.held.push((key, vel));
        self.trigger(key, vel);
    }

    /// A mono voice jumps straight to its note (no glide from the last one).
    pub fn snap(&mut self) {
        if self.patch.mono {
            let v = &mut self.v[0];
            v.hz = v.target_hz;
        }
    }

    /// Per-note expression for `key` (and its stacked chord notes): bend (semitones), timbre
    /// (0..1, 0.5 = the patch as it is: lower is darker, higher brighter), pressure (0..1:
    /// louder, and past the middle a little vibrato).
    pub fn expr(&mut self, key: u8, bend: f32, timbre: f32, press: f32) {
        for v in self.v.iter_mut().filter(|v| v.root == key as i16 && v.amp.stage != 0 && v.amp.stage != 4) {
            v.xb = bend;
            v.xf = (timbre - 0.5) * 5.0;
            v.xg = 0.35 + press.clamp(0.0, 1.0) * 1.3;
            v.xv = ((press - 0.6) * 0.5).max(0.0);
        }
    }

    pub fn note_off(&mut self, key: u8) {
        self.held.retain(|h| h.0 != key);
        if self.patch.mono {
            if let Some(&(k, vel)) = self.held.last() {
                if self.v[0].root == key as i16 {
                    self.trigger(k, vel);
                }
                return;
            }
        }
        if self.sustain {
            return;
        }
        for v in self.v.iter_mut().filter(|v| v.root == key as i16 && v.amp.stage != 0) {
            v.amp.stage = 4;
            v.flt.stage = 4;
        }
    }

    pub fn cc(&mut self, n: u8, val: u8) {
        let x = val as f32 / 127.0;
        match n {
            1 => self.modw = x,
            7 => self.vol = x * x,
            11 => self.expr = x.powf(1.6),
            64 => {
                self.sustain = val >= 64;
                if !self.sustain {
                    let held: Vec<u8> = self.held.iter().map(|h| h.0).collect();
                    for v in self.v.iter_mut().filter(|v| v.amp.stage != 0 && !held.contains(&(v.root as u8))) {
                        v.amp.stage = 4;
                        v.flt.stage = 4;
                    }
                }
            }
            120 | 123 => self.all_off(n == 120),
            _ => {}
        }
    }

    pub fn bend(&mut self, v14: i32) {
        self.bend = (v14 - 8192) as f32 / 8192.0 * 2.0;
    }

    pub fn all_off(&mut self, hard: bool) {
        self.held.clear();
        self.sustain = false;
        for v in self.v.iter_mut() {
            if hard {
                v.amp = Adsr::default();
                v.key = -1;
            } else if v.amp.stage != 0 {
                v.amp.stage = 4;
                v.flt.stage = 4;
            }
        }
    }

    pub fn render(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len();
        let pt = self.patch;
        let sr = self.sr;
        let dt = 1.0 / sr;
        let any = self.v.iter().any(|v| v.amp.stage != 0);
        if !any && pt.chorus <= 0.0 && pt.echo.2 <= 0.0 {
            return;
        }
        let gain = pt.level * self.vol * self.expr;
        // reuse one buffer: no allocation on the audio thread
        let mut mono = std::mem::take(&mut self.mono_buf);
        if mono.len() < n {
            mono.resize(n, 0.0);
        }
        mono[..n].fill(0.0);
        if any {
            let lfo_inc = pt.lfo.0 * dt;
            let glide_k = if pt.glide > 0.0 { (-dt / pt.glide).exp() } else { 0.0 };
            for v in self.v.iter_mut() {
                if v.amp.stage == 0 {
                    continue;
                }
                let mut lph = self.lfo_ph;
                for i in 0..n {
                    lph = (lph + lfo_inc).fract();
                    let lfo = (lph * std::f32::consts::TAU).sin();
                    v.t += dt;
                    v.hz = v.target_hz + (v.hz - v.target_hz) * glide_k;
                    let vib_amt = if v.t > pt.lfo.4 { pt.lfo.1 } else { pt.lfo.1 * v.t / pt.lfo.4.max(0.001) } + self.modw * 0.35 + v.xv;
                    let penv = if pt.pitch_env.0 != 0.0 { pt.pitch_env.0 * (-v.t / pt.pitch_env.1.max(0.001)).exp() } else { 0.0 };
                    let hz = v.hz * 2f32.powf((self.bend + v.xb + lfo * vib_amt + if pt.sync { 0.0 } else { penv }) / 12.0);
                    let inc = (hz / sr) as f64;
                    let pw = (0.5 + lfo * pt.lfo.2 * 0.42) as f64;
                    let osc = |w: Wave, ph: &mut [f64; 9], base: usize, inc: f64| -> f32 {
                        match w {
                            Wave::Off => 0.0,
                            Wave::Saw => {
                                let s = saw(ph[base], inc);
                                ph[base] = (ph[base] + inc).fract();
                                s
                            }
                            Wave::Square => {
                                let s = square(ph[base], inc, 0.5);
                                ph[base] = (ph[base] + inc).fract();
                                s
                            }
                            Wave::Pwm => {
                                let s = square(ph[base], inc, pw);
                                ph[base] = (ph[base] + inc).fract();
                                s
                            }
                            Wave::Tri => {
                                let p = ph[base] as f32;
                                ph[base] = (ph[base] + inc).fract();
                                4.0 * (p - 0.5).abs() - 1.0
                            }
                            Wave::Super => {
                                let mut s = 0.0;
                                for k in 0..7 {
                                    let d = 1.0 + SUPER_DET[k] * pt.spread as f64 * 0.5;
                                    let ik = inc * d;
                                    s += saw(ph[k], ik) * if k == 0 { 1.0 } else { 0.62 };
                                    ph[k] = (ph[k] + ik).fract();
                                }
                                s * 0.3
                            }
                        }
                    };
                    let before = v.ph[0];
                    let s1 = osc(pt.w1, &mut v.ph, 0, inc);
                    let b2 = if pt.w1 == Wave::Super { 7 } else { 1 };
                    if pt.sync && v.ph[0] < before {
                        // osc 1 wrapped: restart osc 2 (hard sync)
                        v.ph[b2] = v.ph[0] * (1.0 + ((pt.semi2 + penv) / 12.0).exp2() as f64);
                        v.ph[b2] = v.ph[b2].fract();
                    }
                    let inc2 = inc * 2f64.powf(((pt.semi2 + pt.det2 / 100.0 + if pt.sync { penv } else { 0.0 }) / 12.0) as f64);
                    let s2 = if pt.w2 == Wave::Off { 0.0 } else { osc(pt.w2, &mut v.ph, b2, inc2) };
                    // a sync lead is mostly the synced oscillator, with a little of the master underneath
                    let s1 = if pt.sync { s1 * 0.25 } else { s1 };
                    v.sub_ph = (v.sub_ph + inc * 0.5).fract();
                    let sub = if v.sub_ph < 0.5 { 1.0 } else { -1.0 };
                    v.noise = v.noise.wrapping_mul(1664525).wrapping_add(1013904223);
                    let nz = (v.noise >> 9) as f32 / (1u32 << 22) as f32 - 1.0;
                    let x = s1 + s2 * if pt.sync { 1.0 } else { pt.mix2 } + sub * pt.sub + nz * pt.noise;
                    // filter: cutoff × envelope × keytrack × velocity × LFO, 4-pole ladder
                    let fe = v.flt.tick(pt.f_adsr, dt);
                    let oct = fe * pt.env_amt * (1.0 - pt.vel_filter + pt.vel_filter * v.vel) + (v.key as f32 - 60.0) / 12.0 * pt.keytrack + lfo * pt.lfo.3 + v.xf;
                    let fc = (pt.cutoff * 2f32.powf(oct)).clamp(20.0, sr * 0.45);
                    let g = 1.0 - (-std::f32::consts::TAU * fc / sr).exp();
                    let fb = pt.res * 3.9;
                    let inp = (x - fb * v.lad[3]).tanh();
                    v.lad[0] += g * (inp - v.lad[0]);
                    v.lad[1] += g * (v.lad[0] - v.lad[1]);
                    v.lad[2] += g * (v.lad[1] - v.lad[2]);
                    v.lad[3] += g * (v.lad[2] - v.lad[3]);
                    let a = v.amp.tick(pt.a_adsr, dt);
                    mono[i] += v.lad[3] * a * (0.4 + 0.6 * v.vel) * (1.0 + pt.res * 0.8) * v.xg;
                }
                if v.amp.stage == 0 {
                    v.key = -1;
                }
            }
            self.lfo_ph = (self.lfo_ph + lfo_inc * n as f32).fract();
        }
        // Juno-style chorus: two delay lines swept in opposite directions
        let len = self.cbuf.len();
        for i in 0..n {
            let x = mono[i] * gain;
            self.cbuf[self.cpos] = x;
            let (l, r) = if pt.chorus > 0.0 {
                self.cph = (self.cph + 0.5 * dt).fract();
                let m = (self.cph * std::f32::consts::TAU).sin();
                let tap = |d: f32, buf: &Vec<f32>, pos: usize| {
                    let ds = d * sr;
                    let i0 = ds as usize;
                    let fr = ds - i0 as f32;
                    let a = buf[(pos + len - i0) % len];
                    let b = buf[(pos + len - i0 - 1) % len];
                    a + (b - a) * fr
                };
                let dl = tap(0.0035 + 0.0018 * m, &self.cbuf, self.cpos);
                let dr = tap(0.0035 - 0.0018 * m, &self.cbuf, self.cpos);
                let c = pt.chorus * 0.7;
                (x * (1.0 - c * 0.4) + dl * c, x * (1.0 - c * 0.4) + dr * c)
            } else {
                (x, x)
            };
            self.cpos = (self.cpos + 1) % len;
            let (mut l, mut r) = (l, r);
            let _ = &mono;
            if pt.echo.2 > 0.0 {
                // ping-pong: left feeds right and back
                let el = self.echo[0].len();
                let d = ((pt.echo.0 * sr) as usize).clamp(1, el - 1);
                let rp = (self.epos + el - d) % el;
                let (yl, yr) = (self.echo[0][rp], self.echo[1][rp]);
                self.echo[0][self.epos] = (l + r) * 0.5 + yr * pt.echo.1;
                self.echo[1][self.epos] = yl * pt.echo.1;
                self.epos = (self.epos + 1) % el;
                l += yl * pt.echo.2;
                r += yr * pt.echo.2;
            }
            out_l[i] += l;
            out_r[i] += r;
        }
        self.mono_buf = mono;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stylophone voices sit at about the same loudness as the original.
    #[test]
    fn stylophone_voices_level() {
        let sr = 48000.0;
        let rms = |i: usize| {
            let mut p = Player::new(PATCHES[i], sr);
            p.note_on(57, 100);
            let (mut l, mut r) = (vec![0.0; 48000], vec![0.0; 48000]);
            p.render(&mut l, &mut r);
            (l.iter().map(|x| x * x).sum::<f32>() / l.len() as f32).sqrt()
        };
        let o = rms(12);
        for i in 14..30 {
            let k = rms(i) / o;
            eprintln!("{} {k:.2}", PATCHES[i].name);
            assert!((0.75..1.35).contains(&k), "{} at {k}", PATCHES[i].name);
        }
    }

    /// A little tune on the stylophone patches, slid note to note, to listen to: /tmp/stylo.wav
    #[test]
    #[ignore]
    fn stylophone_render() {
        let sr = 48000.0;
        let mut out = Vec::new();
        for (pi, tune) in (12..30usize).map(|i| (i, if i % 2 == 0 { &[(57u8, 0.3f32), (61, 0.3), (64, 0.6), (62, 0.3), (57, 0.8)][..] } else { &[(64u8, 0.4f32), (57, 1.0)][..] })).chain([(12usize, &[(57u8, 0.3f32), (59, 0.3), (61, 0.3), (62, 0.3), (64, 0.6), (64, 0.6), (66, 0.3), (66, 0.3), (66, 0.3), (66, 0.3), (64, 1.0)][..]), (13, &[(64, 0.4), (62, 0.4), (61, 0.4), (59, 0.4), (57, 1.4)][..])]) {
            let mut p = Player::new(PATCHES[pi], sr);
            let mut last: Option<u8> = None;
            for &(k, d) in tune {
                p.note_on(k, 100);
                if let Some(o) = last {
                    if o != k {
                        p.note_off(o);
                    } else {
                        p.note_off(o);
                        p.note_on(k, 100);
                    }
                }
                last = Some(k);
                let n = (d * sr) as usize;
                let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
                p.render(&mut l, &mut r);
                out.extend(l.iter().zip(r.iter()).flat_map(|(a, b)| [*a, *b]));
            }
            if let Some(o) = last {
                p.note_off(o);
            }
            let (mut l, mut r) = (vec![0.0; 24000], vec![0.0; 24000]);
            p.render(&mut l, &mut r);
            out.extend(l.iter().zip(r.iter()).flat_map(|(a, b)| [*a, *b]));
        }
        let peak = out.iter().fold(0f32, |a, b| a.max(b.abs()));
        let mut w = hound::WavWriter::create("/tmp/stylo.wav", hound::WavSpec { channels: 2, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int }).unwrap();
        for s in out {
            w.write_sample((s / peak * 0.8 * 32767.0) as i16).unwrap();
        }
        eprintln!("peak {peak}");
    }
    /// A finger's bend reaches its own note only: bend one of two notes up an octave.
    #[test]
    fn expression_bends_one_note() {
        let mut pt = PATCHES[0];
        pt.w2 = Wave::Off;
        pt.lfo = (0.0, 0.0, 0.0, 0.0, 0.0);
        pt.chorus = 0.0;
        pt.echo.2 = 0.0;
        pt.cutoff = 12000.0;
        pt.w1 = Wave::Tri;
        pt.sub = 0.0;
        pt.noise = 0.0;
        pt.res = 0.0;
        pt.pitch_env = (0.0, 0.1);
        pt.chord = &[];
        pt.mono = false;
        let crossings = |p: &mut Player| {
            let (mut l, mut r) = (vec![0.0; 48000], vec![0.0; 48000]);
            p.render(&mut l, &mut r);
            l[24000..].windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
        };
        let mut p = Player::new(pt, 48000.0);
        p.note_on(45, 100);
        let before = crossings(&mut p);
        p.expr(45, 12.0, 0.5, 0.5);
        let after = crossings(&mut p);
        assert!((after as f32 / before as f32 - 2.0).abs() < 0.15, "{before} → {after}");
        // another key's expression leaves it alone
        p.expr(50, -12.0, 0.5, 0.5);
        let still = crossings(&mut p);
        assert!((still as f32 - after as f32).abs() / (after as f32) < 0.05, "{after} → {still}");
    }

    #[test]
    fn every_patch_plays() {
        for pt in BANKS.iter().flat_map(|b| b.iter()).copied() {
            let mut p = Player::new(pt, 48000.0);
            for k in [57, 60, 64] {
                p.note_on(k, 100);
            }
            let mut peak = 0f32;
            for _ in 0..20 {
                let (mut l, mut r) = (vec![0.0; 960], vec![0.0; 960]);
                p.render(&mut l, &mut r);
                peak = l.iter().chain(r.iter()).fold(peak, |a, b| a.max(b.abs()));
            }
            assert!(peak > 0.02 && peak < 1.5 && peak.is_finite(), "{}: {peak}", pt.name);
        }
    }
}
