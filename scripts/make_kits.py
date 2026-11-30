#!/usr/bin/env python3
"""Noodle — builds the recorded drum kits' .sfz files (sounds/kits/), which Noodle bundles; the
samples themselves download from their authors' repositories when you click Get.

  scripts/make_kits.py VIRTUOSITY_CHECKOUT VCSL_CHECKOUT

Virtuosity Drums (Versilian Studios & Karoryfer, CC0): its per-articulation maps, one mic position
each, flattened onto plain notes — the drum machine's eight rows plus the usual GM drum keys.
VCSL (Versilian Studios, CC0): a Balkan kit from its concert bass drum, darbuka, frame drums,
finger cymbals and tambourine, each drum levelled by measured loudness.
"""
import os, re, sys, wave
import numpy as np

VD, VCSL = sys.argv[1], sys.argv[2]
OUT = os.path.join(os.path.dirname(__file__), "..", "sounds", "kits")

# note → articulation map; the first eight are the drum machine's rows
#  36 kick, 38 snare, 39 "clap" row → cross-stick (the rim click), 42 hat, 46 open hat,
#  45 low tom, 50 high tom, 49 crash; then GM extras
VD_KEYS = [
    (36, "kick_snon"), (35, "kick_snoff"), (38, "snare_center"), (37, "snare_crossstick"), (39, "snare_crossstick"),
    (40, "snare_rimshot"), (42, "hh_closed"), (44, "hh_pedal"), (46, "hh_open"), (41, "ltom_center"),
    (43, "ltom_offcenter"), (45, "ltom_center"), (47, "htom_offcenter"), (48, "htom_center"), (50, "htom_center"),
    (49, "crash_crash"), (57, "crash_sizzle"), (51, "ride_ride"), (53, "ride_bell"), (55, "flatride_crash"), (59, "flatride_ride"),
]


def regions(path):
    """The <region> blocks of a map file, as opcode dicts."""
    out, cur = [], None
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.split("//")[0].strip()
        if not line:
            continue
        for tok in re.split(r"(<region>)", line):
            tok = tok.strip()
            if tok == "<region>":
                cur = {}
                out.append(cur)
            elif tok and cur is not None:
                for k, v in re.findall(r"(\w+)=(\S+(?: (?!\w+=)\S+)*)", tok):
                    cur[k] = v
    return out


# each drum's level (dB) for a drum machine's balance, measured against Noodle's other kits
# (tr.rs kit_level): the recordings have cymbals and hats as loud as they are in the room
VD_VOL = {
    "mid": {37: 7.0, 39: 7.0, 40: 0.0, 46: -5.2, 41: -4.5, 43: -4.5, 45: -4.5, 47: -4.1, 48: -4.1, 50: -4.1, 49: -2.0, 57: -2.0, 51: -2.0, 53: -2.0, 55: -2.0, 59: -2.0},
    "lofi": {36: 3.6, 35: 3.6, 38: -2.8, 37: -4.3, 39: -4.3, 40: -2.8, 42: -11.2, 44: -11.2, 46: -16.6, 41: -0.4, 43: -0.4, 45: -0.4, 47: -3.9, 48: -3.9, 50: -3.9, 49: -11.4, 57: -11.4, 51: -11.4, 53: -11.4, 55: -11.4, 59: -11.4},
}


def vd_kit(mic, name, desc):
    lines = [f"// {name} — built by Noodle (scripts/make_kits.py) from Virtuosity Drums",
             "// by Versilian Studios & Karoryfer Samples, CC0. The '" + mic + "' mic position.", "// " + desc, "",
             "<control>", "", "<global>", "loop_mode=one_shot", "amp_veltrack=100", "ampeg_release=0.3", ""]
    for key, art in VD_KEYS:
        f = os.path.join(VD, "Programs", "mappings", mic, f"{art}_map.sfz")
        if not os.path.exists(f):
            continue
        # hats choke each other: a closed or pedal hat cuts an open one off
        grp = ""
        if art == "hh_open":
            grp = "group=1\noff_by=2\n"
        elif art in ("hh_closed", "hh_pedal"):
            grp = "group=2\n"
        vol = VD_VOL.get(mic, {}).get(key, 0.0)
        lines.append(f"<group>\nkey={key}\nvolume={vol:.1f}\n{grp}")
        for r in regions(f):
            ops = " ".join(f"{k}={v}" for k, v in r.items() if k in ("sample", "lovel", "hivel", "seq_length", "seq_position", "volume", "tune", "offset"))
            lines.append("<region> " + ops)
        lines.append("")
    return "\n".join(lines) + "\n"


def loud(path):
    """RMS of the first 200 ms (dBFS), and peak."""
    w = wave.open(path)
    n, ch, sw, sr = w.getnframes(), w.getnchannels(), w.getsampwidth(), w.getframerate()
    raw = w.readframes(n)
    if sw == 3:
        b = np.frombuffer(raw, dtype=np.uint8).reshape(-1, 3)
        a = (b[:, 0].astype(np.int32) | (b[:, 1].astype(np.int32) << 8) | (b[:, 2].astype(np.int32) << 16))
        a = np.where(a >= 1 << 23, a - (1 << 24), a) / float(1 << 23)
    else:
        a = np.frombuffer(raw, dtype={2: np.int16, 4: np.int32}[sw]).astype(np.float64) / (32768 if sw == 2 else 2 ** 31)
    a = a.reshape(-1, ch).mean(1)
    seg = a[: int(sr * 0.2)]
    return 20 * np.log10(np.sqrt((seg ** 2).mean()) + 1e-9), np.abs(a).max()


M = "Membranophones/Struck Membranophones/"
I = "Idiophones/Struck Idiophones/"
# row: (key, name, [(sample, lovel, hivel, seq_pos, seq_len)], target loudness dB relative)
def darb(n):
    return [(f"{M}Darbuka/Darbuka_{n}_hit_vl{v}_rr{r}.wav", 1 if v == 1 else 81, 80 if v == 1 else 127, r, 2) for v in (1, 2) for r in (1, 2)]
def frame(sz, muted):
    kind = "HitMuted" if muted else "Hit"
    return [(f"{M}Frame Drum/HDrum{sz}_{kind}_v{v}_rr{r}_Sum.wav", 1 if v == 2 else 81, 80 if v == 2 else 127, r, 2) for v in (2, 3) for r in (1, 2)]
BD = M + "Bass Drum 2/bassdrum_hit_"
BALKAN = [
    (36, "tapan dum (bass drum)", [(BD + "pp1.wav", 1, 40, 1, 2), (BD + "pp2.wav", 1, 40, 2, 2), (BD + "mp1.wav", 41, 70, 1, 2), (BD + "mp2.wav", 41, 70, 2, 2),
                                   (BD + "mf1.wav", 71, 100, 1, 2), (BD + "mf2.wav", 71, 100, 2, 2), (BD + "f.wav", 101, 118, 1, 1), (BD + "ff.wav", 119, 127, 1, 1)], 0.0),
    (38, "switch (small frame drum, muted)", frame("S", True), -4.0),
    (39, "tek (darbuka rim)", darb(2), -3.0),
    (42, "ka (darbuka slap)", darb(3), -13.7),
    (46, "zils (finger cymbals)", [(I + "Finger Cymbals/Fing_Cymb.wav", 1, 127, 1, 1)], -12.0),
    (45, "doum (darbuka centre)", darb(1), -6.3),
    (50, "def (small frame drum)", frame("S", False), -7.4),
    (49, "tambourine", [(I + "Tambourine 1/Tamb1_Hit_v1_rr1_Mid.wav", 1, 80, 1, 1), (I + "Tambourine 1/Tamb1_Hit_v2_rr1_Mid.wav", 81, 127, 1, 1)], -13.6),
    # extras on the GM keys
    (41, "large frame drum", frame("L", False), -3.0),
    (43, "large frame drum, muted", frame("L", True), -4.0),
    (47, "darbuka slap 2", darb(4), -9.0),
    (48, "darbuka slap 3", darb(5), -9.0),
]


# a last trim after the limits above, measured in Noodle (tr.rs kit_level)
TRIM = {42: -4.7, 47: -4.7, 48: -4.7, 45: -4.5, 50: -3.4}


def balkan_kit():
    lines = ["// Balkan kit (recorded) — built by Noodle (scripts/make_kits.py) from VCSL by Versilian",
             "// Studios, CC0: a concert bass drum for the tapan, darbuka, frame drums, finger cymbals and",
             "// tambourine. Each drum levelled by measured loudness.", "", "<control>", "", "<global>", "loop_mode=one_shot", "amp_veltrack=100", "ampeg_release=0.4", ""]
    for key, name, smp, target in BALKAN:
        top = [s for s in smp if s[2] == max(x[2] for x in smp)]
        db = np.mean([loud(os.path.join(VCSL, s[0]))[0] for s in top])
        pk = max(loud(os.path.join(VCSL, s[0]))[1] for s in top)
        vol = target - 6.0 - db  # everything to ~-6 dB RMS at the top layer, then the role's offset
        vol = min(vol, -20 * np.log10(max(pk, 1e-6)) - 1.0, 24.0)  # never past full scale, never a huge boost (it lifts the noise too)
        vol += TRIM.get(key, 0.0)
        lines.append(f"// {name}\n<group>\nkey={key}\nvolume={vol:.1f}")
        for s, lo, hi, pos, ln in smp:
            rel = os.path.relpath(s, "Membranophones").replace(os.sep, "/")
            lines.append(f"<region> sample={rel} lovel={lo} hivel={hi}" + (f" seq_length={ln} seq_position={pos}" if ln > 1 else ""))
        lines.append("")
    return "\n".join(lines) + "\n"


os.makedirs(OUT, exist_ok=True)
open(os.path.join(OUT, "jazz.sfz"), "w").write(vd_kit("mid", "Jazz kit (recorded)", "A small jazz kit played with sticks."))
open(os.path.join(OUT, "lofi.sfz"), "w").write(vd_kit("lofi", "Lo-fi kit (recorded)", "The same kit through a vintage mic: dusty, narrow, warm."))
open(os.path.join(OUT, "balkan.sfz"), "w").write(balkan_kit())
print("wrote", os.listdir(OUT))
