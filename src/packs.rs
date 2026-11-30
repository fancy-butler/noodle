// Noodle — free sample instruments you can download one at a time.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// Every entry is freely licensed (CC0 unless noted) and fetched straight
// from its authors' public GitHub repositories: only the instrument's .sfz
// and the samples it uses, into ~/.local/share/noodle/instruments.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy)]
pub enum Src {
    /// one .sfz in a GitHub repo (owner, repo, branch, path)
    Sfz(&'static str, &'static str, &'static str, &'static str),
    /// a whole SoundFont file (url, file name, licence url)
    Sf2(&'static str, &'static str, &'static str),
    /// built by Noodle from separate recordings (see pipe_pack.rs)
    Highland,
    /// Noodle's own .sfz (bundled in the app) playing samples from a GitHub repo: saved at that
    /// path in the repo's folder, so its sample paths resolve there (owner, repo, branch, path, text)
    Kit(&'static str, &'static str, &'static str, &'static str, &'static str),
}

#[derive(Clone, Copy)]
pub struct Pack {
    pub name: &'static str,
    pub group: &'static str,
    pub src: Src,
    pub credit: &'static str,
}

const VDRUMS: (&str, &str, &str) = ("sfzinstruments", "virtuosity_drums", "master");
/// The recorded drum kits (the drum machine offers them in its kit menu).
pub const KITS: &[Pack] = &[
    Pack { name: "Jazz kit (recorded)", group: "Drum kits", src: Src::Kit(VDRUMS.0, VDRUMS.1, VDRUMS.2, "Programs/Noodle jazz kit.sfz", include_str!("../sounds/kits/jazz.sfz")), credit: "Virtuosity Drums · Versilian Studios & Karoryfer Samples · CC0" },
    Pack { name: "Lo-fi kit (recorded)", group: "Drum kits", src: Src::Kit(VDRUMS.0, VDRUMS.1, VDRUMS.2, "Programs/Noodle lo-fi kit.sfz", include_str!("../sounds/kits/lofi.sfz")), credit: "Virtuosity Drums (vintage mic) · Versilian Studios & Karoryfer Samples · CC0" },
    Pack { name: "Balkan kit (recorded)", group: "Drum kits", src: Src::Kit(VCSL.0, VCSL.1, VCSL.2, "Membranophones/Noodle Balkan kit.sfz", include_str!("../sounds/kits/balkan.sfz")), credit: "VCSL · Versilian Studios · CC0" },
];

const VSCO: (&str, &str, &str) = ("sgossner", "VSCO-2-CE", "SFZ");
const VCSL: (&str, &str, &str) = ("sgossner", "VCSL", "sfz");
const fn vsco(name: &'static str, group: &'static str, path: &'static str) -> Pack {
    Pack { name, group, src: Src::Sfz(VSCO.0, VSCO.1, VSCO.2, path), credit: "VSCO 2 CE · Versilian Studios · CC0" }
}
const fn vcsl(name: &'static str, group: &'static str, path: &'static str) -> Pack {
    Pack { name, group, src: Src::Sfz(VCSL.0, VCSL.1, VCSL.2, path), credit: "VCSL · Versilian Studios · CC0" }
}

pub const PACKS: &[Pack] = &[
    Pack {
        name: "GeneralUser GS (better default bank)",
        group: "Sound bank",
        src: Src::Sf2("https://raw.githubusercontent.com/mrbumpy409/GeneralUser-GS/main/GeneralUser-GS.sf2", "GeneralUser-GS.sf2", "https://raw.githubusercontent.com/mrbumpy409/GeneralUser-GS/main/documentation/LICENSE.txt"),
        credit: "S. Christian Collins · free licence (use without restriction)",
    },
    Pack { name: "Great Highland chanter (recorded)", group: "Pipes & whistles", src: Src::Highland, credit: crate::pipe_pack::CREDIT },
    Pack { name: "Uilleann chanter (recorded)", group: "Pipes & whistles", src: Src::Sfz("fancy-butler", "noodle", "main", "sounds/uilleann-chanter-2/Uilleann chanter (recorded).sfz"), credit: "Uilleann chanter · recorded by Fancy Butler · CC0" },
    Pack { name: "Great Highland chanter (HFA)", group: "Pipes & whistles", src: Src::Sfz("fancy-butler", "noodle", "main", "sounds/highland-chanter-hfa/Great Highland chanter (HFA).sfz"), credit: "Harmonic Frontier Audio · CC BY-NC 4.0 (free for non-commercial use)" },
    Pack { name: "Highland drones (recorded)", group: "Pipes & whistles", src: Src::Sfz("fancy-butler", "noodle", "main", "sounds/highland-drones/Highland drones (recorded).sfz"), credit: "Highland drones · Iain McCurdy (Freesound 697813) · CC BY 4.0" },
    Pack { name: "Scottish smallpipes (recorded)", group: "Pipes & whistles", src: Src::Sfz("fancy-butler", "noodle", "main", "sounds/smallpipes-a/Scottish smallpipes (recorded).sfz"), credit: "Harmonic Frontier Audio · CC BY-NC 4.0 (free for non-commercial use)" },
    Pack { name: "Scottish smallpipes drones (recorded)", group: "Pipes & whistles", src: Src::Sfz("fancy-butler", "noodle", "main", "sounds/smallpipes-a-drones/Scottish smallpipes drones (recorded).sfz"), credit: "Harmonic Frontier Audio · CC BY-NC 4.0 (free for non-commercial use)" },
    Pack { name: "Uilleann drones (recorded)", group: "Pipes & whistles", src: Src::Sfz("fancy-butler", "noodle", "main", "sounds/uilleann-drones-2/Uilleann drones (recorded).sfz"), credit: "Uilleann drones · recorded by Fancy Butler · CC0" },
    Pack { name: "Uilleann regulators (recorded)", group: "Pipes & whistles", src: Src::Sfz("fancy-butler", "noodle", "main", "sounds/uilleann-regulators/Uilleann regulators (recorded).sfz"), credit: "Uilleann regulators · recorded by Fancy Butler · CC0" },
    Pack { name: "Whistle in D (recorded)", group: "Pipes & whistles", src: Src::Sfz("fancy-butler", "noodle", "main", "sounds/whistle-d-2/Whistle in D (recorded).sfz"), credit: "Wild metal whistle in D · recorded by Fancy Butler · CC0" },
    Pack { name: "Low D whistle (recorded)", group: "Pipes & whistles", src: Src::Sfz("fancy-butler", "noodle", "main", "sounds/whistle-low-d-2/Low D whistle (recorded).sfz"), credit: "Dixon low D whistle · recorded by Fancy Butler · CC0" },
    Pack { name: "Bagpipe in G (with drones)", group: "Pipes & whistles", src: Src::Sfz("freepats", "bagpipe", "main", "Bagpipe 20260806.sfz"), credit: "FreePats · Gilles Sadowski · CC0" },
    vcsl("Harmonica, chromatic (Hohner Super 64)", "Pipes & whistles", "Aerophones/Free Aerophones/Harmonica-Hohner-Super64 - Normal.sfz"),
    vcsl("Harmonica, chromatic (vibrato)", "Pipes & whistles", "Aerophones/Free Aerophones/Harmonica-Hohner-Super64 - Vib.sfz"),
    vcsl("Harmonica in C (Hohner Special 20)", "Pipes & whistles", "Aerophones/Free Aerophones/Harmonica-Hohner-Special20-C - Normal.sfz"),
    vcsl("Harmonica in F (Special 20, hand vibrato)", "Pipes & whistles", "Aerophones/Free Aerophones/Harmonica-Hohner-Special20-F - HandVib.sfz"),
    vcsl("Tenor saxophone (vibrato)", "Woodwinds", "Aerophones/Reed Aerophones/Tenor Saxophone - Vibrato.sfz"),
    vcsl("Saxello (vibrato)", "Woodwinds", "Aerophones/Reed Aerophones/Saxello - Vibrato.sfz"),
    vcsl("Soprano recorder", "Pipes & whistles", "Aerophones/Edge-blown Aerophones/Baroque Soprano Recorder - Sustain.sfz"),
    vcsl("Alto recorder (vibrato)", "Pipes & whistles", "Aerophones/Edge-blown Aerophones/Baroque Alto Recorder - SusVib.sfz"),
    vcsl("Tenor recorder (vibrato)", "Pipes & whistles", "Aerophones/Edge-blown Aerophones/Baroque Tenor Recorder - SusVib.sfz"),
    vcsl("Bass recorder", "Pipes & whistles", "Aerophones/Edge-blown Aerophones/Baroque Bass Recorder - Sustain.sfz"),
    Pack { name: "Ocarina (FreePats)", group: "Pipes & whistles", src: Src::Sfz("freepats", "ocarina1", "main", "Ocarina 20241002.sfz"), credit: "FreePats · Xavimart, Gonzalo, Roberto · CC0" },
    vcsl("Ocarina (vibrato)", "Pipes & whistles", "Aerophones/Edge-blown Aerophones/Ocarina, Typical - SusVib.sfz"),
    vcsl("Ocarina, small", "Pipes & whistles", "Aerophones/Edge-blown Aerophones/Ocarina, Small - Sustain.sfz"),
    vcsl("Ocarina (no vibrato)", "Pipes & whistles", "Aerophones/Edge-blown Aerophones/Ocarina, Typical - Sus.sfz"),
    vsco("Flute (vibrato)", "Woodwinds", "FluteSusVib.sfz"),
    vsco("Flute (no vibrato)", "Woodwinds", "FluteSusNV.sfz"),
    vsco("Flute (expressive)", "Woodwinds", "FluteExpVib.sfz"),
    vsco("Piccolo", "Woodwinds", "PiccoloSus.sfz"),
    vsco("Oboe (vibrato)", "Woodwinds", "OboeSusVib.sfz"),
    vsco("Clarinet", "Woodwinds", "ClarinetSus.sfz"),
    vsco("Bassoon", "Woodwinds", "BassoonSus.sfz"),
    vcsl("Tenor sax (vibrato)", "Woodwinds", "Aerophones/Reed Aerophones/Tenor Saxophone - Vibrato.sfz"),
    vcsl("Tenor sax (straight)", "Woodwinds", "Aerophones/Reed Aerophones/Tenor Saxophone - Non-Vibrato.sfz"),
    vcsl("Saxello (vibrato)", "Woodwinds", "Aerophones/Reed Aerophones/Saxello - Vibrato.sfz"),
    vcsl("Saxello (straight)", "Woodwinds", "Aerophones/Reed Aerophones/Saxello - Non-Vibrato.sfz"),
    vsco("Oboe (no vibrato)", "Woodwinds", "OboeSusNV.sfz"),
    vsco("Bassoon (vibrato)", "Woodwinds", "BassoonVib.sfz"),
    Pack { name: "Button accordion (FreePats)", group: "Free reeds", src: Src::Sfz("freepats", "button-accordion-HN", "main", "PRESET Button Accordion HN tuned.sfz"), credit: "FreePats Button Accordion HN · Hohner recorded by Jeff Stauffer · CC0" },
    vcsl("Harmonica, Special 20 in C", "Free reeds", "Aerophones/Free Aerophones/Harmonica-Hohner-Special20-C - Normal.sfz"),
    vcsl("Harmonica, Special 20 in C (vibrato)", "Free reeds", "Aerophones/Free Aerophones/Harmonica-Hohner-Special20-C - Vib.sfz"),
    vcsl("Chromatic harmonica, Super 64", "Free reeds", "Aerophones/Free Aerophones/Harmonica-Hohner-Super64 - Normal.sfz"),
    vcsl("Harmonica, Special 20 in C (soft)", "Free reeds", "Aerophones/Free Aerophones/Harmonica-Hohner-Special20-C - Soft.sfz"),
    vcsl("Harmonica, Special 20 in F", "Free reeds", "Aerophones/Free Aerophones/Harmonica-Hohner-Special20-F - Normal.sfz"),
    vcsl("Harmonica, Special 20 in F (hand vibrato)", "Free reeds", "Aerophones/Free Aerophones/Harmonica-Hohner-Special20-F - HandVib.sfz"),
    vcsl("Harmonica, Special 20 in F (accented)", "Free reeds", "Aerophones/Free Aerophones/Harmonica-Hohner-Special20-F - Accented.sfz"),
    vcsl("Chromatic harmonica, Super 64 (vibrato)", "Free reeds", "Aerophones/Free Aerophones/Harmonica-Hohner-Super64 - Vib.sfz"),
    vsco("French horn", "Brass", "FHornSus.sfz"),
    vsco("Trumpet (vibrato)", "Brass", "TrumpetSusVib.sfz"),
    vsco("Trombone", "Brass", "TromboneSus.sfz"),
    vsco("Tuba", "Brass", "TubaSus.sfz"),
    vcsl("Didgeridoo", "Brass", "Aerophones/Lip Aerophones/Didgeridoo.sfz"),
    vsco("Trombone (vibrato)", "Brass", "TromboneVib.sfz"),
    vsco("Trumpet, straight mute", "Brass", "TrumpetStraightMuteSus.sfz"),
    vsco("Trumpet, harmon mute", "Brass", "TrumpetHarmonMuteSus.sfz"),
    vsco("French horn, muted", "Brass", "FHornMute.sfz"),
    vsco("Solo violin", "Strings", "SViolinVib.sfz"),
    vsco("Violin section", "Strings", "ViolinEnsSusVib.sfz"),
    vsco("Viola section", "Strings", "ViolaEnsSusVib.sfz"),
    vsco("Cello section", "Strings", "CelloEnsSusVib.sfz"),
    vsco("Double bass", "Strings", "ContrabassSusVB.sfz"),
    vsco("Double bass, pizzicato", "Strings", "ContrabassPizz.sfz"),
    vsco("Solo violin, pizzicato", "Strings", "SViolinPizz.sfz"),
    vsco("Violin section, pizzicato", "Strings", "ViolinEnsPizz.sfz"),
    vsco("Violin section, tremolo", "Strings", "ViolinEnsTrem.sfz"),
    vsco("Cello section, pizzicato", "Strings", "CelloEnsPizz.sfz"),
    Pack { name: "Double bass, arco (Smolken)", group: "Strings", src: Src::Sfz("sfzinstruments", "dsmolken.double-bass", "master", "d_smolken_rubner_bass_arco.sfz"), credit: "Double bass · D. Smolken · CC0" },
    Pack { name: "Double bass, pizzicato (Smolken)", group: "Strings", src: Src::Sfz("sfzinstruments", "dsmolken.double-bass", "master", "d_smolken_rubner_bass_pizz.sfz"), credit: "Double bass · D. Smolken · CC0" },
    Pack { name: "Meatbass (bowed double bass)", group: "Strings", src: Src::Sfz("sfzinstruments", "karoryfer.meatbass", "master", "Programs/arco_basic.sfz"), credit: "Meatbass · Karoryfer Samples · CC0" },
    Pack { name: "Classical guitar (FreePats)", group: "Plucked", src: Src::Sfz("freepats", "spanish-classical-guitar", "main", "SpanishClassicalGuitar-20190618.sfz"), credit: "FreePats Spanish Classical Guitar · CC0" },
    Pack { name: "Banjo, 5-string (Kay)", group: "Plucked", src: Src::Sfz("sfzinstruments", "FlameStudios.Kay5StringBanjo", "master", "FS KayBanjo (release mw1).sfz"), credit: "FS Kay 5-String Banjo · FlameStudios, SFZ by S. Christian Collins · GPL-3.0-or-later" },
    vcsl("Folk harp", "Plucked", "Chordophones/Composite Chordophones/Folk Harp.sfz"),
    vcsl("Concert harp", "Plucked", "Chordophones/Composite Chordophones/Concert Harp.sfz"),
    vcsl("Strumstick", "Plucked", "Chordophones/Composite Chordophones/Strumstick.sfz"),
    vcsl("Đàn tranh (zither)", "Plucked", "Chordophones/Zithers/Dan Tranh - Normal.sfz"),
    vcsl("Bowed psaltery", "Plucked", "Chordophones/Zithers/Psaltery, Bowed and Plucked - LongBow.sfz"),
    vcsl("Kalimba (Kenya)", "Plucked", "Idiophones/Plucked Idiophones/Kalimba, Kenya.sfz"),
    vcsl("Mbira (Zimbabwe)", "Plucked", "Idiophones/Plucked Idiophones/Mbira dzaVadzimu Nyamaropa, Zimbabwe, Low B.sfz"),
    vcsl("Kalimba (Tanzania)", "Plucked", "Idiophones/Plucked Idiophones/Kalimba, Tanzania.sfz"),
    vcsl("Nyunga nyunga (Mozambique)", "Plucked", "Idiophones/Plucked Idiophones/Nyunga Nyunga, Mozambique, Low F.sfz"),
    vcsl("Đàn tranh (vibrato)", "Plucked", "Chordophones/Zithers/Dan Tranh - Vibrato.sfz"),
    vcsl("Psaltery, plucked", "Plucked", "Chordophones/Zithers/Psaltery, Bowed and Plucked - Pluck.sfz"),
    vcsl("Grand piano, Steinway B", "Keys", "Chordophones/Zithers/Grand Piano, Steinway B.sfz"),
    vcsl("Upright piano, Yamaha", "Keys", "Chordophones/Zithers/Upright Piano, Yamaha.sfz"),
    vcsl("Harpsichord, Flemish 8'", "Keys", "Chordophones/Zithers/Harpsichord, Flemish - 8'.sfz"),
    vcsl("Pipe organ", "Keys", "Aerophones/Edge-blown Aerophones/Pipe Organ - Loud.sfz"),
    vcsl("Renaissance organ 8'", "Keys", "Aerophones/Edge-blown Aerophones/Renaissance Organ - 8'.sfz"),
    vcsl("TX81Z FM piano", "Keys", "Electrophones/TX81Z - FM Piano.sfz"),
    vcsl("Harpsichord, French", "Keys", "Chordophones/Zithers/Harpsichord, French.sfz"),
    vcsl("Harpsichord, Italian", "Keys", "Chordophones/Zithers/Harpsichord, Italian.sfz"),
    vcsl("Harpsichord, English (lute stop)", "Keys", "Chordophones/Zithers/Harpsichord, English - Lute.sfz"),
    vcsl("Grand piano, Kawai", "Keys", "Chordophones/Zithers/Grand Piano, Kawai.sfz"),
    vcsl("Upright piano, Knight", "Keys", "Chordophones/Zithers/Upright Piano, Knight.sfz"),
    vcsl("TX81Z piano", "Keys", "Electrophones/TX81Z - Piano 1.sfz"),
    vcsl("TX81Z clavisynth", "Keys", "Electrophones/TX81Z - Clavisynth.sfz"),
    vcsl("Pipe organ, quiet", "Keys", "Aerophones/Edge-blown Aerophones/Pipe Organ - Quiet.sfz"),
    vcsl("Renaissance organ, full", "Keys", "Aerophones/Edge-blown Aerophones/Renaissance Organ - Full.sfz"),
    vsco("Upright piano (VSCO)", "Keys", "UprightPiano.sfz"),
    vsco("Church organ (VSCO)", "Keys", "OrganLoud.sfz"),
    Pack { name: "Rhodes electric piano (jRhodes3d)", group: "Keys", src: Src::Sfz("sfzinstruments", "jlearman.jRhodes3d", "master", "jRhodes3d-st-no-xfade.sfz"), credit: "jRhodes3d · Jeff Learman · samples CC BY-NC (free for your music)" },
    vcsl("Vibraphone", "Mallets & bells", "Idiophones/Struck Idiophones/Vibraphone - Soft Mallets.sfz"),
    vcsl("Marimba", "Mallets & bells", "Idiophones/Struck Idiophones/Marimba.sfz"),
    vcsl("Glockenspiel", "Mallets & bells", "Idiophones/Struck Idiophones/Glockenspiel.sfz"),
    vcsl("Tubular bells", "Mallets & bells", "Idiophones/Struck Idiophones/Tubular Bells 1.sfz"),
    vcsl("Hand bells, Nepalese", "Mallets & bells", "Idiophones/Struck Idiophones/Hand Bells, Nepalese.sfz"),
    vcsl("Wine glasses", "Mallets & bells", "Idiophones/Friction Idiophones/Wine Glasses - Slow.sfz"),
    vcsl("Xylophone", "Mallets & bells", "Idiophones/Struck Idiophones/Xylophone - Medium Mallets.sfz"),
    vcsl("Vibraphone, hard mallets", "Mallets & bells", "Idiophones/Struck Idiophones/Vibraphone - Hard Mallets.sfz"),
    vcsl("Vibraphone, bowed", "Mallets & bells", "Idiophones/Struck Idiophones/Vibraphone - Bowed.sfz"),
    vcsl("Balafon", "Mallets & bells", "Idiophones/Struck Idiophones/Balafon - Traditional Mallet.sfz"),
    vcsl("Hand chimes", "Mallets & bells", "Idiophones/Struck Idiophones/Hand Chimes.sfz"),
    vcsl("Tubular glockenspiel", "Mallets & bells", "Idiophones/Struck Idiophones/Tubular Glockenspiel.sfz"),
    vcsl("Slit drum", "Mallets & bells", "Idiophones/Struck Idiophones/Slit Drum.sfz"),
    vcsl("Frame drum", "Drums", "Membranophones/Struck Membranophones/Frame Drum.sfz"),
    vcsl("Darbuka", "Drums", "Membranophones/Struck Membranophones/Darbuka.sfz"),
    vcsl("Cajón", "Drums", "Idiophones/Struck Idiophones/Cajon.sfz"),
    vcsl("Bongos", "Drums", "Membranophones/Struck Membranophones/Bongos.sfz"),
    vcsl("Congas", "Drums", "Membranophones/Struck Membranophones/Conga.sfz"),
    vcsl("Tambourine", "Drums", "Idiophones/Struck Idiophones/Tambourine 1.sfz"),
    vcsl("Shaker", "Drums", "Idiophones/Struck Idiophones/Shaker, Large.sfz"),
    vcsl("Claves", "Drums", "Idiophones/Struck Idiophones/Claves.sfz"),
    vcsl("Cowbells", "Drums", "Idiophones/Struck Idiophones/Cowbells.sfz"),
    vcsl("Agogô bells", "Drums", "Idiophones/Struck Idiophones/Agogo Bells.sfz"),
    vcsl("Snare drum", "Drums", "Membranophones/Struck Membranophones/Snare Drum, Modern 1.sfz"),
    vcsl("Bass drum (concert)", "Drums", "Membranophones/Struck Membranophones/Bass Drum 1.sfz"),
    vcsl("Timpani", "Drums", "Membranophones/Struck Membranophones/Timpani 1 - Hit.sfz"),
    vsco("Orchestral percussion kit (GM keys)", "Drums", "GM-StylePerc.sfz"),
];

pub fn root() -> PathBuf {
    crate::sounds::user_dir().join("instruments")
}

/// Where an installed pack's playable file lives.
pub fn installed_path(p: &Pack) -> PathBuf {
    match p.src {
        // one component at a time, so on Windows it's all backslashes — the same path (and so the
        // same sound id) as the folder scan gives; "a/b" joined whole kept forward slashes
        Src::Sfz(owner, repo, _, path) | Src::Kit(owner, repo, _, path, _) => path.split('/').fold(root().join(format!("{owner}-{repo}")), |p, s| p.join(s)),
        Src::Sf2(_, file, _) => crate::sounds::user_dir().join("soundfonts").join(file),
        Src::Highland => crate::pipe_pack::sfz_path(),
    }
}

/// The pack the accordion's real reeds are made from.
pub fn reed_pack() -> &'static Pack {
    PACKS.iter().find(|p| p.name.starts_with("Harmonica, chromatic (Hohner Super 64)")).unwrap()
}

/// A recorded instrument that can stand in for a General MIDI program.
pub fn better_for_gm(prog: i32) -> Option<&'static Pack> {
    let name = match prog {
        0 | 1 => "Grand piano, Steinway B",
        4 | 5 => "Rhodes electric piano (jRhodes3d)",
        6 => "Harpsichord, Flemish 8'",
        8 | 9 => "Glockenspiel",
        11 => "Vibraphone",
        12 => "Marimba",
        13 => "Xylophone",
        14 => "Tubular bells",
        19 | 20 => "Pipe organ",
        21 | 23 => "Button accordion (FreePats)",
        22 => "Harmonica in C (Hohner Special 20)",
        24 => "Classical guitar (FreePats)",
        105 => "Banjo, 5-string (Kay)",
        40 => "Solo violin",
        42 => "Cello section",
        43 => "Double bass",
        45 => "Violin section, pizzicato",
        46 => "Concert harp",
        48 | 49 => "Violin section",
        56 => "Trumpet (vibrato)",
        57 => "Trombone",
        58 => "Tuba",
        59 => "Trumpet, harmon mute",
        60 => "French horn",
        64 => "Saxello (vibrato)",
        65 | 66 | 67 => "Tenor saxophone (vibrato)",
        68 => "Oboe (vibrato)",
        70 => "Bassoon",
        71 => "Clarinet",
        72 => "Piccolo",
        73 => "Flute (vibrato)",
        74 => "Soprano recorder",
        78 => "Whistle in D (recorded)",
        79 => "Ocarina (FreePats)",
        109 => "Bagpipe in G (with drones)",
        _ => return None,
    };
    PACKS.iter().find(|p| p.name == name)
}

/// Packs that aren't instruments to play from the keys (the drone loop is played by the Drone panel).
pub fn not_an_instrument(path: &Path) -> bool {
    // also the first uilleann chanter folder: Noodle 0.27 downloaded it, uilleann-chanter-2 replaces it
    let old = path.parent().and_then(|p| p.file_name()).map(|d| d == "uilleann-chanter").unwrap_or(false);
    old || path.file_name().map(|n| { let n = n.to_string_lossy(); n.contains("drones (recorded)") || n.contains("regulators (recorded)") }).unwrap_or(false)
}

pub fn installed(p: &Pack) -> bool {
    installed_path(p).exists()
}

#[derive(Clone)]
pub enum Status {
    Working(usize, usize),
    Done(PathBuf),
    Failed(String),
}

#[derive(Clone, Default)]
pub struct Downloads {
    pub state: Arc<Mutex<HashMap<&'static str, Status>>>,
}

fn encode(path: &str) -> String {
    path.split('/')
        .map(|seg| {
            seg.bytes()
                .map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn raw_url(owner: &str, repo: &str, branch: &str, path: &str) -> String {
    format!("https://raw.githubusercontent.com/{owner}/{repo}/{branch}/{}", encode(path))
}

fn fetch(url: &str) -> Result<Vec<u8>, String> {
    // GitHub throttles lots of downloads at once (429) and has the odd hiccup: wait and try again
    let mut last = String::new();
    for attempt in 0..5u32 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_secs(2u64.pow(attempt)));
        }
        match ureq::get(url).call() {
            Ok(mut r) => match r.body_mut().with_config().limit(512 * 1024 * 1024).read_to_vec() {
                Ok(b) => return Ok(b),
                Err(e) => last = format!("{url}: {e}"),
            },
            Err(ureq::Error::StatusCode(c)) if c == 429 || c >= 500 => last = format!("{url}: HTTP {c}"),
            Err(ureq::Error::StatusCode(c)) => return Err(format!("{url}: HTTP {c}")),
            Err(e) => last = format!("{url}: {e}"),
        }
    }
    Err(last)
}

/// "a/b/../c" → "a/c"
fn normalize(p: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for seg in p.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            s => out.push(s),
        }
    }
    out.join("/")
}

fn parent(p: &str) -> &str {
    p.rsplit_once('/').map(|x| x.0).unwrap_or("")
}


/// `sfz_refs` for one file of several: `default_path` comes in from the files before it
/// (the top .sfz's <control> applies to the regions its #includes hold) and goes out changed.
/// Samples a library keeps somewhere other than where its .sfz says: (where the .sfz looks,
/// where the files really are). VCSL filed the psaltery inside the Italian harpsichord's folder.
const MOVED: &[(&str, &str)] = &[("Chordophones/Zithers/Psaltery, Bowed and Plucked/", "Chordophones/Zithers/Harpsichord, Italian/Psaltery, Bowed and Plucked/")];

fn moved(f: &str) -> String {
    for (a, b) in MOVED {
        if let Some(rest) = f.strip_prefix(a) {
            return format!("{b}{rest}");
        }
    }
    f.to_string()
}

pub fn sfz_refs_in(text: &str, default_path: &mut String) -> (Vec<String>, Vec<String>) {
    let mut defines: Vec<(String, String)> = Vec::new();
    let mut includes = Vec::new();
    let mut samples = Vec::new();
    let mut in_control = false;
    // drop block comments
    let mut t = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("/*") {
        t.push_str(&rest[..i]);
        rest = rest[i..].find("*/").map(|j| &rest[i + j + 2..]).unwrap_or("");
    }
    t.push_str(rest);
    for raw in t.lines() {
        let mut line = raw.split("//").next().unwrap_or("").to_string();
        let tl = line.trim();
        if let Some(d) = tl.strip_prefix("#define") {
            let mut it = d.split_whitespace();
            if let (Some(k), Some(v)) = (it.next(), it.next()) {
                defines.push((k.to_string(), v.to_string()));
                defines.sort_by_key(|d| std::cmp::Reverse(d.0.len()));
            }
            continue;
        }
        // #include "file" anywhere on the line; what's around it is ordinary text
        if line.contains("#include") {
            let mut kept = String::new();
            let mut rest = line.as_str();
            while let Some(i) = rest.find("#include") {
                kept.push_str(&rest[..i]);
                let after = &rest[i + 8..];
                match after.find('"').and_then(|a| after[a + 1..].find('"').map(|b| (a, a + 1 + b))) {
                    Some((a, b)) => {
                        includes.push(after[a + 1..b].replace('\\', "/"));
                        rest = &after[b + 1..];
                    }
                    None => {
                        includes.push(after.trim().replace('\\', "/"));
                        rest = "";
                    }
                }
            }
            kept.push_str(rest);
            line = kept;
        }
        for (k, v) in &defines {
            line = line.replace(k.as_str(), v);
        }
        // headers on this line change the context
        let mut seg = line.as_str();
        loop {
            match seg.find('<') {
                Some(i) => {
                    scan_ops(&seg[..i], in_control, default_path, &mut samples);
                    let Some(j) = seg[i..].find('>') else { break };
                    in_control = seg[i + 1..i + j].trim() == "control";
                    seg = &seg[i + j + 1..];
                }
                None => {
                    scan_ops(seg, in_control, default_path, &mut samples);
                    break;
                }
            }
        }
    }
    samples.sort();
    samples.dedup();
    (includes, samples)
}

fn scan_ops(seg: &str, in_control: bool, default_path: &mut String, samples: &mut Vec<String>) {
    for (k, v) in crate::sampler::opcodes_pub(seg) {
        if in_control && k == "default_path" {
            *default_path = v.replace('\\', "/");
        } else if k == "sample" && !v.starts_with('*') {
            samples.push(format!("{default_path}{}", v.replace('\\', "/")));
        }
    }
}

impl Downloads {
    pub fn status(&self, name: &str) -> Option<Status> {
        self.state.lock().ok().and_then(|m| m.get(name).cloned())
    }

    fn set(&self, name: &'static str, s: Status) {
        if let Ok(mut m) = self.state.lock() {
            m.insert(name, s);
        }
    }

    pub fn start(&self, p: Pack, ctx: eframe::egui::Context) {
        if matches!(self.status(p.name), Some(Status::Working(..))) {
            return;
        }
        self.set(p.name, Status::Working(0, 1));
        let me = self.clone();
        std::thread::spawn(move || {
            let r = me.run(p, &ctx);
            me.set(p.name, match r {
                Ok(path) => Status::Done(path),
                Err(e) => Status::Failed(e),
            });
            ctx.request_repaint();
        });
    }

    fn run(&self, p: Pack, ctx: &eframe::egui::Context) -> Result<PathBuf, String> {
        match p.src {
            Src::Highland => {
                let dir = crate::pipe_pack::dir();
                let tmp = dir.with_extension("building");
                let _ = std::fs::remove_dir_all(&tmp);
                let me = self.clone();
                let c = ctx.clone();
                let progress = move |i: usize, n: usize| {
                    me.set(p.name, Status::Working(i, n));
                    c.request_repaint();
                };
                crate::pipe_pack::build(&tmp, &fetch, &progress)?;
                let _ = std::fs::remove_dir_all(&dir);
                std::fs::rename(&tmp, &dir).map_err(|e| e.to_string())?;
                Ok(crate::pipe_pack::sfz_path())
            }
            Src::Sf2(url, file, lic) => {
                let dir = crate::sounds::user_dir().join("soundfonts");
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let b = fetch(url)?;
                let tmp = dir.join(format!("{file}.part"));
                std::fs::write(&tmp, &b).map_err(|e| e.to_string())?;
                if let Ok(l) = fetch(lic) {
                    let _ = std::fs::write(dir.join(format!("{file}-LICENSE.txt")), l);
                }
                let dest = dir.join(file);
                std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
                Ok(dest)
            }
            Src::Sfz(..) | Src::Kit(..) => {
                let (owner, repo, branch, sfz, bundled) = match p.src {
                    Src::Kit(o, r, b, s, t) => (o, r, b, s, Some(t)),
                    Src::Sfz(o, r, b, s) => (o, r, b, s, None),
                    _ => unreachable!(),
                };
                let base = root().join(format!("{owner}-{repo}"));
                // the .sfz and anything it #includes
                let mut texts: Vec<(String, Vec<u8>)> = Vec::new();
                let mut todo = vec![sfz.to_string()];
                let mut dp = String::new();
                let mut samples = Vec::new();
                while let Some(f) = todo.pop() {
                    if texts.iter().any(|t| t.0 == f) || texts.len() > 64 {
                        continue;
                    }
                    // a kit's own .sfz comes with Noodle; everything else from the repo
                    let b = match bundled {
                        Some(t) if f == sfz => t.as_bytes().to_vec(),
                        _ => fetch(&raw_url(owner, repo, branch, &f))?,
                    };
                    let (inc, smp) = sfz_refs_in(&String::from_utf8_lossy(&b), &mut dp);
                    // includes are relative to the top .sfz's folder (SFZ spec)
                    let dir = parent(sfz).to_string();
                    for i in inc {
                        todo.push(normalize(&format!("{dir}/{i}")));
                    }
                    // samples are relative to the top-level .sfz's folder
                    let top = parent(sfz);
                    for s in smp {
                        samples.push(normalize(&format!("{top}/{s}")));
                    }
                    texts.push((f, b));
                }
                samples.sort();
                samples.dedup();
                let total = samples.len();
                let done = Arc::new(AtomicUsize::new(0));
                let queue = Arc::new(Mutex::new(samples));
                let err: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
                self.set(p.name, Status::Working(0, total));
                let mut workers = Vec::new();
                for _ in 0..6 {
                    let (q, d, e, base, me, ctx) = (queue.clone(), done.clone(), err.clone(), base.clone(), self.clone(), ctx.clone());
                    workers.push(std::thread::spawn(move || loop {
                        let Some(f) = q.lock().ok().and_then(|mut q| q.pop()) else { break };
                        if e.lock().map(|e| e.is_some()).unwrap_or(true) {
                            break;
                        }
                        let dest = base.join(&f);
                        if !dest.exists() {
                            // saved where the .sfz looks for it, fetched from where it really is
                            let from = moved(&f);
                            let r = fetch(&raw_url(owner, repo, branch, &from)).and_then(|b| {
                                if let Some(par) = dest.parent() {
                                    std::fs::create_dir_all(par).map_err(|e| e.to_string())?;
                                }
                                let tmp = dest.with_extension("part");
                                std::fs::write(&tmp, b).map_err(|e| e.to_string())?;
                                std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())
                            });
                            if let Err(x) = r {
                                if let Ok(mut e) = e.lock() {
                                    e.get_or_insert(x);
                                }
                                break;
                            }
                        }
                        let n = d.fetch_add(1, Relaxed) + 1;
                        me.set(p.name, Status::Working(n, total));
                        ctx.request_repaint();
                    }));
                }
                for w in workers {
                    let _ = w.join();
                }
                if let Some(e) = err.lock().ok().and_then(|e| e.clone()) {
                    return Err(e);
                }
                // the .sfz files last: an instrument only appears once all its samples are here
                for (f, b) in texts.iter().rev() {
                    let dest = base.join(f);
                    if let Some(par) = dest.parent() {
                        std::fs::create_dir_all(par).map_err(|e| e.to_string())?;
                    }
                    std::fs::write(&dest, b).map_err(|e| e.to_string())?;
                }
                let lic = base.join("LICENSE-CC0.txt");
                if !lic.exists() {
                    let _ = std::fs::write(&lic, format!("{}\nhttps://github.com/{owner}/{repo}\nCreative Commons CC0 1.0: https://creativecommons.org/publicdomain/zero/1.0/\n", p.credit));
                }
                Ok(base.join(sfz))
            }
        }
    }
}

/// Delete an installed instrument (only its .sfz; shared samples stay for other instruments).
pub fn remove(p: &Pack) {
    let _ = std::fs::remove_file(installed_path(p));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kits_resolve_to_their_samples() {
        // each kit's sample paths, from where its .sfz sits in the repo, land on real repo paths
        for k in KITS {
            let Src::Kit(_, _, _, sfz, text) = k.src else { panic!("{} isn't a kit", k.name) };
            let mut dp = String::new();
            let (inc, smp) = sfz_refs_in(text, &mut dp);
            assert!(inc.is_empty(), "{}: includes", k.name);
            assert!(smp.len() > 30, "{}: {} samples", k.name, smp.len());
            for s in smp {
                let p = normalize(&format!("{}/{s}", parent(sfz)));
                assert!(!p.contains(".."), "{}: {p}", k.name);
                assert!(p.starts_with("Samples/") || p.starts_with("Membranophones/Struck Membranophones/") || p.starts_with("Idiophones/Struck Idiophones/"), "{}: {p}", k.name);
                assert!(p.ends_with(".flac") || p.ends_with(".wav"), "{}: {p}", k.name);
            }
        }
    }

    #[test]
    fn refs_and_paths() {
        let (inc, smp) = sfz_refs("<control>\ndefault_path=Woodwinds\\Flute\\susvib\\\n<global> ampeg_release=0.7\n<region> sample=LDFlute A3.wav lokey=67 // c\n<region>\nsample=B 4#.wav\n#include \"x/common.sfzh\"\n");
        assert_eq!(smp, vec!["Woodwinds/Flute/susvib/B 4#.wav", "Woodwinds/Flute/susvib/LDFlute A3.wav"]);
        assert_eq!(inc, vec!["x/common.sfzh"]);
        assert_eq!(normalize("a/b/../c/./d.wav"), "a/c/d.wav");
        assert_eq!(encode("Aerophones/Ocarina, Small - Sustain.sfz"), "Aerophones/Ocarina%2C%20Small%20-%20Sustain.sfz");
        assert_eq!(encode("C#5_31.flac"), "C%235_31.flac");
    }

    #[test]
    fn gm_upgrades_exist() {
        for prog in [0, 4, 6, 8, 11, 12, 13, 14, 19, 22, 40, 42, 43, 45, 46, 48, 56, 57, 58, 59, 60, 66, 68, 70, 71, 72, 73, 74, 79, 109] {
            assert!(better_for_gm(prog).is_some(), "GM {prog}");
        }
        assert!(reed_pack().name.contains("Super 64"));
    }

    /// cargo test --release packs::tests::live -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live() {
        // a real instrument end to end: refs from the live repo, then load + play
        let names: Vec<String> = std::env::var("NOODLE_PACKS").map(|v| v.split('|').map(String::from).collect()).unwrap_or_else(|_| vec!["Bagpipe in G (with drones)".into(), "Flute (vibrato)".into(), "Soprano recorder".into()]);
        for name in names.iter().map(|s| s.as_str()) {
            let p = PACKS.iter().find(|p| p.name == name).unwrap();
            let d = Downloads::default();
            let path = d.run(*p, &eframe::egui::Context::default()).unwrap();
            let inst = crate::sampler::load(&path).unwrap();
            let looped = inst.regions.iter().filter(|r| r.loop_mode != crate::sampler::LoopMode::Off).count();
            println!("{}: {} regions, mono {} from {}, {} looped", inst.name, inst.regions.len(), inst.mono, inst.mono_from, looped);
            assert!(inst.regions.len() >= 8);
        }
    }
}

#[cfg(test)]
/// Sample files and #include files an SFZ refers to (relative to the SFZ's folder).
pub fn sfz_refs(text: &str) -> (Vec<String>, Vec<String>) {
    let mut dp = String::new();
    sfz_refs_in(text, &mut dp)
}
