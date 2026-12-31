# Noodle — the laundry list

What's being fixed and built next. Newest requests near the top of each section.
Rules that don't change: no paywalls, no ads, no accounts; features on the phone also go in the desktop app unless they can't.

## Fixes (bugs and things that feel wrong)

- (none open: add them as they come)

## Standalone modes

- **Breakaway modules.** Any Synth-rack module can pop out into its own full window/screen (and its own phone tab). The **tracker** does (0.135.0), and every other rack device since 0.144.0 (↗ on its faceplate). On the phone, ↗ opens a device on a page of its own (0.151.0). The rack stays for people who like everything at once; a module that's broken away isn't drawn in the rack.

## Tracker, after Furnace (github.com/tildearrow/furnace, GPL — fits Noodle's GPL-3.0)

Ideas from Furnace and the SID tracker view:
- a **dockable layout** (done in 0.148.0: ▦ Layout in the tracker's window: orders, macros, generator and piano each top / left / right / bottom / floating / hidden). Dragging a panel by its title to dock it: done in 0.150.0.


## Learn modes

- Interval references from session tunes (needs tunes checked by ear: which ones start with which interval).

## Tooltips

- A tooltip on every button, mode and item across the app (done in 0.145.0 and 0.146.0; keep adding them to anything new).

## Controllers

- Nice to have, not important: Traktor S4 jobs in Noodle (mixer faders as part volumes, crossfader between parts, jogs scrubbing the tape, transport on the beat grid). Use S4 Bridge's drawing of the S4 if this is ever done.
- SMC-PAD drawing: the Shift functions printed on its pads (transpose, octave, swing, latch, tap tempo, note repeat). NEEDS THE DEVICE (or a clear photo of it): which pad has which isn't published.
- **See your controller on screen.** (Done in 0.142.0: drawing, SMC-PAD, Learn, photo. 0.147.0: MiniLab 3, Chocolate and Traktor S4 layouts, layouts saved and opened as files. Still to do: lighting the device's own pads.) A drawing of the connected device showing every pad, knob, fader and key, each labelled with what it's assigned to, lighting up as you use it.
- **Layouts:** there's no open database of controller *layouts* with pictures. midi.guide (CC-BY) documents what synths *receive*, and Mixxx's mappings cover DJ controllers. So:
  - built-in layouts for the devices we have, **M-Vave SMC-PAD first**: 16 velocity/aftertouch RGB pads (4×4), 8 endless encoders, 5 buttons, the Shift functions printed on the pads (transpose, octave, swing, latch, tap tempo, note repeat…). Its default notes and CCs aren't published, so the drawing learns them from the device the first time it's touched. Then the Chocolate foot controller, MiniLab 3, Push 1, Traktor S4
  - the pads light the SMC-PAD's own RGB pads back in Noodle's colours where the device accepts it (to find out on the real thing)
  - **a learn mode for any other device**: touch each control once and Noodle records what it sends and draws it on a grid. Optionally drop in a photo of the device and drag each control onto it, so the drawing matches the real thing
  - share layouts as small files (and accept them into Noodle)

## Tunes and sessions (carried over)

- Match the session's YouTube playlist to tunes (needs the playlist page text pasted in).
- Chordonomicon for pop-song chords. NEEDS STANLEY: the dataset has no titles or artists, only Spotify IDs (so: paste a Spotify link, get its chords; or the commonest progressions by genre and decade). Hugging Face is blocked from the sandbox: allow huggingface.co, or attach the first few hundred lines of chordonomicon.csv, so the parser's built on the real columns.

## Sheet-music scanner (carried over)

- Missed barlines: leaning ones fixed in 0.149.0 (metre 12 → 15 of 21 photos). Still missed: p06 (barlines broken by the photo), p07 (6/8 read as 8/8: its barlines touch the notes beside them, so they're swallowed into bigger shapes; needs barlines found inside shapes, as full-staff-height strokes).
- Sharps fused to the clef: one welded sharp, and sharps whose uprights the photo lost, fixed in 0.149.0 (keys 12 → 14 of 21). Still missed: p03 (both sharps welded on), p06, and flats on p05 / p13 / w02 / w07 (small pages, a space under 9 px: a flat's stem reads like a one-stroke sharp; the obvious fix broke w05).
- Notes on badly curved photos (p13 reads few of its notes).
- Noodle's own scanner without Google Play services: 0.152.0 adds the switch (camera + Noodle's corner screen, nothing through Google) and a tune's pages one after another. Still to do: a live viewfinder that finds the page and takes it when steady, like Google's (needs testing on a phone).


## Done

- 0.152.0: Noodle's own scanner (a switch beside 📸 Scan a page: the camera and Noodle's corner screen, not Google's), and + Next page for a tune over several pages, read together as one
- 0.151.0: on the phone, ↗ beside a device's name opens it on a page of its own (← Rack goes back); the ↗ moved beside the name on desktop too
- 0.150.0: tracker panels move by dragging their title bar: drop on the left, right, top or bottom of the window, or anywhere else to float; × hides one
- 0.149.0: the scanner reads leaning barlines on skewed photos, a sharp welded onto the clef, and sharps whose thin strokes the photo lost; the metre from real metres' bar lengths (21 real photos: keys 12 → 14, metres 12 → 15)
- 0.148.0: the tracker's window in panels, as in Furnace: the pattern in the middle; orders, macros, generator and piano each left, right, top, bottom, floating or hidden (▦ Layout), panels sized by dragging their edges
- 0.147.0: controller drawings of the Arturia MiniLab 3 (taught already, from its factory messages), the M-Vave Chocolate and the Traktor Kontrol S4; crossfaders, footswitches and jog wheels; 💾 Save / 📂 Open layouts as files to share
- 0.146.0: tooltips on every button, mode and choice across Noodle, and every knob says what it does
- 0.145.0: Ear: 🔀 Daily mix (15 questions across the drills, weighted to what you miss, today and on other days); the tunes that start each interval, the old ones playable from the question's note; tooltips on every drill, level, style and answer
- 0.144.0: breakaway modules: ↗ on any rack device's faceplate pops it into a window of its own; closing the window (or ↙ above the rack) puts it back; popped devices stay popped next time
- 0.143.0: capo on the Page's tab line (frets counted from it, "Capo n" written over the tab); 💾 Save page: the whole page as an A4 PDF cut between lines, plus a PNG, on white paper (Android: the share sheet, to save, print or send)
- 0.142.0: your controller drawn (rack: Controller): the M-Vave SMC-PAD's layout to start from, Learn any device by touching its controls, move them into place over a photo of it, each lit as you use it with what it does in Noodle
- 0.141.0: Learn explains itself: ear training's How-it-works card with ▶ Show me (a demonstration that answers out loud), and a how-to card on every Learn page
- 0.140.0: ☕ Cozy as its own mode (desktop tab and phone tab); tracker Follow toggles; tools/build-mac.sh
- 0.139.0: tracker macros (volume and arpeggio, drawn as bars, with presets), effect hints on hover, a piano under the pattern numbered by channel
- 0.138.0: tracker systems (NES, Game Boy, Master System, C64, Genesis 9 ch, SNES 8 ch with echo, Amiga 4 ch hard-panned); General MIDI samples on any channel; Windows 3-finger touch fix button
- 0.137.0: the tracker's orders matrix (a pattern per channel at each place); Hex's All 12 button and a guide to its layouts and tunings
- 0.136.0: full screen for laptops and touchscreens: F11 / Ctrl+F / ⛶ cycle normal → just play (the instrument alone) → the phone layout
- 0.135.0: the tracker in its own window (phone: its own tab), a scope and note badge per channel, channel colours
- 0.134.0: one bar grid for drums, tracker, looper, arp and metronome (whatever starts first sets the downbeat; the rest join on the next bar), a count-in, bar.beat from the grid; the Shape page's creature became a spectrum
- 0.133.0: quavers beamed like printed music (four to a beam in reels and hornpipes) and the notes you play beamed as you played them
- 0.132.0: every sound at about the same level (measured and trimmed); gentler cozy drums
- 0.131.1: an APK that runs on every phone again, for Obtainium; Learn leaves an arrangement's three staves behind
