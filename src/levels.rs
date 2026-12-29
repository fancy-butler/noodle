// Noodle — loudness trims, so every sound plays at about the same level.
// Generated from `noodle --level-all <bank>.sf2` (the loudest 100 ms of one C4 at velocity 100, against
// the General MIDI piano); each sound is brought to +2 dB. SoundFont presets can only come up
// about 4 dB (channel volume), so the quietest stay a little under; built-in synths go either way.
// Re-measure and regenerate after changing a patch or the default banks.

/// (bank, program, trim in dB) for GeneralUser GS
const GENERALUSER: &[(u16, u8, f32)] = &[
    (0, 0, 2.0), // Grand Piano
    (0, 1, 2.3), // Bright Grand Piano
    (0, 2, 0.5), // Electric Grand Piano
    (0, 3, 4.0), // Honky-Tonk Piano
    (0, 4, 4.0), // Tine Electric Piano
    (0, 5, 3.8), // FM Electric Piano
    (0, 6, 4.0), // Harpsichord
    (0, 7, 4.0), // Clavinet
    (0, 8, -2.6), // Celeste
    (0, 9, 2.1), // Glockenspiel
    (0, 10, 3.7), // Music Box
    (0, 11, -1.4), // Vibraphone
    (0, 12, -1.7), // Marimba
    (0, 13, 1.9), // Xylophone
    (0, 14, 2.1), // Tubular Bells
    (0, 15, 3.7), // Dulcimer
    (0, 16, 2.0), // Tonewheel Organ
    (0, 17, -0.6), // Percussive Organ
    (0, 18, 2.3), // Rock Organ
    (0, 20, -0.6), // Reed Organ
    (0, 21, 4.0), // Accordion
    (0, 22, 1.8), // Harmonica
    (0, 23, 3.0), // Bandoneon
    (0, 25, 4.0), // Steel Guitar
    (0, 26, -1.5), // Jazz Guitar
    (0, 27, 2.3), // Clean Guitar
    (0, 28, 2.9), // Muted Guitar
    (0, 30, 1.2), // Distortion Guitar
    (0, 31, -1.1), // Guitar Harmonics
    (0, 32, -0.8), // Acoustic Bass
    (0, 33, -0.9), // Finger Bass
    (0, 34, 4.0), // Pick Bass
    (0, 35, -5.9), // Fretless Bass
    (0, 36, 4.0), // Slap Bass 1
    (0, 37, 4.0), // Slap Bass 2
    (0, 38, -4.8), // Synth Bass 1
    (0, 39, 2.9), // Synth Bass 2
    (0, 40, -6.6), // Violin
    (0, 41, 0.8), // Viola
    (0, 42, -3.9), // Cello
    (0, 43, -3.6), // Double Bass
    (0, 44, 2.5), // Tremolo Strings
    (0, 45, 1.7), // Pizzicato Strings
    (0, 46, -2.7), // Orchestral Harp
    (0, 47, 1.0), // Timpani
    (0, 50, -3.7), // Synth Strings 1
    (0, 51, 4.0), // Synth Strings 2
    (0, 52, -1.2), // Concert Choir
    (0, 53, -3.6), // Voice Oohs
    (0, 54, 3.2), // Synth Voice
    (0, 55, -3.0), // Orchestra Hit
    (0, 56, 1.8), // Trumpet
    (0, 57, 2.0), // Trombone
    (0, 58, -0.8), // Tuba
    (0, 59, 4.0), // Muted Trumpet
    (0, 60, 1.4), // French Horns
    (0, 61, 1.1), // Brass Section
    (0, 62, -0.5), // Synth Brass 1
    (0, 63, -3.0), // Synth Brass 2
    (0, 64, 1.3), // Soprano Sax
    (0, 65, 1.3), // Alto Sax
    (0, 66, 1.9), // Tenor Sax
    (0, 67, -1.6), // Baritone Sax
    (0, 68, -3.9), // Oboe
    (0, 69, 0.8), // English Horn
    (0, 70, -4.9), // Bassoon
    (0, 71, 1.5), // Clarinet
    (0, 72, -5.8), // Piccolo
    (0, 73, -1.5), // Flute
    (0, 74, -2.6), // Recorder
    (0, 75, -2.4), // Pan Flute
    (0, 76, -1.0), // Bottle Blow
    (0, 77, -4.5), // Shakuhachi
    (0, 78, -9.2), // Whistle
    (0, 79, -6.2), // Ocarina
    (0, 80, -2.1), // Square Lead
    (0, 81, -2.2), // Saw Lead
    (0, 82, -8.1), // Synth Calliope
    (0, 83, -1.6), // Chiffer Lead
    (0, 84, 3.2), // Charang
    (0, 85, -3.4), // Solo Vox
    (0, 86, -3.4), // 5th Saw Wave
    (0, 87, -7.9), // Bass & Lead
    (0, 88, -6.4), // Fantasia
    (0, 93, 2.1), // Metal Pad
    (0, 94, -1.4), // Halo Pad
    (0, 95, -1.9), // Sweep Pad
    (0, 96, -1.7), // Ice Rain
    (0, 97, -3.6), // Soundtrack
    (0, 99, -2.9), // Atmosphere
    (0, 100, -2.8), // Brightness
    (0, 101, 0.6), // Goblin
    (0, 102, -1.0), // Echo Drops
    (0, 103, -4.4), // Star Theme
    (0, 104, 1.4), // Sitar
    (0, 105, -1.4), // Banjo
    (0, 106, 4.0), // Shamisen
    (0, 108, -2.8), // Kalimba
    (0, 109, -0.6), // Bagpipes
    (0, 110, -6.5), // Fiddle
    (0, 111, -0.7), // Shenai
    (0, 112, -0.5), // Tinker Bell
    (0, 113, 1.1), // Agogo
    (0, 114, -2.0), // Steel Drums
    (0, 115, 3.4), // Wood Block
    (0, 116, -3.9), // Taiko Drum
    (0, 117, -2.2), // Melodic Tom
    (0, 118, -1.5), // Synth Drum
    (0, 119, 4.0), // Reverse Cymbal
    (0, 120, 4.0), // Fret Noise
    (0, 121, 4.0), // Breath Noise
    (0, 122, 3.0), // Seashore
    (0, 123, 2.9), // Birds
    (0, 124, 4.0), // Telephone 1
    (0, 125, 4.0), // Helicopter
    (0, 126, 4.0), // Applause
    (0, 127, 0.6), // Gun Shot
    (1, 38, 3.8), // Synth Bass 101
    (1, 44, -1.3), // Tremolo Strings Mono
    (1, 48, -3.4), // Fast Strings Mono
    (1, 49, -3.3), // Slow Strings Mono
    (1, 52, -0.8), // Concert Choir Mono
    (1, 56, 2.8), // Trumpet 2
    (1, 57, 2.3), // Trombone 2
    (1, 60, 1.0), // Solo French Horn
    (1, 61, 1.1), // Brass Section Mono
    (1, 80, 0.7), // Square Wave
    (1, 81, 4.0), // Saw Wave
    (1, 98, -2.1), // Synth Mallet
    (1, 120, 4.0), // Cut Noise
    (1, 121, 4.0), // Fl. Key Click
    (1, 122, 4.0), // Rain
    (1, 124, 2.4), // Telephone 2
    (1, 125, 4.0), // Car-Engine
    (1, 126, 3.5), // Laughing
    (1, 127, 1.3), // Machine Gun
    (2, 102, -3.6), // Echo Pan
    (2, 120, 4.0), // String Slap
    (2, 122, 2.2), // Thunder
    (2, 123, 4.0), // Horse Gallop
    (2, 124, 4.0), // Door Creaking
    (2, 126, -1.8), // Scream
    (2, 127, 1.6), // Lasergun
    (3, 122, 2.9), // Wind
    (3, 123, 4.0), // Bird 2
    (3, 124, 3.0), // Door
    (3, 125, 2.6), // Car-Pass
    (3, 126, 2.1), // Punch
    (3, 127, -1.6), // Explosion
    (4, 122, 4.0), // Stream
    (4, 124, 1.4), // Scratch
    (4, 125, -0.7), // Car-Crash
    (4, 126, -1.7), // Heart Beat
    (5, 122, -0.8), // Bubbles
    (5, 124, 2.3), // Windchime
    (5, 125, 4.0), // Siren
    (5, 126, 4.0), // Footsteps
    (6, 125, 4.0), // Train
    (7, 125, 3.4), // Jet Plane
    (8, 4, 4.0), // Chorused Tine EP
    (8, 5, 2.5), // Chorused FM EP
    (8, 6, 4.0), // Coupled Harpsichord
    (8, 14, 2.8), // Church Bells
    (8, 17, -3.0), // Detuned Perc. Organ
    (8, 19, 0.6), // Pipe Organ 2
    (8, 21, 3.7), // Italian Accordion
    (8, 25, 4.0), // 12-String Guitar
    (8, 26, -1.2), // Hawaiian Guitar
    (8, 27, 4.0), // Chorused Clean Gt.
    (8, 28, 4.0), // Funk Guitar
    (8, 30, 1.2), // Feedback Guitar
    (8, 31, 4.0), // Guitar Feedback
    (8, 38, 4.0), // Acid Bass
    (8, 39, 4.0), // Beef FM Bass
    (8, 48, -0.8), // Orchestra Pad
    (8, 50, -3.9), // Synth Strings 3
    (8, 62, 1.6), // Synth Brass 3
    (8, 63, -0.5), // Synth Brass 4
    (8, 80, -3.9), // Sine Wave
    (8, 81, -4.7), // Doctor Solo
    (8, 107, 2.0), // Taisho Koto
    (8, 115, 4.0), // Castanets
    (8, 116, -4.5), // Concert Bass Drum
    (8, 117, -0.6), // Melodic Tom 2
    (8, 118, -4.8), // 808 Tom
    (8, 125, 4.0), // Starship
    (9, 125, 4.0), // Burst Noise
    (11, 0, 2.0), // Piano & Str.-Fade
    (11, 1, 2.1), // Piano & Str.-Sus
    (11, 4, 2.6), // Tine & FM EPs
    (11, 5, -0.7), // Piano & FM EP
    (11, 6, 4.0), // Harpsichord noVel
    (11, 8, 4.0), // Tinkling Bells
    (11, 11, -0.9), // Vibraphone No Trem.
    (11, 14, 1.8), // Bell Tower
    (11, 16, 4.0), // Tonewheel Org noVel
    (11, 17, 4.0), // Percussive Org noVel
    (11, 18, 4.0), // Rock Organ noVel
    (11, 19, 4.0), // Pipe Organ noVel
    (11, 20, 4.0), // Reed Organ noVel
    (11, 29, 4.0), // Wah Guitar (CC21)
    (11, 38, 0.7), // Techno Bass
    (11, 39, -0.9), // Pulse Bass
    (11, 50, 3.0), // Synth Strings 4
    (11, 51, 4.0), // Synth Strings 5
    (11, 61, 1.8), // Brass Section 3
    (11, 78, -3.2), // Whistlin'
    (11, 81, 3.0), // Sawtooth Stab
    (11, 88, 3.9), // Harpsi Pad
    (11, 89, 4.0), // Solar Wind
    (11, 96, 4.0), // Mystery Pad
    (11, 98, 2.3), // Synth Chime
    (11, 100, 1.1), // Bright Saw Stack
    (11, 119, 3.1), // Cymbal Crash
    (11, 121, 3.3), // Filter Snap
    (11, 122, 4.0), // Howling Winds
    (11, 127, 4.0), // Interference
    (12, 0, 1.6), // Bell Piano
    (12, 4, 4.0), // Bell Tine EP
    (12, 6, 4.0), // Coupled Harpsi noVel
    (12, 10, 4.0), // Christmas Bells
    (12, 16, 4.0), // Detun Tnwl Org noVel
    (12, 17, 2.6), // Detun Perc Org noVel
    (12, 19, 4.0), // Pipe Organ 2 noVel
    (12, 27, 3.5), // Clean Guitar 2
    (12, 38, 0.5), // Mean Saw Bass
    (12, 48, -3.9), // Full Orchestra
    (12, 49, -1.9), // Velo Strings Mono
    (12, 80, -1.3), // Square Lead 2
    (12, 81, 2.5), // Saw Lead 2
    (12, 88, 3.1), // Fantasia 2
    (12, 89, 4.0), // Solar Wind 2
    (12, 119, 4.0), // Tambourine
    (12, 122, 4.0), // White Noise Wave
    (12, 127, 4.0), // Shooting Star
    (13, 48, -3.7), // Woodwind Choir
    (13, 80, -1.8), // Square Lead 3
    (13, 81, 1.0), // Saw Lead 3
    (13, 88, 2.6), // Night Vision
    (16, 25, 1.8), // Mandolin
    (24, 75, -1.6), // Tin Whistle
    (25, 75, -1.4), // Tin Whistle Nm
    (26, 75, -1.6), // Tin Whistle Or
    (120, 0, 4.0), // Standard 1 Kit
    (120, 1, 4.0), // Standard 2 Kit
    (120, 2, 4.0), // Standard 3 Kit
    (120, 8, 4.0), // Room Kit
    (120, 16, 4.0), // Power Kit
    (120, 24, 4.0), // Electronic Kit
    (120, 25, 4.0), // 808/909 Kit
    (120, 26, 4.0), // Dance Kit
    (120, 32, 4.0), // Jazz Kit
    (120, 40, 4.0), // Brush Kit
    (120, 48, 4.0), // Orchestral Kit
    (120, 56, 1.0), // SFX Kit
    (120, 127, 4.0), // CM-64/32L Kit
];

/// the same for TimGM6mb (the starter bank on Android)
const TIMGM6MB: &[(u16, u8, f32)] = &[
    (0, 0, 2.0), // Piano 1
    (0, 1, 1.9), // Piano 2
    (0, 3, -0.8), // Honky Tonk
    (0, 5, 0.6), // E.Piano 2
    (0, 6, 2.7), // Harpsichord
    (0, 7, -0.7), // Clavinet
    (0, 8, 2.0), // Celesta
    (0, 10, -3.1), // MusicBox
    (0, 11, -7.0), // Vibraphone
    (0, 12, -1.0), // Marimba
    (0, 13, 1.8), // Xylophone
    (0, 14, -4.7), // Tubular Bells
    (0, 16, -2.2), // Organ 1
    (0, 18, -3.9), // Organ 3
    (0, 19, -0.8), // Church Organ
    (0, 20, -1.9), // Reed Organ
    (0, 22, -3.2), // Harmonica
    (0, 24, -1.9), // Nylon Guitar
    (0, 25, 0.5), // Steel Guitar
    (0, 26, -3.1), // Jazz Guitar
    (0, 27, 2.0), // Clean Guitar
    (0, 29, 1.6), // Overdrive Guitar
    (0, 30, -4.5), // DistortionGuitar
    (0, 31, -2.2), // Guitar Harmonics
    (0, 32, -3.1), // Acoustic Bass
    (0, 33, -2.6), // Fingered Bass
    (0, 34, -1.1), // Picked Bass
    (0, 35, -2.9), // Fretless Bass
    (0, 36, -2.5), // Slap Bass 1
    (0, 37, 3.5), // Slap Bass 2
    (0, 38, -1.6), // Synth Bass 1
    (0, 39, -2.4), // Synth Bass 2
    (0, 40, -4.9), // Violin
    (0, 41, -4.3), // Viola
    (0, 42, -6.6), // Cello
    (0, 43, -3.6), // Contrabass
    (0, 44, -2.6), // Strings (Tremelo)
    (0, 45, -4.6), // Pizzicato
    (0, 46, -7.5), // Harp LP
    (0, 47, -3.0), // Timpani
    (0, 48, -5.6), // Strings CLP
    (0, 49, -3.8), // Slow Strings LP
    (0, 51, -4.4), // Synth Strings 2
    (0, 52, -5.0), // Choir Aahs
    (0, 53, -2.4), // Voice Oohs
    (0, 54, -4.3), // Synth Vox
    (0, 55, -5.5), // Orchestra Hit
    (0, 57, -1.2), // Trombone
    (0, 58, -1.3), // Tuba
    (0, 59, 4.0), // Mute Trumpet
    (0, 60, -9.8), // French Horns
    (0, 61, 2.3), // Brass
    (0, 62, -3.9), // Synth Brass 1
    (0, 63, -4.7), // Synth Brass 2
    (0, 64, -2.2), // SopSax (TB) v2.3
    (0, 66, -0.9), // Tenor Sax (TB) v2.3
    (0, 67, 0.6), // BariSax (TB) v2.3
    (0, 68, -3.4), // Oboe (Orch)
    (0, 69, -3.0), // English Horn
    (0, 70, -4.0), // Bassoon
    (0, 71, -2.4), // Clarinet
    (0, 72, -5.3), // Piccolo
    (0, 73, -2.6), // Flute TB
    (0, 74, -5.3), // Recorder
    (0, 75, -2.6), // Pan Flute
    (0, 76, -2.4), // Bottle Chiff
    (0, 77, -4.9), // Shakuhachi
    (0, 78, -8.4), // Whistle
    (0, 79, -7.5), // Ocarina
    (0, 80, -6.7), // Square Wave
    (0, 81, -4.9), // Saw Wave
    (0, 82, -8.1), // Synth Calliope
    (0, 83, -4.2), // Chiffer Lead
    (0, 84, -2.4), // Charang
    (0, 85, -8.1), // Solo Vox
    (0, 86, -2.5), // 5th Saw Wave
    (0, 87, -4.2), // Bass & Lead
    (0, 88, -2.4), // Fantasia
    (0, 89, -3.4), // Warm Pad
    (0, 90, -2.9), // Poly Synth
    (0, 91, -3.6), // Space Voice
    (0, 92, -1.8), // Bowed Glass
    (0, 93, -1.0), // Metal Pad
    (0, 94, -4.5), // Halo Pad
    (0, 95, -1.5), // Sweep Pad
    (0, 96, -2.8), // IceRain
    (0, 97, -2.1), // Soundtrack
    (0, 98, -2.0), // Crystal
    (0, 99, -4.1), // Atmosphere
    (0, 100, -4.3), // Brightness
    (0, 101, -4.5), // Goblin
    (0, 102, -5.2), // Echo Drops
    (0, 103, -3.9), // Star Theme
    (0, 105, -4.2), // Banjo
    (0, 108, -4.7), // Kalimba
    (0, 109, -5.8), // Bagpipe
    (0, 110, -3.4), // Fiddle
    (0, 111, -3.1), // Shenai
    (0, 112, -0.8), // Tinker Bell
    (0, 113, 0.7), // Agogo
    (0, 114, -3.6), // Steel Drum
    (0, 115, 1.2), // Wood Block
    (0, 116, -4.9), // Taiko Drum
    (0, 117, 0.5), // Melodic Tom
    (0, 118, -4.3), // Synth Drum
    (0, 119, 4.0), // Reverse Cymbal
    (0, 120, 3.4), // Fret Noise
    (0, 121, 4.0), // Breath Noise
    (0, 122, -1.6), // Seashore
    (0, 123, -2.1), // Bird
    (0, 124, -2.3), // Telephone
    (0, 125, 4.0), // Helicopter
    (0, 126, 4.0), // Applause
];

/// built-in synths by name (analog, chip and FM), trim in dB; sorted for the binary search
const NATIVE: &[(&str, f32)] = &[
    ("Acid bass (squelch)", 1.3),
    ("Acid line (square)", 1.5),
    ("Amiga 8-bit bass", -0.8),
    ("Amiga 8-bit strings", 2.2),
    ("Analog strings", -8.3),
    ("Arp pluck", -6.0),
    ("Balkan brass (trumpet)", -1.3),
    ("Balkan clarinet", 1.1),
    ("Big stab (major)", -2.2),
    ("Big-room rave stab (minor)", -4.9),
    ("Bleep (bleep techno)", -7.0),
    ("Bubblegum pluck", -5.6),
    ("C64 SID PWM bass", -4.6),
    ("C64 SID Saw lead", 0.5),
    ("C64 SID arpeggio", -2.0),
    ("Crystal bells", -3.3),
    ("Deep house chord (min 9)", -3.3),
    ("Detroit strings", -2.9),
    ("Dusty e-piano", -2.4),
    ("Euro '93 riff lead", -0.7),
    ("Euro brass stab", -2.4),
    ("Euro choir pad", -0.9),
    ("Euro sub bass", -5.0),
    ("Euro supersaw lead", -4.2),
    ("FM BASS", -6.1),
    ("FM BELLS", -2.3),
    ("FM BRASS", -4.0),
    ("FM CLAV", -10.1),
    ("FM E.PIANO", -1.4),
    ("FM GLASS PAD", -4.1),
    ("FM HOUSE PIANO", -5.8),
    ("FM MARIMBA", -6.2),
    ("FM ORGAN", 1.2),
    ("FM SOLID BASS", -8.4),
    ("Felt piano", -4.4),
    ("Filter-house chord", 1.6),
    ("Gadulka (bowed)", -1.7),
    ("Gaida (chanter)", 0.1),
    ("Game Boy Pulse 25%", -3.1),
    ("Game Boy Wave", -4.6),
    ("Garage organ", -0.8),
    ("Genesis FM bass", 3.7),
    ("Genesis FM brass", 3.7),
    ("Genesis FM e-piano", 5.9),
    ("Genesis FM lead", -1.2),
    ("Glass whistle lead", -4.9),
    ("Hands-up supersaw", -0.3),
    ("Hoover", -1.2),
    ("House whistle lead", -0.2),
    ("Italo saw lead", -7.2),
    ("Italo square lead", -5.0),
    ("Italo strings", -5.7),
    ("Jazzy chord (maj 9)", 0.2),
    ("Jazzy chord (min 9)", 0.1),
    ("Juno pad", -6.2),
    ("Jupiter brass", -2.4),
    ("Kaval (breathy)", 0.5),
    ("Kaval (low, dusky)", 0.4),
    ("Laser zap", -8.6),
    ("Master System square", -3.7),
    ("Mellow keys (tine)", -2.3),
    ("Mono synth lead", -5.4),
    ("Moroder sequence", -0.1),
    ("Music box", -5.0),
    ("Muted guitar pluck", -10.7),
    ("NES Noise drums", 1.4),
    ("NES Pulse 12.5%", -0.7),
    ("NES Pulse 25%", -2.5),
    ("NES Pulse 50% lead", -3.5),
    ("NES Triangle bass", -3.8),
    ("Neon lead", -7.6),
    ("Nightdrive pad", -6.2),
    ("Octave bass", 0.0),
    ("Offbeat bass", -2.0),
    ("Offbeat trance bass", -0.5),
    ("Organ bass (house)", -5.0),
    ("Outrun bass", -1.2),
    ("PWM stab", -3.5),
    ("Piano-house organ", -3.0),
    ("Piano-house stab (maj 7)", -3.5),
    ("Pizzicato synth", -4.8),
    ("Plucked house bass", -4.1),
    ("PolySix brass", -0.6),
    ("Rave stab (minor 7th)", 0.0),
    ("Reese bass", 1.1),
    ("SNES flute", -3.4),
    ("SNES harp", 3.3),
    ("SNES strings", -0.4),
    ("Shimmer pad", -1.4),
    ("Sleepy pad", -4.4),
    ("Stylophone", -7.6),
    ("Stylophone (vibrato)", -8.4),
    ("Stylophone 350S brass", -9.4),
    ("Stylophone 350S brass (vibrato)", -9.4),
    ("Stylophone 350S long decay", -7.6),
    ("Stylophone 350S long decay (vibrato)", -8.4),
    ("Stylophone 350S strings", -8.0),
    ("Stylophone 350S strings (vibrato)", -8.6),
    ("Stylophone 350S waa-waa", -10.6),
    ("Stylophone 350S waa-waa (vibrato)", -9.2),
    ("Stylophone 350S woodwind", -7.6),
    ("Stylophone 350S woodwind (vibrato)", -8.7),
    ("Stylophone Gen X-1", -7.9),
    ("Stylophone Gen X-1 (vibrato)", -8.8),
    ("Stylophone S1 bass", -7.1),
    ("Stylophone S1 bass (vibrato)", -7.8),
    ("Stylophone S1 treble", -8.2),
    ("Stylophone S1 treble (vibrato)", -8.5),
    ("Sunset supersaw", -1.9),
    ("Sweep pad", -0.9),
    ("Sync lead", -7.7),
    ("Tambura (plucked)", -7.9),
    ("Tape flute", 1.0),
    ("Toy bells", -5.9),
    ("Trance pluck", -0.4),
    ("Trance pluck (gated)", -0.4),
    ("Upside-down arp", -1.0),
    ("Warehouse pad", -0.1),
    ("Warm sub bass", 1.8),
    ("Zurna (shawm)", 1.2),
];

fn gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// The trim for a SoundFont preset (as a gain), for the bank file it's from; 1.0 for banks not measured.
pub fn sf2(file: Option<&std::path::Path>, bank: i32, prog: i32) -> f32 {
    let name = file.and_then(|f| f.file_name()).map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let table = if name.contains("generaluser") { GENERALUSER } else if name.contains("timgm6mb") { TIMGM6MB } else { return 1.0 };
    table.iter().find(|t| t.0 as i32 == bank && t.1 as i32 == prog).map(|t| gain(t.2)).unwrap_or(1.0)
}

/// The trim for a built-in synth sound (as a gain), by its name.
pub fn native(name: &str) -> f32 {
    NATIVE.binary_search_by(|t| t.0.cmp(name)).map(|i| gain(NATIVE[i].1)).unwrap_or(1.0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn sorted_and_found() {
        assert!(super::NATIVE.windows(2).all(|w| w[0].0 < w[1].0), "the native table is sorted");
        for (n, db) in super::NATIVE {
            assert!((super::native(n) - 10f32.powf(db / 20.0)).abs() < 1e-6, "{n}");
        }
        assert!(super::native("FM CLAV") < 0.5, "the loudest FM patch comes down");
        assert_eq!(super::native("no such sound"), 1.0);
    }
}
