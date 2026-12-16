// Noodle — fingering charts for the visual chanter / whistle / recorder / sopilka.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
//
// Every table here is transcribed from a reference chart the user supplied
// (see `source`). Nothing is derived from theory. Entries marked `check` were
// hard to read on the source chart and are flagged in the UI until confirmed.
//
// State strings, one character per hole in `holes` order (spaces ignored):
//   C = closed / pressed, O = open, H = half-covered, T = mostly covered (a sliver open)
// and after a `|`, a playing note shown with the fingering (shakuhachi meri / kari).

#[derive(Clone, Copy, PartialEq)]
pub enum Hole {
    /// finger hole on the front
    Front,
    /// thumb hole on the back (drawn to the side)
    Thumb,
    /// double hole (recorder): H = one of the pair covered
    Double,
    /// bottom end of the pipe: C = closed (resting on the knee, or ×-stopped)
    End,
    /// a key (C = pressed); drawn as a pill beside the previous hole, on its right
    Key,
    /// a key on the left of the holes (a flute's thumb and foot keys)
    KeyL,
    /// small key / trill key / bis key drawn between two holes
    Small,
}

pub struct Fing {
    pub midi: u8,
    pub states: &'static str,
    pub check: bool,
    /// an alternate fingering for a note that has a usual one before it in the chart
    pub alt: bool,
}

pub struct Chart {
    pub name: &'static str,
    pub source: &'static str,
    pub holes: &'static [(Hole, &'static str)],
    /// group break before these hole indices (gap between hands)
    pub breaks: &'static [usize],
    pub fings: &'static [Fing],
    pub note: &'static str,
    /// transposing instruments: (name, semitones sounding minus written).
    /// Chart notes are written pitch; empty = sounds as written.
    pub trans: &'static [(&'static str, i8)],
}

/// The chromatic sopilka family: one fingering, written in C, sounding in each size's key
/// (sopranino F5, prima/soprano C5, alto G4 or F4, tenor C4, bass F3).
const SOPILKAS: &[(&str, i8)] = &[("Prima / soprano in C", 12), ("Alto in G", 7), ("Alto in F", 5), ("Sopranino in F", 17), ("Tenor in C", 0), ("Bass in F", -7), ("Written pitch", 0)];

const fn f(midi: u8, states: &'static str) -> Fing {
    Fing { midi, states, check: false, alt: false }
}
const fn q(midi: u8, states: &'static str) -> Fing {
    Fing { midi, states, check: true, alt: false }
}
/// an alternate fingering (shown after the usual one, labelled "alt")
const fn a(midi: u8, states: &'static str) -> Fing {
    Fing { midi, states, check: false, alt: true }
}

use Hole::*;

const PIPE8: &[(Hole, &str)] = &[
    (Thumb, "LH thumb"),
    (Front, "LH 1st"),
    (Front, "LH 2nd"),
    (Front, "LH 3rd"),
    (Front, "RH 1st"),
    (Front, "RH 2nd"),
    (Front, "RH 3rd"),
    (Front, "RH 4th"),
];

pub const CHARTS: &[Chart] = &[
    Chart {
        name: "Great Highland chanter",
        source: "Northern Border Caledonia Pipe Band chart",
        holes: PIPE8,
        breaks: &[4],
        note: "Pipe music's C and F are played as C♯ and F♯.",
        trans: &[],
        fings: &[
            f(67, "CCCC CCCC"),
            f(69, "CCCC CCCO"),
            f(71, "CCCC CCOO"),
            f(73, "CCCC COOC"),
            f(74, "CCCC OOOC"),
            f(76, "CCCO CCCO"),
            f(78, "CCOO CCCO"),
            f(79, "COOO CCCO"),
            f(81, "OOOC CCCO"),
        ],
    },
    Chart {
        name: "Scottish smallpipes",
        source: "Scottish small pipe fingering chart",
        holes: PIPE8,
        breaks: &[4],
        note: "",
        trans: &[],
        fings: &[
            f(67, "CCCC CCCC"),
            f(69, "CCCC CCCO"),
            f(71, "CCCC CCOO"),
            f(73, "CCCC COOC"),
            f(74, "CCCC OOOC"),
            f(76, "CCCO CCCO"),
            f(78, "CCOO CCCO"),
            f(79, "COOO CCCO"),
            f(81, "OOOC CCCO"),
        ],
    },
    Chart {
        name: "Leicestershire smallpipes (covered)",
        source: "Basic gamut for Leicestershire smallpipes in D — covered fingering",
        holes: &[(Thumb, "T"), (Front, "1"), (Front, "2"), (Front, "3"), (Front, "4"), (Front, "5"), (Front, "6"), (Front, "7")],
        breaks: &[4, 7],
        note: "Covered (closed) fingering: one finger lifts per note.",
        trans: &[],
        fings: &[
            f(61, "CCCC CCC C"),
            f(62, "CCCC CCC O"),
            f(64, "CCCC CCO O"),
            f(66, "CCCC COC O"),
            f(67, "CCCC OCC O"),
            f(69, "CCCO CCC O"),
            f(71, "CCOC CCC O"),
            f(73, "COCC CCC O"),
            f(74, "OCCC CCC O"),
        ],
    },
    Chart {
        name: "Leicestershire smallpipes (open)",
        source: "Basic gamut for Leicestershire smallpipes in D — open fingering",
        holes: &[(Thumb, "T"), (Front, "1"), (Front, "2"), (Front, "3"), (Front, "4"), (Front, "5"), (Front, "6"), (Front, "7")],
        breaks: &[4, 7],
        note: "",
        trans: &[],
        fings: &[
            f(61, "CCCC CCC C"),
            f(62, "CCCC CCC O"),
            f(64, "CCCC CCO O"),
            f(66, "CCCC COO O"),
            f(67, "CCCC OOO O"),
            f(69, "CCCO OOO O"),
            f(71, "CCOO OOO O"),
            f(73, "COOO OOC O"),
            f(74, "OOOO OOC O"),
        ],
    },
    Chart {
        name: "Uilleann chanter",
        source: "Bigley Music Workshop uilleann pipes fingering chart",
        holes: &[
            (Thumb, "Thumb"),
            (Front, "LH 1st"),
            (Front, "LH 2nd"),
            (Front, "LH 3rd"),
            (Front, "RH 1st"),
            (Front, "RH 2nd"),
            (Front, "RH 3rd"),
            (Front, "RH 4th"),
            (End, "On the knee"),
            (Key, "C key"),
        ],
        breaks: &[4],
        note: "Second octave: stop the chanter on the knee and squeeze the bag harder.",
        trans: &[],
        fings: &[
            f(62, "CCCC CCCC O O"),
            f(63, "CCCC CCCO C O"),
            f(64, "CCCC CCOO C O"),
            f(66, "CCCC COCC C O"),
            f(67, "CCCC OOCC C O"),
            f(69, "CCCO CCCC C O"),
            f(71, "CCOO CCCC C O"),
            f(72, "COCC COCC C O"),
            f(73, "COCC CCCC C O"),
            f(74, "OCCC CCCC C O"),
            f(75, "CCCC CCCO C O"),
            f(76, "CCCC CCOO C O"),
            f(78, "CCCC COCO C O"),
            f(79, "CCCC OOCC C O"),
            f(81, "CCCO CCCC C O"),
            f(83, "CCOO CCCC C O"),
            q(84, "CCOO CCCC C C"),
            q(85, "CHOO CCCC C O"),
            f(86, "COCC COCC C O"),
        ],
    },
    Chart {
        name: "Recorder (soprano, German)",
        source: "Recorder fingering chart (after Yamaha)",
        holes: &[(Thumb, "Thumb"), (Front, "1"), (Front, "2"), (Front, "3"), (Front, "4"), (Front, "5"), (Double, "6"), (Double, "7")],
        breaks: &[4],
        note: "German fingering. The thumb is half-holed (pinched) for the top octave.",
        trans: &[],
        fings: &[
            f(72, "C CCCCC C C"),
            q(73, "C CCCCC C H"),
            f(74, "C CCCCC C O"),
            q(75, "C CCCCC H O"),
            f(76, "C CCCCC O O"),
            f(77, "C CCCCO O O"),
            f(78, "C CCCOC C C"),
            f(79, "C CCCOO O O"),
            f(80, "C CCOCC C O"),
            f(81, "C CCOOO O O"),
            f(82, "C COCCO O O"),
            f(83, "C COOOO O O"),
            f(84, "C OCOOO O O"),
            q(85, "C OOOOO O O"),
            f(86, "O OCOOO O O"),
            q(87, "O OCCCC C O"),
            f(88, "H CCCCC O O"),
            f(89, "H CCCCO O O"),
            q(90, "H CCCOC O C"),
            f(91, "H CCCOO O O"),
            f(92, "H CCCOC C C"),
            f(93, "H CCOOO O O"),
            f(94, "H CCOCC C O"),
            f(95, "H CCOCC O O"),
        ],
    },
    Chart {
        name: "Sopilka (prima)",
        source: "Аплікатура сопілки прима (Kyiv chart)",
        holes: &[
            (Thumb, "Upper thumb"),
            (Front, "1"),
            (Front, "2"),
            (Front, "3"),
            (Front, "4"),
            (Thumb, "Lower thumb"),
            (Front, "5"),
            (Front, "6"),
            (Front, "7"),
            (Front, "8"),
            (End, "Bottom end (×)"),
        ],
        breaks: &[5],
        note: "10-hole chromatic sopilka. × = close the bottom end. Written in C; pick your sopilka's size and key — the fingerings are the same across the family.",
        trans: SOPILKAS,
        fings: &[
            f(60, "C CCCC C CCCC O"),
            f(61, "C CCCC C CCCO O"),
            f(62, "C CCCC C CCOO O"),
            f(63, "C CCCC O CCOO O"),
            f(64, "C CCCC C COOO O"),
            f(65, "C CCCC C OOOO O"),
            f(66, "C CCCO C OOOO O"),
            f(67, "C CCOO C OOOO O"),
            f(68, "C COCC C CCCC O"),
            f(69, "C COOO C OOOO O"),
            f(70, "O OOOO C CCCC O"),
            f(71, "C OOOO C CCCC O"),
            f(72, "C CCCC C CCCC O"),
            f(73, "C CCCC C CCCO O"),
            f(74, "C CCCC C CCOO O"),
            f(75, "C CCCC O CCOO O"),
            f(76, "C CCCC C COOO O"),
            f(77, "C CCCC C OOOO O"),
            f(78, "C CCCO C OOOO O"),
            f(79, "C CCOO C OOOO O"),
            f(80, "C COCC C OOOO C"),
            f(81, "C COOO C OOOO O"),
            f(82, "O OOOO C CCCC O"),
            f(83, "C OOOO C CCCC O"),
            f(84, "C CCCC C CCCC O"),
            f(85, "C CCCC C CCCO O"),
            q(86, "C CCOO C OCCO C"),
            q(87, "C COCO C OCOO C"),
            f(88, "C CCCC C CCCC C"),
            f(89, "C CCCC C OOOO O"),
            f(90, "C CCCO C OOOO O"),
            f(91, "C CCCC C CCCC C"),
        ],
    },
    Chart {
        name: "Tin whistle",
        source: "The Whistle Shop whistle fingering chart",
        holes: &[(Front, "LH 1st"), (Front, "LH 2nd"), (Front, "LH 3rd"), (Front, "RH 1st"), (Front, "RH 2nd"), (Front, "RH 3rd")],
        breaks: &[3],
        note: "Upper octave: same fingering, blow harder. High C natural: OXO XXX.",
        trans: &[("D whistle", 0), ("E♭ whistle", 1), ("E whistle", 2), ("F whistle", 3), ("F♯ whistle", 4), ("G whistle", 5), ("A whistle", -5), ("B♭ whistle", -4), ("B whistle", -3), ("C whistle", -2), ("Low D whistle", -12)],
        fings: &[
            f(74, "CCC CCC"),
            f(76, "CCC CCO"),
            f(78, "CCC COO"),
            f(79, "CCC OOO"),
            f(81, "CCO OOO"),
            f(83, "COO OOO"),
            f(84, "OCC OOO"),
            f(85, "OOO OOO"),
            f(86, "OCC CCC"),
            f(88, "CCC CCO"),
            f(90, "CCC COO"),
            f(91, "CCC OOO"),
            f(93, "CCO OOO"),
            f(95, "COO OOO"),
            f(96, "OCO CCC"),
            f(97, "OOO OOO"),
        ],
    },
    Chart {
        name: "Flute (Boehm, B foot)",
        source: "Flute fingering chart (Dummies-style key diagram); checked against the QMG and Yamaha flute charts (A♯6, B6 and the alternates from Yamaha)",
        holes: &[
            (Thumb, "B thumb"),
            (Key, "B♭ thumb lever"),
            (Front, "LH 1st"),
            (Front, "LH 2nd"),
            (Front, "LH 3rd"),
            (Key, "G♯ key"),
            (Front, "RH 1st"),
            (Key, "B♭ side lever"),
            (Small, "D trill"),
            (Front, "RH 2nd"),
            (Small, "D♯ trill"),
            (Front, "RH 3rd"),
            (Key, "E♭ key"),
            (Key, "C♯ roller"),
            (Key, "C roller"),
            (Key, "B roller"),
            (Key, "gizmo"),
        ],
        breaks: &[6],
        note: "A♯/B♭: thumb + 1 + RH 1, or (alt) the B♭ thumb lever + 1, or (alt) 1 + the side lever.",
        trans: &[],
        fings: &[
            f(59, "CO CCC O COOCOC OCCCO"),
            f(60, "CO CCC O COOCOC OCCOO"),
            f(61, "CO CCC O COOCOC OCOOO"),
            f(62, "CO CCC O COOCOC OOOOO"),
            f(63, "CO CCC O COOCOC COOOO"),
            f(64, "CO CCC O COOCOO COOOO"),
            f(65, "CO CCC O COOOOO COOOO"),
            f(66, "CO CCC O OOOOOC COOOO"),
            f(67, "CO CCC O OOOOOO COOOO"),
            f(68, "CO CCC C OOOOOO COOOO"),
            f(69, "CO CCO O OOOOOO COOOO"),
            f(70, "CO COO O COOOOO COOOO"),
            a(70, "OC COO O OOOOOO COOOO"),
            a(70, "CO COO O OCOOOO COOOO"),
            f(71, "CO COO O OOOOOO COOOO"),
            f(72, "OO COO O OOOOOO COOOO"),
            f(73, "OO OOO O OOOOOO COOOO"),
            f(74, "CO OCC O COOCOC OOOOO"),
            f(75, "CO OCC O COOCOC COOOO"),
            f(76, "CO CCC O COOCOO COOOO"),
            f(77, "CO CCC O COOOOO COOOO"),
            f(78, "CO CCC O OOOOOC COOOO"),
            f(79, "CO CCC O OOOOOO COOOO"),
            f(80, "CO CCC C OOOOOO COOOO"),
            f(81, "CO CCO O OOOOOO COOOO"),
            f(82, "CO COO O COOOOO COOOO"),
            a(82, "OC COO O OOOOOO COOOO"),
            a(82, "CO COO O OCOOOO COOOO"),
            f(83, "CO COO O OOOOOO COOOO"),
            f(84, "OO COO O OOOOOO COOOO"),
            f(85, "OO OOO O OOOOOO COOOO"),
            f(86, "CO OCC O OOOOOO COOOO"),
            f(87, "CO CCC C COOCOC COOOO"),
            f(88, "CO CCO O COOCOO COOOO"),
            f(89, "CO COC O COOOOO COOOO"),
            f(90, "CO COC O OOOOOC COOOO"),
            f(91, "OO CCC O OOOOOO COOOO"),
            f(92, "OO OCC C OOOOOO COOOO"),
            a(92, "OO OCC C OOOCOC COOOO"),
            f(93, "CO OCO O COOOOO COOOO"),
            f(94, "CO OOO O COCOOO OOOOO"),
            f(95, "CO COC O OOOOCO OOOOO"),
            f(96, "OO CCC C COOOOO OOOOC"),
            q(97, "OO OCO O COOOOO OCCOO"),
            q(98, "CO OOC O COOCOO OCCOO"),
            f(99, "CO CCC C COCOOC COOOO"),
            q(100, "OO CCO O OOOOCC CCOOO"),
        ],
    },
    Chart {
        name: "Saxophone",
        source: "Saxophone fingering chart (checked against McGill Music Sax School chart)",
        holes: &[
            (Thumb, "octave key"),
            (Front, "LH 1st"),
            (Key, "palm D"),
            (Key, "palm E♭"),
            (Key, "palm F"),
            (Small, "bis"),
            (Front, "LH 2nd"),
            (Front, "LH 3rd"),
            (Key, "G♯"),
            (Key, "low C♯"),
            (Key, "low B"),
            (Key, "low B♭"),
            (Front, "RH 1st"),
            (Key, "side B♭"),
            (Key, "side E"),
            (Front, "RH 2nd"),
            (Front, "RH 3rd"),
            (Key, "E♭"),
            (Key, "low C"),
        ],
        breaks: &[12],
        note: "Same fingering on every sax; pick yours so the keyboard's concert pitch maps to your written note.",
        trans: &[("Alto (E♭)", -9), ("Tenor (B♭)", -14), ("Soprano (B♭)", -2), ("Baritone (E♭)", -21), ("Written pitch (EWI / Aerophone sax)", 0)],
        fings: &[
            f(58, "O C OOO O CC OOOC C OO CC OC"),
            f(59, "O C OOO O CC OOCO C OO CC OC"),
            f(60, "O C OOO O CC OOOO C OO CC OC"),
            f(61, "O C OOO O CC OCOO C OO CC OC"),
            f(62, "O C OOO O CC OOOO C OO CC OO"),
            f(63, "O C OOO O CC OOOO C OO CC CO"),
            f(64, "O C OOO O CC OOOO C OO CO OO"),
            f(65, "O C OOO O CC OOOO C OO OO OO"),
            f(66, "O C OOO O CC OOOO O OO CO OO"),
            f(67, "O C OOO O CC OOOO O OO OO OO"),
            f(68, "O C OOO O CC COOO O OO OO OO"),
            f(69, "O C OOO O CO OOOO O OO OO OO"),
            f(70, "O C OOO O CO OOOO O CO OO OO"),
            f(71, "O C OOO O OO OOOO O OO OO OO"),
            f(72, "O O OOO O CO OOOO O OO OO OO"),
            f(73, "O O OOO O OO OOOO O OO OO OO"),
            f(74, "C C OOO O CC OOOO C OO CC OO"),
            f(75, "C C OOO O CC OOOO C OO CC CO"),
            f(76, "C C OOO O CC OOOO C OO CO OO"),
            f(77, "C C OOO O CC OOOO C OO OO OO"),
            f(78, "C C OOO O CC OOOO O OO CO OO"),
            f(79, "C C OOO O CC OOOO O OO OO OO"),
            f(80, "C C OOO O CC COOO O OO OO OO"),
            f(81, "C C OOO O CO OOOO O OO OO OO"),
            f(82, "C C OOO O CO OOOO O CO OO OO"),
            f(83, "C C OOO O OO OOOO O OO OO OO"),
            f(84, "C O OOO O CO OOOO O OO OO OO"),
            f(85, "C O OOO O OO OOOO O OO OO OO"),
            f(86, "C O COO O OO OOOO O OO OO OO"),
            f(87, "C O CCO O OO OOOO O OO OO OO"),
            f(88, "C O CCO O OO OOOO O OC OO OO"),
            f(89, "C O CCC O OO OOOO O OC OO OO"),
        ],
    },
    Chart {
        name: "Trumpet",
        source: "TrumpetStudio trumpet fingering chart (Michael Droste), checked against theonlinemetronome.com's table",
        holes: &[(Key, "valve 1"), (Key, "valve 2"), (Key, "valve 3")],
        breaks: &[],
        note: "Written pitch, F♯3–C6. Pick B♭ for a B♭ trumpet, cornet or flugelhorn so the keyboard's concert pitch maps to your written note.",
        trans: &[("B♭ trumpet / cornet / flugelhorn", -2), ("C trumpet", 0)],
        fings: &[
            f(54, "CCC"),
            f(55, "COC"),
            f(56, "OCC"),
            f(57, "CCO"),
            f(58, "COO"),
            f(59, "OCO"),
            f(60, "OOO"),
            f(61, "CCC"),
            f(62, "COC"),
            f(63, "OCC"),
            f(64, "CCO"),
            f(65, "COO"),
            f(66, "OCO"),
            f(67, "OOO"),
            f(68, "OCC"),
            f(69, "CCO"),
            f(70, "COO"),
            f(71, "OCO"),
            f(72, "OOO"),
            f(73, "CCO"),
            f(74, "COO"),
            f(75, "OCO"),
            f(76, "OOO"),
            f(77, "COO"),
            f(78, "OCO"),
            f(79, "OOO"),
            f(80, "OCC"),
            f(81, "CCO"),
            f(82, "COO"),
            f(83, "OCO"),
            f(84, "OOO"),
        ],
    },
    Chart {
        name: "Clarinet (Boehm)",
        source: "Woodwind Fingering Guide (wfg.woodwind.org, Timothy Reichard et al.), basic fingering chart for Boehm-system clarinet; checked against clarinetfingeringchart.com from E3 to E6",
        holes: &[
            (Key, "register key"),
            (Thumb, "thumb hole"),
            (Key, "A key"),
            (Key, "G♯ key"),
            (Front, "LH 1st"),
            (Front, "LH 2nd"),
            (Front, "LH 3rd"),
            (Key, "LH pinky E/B"),
            (Key, "LH pinky F/C"),
            (Key, "LH pinky F♯/C♯"),
            (Key, "LH pinky C♯/G♯"),
            (Key, "side key E♭/B♭"),
            (Front, "RH 1st"),
            (Front, "RH 2nd"),
            (Front, "RH 3rd"),
            (Small, "B/F♯ sliver"),
            (Key, "RH pinky E/B"),
            (Key, "RH pinky F/C"),
            (Key, "RH pinky F♯/C♯"),
            (Key, "RH pinky G♯/D♯"),
        ],
        breaks: &[12],
        note: "Written pitch. Low E, F and F♯ (and B, C, C♯ an octave and a fifth up) can be played with either little finger; the chart shows the first one the Guide lists.",
        trans: &[("B♭ clarinet", -2), ("A clarinet", -3), ("E♭ clarinet", 3), ("Bass clarinet (B♭)", -14), ("Written pitch", 0)],
        fings: &[
            f(52, "OCOOCCCCOOOOCCCOOOOO"), // E3  T 123E|123
            f(53, "OCOOCCCOOOOOCCCOOCOO"), // F3  T 123|123F
            f(54, "OCOOCCCOOCOOCCCOOOOO"), // F#3  T 123F#|123
            f(55, "OCOOCCCOOOOOCCCOOOOO"), // G3  T 123|123
            f(56, "OCOOCCCOOOOOCCCOOOOC"), // G#3  T 123|123G#
            f(57, "OCOOCCCOOOOOCCOOOOOO"), // A3  T 123|12-
            f(58, "OCOOCCCOOOOOCOOOOOOO"), // Bb3  T 123|1--
            f(59, "OCOOCCCOOOOOOCOOOOOO"), // B3  T 123|-2-
            f(60, "OCOOCCCOOOOOOOOOOOOO"), // C4  T 123|---
            f(61, "OCOOCCCOOOCOOOOOOOOO"), // C#4  T 123C#|---
            f(62, "OCOOCCOOOOOOOOOOOOOO"), // D4  T 12-|---
            f(63, "OCOOCCOOOOOCOOOOOOOO"), // D#4  T 12-|4---
            f(64, "OCOOCOOOOOOOOOOOOOOO"), // E4  T 1--|---
            f(65, "OCOOOOOOOOOOOOOOOOOO"), // F4  T ---|---
            f(66, "OOOOCOOOOOOOOOOOOOOO"), // F#4  1--|---
            f(67, "OOOOOOOOOOOOOOOOOOOO"), // G4  ---|---
            f(68, "OOOCOOOOOOOOOOOOOOOO"), // G#4  G#---|---
            f(69, "OOCOOOOOOOOOOOOOOOOO"), // A4  A---|---
            f(70, "COCOOOOOOOOOOOOOOOOO"), // Bb4  R A---|---
            a(70, "COCOOOOOOOOCOOOOOOOO"), // Bb4  R A + side key (resonance)
            f(71, "CCOOCCCCOOOOCCCOOOOO"), // B4  RT 123E|123
            f(72, "CCOOCCCOOOOOCCCOOCOO"), // C5  RT 123|123F
            f(73, "CCOOCCCOOCOOCCCOOOOO"), // C#5  RT 123F#|123
            f(74, "CCOOCCCOOOOOCCCOOOOO"), // D5  RT 123|123
            f(75, "CCOOCCCOOOOOCCCOOOOC"), // D#5  RT 123|123G#
            f(76, "CCOOCCCOOOOOCCOOOOOO"), // E5  RT 123|12-
            f(77, "CCOOCCCOOOOOCOOOOOOO"), // F5  RT 123|1--
            f(78, "CCOOCCCOOOOOOCOOOOOO"), // F#5  RT 123|-2-
            f(79, "CCOOCCCOOOOOOOOOOOOO"), // G5  RT 123|---
            f(80, "CCOOCCCOOOCOOOOOOOOO"), // G#5  RT 123C#|---
            f(81, "CCOOCCOOOOOOOOOOOOOO"), // A5  RT 12-|---
            f(82, "CCOOCCOOOOOCOOOOOOOO"), // Bb5  RT 12-|4---
            f(83, "CCOOCOOOOOOOOOOOOOOO"), // B5  RT 1--|---
            f(84, "CCOOOOOOOOOOOOOOOOOO"), // C6  RT ---|---
            f(85, "CCOOOCCOOOOOCCOOOOOO"), // C#6  RT -23|12-
            f(86, "CCOOOCCOOOOOCOOOOOOC"), // D6  RT -23|1--G#
            f(87, "CCOOOCCOOOOOCOOCOOOC"), // D#6  RT -23|1-B-G#
            f(88, "CCOOOCCOOOOOOOOOOOOC"), // E6  RT -23|---G#
            f(89, "CCOOOCCOOOCOOOOOOOOC"), // F6  RT -23C#|---G#
            f(90, "CCOOOCOOOOOOOOOOOOOC"), // F#6  RT -2-|---G#
            f(91, "CCOOOCOOOOOOCCOOOOOC"), // G6  RT -2-|12-G#
        ],
    },
    Chart {
        name: "Oboe",
        source: "Woodwind Fingering Guide (wfg.woodwind.org, Timothy Reichard et al.), basic fingering chart for oboe",
        holes: &[
            (Key, "octave key I (thumb)"),
            (Key, "octave key II"),
            (Front, "LH 1st (half-hole)"),
            (Front, "LH 2nd"),
            (Front, "LH 3rd"),
            (Key, "LH pinky G♯"),
            (Key, "LH pinky E♭"),
            (Key, "LH pinky low B"),
            (Key, "LH pinky low B♭"),
            (Small, "B trill key"),
            (Front, "RH 1st"),
            (Front, "RH 2nd"),
            (Small, "F key"),
            (Front, "RH 3rd"),
            (Key, "RH pinky low C"),
            (Key, "RH pinky C♯"),
            (Key, "RH pinky E♭"),
        ],
        breaks: &[10],
        note: "Half-filled LH 1st = half-hole. Third-octave fingerings (C♯6 up) vary a lot between oboes; they're flagged.",
        trans: &[],
        fings: &[
            f(58, "OOCCCOOOCOCCOCCOO"), // Bb3  123Bb|123C
            f(59, "OOCCCOOCOOCCOCCOO"), // B3  123B|123C
            f(60, "OOCCCOOOOOCCOCCOO"), // C4  123|123C
            f(61, "OOCCCOOOOOCCOCOCO"), // C#4  123|123C#
            f(62, "OOCCCOOOOOCCOCOOO"), // D4  123|123
            f(63, "OOCCCOOOOOCCOCOOC"), // Eb4  123|123Eb
            f(64, "OOCCCOOOOOCCOOOOO"), // E4  123|12-
            f(65, "OOCCCOOOOOCCCOOOO"), // F4  123|12F-
            f(66, "OOCCCOOOOOCOOOOOO"), // F#4  123|1--
            f(67, "OOCCCOOOOOOOOOOOO"), // G4  123|---
            f(68, "OOCCCCOOOOOOOOOOO"), // G#4  123G#|---
            f(69, "OOCCOOOOOOOOOOOOO"), // A4  12-|---
            f(70, "OOCCOOOOOOCOOOOOO"), // Bb4  12-|1--
            f(71, "OOCOOOOOOOOOOOOOO"), // B4  1--|---
            f(72, "OOCOOOOOOOCOOOOOO"), // C5  1--|1--
            f(73, "OOHCCOOOOOCCOCOCO"), // C#5  023|123C#
            f(74, "OOHCCOOOOOCCOCOOO"), // D5  023|123
            f(75, "OOHCCOOOOOCCOCOOC"), // Eb5  023|123Eb
            f(76, "COCCCOOOOOCCOOOOO"), // E5  I 123|12-
            f(77, "COCCCOOOOOCCCOOOO"), // F5  I 123|12F-
            f(78, "COCCCOOOOOCOOOOOO"), // F#5  I 123|1--
            f(79, "COCCCOOOOOOOOOOOO"), // G5  I 123|---
            f(80, "COCCCCOOOOOOOOOOO"), // G#5  I 123G#|---
            f(81, "OCCCOOOOOOOOOOOOO"), // A5  II 12-|---
            f(82, "OCCCOOOOOOCOOOOOO"), // Bb5  II 12-|1--
            f(83, "OCCOOOOOOOOOOOOOO"), // B5  II 1--|---
            f(84, "OCCOOOOOOOCOOOOOO"), // C6  II 1--|1--
            q(85, "OOOCCOOOOOCOOOCOO"), // C#6  -23|1--C
            q(86, "OOHCCOOOOOOOOOCOO"), // D6  023|---C
            q(87, "OOHCCOOOOCOCOCOOO"), // Eb6  023B|-23
            q(88, "COHCCCCOOOOCOCOOO"), // E6  I 023G#Eb|-23
            q(89, "COHCOCCOOOOCOCOOO"), // F6  I 02-G#Eb|-23
        ],
    },
    Chart {
        name: "Bassoon",
        source: "Woodwind Fingering Guide (wfg.woodwind.org, Timothy Reichard et al.), basic fingering chart for Heckel-system bassoon",
        holes: &[
            (Key, "LH thumb low B♭"),
            (Key, "LH thumb low B"),
            (Key, "LH thumb low C"),
            (Key, "LH thumb low D"),
            (Key, "whisper key"),
            (Key, "LH thumb C♯"),
            (Key, "A flick key"),
            (Front, "LH 1st (half-hole)"),
            (Front, "LH 2nd"),
            (Front, "LH 3rd"),
            (Key, "LH pinky E♭"),
            (Key, "LH pinky C♯"),
            (Key, "RH thumb B♭"),
            (Key, "RH thumb E"),
            (Key, "RH thumb F♯"),
            (Front, "RH 1st"),
            (Front, "RH 2nd"),
            (Front, "RH 3rd"),
            (Key, "RH pinky F"),
            (Key, "RH pinky G♯"),
        ],
        breaks: &[12],
        note: "Concert pitch (bass clef). Half-filled LH 1st = half-hole (the Guide gives ¼, ½ or ¾ for F♯3, G3, G♯3, G4, G♯4).",
        trans: &[],
        fings: &[
            f(34, "CCCCOOOCCCOOOCOCCCCO"), // Bb1  Bb B C D 123|E 123F
            f(35, "OCCCOOOCCCOOOCOCCCCO"), // B1  B C D 123|E 123F
            f(36, "OOCCOOOCCCOOOCOCCCCO"), // C2  C D 123|E 123F
            f(37, "OOCCOOOCCCOCOCOCCCCO"), // C#2  C D 123C#|E 123F
            f(38, "OOOCOOOCCCOOOCOCCCCO"), // D2  D 123|E 123F
            f(39, "OOOCOOOCCCCOOCOCCCCO"), // D#2  D 123Eb|E 123F
            f(40, "OOOOCOOCCCOOOCOCCCCO"), // E2  W 123|E 123F
            f(41, "OOOOCOOCCCOOOOOCCCCO"), // F2  W 123|123F
            f(42, "OOOOCOOCCCOOOOCCCCCO"), // F#2  W 123|F# 123F
            f(43, "OOOOCOOCCCOOOOOCCCOO"), // G2  W 123|123
            f(44, "OOOOCOOCCCOOOOOCCCOC"), // G#2  W 123|123G#
            f(45, "OOOOCOOCCCOOOOOCCOOO"), // A2  W 123|12-
            f(46, "OOOOCOOCCCOOCOOCCOOO"), // Bb2  W 123|Bb 12-
            f(47, "OOOOCOOCCCOOOOOCOOOO"), // B2  W 123|1--
            f(48, "OOOOCOOCCCOOOOOOOOOO"), // C3  W 123|---
            f(49, "OOOCCCOCCCOOOOOOOOOO"), // C#3  D C# W 123|---
            f(50, "OOOOCOOCCOOOOOOOOOOO"), // D3  W 12-|---
            f(51, "OOOOCOOCOCOOOOOOOOOO"), // D#3  W 1-3|---
            f(52, "OOOOCOOCOOOOOOOOOOOO"), // E3  W 1--|---
            f(53, "OOOOCOOOOOOOOOOOOOOO"), // F3  W ---|---
            f(54, "OOOOCOOHCCOOOOCCCCCO"), // F#3  W ¼23|F# 123F
            f(55, "OOOOCOOHCCCOOOOCCCOO"), // G3  W ½23Eb|123
            f(56, "OOOOCOOHCCOOOOOCCCOC"), // G#3  W ¾23|123G#
            f(57, "OOOOOOOCCCOOOOOCCOOO"), // A3  123|12-
            f(58, "OOOOOOOCCCOOCOOCCOOO"), // Bb3  123|Bb 12-
            f(59, "OOOOOOOCCCOOOOOCOOOO"), // B3  123|1--
            f(60, "OOOOOOOCCCOOOOOOOOOO"), // C4  123|---
            f(61, "OOOCOCOCCCOOOOOOOOOO"), // C#4  D C# 123|---
            f(62, "OOOOOOOCCOOOOOOOOOOO"), // D4  12-|---
            f(63, "OOOOOOOCCOOOOOOCCCOO"), // Eb4  12-|123
            f(64, "OOOOOOOCOCCOOOOCCCOO"), // E4  1-3Eb|123
            f(65, "OOOOOOOCOCCOOOOCCOOO"), // F4  1-3Eb|12-
            f(66, "OOOOOOOOCCCOCOOCCOOO"), // F#4  -23Eb|Bb 12-
            f(67, "OOOOCOOHCCCOOOOCOOCO"), // G4  W ½23Eb|1--F
            f(68, "OOOOCOOHCCCOOOOOOCOO"), // G#4  W ¾23Eb|--3
            f(69, "OOOOOCCCCCCOOOOOOCOO"), // A4  a C# 123Eb|--3
            f(70, "OOOOOCCCCCCOOOOCCOCO"), // Bb4  a C# 123Eb|12-F
        ],
    },
    Chart {
        name: "Ocarina (12-hole, alto C)",
        source: "Pure Ocarinas (pureocarinas.com): fingering system, high-note and accidental charts; low A and B from its 12-hole subhole diagram",
        holes: &[
            (Thumb, "left thumb"),
            (Front, "L index"),
            (Front, "L middle"),
            (Front, "L ring"),
            (Small, "L pinky"),
            (Thumb, "right thumb"),
            (Front, "R index"),
            (Front, "R middle"),
            (Front, "R ring"),
            (Small, "R pinky"),
            (Small, "L subhole"),
            (Small, "R subhole"),
        ],
        breaks: &[5, 10],
        note: "Taiwanese/Asian 12-hole system. Subholes are covered by sliding the middle finger forward over both holes. Half-filled = half-cover. Pure Ocarinas gives no A♯4, and its two charts disagree on high C, so that one is flagged.",
        trans: &[("Alto C", 0), ("Alto G", -5), ("Alto F", -7), ("Soprano C", 12), ("Soprano G", 7), ("Bass C", -12)],
        fings: &[
            f(69, "CCCCC CCCCC CC"),
            f(71, "CCCCC CCCCC OC"),
            f(72, "CCCCC CCCCC OO"),
            f(73, "CCCCC CCCCH OO"),
            f(74, "CCCCC CCCCO OO"),
            f(75, "CCCCC CCCOC OO"),
            f(76, "CCCCC CCCOO OO"),
            f(77, "CCCCC CCOOO OO"),
            f(78, "CCCCC COCOH OO"),
            f(79, "CCCCC COOOO OO"),
            f(80, "CCCOC COOCO OO"),
            f(81, "CCCOC COOOO OO"),
            f(82, "CCOOC COOCO OO"),
            f(83, "CCOOC COOOO OO"),
            q(84, "COOOC COOOO OO"),
            f(85, "OOOOC COOCO OO"),
            f(86, "OOOOC COOOO OO"),
            f(87, "OOCOC OOOOO OO"),
            f(88, "OOOOC OOOOO OO"),
            f(89, "OOOOO OOOOO OO"),
        ],
    },
    Chart {
        name: "Recorder (soprano, Baroque)",
        source: "Yamaha soprano recorder (Baroque) fingering chart",
        holes: &[(Thumb, "Thumb"), (Front, "1"), (Front, "2"), (Front, "3"), (Front, "4"), (Front, "5"), (Double, "6"), (Double, "7")],
        breaks: &[4],
        note: "Baroque (English) fingering: F is forked (4 open, 6 and 7 closed). H on the thumb = pinch it half open for the top octave.",
        trans: &[],
        fings: &[
            f(72, "C CCCCC C C"),
            f(73, "C CCCCC C H"),
            f(74, "C CCCCC C O"),
            f(75, "C CCCCC H O"),
            f(76, "C CCCCC O O"),
            f(77, "C CCCCO C C"),
            f(78, "C CCCOC C O"),
            f(79, "C CCCOO O O"),
            f(80, "C CCOCC H O"),
            f(81, "C CCOOO O O"),
            f(82, "C COCCO O O"),
            f(83, "C COOOO O O"),
            a(83, "C OCCOO O O"),
            f(84, "C OCOOO O O"),
            f(85, "O CCOOO O O"),
            a(85, "C OOOOO O O"),
            f(86, "O OCOOO O O"),
            f(87, "O OCCCC C O"),
            f(88, "H CCCCC O O"),
            f(89, "H CCCCO C O"),
            f(90, "H CCCOC O O"),
            f(91, "H CCCOO O O"),
            f(92, "H CCOCO O O"),
            f(93, "H CCOOO O O"),
            f(94, "H CCOCC C O"),
            f(95, "H CCOCC O O"),
            a(95, "H COOOC C C"),
            f(96, "H COOCC O O"),
            f(97, "H COCCC O C"),
        ],
    },
    Chart {
        name: "Fife (Yamaha, in C)",
        source: "Yamaha fife fingering chart (The Whistle Shop)",
        holes: &[(Thumb, "LH thumb"), (Front, "LH index"), (Front, "LH middle"), (Front, "LH third"), (Front, "RH index"), (Front, "RH middle"), (Front, "RH third"), (Front, "RH little")],
        breaks: &[4],
        note: "Yamaha's 8-hole fife: half-holes where the chart shows a half-filled circle. Written an octave below where it sounds, like a piccolo.",
        trans: &[("Fife (sounds an octave up)", 12), ("Written pitch", 0)],
        fings: &[
            f(60, "C CCC CCCC"),
            f(61, "C CCC CCCH"),
            f(62, "C CCC CCCO"),
            f(63, "C CCC CCHO"),
            f(64, "C CCC CCOC"),
            f(65, "C CCC COOC"),
            f(66, "C CCC OCCC"),
            f(67, "C CCC OOOC"),
            f(68, "C CCO CCCC"),
            f(69, "C CCO OOOC"),
            f(70, "C COC CCOC"),
            f(71, "C COO OOOC"),
            f(72, "O COO OOOC"),
            f(73, "O OOO OOOC"),
            f(74, "C OCC CCCO"),
            f(75, "C CCC CCHO"),
            f(76, "C CCC CCOC"),
            f(77, "C CCC COOC"),
            q(78, "C CCC OCOC"),
            f(79, "C CCC OOOC"),
            q(80, "C CCO COOC"),
            f(81, "C CCO OOOC"),
            f(82, "C COC OOOC"),
            f(83, "C COO OOOC"),
            f(84, "O COO OOOC"),
            f(85, "O OOO OOOC"),
            f(86, "O OCC OOOC"),
            q(88, "O CCC CCOC"),
        ],
    },
    Chart {
        name: "Sopilka (chromatic, in C)",
        source: "Standard fingering chart (10 holes) for Chromatic Sopilka Prima in C",
        holes: &[
            (Thumb, "Upper thumb"),
            (Front, "1"),
            (Front, "2"),
            (Front, "3"),
            (Front, "4"),
            (Thumb, "Lower thumb"),
            (Front, "5"),
            (Front, "6"),
            (Front, "7"),
            (Front, "8"),
            (End, "Bottom end (×)"),
        ],
        breaks: &[5],
        note: "10-hole chromatic sopilka, written in C (the prima sounds an octave higher). The same fingerings work on every size and key — pick yours. The low and middle octaves share fingerings (overblow); this chart never closes the bottom end — the Kyiv chart (Sopilka (prima)) does for some top notes.",
        trans: SOPILKAS,
        fings: &[
            f(60, "C CCCC C CCCC O"),
            f(61, "C CCCC C CCCO O"),
            f(62, "C CCCC C CCOO O"),
            f(63, "C CCCC O CCOO O"),
            f(64, "C CCCC C COOO O"),
            f(65, "C CCCC C OOOO O"),
            f(66, "C CCCO C OOOO O"),
            f(67, "C CCOO C OOOO O"),
            f(68, "C COCC C CCCC O"),
            f(69, "C COOO C OOOO O"),
            f(70, "O COOO C CCCC O"),
            f(71, "C OOOO C CCCC O"),
            f(72, "C CCCC C CCCC O"),
            f(73, "C CCCC C CCCO O"),
            f(74, "C CCCC C CCOO O"),
            f(75, "C CCCC O CCOO O"),
            f(76, "C CCCC C COOO O"),
            f(77, "C CCCC C OOOO O"),
            f(78, "C CCCO C OOOO O"),
            f(79, "C CCOO C OOOO O"),
            f(80, "C COCC C OOOO O"),
            f(81, "C COOO C OOOO O"),
            f(82, "O COOO C CCCC O"),
            f(83, "C OOOO C CCCC O"),
            f(84, "C CCCC C CCCC O"),
            f(85, "C CCCC C CCCO O"),
            f(86, "C CCCO C CCOO O"),
            f(87, "C COCO C OCCO O"),
            f(88, "C CCCC C CCCC O"),
            f(89, "C CCCC C OOOC O"),
            f(90, "C CCCO C OOCO O"),
            f(91, "C CCCO C CCCC O"),
        ],
    },
    Chart {
        name: "Bass clarinet (to low E♭)",
        source: "Bass Clarinet/Alto Clarinet/Contralto Clarinet Fingering Chart (W33F); checked against W26CLB and the Valanzola Master Bass Clarinet chart",
        holes: &[
            (Key, "register key"),
            (Thumb, "thumb hole"),
            (Key, "A key"),
            (Key, "G♯ key"),
            (Front, "LH 1st"),
            (Front, "LH 2nd"),
            (Front, "LH 3rd"),
            (Key, "LH pinky E/B"),
            (Key, "LH pinky F/C"),
            (Key, "LH pinky F♯/C♯"),
            (Key, "LH pinky C♯/G♯"),
            (Key, "side key E♭/B♭"),
            (Front, "RH 1st"),
            (Front, "RH 2nd"),
            (Front, "RH 3rd"),
            (Small, "B/F♯ sliver"),
            (Key, "RH pinky E/B"),
            (Key, "RH pinky F/C"),
            (Key, "RH pinky F♯/C♯"),
            (Key, "RH pinky G♯/D♯"),
            (Key, "low E♭ (RH pinky)"),
        ],
        breaks: &[12],
        note: "Written pitch, treble clef: sounds a major ninth lower. The same fingerings as the soprano clarinet up to G6, plus the low E♭ key; where a note has a left or right little-finger choice, the first one the W33F chart shows. The chart's harmonic fingerings for the top notes aren't shown.",
        trans: &[("Bass clarinet (B♭), treble clef", -14), ("Written pitch", 0)],
        fings: &[
            f(51, "OCOOCCCCOOOOCCCOOOOOC"), // Eb3  T 123E|123 + low Eb
            f(52, "OCOOCCCCOOOOCCCOOOOOO"), // E3  T 123E|123
            f(53, "OCOOCCCOOOOOCCCOOCOOO"), // F3  T 123|123F
            f(54, "OCOOCCCOOOOOCCCOOOCOO"), // F#3  T 123|123 + RH F#
            f(55, "OCOOCCCOOOOOCCCOOOOOO"), // G3  T 123|123
            f(56, "OCOOCCCOOOOOCCCOOOOCO"), // G#3  T 123|123G#
            f(57, "OCOOCCCOOOOOCCOOOOOOO"), // A3  T 123|12-
            f(58, "OCOOCCCOOOOOCOOOOOOOO"), // Bb3  T 123|1--
            f(59, "OCOOCCCOOOOOOCOOOOOOO"), // B3  T 123|-2-
            f(60, "OCOOCCCOOOOOOOOOOOOOO"), // C4  T 123|---
            f(61, "OCOOCCCOOOCOOOOOOOOOO"), // C#4  T 123C#|---
            f(62, "OCOOCCOOOOOOOOOOOOOOO"), // D4  T 12-|---
            f(63, "OCOOCCOOOOOCOOOOOOOOO"), // D#4  T 12-|4---
            f(64, "OCOOCOOOOOOOOOOOOOOOO"), // E4  T 1--|---
            f(65, "OCOOOOOOOOOOOOOOOOOOO"), // F4  T ---|---
            f(66, "OOOOCOOOOOOOOOOOOOOOO"), // F#4  1--|---
            f(67, "OOOOOOOOOOOOOOOOOOOOO"), // G4  ---|---
            f(68, "OOOCOOOOOOOOOOOOOOOOO"), // G#4  G#---|---
            f(69, "OOCOOOOOOOOOOOOOOOOOO"), // A4  A---|---
            f(70, "COCOOOOOOOOOOOOOOOOOO"), // Bb4  R A---|---
            a(70, "COCOOOOOOOOCOOOOOOOOO"), // Bb4  R A + side key (resonance)
            f(71, "CCOOCCCCOOOOCCCOOOOOO"), // B4  RT 123E|123
            f(72, "CCOOCCCOOOOOCCCOOCOOO"), // C5  RT 123|123F
            f(73, "CCOOCCCOOOOOCCCOOOCOO"), // C#5  RT 123|123 + RH C#
            f(74, "CCOOCCCOOOOOCCCOOOOOO"), // D5  RT 123|123
            f(75, "CCOOCCCOOOOOCCCOOOOCO"), // D#5  RT 123|123G#
            f(76, "CCOOCCCOOOOOCCOOOOOOO"), // E5  RT 123|12-
            f(77, "CCOOCCCOOOOOCOOOOOOOO"), // F5  RT 123|1--
            f(78, "CCOOCCCOOOOOOCOOOOOOO"), // F#5  RT 123|-2-
            f(79, "CCOOCCCOOOOOOOOOOOOOO"), // G5  RT 123|---
            f(80, "CCOOCCCOOOCOOOOOOOOOO"), // G#5  RT 123C#|---
            f(81, "CCOOCCOOOOOOOOOOOOOOO"), // A5  RT 12-|---
            f(82, "CCOOCCOOOOOCOOOOOOOOO"), // Bb5  RT 12-|4---
            f(83, "CCOOCOOOOOOOOOOOOOOOO"), // B5  RT 1--|---
            f(84, "CCOOOOOOOOOOOOOOOOOOO"), // C6  RT ---|---
            f(85, "CCOOOCCOOOOOCCOOOOOOO"), // C#6  RT -23|12-
            f(86, "CCOOOCCOOOOOCOOOOOOCO"), // D6  RT -23|1--G#
            f(87, "CCOOOCCOOOOOCOOCOOOCO"), // D#6  RT -23|1-B-G#
            f(88, "CCOOOCCOOOOOOOOOOOOCO"), // E6  RT -23|---G#
            f(89, "CCOOOCCOOOCOOOOOOOOCO"), // F6  RT -23C#|---G#
            f(90, "CCOOOCOOOOOOOOOOOOOCO"), // F#6  RT -2-|---G#
            f(91, "CCOOOCOOOOOOCCOOOOOCO"), // G6  RT -2-|12-G#
        ],
    },    Chart {
        name: "Flute (8-key simple system)",
        source: "Grey Larsen, The Essential Guide to Irish Flute and Tin Whistle, p. 454 (low register)",
        holes: &[(Front, "T1"), (KeyL, "C♮ key"), (Front, "T2"), (KeyL, "B♭ key"), (Front, "T3"), (Key, "G♯ key"), (Key, "long F♮ key"), (Front, "B1"), (Front, "B2"), (Key, "short F♮ key"), (Front, "B3"), (KeyL, "E♭ key"), (KeyL, "C♯ key"), (KeyL, "low C♮ key")],
        breaks: &[7],
        note: "Keyed wooden flute in D (Irish flute): the low register, from Grey Larsen's chart. Keys sit where they are on the flute: C♮, B♭ and the foot keys (E♭, C♯, C) on the left of the holes, G♯ and both F keys on the right. The second octave is the same fingerings blown harder. 'alt' fingerings are the lesser-used ones (small circles on the chart).",
        trans: &[("Flute in D", 0)],
        fings: &[
            f(60, "C O C O C O O C C O C O C C"), // C4
            f(61, "C O C O C O O C C O C O C O"), // C#4
            f(62, "C O C O C O O C C O C O O O"), // D4
            f(63, "C O C O C O O C C O C C O O"), // D#4
            f(64, "C O C O C O O C C O O O O O"), // E4
            f(65, "C O C O C O O C C C O O O O"), // F4
            a(65, "C O C O C O C C C O O O O O"), // F4
            a(65, "C O C O C O O C H O O O O O"), // F4
            f(66, "C O C O C O O C O O O O O O"), // F#4
            f(67, "C O C O C O O O O O O O O O"), // G4
            f(68, "C O C O C C O O O O O O O O"), // G#4
            f(69, "C O C O O O O O O O O O O O"), // A4
            f(70, "C O C C O O O O O O O O O O"), // A#4
            f(71, "C O O O O O O O O O O O O O"), // B4
            f(72, "O O C O C O O O O O O O O O"), // C5
            a(72, "C C O O O O O O O O O O O O"), // C5
            a(72, "H O O O O O O O O O O O O O"), // C5
            f(73, "O O O O O O O O O O O O O O"), // C#5
        ],
    },
    Chart {
        name: "Xiao (8-hole, in G)",
        source: "Fancy Butler's 8-hole xiao chart (slow, normal and strong octaves)",
        holes: &[(Thumb, "8 · thumb"), (Front, "7"), (Front, "6"), (Front, "5"), (Front, "4"), (Front, "3"), (Front, "2"), (Front, "1")],
        breaks: &[4],
        note: "8-hole xiao in G: all holes closed is D4 (5 in 1=G). The low octave is played slow and soft, the middle one normally, the top one strong. Turn on Jianpu to see the numbers for the key you're playing in.",
        trans: &[("Xiao in G", 0), ("Xiao in F", -2)],
        fings: &[
            f(62, "C CCC CCCC"), // D4
            f(63, "C CCC CCCH"), // D#4
            f(64, "C CCC CCCO"), // E4
            f(65, "C CCC CCOO"), // F4
            f(66, "C CCC COOO"), // F#4
            f(67, "C CCC OOOO"), // G4
            f(68, "C CCH OOOO"), // G#4
            f(69, "C CCO OOOO"), // A4
            f(70, "C COO OOOO"), // A#4
            f(71, "C OOO OOOO"), // B4
            f(72, "O CCC OOOO"), // C5
            f(73, "O OOO OOOO"), // C#5
            f(74, "C CCC CCCC"), // D5
            f(75, "C CCC CCCH"), // D#5
            f(76, "C CCC CCCO"), // E5
            f(77, "C CCC CCOO"), // F5
            f(78, "C CCC COOO"), // F#5
            f(79, "C CCC OOOO"), // G5
            f(80, "C CCH OOOO"), // G#5
            f(81, "C CCO OOOO"), // A5
            f(82, "C COO OOOO"), // A#5
            f(83, "C OOO OOOO"), // B5
            f(84, "C OCC CCOO"), // C6
            f(85, "O OOO OOOO"), // C#6
            f(86, "O CCC OOOO"), // D6
            f(87, "C CCH OOOC"), // D#6
            f(88, "C CCO OOOC"), // E6
            f(89, "C COO OOOC"), // F6
            f(90, "C HCC CCCC"), // F#6
            f(91, "C OCC OCCC"), // G6
        ],
    },
    Chart {
        name: "Dizi (6-hole, D qudi)",
        source: "Yueqi D qudi chart (Thrasher & Wong, 2011), sent by Fancy Butler",
        holes: &[(Front, "6"), (Front, "5"), (Front, "4"), (Front, "3"), (Front, "2"), (Front, "1")],
        breaks: &[3],
        note: "6-hole dizi in D (1=D): all holes closed is A4, the 5 below 1. Left hand on 6 5 4, right hand on 3 2 1; the membrane hole stays open. The second octave is the same fingerings overblown; G and B up top have two fingerings each. Turn on Jianpu to read the numbers.",
        trans: &[("D qudi", 0), ("C qudi", -2), ("E qudi", 2), ("A qudi", -5), ("G qudi", -7), ("F bangdi", 3), ("G bangdi", 5)],
        fings: &[
            f(69, "CCC CCC"), // A4
            f(71, "CCC CCO"), // B4
            f(73, "CCC COO"), // C#5
            f(74, "CCC OOO"), // D5
            f(76, "CCO OOO"), // E5
            f(78, "COO OOO"), // F#5
            f(79, "OCC OOO"), // G5
            f(80, "OOO OOO"), // G#5
            f(81, "OCC CCC"), // A5
            f(83, "CCC CCO"), // B5
            f(85, "CCC COO"), // C#6
            f(86, "CCC OOO"), // D6
            f(88, "CCO OOO"), // E6
            f(90, "COO OOO"), // F#6
            f(91, "OCC CCO"), // G6
            a(91, "HOO OOO"), // G6
            f(92, "OOO CCC"), // G#6
            f(93, "OCC CCC"), // A6
            f(95, "CCO CCO"), // B6
            a(95, "CCO OOC"), // B6
        ],
    },
    Chart {
        name: "Shakuhachi (5-hole, 1.8 in D)",
        source: "Fancy Butler's 5-hole shakuhachi chart (otsu, kan and dai kan, with meri), kan ro and dai kan ha checked against the Renzoh Studio chart; sizes from the shaku length table",
        holes: &[(Thumb, "5 · thumb"), (Front, "4"), (Front, "3"), (Front, "2"), (Front, "1")],
        breaks: &[3],
        note: "1.8 shakuhachi: ro (all closed) is D4. meri = chin down (lip covers more of the utaguchi) to bend the note down, dai meri = further; kari = chin up. The kan octave is the otsu fingerings blown harder; dai kan has its own. ◒ = hole mostly covered.",
        trans: &[("1.8 in D", 0), ("1.3 in G", 5), ("1.4 in F♯", 4), ("1.5 in F", 3), ("1.6 in E", 2), ("1.7 in E♭", 1), ("1.9 in C♯", -1), ("2.0 in C", -2), ("2.1 in B", -3), ("2.3 in B♭", -4), ("2.4 in A", -5), ("2.6 in G♯", -6), ("2.8 in G", -7)],
        fings: &[
            f(60, "C CC CC|dai meri"), // C4
            f(61, "C CC CC|meri"), // C#4
            f(62, "C CC CC|ro"), // D4
            f(63, "C CC CT|dai meri"), // D#4
            f(64, "C CC CH|meri"), // E4
            f(65, "C CC CO|tsu"), // F4
            f(66, "C CC HO|meri"), // F#4
            f(67, "C CC OO|re"), // G4
            f(68, "C CH OO|meri"), // G#4
            f(69, "C CO OO|chi"), // A4
            f(70, "C TO CC|dai meri"), // A#4
            f(71, "C HO CC|meri"), // B4
            f(72, "C OO CC|ri"), // C5
            f(73, "H OO CC|hi · meri"), // C#5
            f(74, "C CC CC|ro"), // D5
            f(75, "C CC CT|dai meri"), // D#5
            f(76, "C CC CH|meri"), // E5
            f(77, "C CC CO|tsu"), // F5
            f(78, "C CC HO|meri"), // F#5
            f(79, "C CC OO|re"), // G5
            f(80, "C CH OO|meri"), // G#5
            f(81, "C CO OO|chi"), // A5
            f(82, "C TO CC|dai meri"), // A#5
            f(83, "C HO CC|meri"), // B5
            f(84, "C OO CC|hi"), // C6
            f(85, "H OO CC|meri"), // C#6
            f(86, "H CC CC|ha"), // D6
            f(87, "O CC OC"), // D#6
            f(88, "H CO OO"), // E6
            f(89, "C CC CT"), // F6
            f(90, "C CC CO"), // F#6
            f(91, "C CC OO"), // G6
            f(92, "C OC OO"), // G#6
            f(93, "C OC CC"), // A6
            f(94, "O CC CO"), // A#6
            f(95, "O CO OO"), // B6
            f(96, "C CC OC"), // C7
            f(97, "C OC OC"), // C#7
            f(98, "C OO CC"), // D7
        ],
    },
];

/// Parsed states (0 open, 1 closed, 2 half, 3 three-quarters covered) for a chart entry.
/// Anything after a `|` is a playing note shown with the fingering (e.g. "meri").
pub fn parse(states: &str) -> Vec<u8> {
    states
        .split('|')
        .next()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            'C' => 1,
            'H' => 2,
            'T' => 3,
            _ => 0,
        })
        .collect()
}

/// The playing note after a fingering's `|`, if any ("meri", "dai meri").
pub fn tip(states: &str) -> Option<&str> {
    states.split_once('|').map(|x| x.1.trim()).filter(|s| !s.is_empty())
}

/// Find the fingering for `key`. With `any_octave`, falls back to the same
/// pitch class at the nearest octave on the chart. Returns (entry, exact?).
pub fn lookup(chart: &Chart, key: u8, any_octave: bool, tr: i8) -> Option<(&Fing, bool)> {
    let w = key as i32 - tr as i32;
    if !(0..128).contains(&w) {
        return None;
    }
    let key = w as u8;
    if let Some(e) = chart.fings.iter().find(|e| e.midi == key) {
        return Some((e, true));
    }
    if !any_octave {
        return None;
    }
    chart.fings.iter().filter(|e| e.midi % 12 == key % 12).min_by_key(|e| (e.midi as i32 - key as i32).abs()).map(|e| (e, false))
}

/// Which chart goes with a bagpipe (pipes::PIPES index), if any.
/// Which chart (and transposition) fits a sound, from its name. None = no fingering for it.
pub fn chart_for_sound(name: &str) -> Option<(usize, usize)> {
    let n = name.to_lowercase();
    let find = |prefix: &str| CHARTS.iter().position(|c| c.name.starts_with(prefix));
    let trans = |chart: usize, word: &str| CHARTS[chart].trans.iter().position(|t| t.0.to_lowercase().starts_with(word)).unwrap_or(0);
    if n.contains("uilleann") {
        return find("Uilleann").map(|c| (c, 0));
    }
    if n.contains("smallpipe") {
        return find("Scottish smallpipes").map(|c| (c, 0));
    }
    if n.contains("bagpipe") || n.contains("highland") || n.contains("chanter") {
        return find("Great Highland").map(|c| (c, 0));
    }
    if n.contains("shakuhachi") {
        return find("Shakuhachi").map(|c| (c, 0));
    }
    if n.contains("dizi") || n.contains("bangdi") || n.contains("qudi") {
        return find("Dizi").map(|c| (c, 0));
    }
    if n.contains("xiao") {
        return find("Xiao").map(|c| (c, 0));
    }
    if n.contains("sopilka") {
        return find("Sopilka").map(|c| (c, 0));
    }
    if n.contains("whistle") && !n.contains("train") && !n.contains("ball") {
        let c = find("Tin whistle")?;
        let t = if n.contains("low") { trans(c, "low d") } else { 0 };
        return Some((c, t));
    }
    if n.contains("recorder") && !n.contains("alto") && !n.contains("bass") {
        // soprano and tenor recorders share the C fingering
        return find("Recorder").map(|c| (c, 0));
    }
    if n.contains("irish flute") || n.contains("wooden flute") || n.contains("keyed flute") || n.contains("simple system") {
        return find("Flute (8-key").map(|c| (c, 0));
    }
    if (n.contains("flute") || n.contains("piccolo")) && !n.contains("pan") && !n.contains("shakuhachi") {
        return find("Flute").map(|c| (c, 0));
    }
    if n.contains("trumpet") || n.contains("cornet") || n.contains("flugel") {
        let c = find("Trumpet")?;
        let t = if n.contains(" c ") || n.ends_with(" c") { 1 } else { 0 };
        return Some((c, t));
    }
    if n.contains("clarinet") && n.contains("bass") {
        return find("Bass clarinet").map(|c| (c, 0));
    }
    if n.contains("fife") {
        return find("Fife").map(|c| (c, 0));
    }
    if n.contains("clarinet") {
        let c = find("Clarinet")?;
        let t = if n.contains("bass") { trans(c, "bass") } else if n.contains("e♭") || n.contains("eb ") { trans(c, "e♭") } else { 0 };
        return Some((c, t));
    }
    if n.contains("ocarina") {
        return find("Ocarina").map(|c| (c, 0));
    }
    if n.contains("oboe") {
        return find("Oboe").map(|c| (c, 0));
    }
    if n.contains("bassoon") && !n.contains("contra") {
        return find("Bassoon").map(|c| (c, 0));
    }
    if n.contains("sax") {
        let c = find("Saxophone")?;
        let t = ["alto", "tenor", "soprano", "bari"].iter().find(|w| n.contains(*w)).map(|w| trans(c, w)).unwrap_or(0);
        return Some((c, t));
    }
    None
}

pub fn chart_for_pipe(pipe: usize) -> Option<usize> {
    let name = match pipe {
        0 => "Great Highland chanter",
        1 => "Scottish smallpipes",
        3 => "Uilleann chanter",
        11 => "Leicestershire smallpipes (covered)",
        _ => return None,
    };
    CHARTS.iter().position(|c| c.name == name)
}

/// The modelled bagpipe (pipes::PIPES index) that a chart's sound is.
pub fn pipe_for_chart(chart: usize) -> Option<usize> {
    let n = CHARTS.get(chart)?.name;
    if n.starts_with("Great Highland") {
        Some(0)
    } else if n.starts_with("Scottish smallpipes") {
        Some(1)
    } else if n.starts_with("Uilleann") {
        Some(3)
    } else if n.starts_with("Leicestershire") {
        Some(11)
    } else {
        None
    }
}

/// Closed (covered) fingering: the chanter is stopped between notes, so they come out detached.
pub fn chart_is_closed(chart: usize) -> bool {
    CHARTS.get(chart).map(|c| c.name.contains("(covered)")).unwrap_or(false)
}


/// One trill (颤音) fingering on the 6-hole dizi, from the tremolo chart Fancy Butler sent
/// (6-hole-dizi-tr): start on `before`, alternate with `after`. `from` counts semitones above
/// all holes closed (5̣, the dizi's lowest note); `by` is the interval in semitones.
pub struct Trill {
    pub from: u8,
    pub by: u8,
    pub before: &'static str,
    pub after: &'static str,
    /// a footnote from the chart (TRILL_NOTES), 0 for none
    pub note: u8,
}

/// The chart's footnotes, translated.
pub const TRILL_NOTES: [&str; 6] = [
    "",
    "awkward: avoid if you can",
    "blow softly to bring the pitch down",
    "tends flat: give it more air",
    "overblown fingering, uncommon; most likely to work on a qudi",
    "start on the basic fingering, trill to the second one, then trill between the two",
];

pub const DIZI_TRILLS: &[Trill] = &[
    Trill { from: 0, by: 1, before: "CCC CCC", after: "CCC CCH", note: 1 },
    Trill { from: 0, by: 2, before: "CCC CCC", after: "CCC CCO", note: 0 },
    Trill { from: 0, by: 3, before: "CCC CCC", after: "CCC COC", note: 0 },
    Trill { from: 0, by: 4, before: "CCC CCC", after: "CCC COO", note: 0 },
    Trill { from: 1, by: 1, before: "CCC CCH", after: "CCC CCO", note: 0 },
    Trill { from: 1, by: 2, before: "CCC CCH", after: "CCC CHH", note: 1 },
    Trill { from: 1, by: 3, before: "CCC CCH", after: "CCC COH", note: 0 },
    Trill { from: 1, by: 4, before: "CCC CCH", after: "CCC OOH", note: 0 },
    Trill { from: 2, by: 1, before: "CCC CCO", after: "CCC COC", note: 0 },
    Trill { from: 2, by: 2, before: "CCC CCO", after: "CCC COO", note: 0 },
    Trill { from: 2, by: 3, before: "CCC CCO", after: "CCC OOO", note: 0 },
    Trill { from: 2, by: 4, before: "CCC CCO", after: "CCO CCC", note: 0 },
    Trill { from: 3, by: 1, before: "CCC CHO", after: "CCC COO", note: 0 },
    Trill { from: 3, by: 2, before: "CCC CHO", after: "CCC OHO", note: 0 },
    Trill { from: 3, by: 3, before: "CCC COC", after: "CCO CCC", note: 0 },
    Trill { from: 3, by: 4, before: "CCC CHO", after: "CCO OHO", note: 0 },
    Trill { from: 4, by: 1, before: "CCC COO", after: "CCC OOO", note: 0 },
    Trill { from: 4, by: 2, before: "CCC COO", after: "CCO CCO", note: 2 },
    Trill { from: 4, by: 3, before: "CCC COO", after: "CCO COO", note: 0 },
    Trill { from: 4, by: 4, before: "CCC COO", after: "COC COO", note: 0 },
    Trill { from: 5, by: 1, before: "CCC OOO", after: "CCO CCC", note: 0 },
    Trill { from: 5, by: 2, before: "CCC OOO", after: "CCO OOO", note: 0 },
    Trill { from: 5, by: 3, before: "CCC OOO", after: "COC OOO", note: 2 },
    Trill { from: 5, by: 4, before: "CCC OOO", after: "COO OOO", note: 0 },
    Trill { from: 6, by: 1, before: "CCO CCC", after: "CCO OOO", note: 0 },
    Trill { from: 6, by: 2, before: "CCO CCC", after: "COC CCC", note: 0 },
    Trill { from: 6, by: 3, before: "CCO CCC", after: "COO CCC", note: 0 },
    Trill { from: 6, by: 4, before: "CCO CCC", after: "OCC OCC", note: 0 },
    Trill { from: 7, by: 1, before: "CCO CCO", after: "COC CCO", note: 0 },
    Trill { from: 7, by: 2, before: "CCO OOO", after: "COO OOO", note: 0 },
    Trill { from: 7, by: 3, before: "CCO OOO", after: "OCO CCC", note: 2 },
    Trill { from: 7, by: 4, before: "CCO OOO", after: "OOO OOO", note: 3 },
    Trill { from: 8, by: 1, before: "COC CCO", after: "COO OOO", note: 0 },
    Trill { from: 8, by: 2, before: "COC CCO", after: "OOO CCO", note: 2 },
    Trill { from: 8, by: 3, before: "COC CCC", after: "OOO CCC", note: 3 },
    Trill { from: 8, by: 4, before: "COC OCC", after: "CCC CCC", note: 0 },
    Trill { from: 9, by: 1, before: "OCC CCH", after: "OCC OCH", note: 0 },
    Trill { from: 9, by: 2, before: "COO OOO", after: "OOO OOO", note: 3 },
    Trill { from: 9, by: 3, before: "COO CCC", after: "OCC CCC", note: 3 },
    Trill { from: 9, by: 4, before: "COO OOH", after: "CCC CCH", note: 0 },
    Trill { from: 10, by: 1, before: "OCC OOO", after: "OOO OOO", note: 2 },
    Trill { from: 10, by: 2, before: "OCC OCC", after: "OCC CCC", note: 0 },
    Trill { from: 10, by: 3, before: "OCC OCH", after: "CCC CCH", note: 0 },
    Trill { from: 10, by: 4, before: "OCC OCO", after: "CCC CCO", note: 0 },
    Trill { from: 11, by: 1, before: "OOO CCC", after: "OCC CCC", note: 3 },
    Trill { from: 11, by: 2, before: "OOO CCH", after: "HCC CCH", note: 3 },
    Trill { from: 11, by: 3, before: "OOO CCO", after: "HCC CCO", note: 3 },
    Trill { from: 11, by: 4, before: "OOO OOO", after: "HCC CHO", note: 0 },
    Trill { from: 12, by: 1, before: "CCC CCC", after: "CCC CCH", note: 1 },
    Trill { from: 12, by: 2, before: "CCC CCC", after: "CCC CCO", note: 0 },
    Trill { from: 12, by: 3, before: "CCC CCC", after: "CCC COC", note: 0 },
    Trill { from: 12, by: 4, before: "CCC CCC", after: "CCC COO", note: 0 },
    Trill { from: 13, by: 1, before: "CCC CCH", after: "CCC CCO", note: 0 },
    Trill { from: 13, by: 2, before: "CCC CCH", after: "CCC CHH", note: 1 },
    Trill { from: 13, by: 3, before: "CCC CCH", after: "CCC COH", note: 0 },
    Trill { from: 13, by: 4, before: "CCC CCH", after: "CCC OOH", note: 0 },
    Trill { from: 14, by: 1, before: "CCC CCO", after: "CCC COC", note: 0 },
    Trill { from: 14, by: 2, before: "CCC CCO", after: "CCC COO", note: 0 },
    Trill { from: 14, by: 3, before: "CCC CCO", after: "CCC OOO", note: 0 },
    Trill { from: 14, by: 4, before: "CCC CCO", after: "CCO COC", note: 0 },
    Trill { from: 15, by: 1, before: "CCC CHO", after: "CCC COO", note: 0 },
    Trill { from: 15, by: 2, before: "CCC COC", after: "CCC OOC", note: 0 },
    Trill { from: 15, by: 3, before: "CCC COC", after: "CCO COC", note: 2 },
    Trill { from: 15, by: 4, before: "CCC CHO", after: "CCO OHO", note: 0 },
    Trill { from: 16, by: 1, before: "CCC COO", after: "CCC OOO", note: 0 },
    Trill { from: 16, by: 2, before: "CCC COO", after: "CCO COC", note: 2 },
    Trill { from: 16, by: 3, before: "CCC COO", after: "CCO OOO", note: 0 },
    Trill { from: 16, by: 4, before: "CCC COO", after: "COC OOO", note: 0 },
    Trill { from: 17, by: 1, before: "CCC OOO", after: "CCO COO", note: 2 },
    Trill { from: 17, by: 2, before: "CCC OOO", after: "CCO OOO", note: 0 },
    Trill { from: 17, by: 3, before: "CCC OOO", after: "COC OOO", note: 2 },
    Trill { from: 17, by: 4, before: "CCC OOO", after: "COO OOO", note: 0 },
    Trill { from: 18, by: 1, before: "CCO COC", after: "CCO OOO", note: 0 },
    Trill { from: 18, by: 2, before: "CCH OOO", after: "CHH OOO", note: 2 },
    Trill { from: 18, by: 3, before: "CCO COC", after: "COO COC", note: 0 },
    Trill { from: 18, by: 4, before: "CCO COC", after: "OCO CCC", note: 0 },
    Trill { from: 19, by: 1, before: "CCO OOO", after: "COC OOO", note: 0 },
    Trill { from: 19, by: 2, before: "CCO OOO", after: "COO OOO", note: 0 },
    Trill { from: 19, by: 3, before: "CCO OOO", after: "OCO OOO", note: 2 },
    Trill { from: 19, by: 4, before: "CCO OOO", after: "OOO OOO", note: 3 },
    Trill { from: 20, by: 1, before: "COC OOO", after: "COO OOO", note: 0 },
    Trill { from: 20, by: 2, before: "CHO OOO", after: "OHO OOO", note: 2 },
    Trill { from: 20, by: 3, before: "COC OOO", after: "OOC COO", note: 3 },
    Trill { from: 20, by: 4, before: "COC OOO", after: "OCC OOO", note: 0 },
    Trill { from: 21, by: 1, before: "COO CCC", after: "OCO CCC", note: 2 },
    Trill { from: 21, by: 2, before: "COO OOO", after: "OOO OOO", note: 3 },
    Trill { from: 21, by: 3, before: "COO OOO", after: "OCC OOO", note: 0 },
    Trill { from: 21, by: 4, before: "COO OOO", after: "CCO COC", note: 0 },
    Trill { from: 22, by: 1, before: "OCC CCO", after: "OCC COO", note: 0 },
    Trill { from: 22, by: 2, before: "OCC CCO", after: "OCC OOO", note: 0 },
    Trill { from: 22, by: 3, before: "OCO OOC", after: "CCO COC", note: 0 },
    Trill { from: 22, by: 4, before: "OCC CCO", after: "CCO OCO", note: 0 },
    Trill { from: 23, by: 1, before: "OCC COO", after: "OCC OOO", note: 0 },
    Trill { from: 23, by: 2, before: "OCC COO", after: "CCO COC", note: 0 },
    Trill { from: 23, by: 3, before: "OCC COO", after: "CCO CCO", note: 3 },
    Trill { from: 23, by: 4, before: "OCC COO", after: "CHO OCO", note: 0 },
    Trill { from: 24, by: 1, before: "HCC CCC", after: "CCO COC", note: 0 },
    Trill { from: 24, by: 2, before: "HCC OOC", after: "HCO OOC", note: 5 },
    Trill { from: 24, by: 3, before: "OCC OOO", after: "CHO OCO", note: 1 },
    Trill { from: 24, by: 4, before: "OCC CCC", after: "COC CCC", note: 0 },
    Trill { from: 25, by: 1, before: "CCO COC", after: "CCO CCO", note: 0 },
    Trill { from: 25, by: 2, before: "CCO COC", after: "CHO OCO", note: 1 },
    Trill { from: 25, by: 3, before: "CCO COC", after: "COC CCC", note: 0 },
    Trill { from: 25, by: 4, before: "CCO COC", after: "COC OOC", note: 0 },
    Trill { from: 26, by: 1, before: "CCO OCO", after: "CHO OCO", note: 2 },
    Trill { from: 26, by: 2, before: "CCO OCO", after: "COO OCO", note: 0 },
    Trill { from: 26, by: 3, before: "CCO CCO", after: "COC OOC", note: 0 },
    Trill { from: 26, by: 4, before: "CCO OCO", after: "OOC OOO", note: 4 },
    Trill { from: 27, by: 1, before: "CHO OCO", after: "COC CCC", note: 0 },
    Trill { from: 27, by: 2, before: "CHO OCO", after: "COC OOC", note: 0 },
    Trill { from: 27, by: 3, before: "CHO OCO", after: "OOC OOO", note: 4 },
    Trill { from: 27, by: 4, before: "CHO OCO", after: "OCC CCO", note: 4 },
    Trill { from: 28, by: 1, before: "COC CCC", after: "COC OCC", note: 0 },
    Trill { from: 28, by: 2, before: "COC CCC", after: "OOC OOO", note: 4 },
    Trill { from: 28, by: 3, before: "COC CCC", after: "OCC CCO", note: 4 },
    Trill { from: 28, by: 4, before: "COC CCC", after: "OCC COO", note: 4 },
    Trill { from: 29, by: 1, before: "COC OOC", after: "OOC OOO", note: 4 },
    Trill { from: 29, by: 2, before: "COC OOC", after: "OOC OOC", note: 4 },
    Trill { from: 29, by: 3, before: "COC OOC", after: "OCC COO", note: 4 },
    Trill { from: 29, by: 4, before: "COC OOC", after: "CHC OCO", note: 4 },
    Trill { from: 30, by: 1, before: "OOC OOO", after: "OCC CCO", note: 4 },
    Trill { from: 30, by: 2, before: "OOC OOO", after: "OCC COO", note: 4 },
    Trill { from: 30, by: 3, before: "OOC OOO", after: "CHC OCO", note: 4 },
    Trill { from: 30, by: 4, before: "OOC OOO", after: "COC OCC", note: 4 },
    Trill { from: 31, by: 1, before: "OCC CCO", after: "OCC COO", note: 4 },
    Trill { from: 31, by: 2, before: "OCC CCO", after: "CHC OCO", note: 4 },
    Trill { from: 31, by: 3, before: "OCC CCO", after: "COC OCO", note: 4 },
    Trill { from: 32, by: 1, before: "OCC COO", after: "CHC OCO", note: 4 },
    Trill { from: 32, by: 2, before: "OCC COO", after: "COC OCO", note: 4 },
    Trill { from: 32, by: 4, before: "OCC COO", after: "OCO CCC", note: 4 },
    Trill { from: 33, by: 1, before: "CHC OCO", after: "COC OCO", note: 4 },
    Trill { from: 33, by: 3, before: "CHC OCO", after: "OCO CCC", note: 4 },
    Trill { from: 34, by: 2, before: "COC OCC", after: "OCO CCC", note: 4 },
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tables_are_consistent() {
        for c in CHARTS {
            for e in c.fings {
                assert_eq!(parse(e.states).len(), c.holes.len(), "{} midi {}", c.name, e.midi);
            }
            // each note once, plus alternates — which come right after the usual fingering
            let mut m: Vec<u8> = c.fings.iter().filter(|e| !e.alt).map(|e| e.midi).collect();
            let n = m.len();
            m.dedup();
            assert_eq!(m.len(), n, "{}: duplicate notes", c.name);
            for w in c.fings.windows(2) {
                if w[1].alt {
                    assert_eq!(w[0].midi, w[1].midi, "{}: alternate {} not after its note", c.name, w[1].midi);
                }
            }
            assert!(c.fings.first().map(|e| !e.alt).unwrap_or(true));
        }
        let ghb = &CHARTS[0];
        assert_eq!(parse(lookup(ghb, 81, false, 0).unwrap().0.states), vec![0, 0, 0, 1, 1, 1, 1, 0]);
        // any-octave fallback: A3 on a GHB maps to low A
        assert_eq!(lookup(ghb, 57, true, 0).unwrap().0.midi, 69);
        assert!(lookup(ghb, 57, false, 0).is_none());
        // alto sax: concert C♯4 is written B♭4 (side-B♭ fingering, 1+2)
        let sax = CHARTS.iter().find(|c| c.name == "Saxophone").unwrap();
        assert_eq!(lookup(sax, 61, false, -9).unwrap().0.midi, 70);
        // whistle: D whistle bottom note is D5
        let wh = CHARTS.iter().find(|c| c.name == "Tin whistle").unwrap();
        assert_eq!(parse(lookup(wh, 74, false, 0).unwrap().0.states), vec![1; 6]);
        // the panel follows the sound
        let sax = CHARTS.iter().position(|c| c.name == "Saxophone").unwrap();
        assert_eq!(chart_for_sound("Tenor Sax"), Some((sax, 1)));
        assert_eq!(chart_for_sound("Flute (vibrato)").map(|x| CHARTS[x.0].name), Some("Flute (Boehm, B foot)"));
        assert_eq!(chart_for_sound("Pan Flute"), None);
        assert_eq!(chart_for_sound("Yamaha Grand Piano"), None);
        // trumpet: written C5 = open, written D4 = 1+3; B♭ trumpet sounds a tone lower
        let tp = CHARTS.iter().find(|c| c.name == "Trumpet").unwrap();
        assert_eq!(parse(lookup(tp, 72, false, 0).unwrap().0.states), vec![0, 0, 0]);
        assert_eq!(parse(lookup(tp, 62, false, 0).unwrap().0.states), vec![1, 0, 1]);
        assert_eq!(lookup(tp, 60, false, -2).unwrap().0.midi, 62);
        assert_eq!(chart_for_sound("Trumpet (vibrato)").map(|x| CHARTS[x.0].name), Some("Trumpet"));
        // clarinet: B♭ clarinet, concert C5 = written D5 = register + thumb + all six
        let cl = CHARTS.iter().find(|c| c.name.starts_with("Clarinet")).unwrap();
        let st = parse(lookup(cl, 72, false, -2).unwrap().0.states);
        assert_eq!(st[0..2], [1, 1]);
        assert_eq!([st[4], st[5], st[6], st[12], st[13], st[14]], [1; 6]);
        // open G
        assert!(parse(lookup(cl, 67, false, 0).unwrap().0.states).iter().all(|x| *x == 0));
        // oboe D5 = half-hole
        let ob = CHARTS.iter().find(|c| c.name == "Oboe").unwrap();
        assert_eq!(parse(lookup(ob, 74, false, 0).unwrap().0.states)[2], 2);
        // bassoon low B♭ = all four left-thumb low keys
        let bn = CHARTS.iter().find(|c| c.name == "Bassoon").unwrap();
        assert_eq!(parse(lookup(bn, 34, false, 0).unwrap().0.states)[0..4], [1, 1, 1, 1]);
        assert_eq!(chart_for_sound("Clarinet").map(|x| x.0), Some(CHARTS.iter().position(|c| c.name.starts_with("Clarinet")).unwrap()));
        assert_eq!(chart_for_sound("Bassoon").map(|x| CHARTS[x.0].name), Some("Bassoon"));
        // ocarina: low C = ten main holes, no subholes; F6 all open; A4 both subholes
        let oc = CHARTS.iter().find(|c| c.name.starts_with("Ocarina")).unwrap();
        assert_eq!(parse(lookup(oc, 72, false, 0).unwrap().0.states), [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0]);
        assert!(parse(lookup(oc, 89, false, 0).unwrap().0.states).iter().all(|x| *x == 0));
        assert_eq!(parse(lookup(oc, 69, false, 0).unwrap().0.states)[10..], [1, 1]);
        assert_eq!(chart_for_sound("Ocarina").map(|x| CHARTS[x.0].name), Some("Ocarina (12-hole, alto C)"));
        assert_eq!(chart_for_sound("Bagpipe in G (with drones)").map(|x| x.0), Some(0));
    }
}

/// The General MIDI program that sounds like this chart's instrument (and transposition):
/// what "Play as" switches the sound to, unless you keep your own.
pub fn gm_for_chart(idx: usize, tr: usize) -> i32 {
    let c = &CHARTS[idx.min(CHARTS.len() - 1)];
    let t = c.trans.get(tr).map(|t| t.0.to_lowercase()).unwrap_or_default();
    let n = c.name;
    if n.contains("chanter") || n.contains("smallpipes") {
        109 // bagpipe
    } else if n.starts_with("Recorder") || n.starts_with("Sopilka") {
        74
    } else if n.starts_with("Tin whistle") {
        78
    } else if n.starts_with("Shakuhachi") {
        77
    } else if n.starts_with("Dizi") {
        // GM has no dizi; the flute is closest (the membrane buzz is missing)
        73
    } else if n.starts_with("Xiao") {
        // GM has no xiao; the shakuhachi is the nearest end-blown flute
        77
    } else if n.starts_with("Flute") {
        73
    } else if n.starts_with("Saxophone") {
        if t.starts_with("tenor") {
            66
        } else if t.starts_with("soprano") {
            64
        } else if t.starts_with("bari") {
            67
        } else {
            65
        }
    } else if n.starts_with("Trumpet") {
        56
    } else if n.starts_with("Clarinet") {
        71
    } else if n.starts_with("Oboe") {
        68
    } else if n.starts_with("Bassoon") {
        70
    } else if n.starts_with("Ocarina") {
        79
    } else {
        73
    }
}

#[cfg(test)]
mod gm_tests {
    use super::*;
    #[test]
    fn every_chart_has_a_sound() {
        for (i, c) in CHARTS.iter().enumerate() {
            let g = gm_for_chart(i, 0);
            assert!((0..128).contains(&g), "{}", c.name);
        }
        let sax = CHARTS.iter().position(|c| c.name == "Saxophone").unwrap();
        assert_eq!(gm_for_chart(sax, 1), 66);
        assert_eq!(gm_for_chart(sax, 3), 67);
        let sh = CHARTS.iter().position(|c| c.name.starts_with("Shakuhachi")).unwrap();
        assert_eq!(gm_for_chart(sh, 0), 77);
    }

    #[test]
    fn dizi_trills() {
        // every trill lands on the right number of holes, and its start is the note's usual
        // fingering or close to it: the low A all closed
        assert!(DIZI_TRILLS.iter().all(|t| parse(t.before).len() == 6 && parse(t.after).len() == 6));
        let a = DIZI_TRILLS.iter().find(|t| t.from == 0 && t.by == 2).unwrap();
        assert_eq!(parse(a.before), vec![1; 6]);
        assert_eq!(parse(a.after), vec![1, 1, 1, 1, 1, 0]);
        assert!(DIZI_TRILLS.iter().all(|t| (t.note as usize) < TRILL_NOTES.len()));
        assert!(DIZI_TRILLS.len() > 120);
    }

    #[test]
    fn eight_key_flute() {
        let c = CHARTS.iter().find(|c| c.name.starts_with("Flute (8-key")).unwrap();
        // low D: all six holes, no keys
        let d = parse(lookup(c, 62, false, 0).unwrap().0.states);
        assert_eq!(d, vec![1, 0, 1, 0, 1, 0, 0, 1, 1, 0, 1, 0, 0, 0]);
        // three F fingerings, one of them the main one
        assert_eq!(c.fings.iter().filter(|f| f.midi == 65).count(), 3);
        assert_eq!(c.fings.iter().filter(|f| f.midi == 65 && !f.alt).count(), 1);
        assert_eq!(chart_for_sound("Irish Flute").map(|x| CHARTS[x.0].name.starts_with("Flute (8-key")), Some(true));
    }

    #[test]
    fn dizi_chart() {
        let d = CHARTS.iter().find(|c| c.name.starts_with("Dizi")).unwrap();
        assert_eq!(parse(lookup(d, 69, false, 0).unwrap().0.states), vec![1; 6]);
        assert_eq!(parse(lookup(d, 74, false, 0).unwrap().0.states), vec![1, 1, 1, 0, 0, 0]);
        assert_eq!(d.fings.iter().filter(|f| f.midi == 91).count(), 2);
    }

    #[test]
    fn xiao_and_shakuhachi_charts() {
        let x = CHARTS.iter().find(|c| c.name.starts_with("Xiao")).unwrap();
        assert_eq!(x.fings.len(), 30);
        assert_eq!(parse(lookup(x, 73, false, 0).unwrap().0.states), vec![0; 8]);
        assert_eq!(parse(lookup(x, 63, false, 0).unwrap().0.states)[7], 2);
        let s = CHARTS.iter().find(|c| c.name.starts_with("Shakuhachi")).unwrap();
        let ro = lookup(s, 62, false, 0).unwrap().0;
        assert_eq!(parse(ro.states), vec![1; 5]);
        assert_eq!(tip(ro.states), Some("ro"));
        let eb = lookup(s, 63, false, 0).unwrap().0;
        assert_eq!(parse(eb.states), vec![1, 1, 1, 1, 3]);
        assert_eq!(tip(eb.states), Some("dai meri"));
        assert_eq!(chart_for_sound("Shakuhachi").map(|c| CHARTS[c.0].name.starts_with("Shakuhachi")), Some(true));
    }
}
