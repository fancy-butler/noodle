# Noodle — the laundry list

What's being fixed and built next. Newest requests near the top of each section.
Rules that don't change: no paywalls, no ads, no accounts; features on the phone also go in the desktop app unless they can't.

## Fixes (bugs and things that feel wrong)

- **Staff keeps three voices after leaving an arrangement.** Arrange a tune for a trio, then open a Learn mode: the staff still shows three voices. Leaving the arrangement should give Learn its own single-voice staff.
- **Single-flag quavers look odd.** Eighths and sixteenths should be beamed together by beat, the way they're played: in 2s or 4s in simple time, in 3s in jigs (6/8, 9/8, 12/8), across ties and rests the usual way. Lone flags only where a note really stands alone.
- **Some voices are much quieter than others.** Measure every built-in sound and SoundFont preset at the same note and velocity, and store a loudness trim for each so every sound plays at about the same level. Then check by ear and against a meter.
- **Cozy (lo-fi) drums are too harsh and loud.** Softer kit: rounder kick, dusty rim/snare, quieter hats. The drums should sit under the keys, not on top of them. Re-balance with the cozy engine probe.
- **Synth modules don't stay in sync.** Tracker, drums, arp, looper and cozy should all follow one clock: same tempo, same bar, started and stopped together, with a shared count-in.

## Standalone modes

- **Breakaway modules.** Any Synth-rack module can pop out into its own full window/screen (and its own phone tab), starting with the **tracker**. The rack stays for people who like everything at once; a module that's broken away isn't drawn in the rack.
- **Cozy as its own mode.** A lo-fi screen with everything it needs in one place: keys, chord pads, the groove (softer drums, vinyl and tape), a chord progression picker, the swing and wobble controls, and record/loop. On the phone too.

## Tracker, after Furnace (github.com/tildearrow/furnace, GPL — fits Noodle's GPL-3.0)

Ideas from Furnace and the SID tracker view:
- a **scope for each channel**, drawn in its header, with the note now playing on it
- **colours by channel** through the scopes, the note columns and the playing row
- an **orders matrix** (patterns per channel per position) with add, clone, move up and move down
- **Follow orders** and **Follow pattern** toggles, octave and step at the top
- an **instrument list** with a small tag for each instrument's kind, and an instrument editor with **macros** drawn as bars (volume, arpeggio, duty, pitch)
- **effect columns** shown in their own colour, with a hover hint for what each effect does
- a **piano under the pattern** showing which channel plays which key (numbered by channel)
- a **dockable layout**: orders, instruments, the pattern and the editor as panels you can move, close and reopen

## Learn modes

- **Every mode explains itself, with a demo.** A short "How this works" card the first time you open each mode (and from a ? button after that), plus **▶ Show me**: Noodle plays a round itself, slowly, highlighting what to watch and what to press, then hands over.
- Interval references (public-domain songs and session tunes) and a daily practice mix.

## Controllers

- **See your controller on screen.** A drawing of the connected device showing every pad, knob, fader and key, each labelled with what it's assigned to, lighting up as you use it.
- **Layouts:** there's no open database of controller *layouts* with pictures. midi.guide (CC-BY) documents what synths *receive*, and Mixxx's mappings cover DJ controllers. So:
  - built-in layouts for the devices we have, **M-Vave SMC-PAD first**: 16 velocity/aftertouch RGB pads (4×4), 8 endless encoders, 5 buttons, the Shift functions printed on the pads (transpose, octave, swing, latch, tap tempo, note repeat…). Its default notes and CCs aren't published, so the drawing learns them from the device the first time it's touched. Then the Chocolate foot controller, MiniLab 3, Push 1, Traktor S4
  - the pads light the SMC-PAD's own RGB pads back in Noodle's colours where the device accepts it (to find out on the real thing)
  - **a learn mode for any other device**: touch each control once and Noodle records what it sends and draws it on a grid. Optionally drop in a photo of the device and drag each control onto it, so the drawing matches the real thing
  - share layouts as small files (and accept them into Noodle)

## Tunes and sessions (carried over)

- Capo on the tab line.
- Save or share the Page view as a PDF or image.
- Match the session's YouTube playlist to tunes (needs the playlist page text pasted in).
- Chordonomicon for pop-song chords.

## Sheet-music scanner (carried over)

- Missed barlines on long bars (photos p06/p08/p13).
- Sharps fused to the clef.
- Noodle's own scanner without Google Play services.

## Phone (carried over)

- Obtainium: if deleting and re-adding Noodle's entry doesn't fix "unknown [Noodle]", add a universal APK.
