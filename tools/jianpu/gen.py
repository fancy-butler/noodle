#!/usr/bin/env python3
"""Synthetic jianpu pages with ground truth, for training and testing Noodle's jianpu reader.

gen.py OUT_DIR N [--test]   writes page_000.png + page_000.txt (jianpu-ly text, one music row per line)
"""
import random, sys, os, math
from PIL import Image, ImageDraw, ImageFont, ImageFilter
import numpy as np

TRAIN_FONTS = [
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSerifCondensed.ttf",
    "/usr/share/texmf/fonts/opentype/public/tex-gyre/texgyretermes-regular.otf",
    "/usr/share/texmf/fonts/opentype/public/tex-gyre/texgyreheros-regular.otf",
    "/usr/share/texmf/fonts/opentype/public/tex-gyre/texgyreschola-regular.otf",
    "/usr/share/texmf/fonts/opentype/public/lm/lmroman10-regular.otf",
    "/usr/share/fonts/truetype/freefont/FreeSans.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    "/usr/share/fonts/truetype/google-fonts/ofl/cardo/Cardo-Regular.ttf",
    "/usr/share/texmf/fonts/opentype/public/tex-gyre/texgyreheroscn-regular.otf",
    "/usr/share/fonts/truetype/liberation/LiberationSansNarrow-Regular.ttf",
]
TEST_FONTS = [
    "/usr/share/fonts/truetype/google-fonts/ofl/gelasio/Gelasio[wght].ttf",
    "/usr/share/texmf/fonts/opentype/public/tex-gyre/texgyrecursor-regular.otf",
    "/usr/share/fonts/truetype/freefont/FreeSerif.ttf",
]
_here = os.path.dirname(os.path.abspath(__file__))
def _fonts(name, fallback):
    p = os.path.join(_here, name)
    if os.path.exists(p):
        l = [x.strip() for x in open(p) if x.strip() and os.path.exists(x.strip())]
        if l:
            return l
    return fallback
TRAIN_FONTS = _fonts("fonts_train.txt", TRAIN_FONTS)
TEST_FONTS = _fonts("fonts_test.txt", TEST_FONTS)
CJK = ["/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc", "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"]
HANZI = "春江花月夜茉莉花赛马二泉映月小河淌水好一朵美丽的芬芳满枝桠又香又白人人夸让我来将你摘下送给别人家山歌唱起来风吹草低见牛羊月亮出来亮汪汪想起我的阿哥在深山"
KEYS = ["C", "D", "E", "F", "G", "A", "bB", "bE", "B"]


def beat_patterns():
    # (tokens for one beat) each token: (underlines, dotted)
    return [
        [(0, False)] * 1,
        [(1, False), (1, False)],
        [(2, False), (2, False), (1, False)],
        [(1, False), (2, False), (2, False)],
        [(2, False)] * 4,
        [(1, True), (2, False)],
    ]


def tune(beats_per_bar, bars):
    """bars of [(kind, digit, octave, under, dotted, dash_count, acc)] grouped by beat."""
    out = []
    prev = 5
    for _ in range(bars):
        bar = []
        b = 0
        while b < beats_per_bar:
            left = beats_per_bar - b
            r = random.random()
            if r < 0.12 and left >= 2:
                n = 2 if left < 4 or random.random() < 0.7 else 4
                bar.append(("long", n))
                b += n
            elif r < 0.2 and left >= 2:
                bar.append(("dottedq", 0))
                b += 2
            else:
                bar.append(("beat", random.choice(beat_patterns())))
                b += 1
        out.append(bar)
    # fill in notes
    res = []
    for bar in out:
        rbar = []
        for kind, x in bar:
            def note(under, dotted, dashes=0):
                nonlocal prev
                if random.random() < 0.06:
                    return (0, 0, under, dotted, dashes, 0)
                step = random.choice([-2, -1, -1, 0, 1, 1, 2, 3, -3])
                prev = max(-5, min(12, prev + step))
                deg = prev % 7 + 1
                octv = prev // 7
                acc = 0
                if random.random() < 0.04:
                    acc = random.choice([-1, 1])
                return (deg, octv - 0, under, dotted, dashes, acc)
            if kind == "long":
                rbar.append([note(0, False, x - 1)])
            elif kind == "dottedq":
                rbar.append([note(0, True), note(1, False)])
            else:
                rbar.append([note(u, d) for (u, d) in x])
        res.append(rbar)
    return res


def tok(n):
    deg, octv, under, dotted, dashes, acc = n
    s = ""
    s += ["", "q", "s", "d"][under]
    s += {-1: "b", 0: "", 1: "#"}[acc]
    s += str(deg)
    if deg != 0:
        s += "'" * max(0, octv) + "," * max(0, -octv)
    if dotted:
        s += "."
    out = [s] + ["-"] * dashes
    return " ".join(out)


def render(path_png, path_txt, fonts):
    W, H = 1400, 1980
    boxes = []  # (x, y, label): the middle of each glyph we draw, for training on real context
    img = Image.new("L", (W, H), 255)
    d = ImageDraw.Draw(img)
    fpath = random.choice(fonts)
    h = random.randint(24, 40)  # digit height in px
    try:
        f = ImageFont.truetype(fpath, int(h * 1.38))
    except Exception:
        f = ImageFont.truetype(TRAIN_FONTS[0], int(h * 1.38))
    cj = ImageFont.truetype(random.choice(CJK), int(h * 1.0))
    title_f = ImageFont.truetype(random.choice(CJK), int(h * 1.6))
    ink = random.randint(0, 50)
    # header
    title = "".join(random.choice(HANZI) for _ in range(random.randint(2, 5)))
    d.text((W / 2, 60), title, font=title_f, fill=ink, anchor="mt")
    key = random.choice(KEYS)
    bpb = random.choice([2, 2, 3, 4, 4])
    hy = 60 + h * 2.6
    d.text((90, hy), f"1={key}", font=f, fill=ink, anchor="ls")
    for ch, (bx0, by0, bx1, by1) in zip(f"1={key}", [d.textbbox((90 + d.textlength(f"1={key}"[:i], font=f), hy), c, font=f, anchor="ls") for i, c in enumerate(f"1={key}")]):
        if ch != "=":
            boxes.append(((bx0 + bx1) / 2, (by0 + by1) / 2, ch))
    kw = d.textlength(f"1={key}", font=f)
    tx = 90 + kw + h
    # time signature stacked or inline
    if random.random() < 0.5:
        sf = ImageFont.truetype(fpath, int(h * 0.9))
        d.text((tx, hy - h * 0.55), str(bpb), font=sf, fill=ink, anchor="ms")
        d.line((tx - h * 0.4, hy - h * 0.5, tx + h * 0.4, hy - h * 0.5), fill=ink, width=max(1, h // 14))
        d.text((tx, hy + h * 0.35), "4", font=sf, fill=ink, anchor="ms")
    else:
        d.text((tx, hy), f"{bpb}/4", font=f, fill=ink, anchor="ls")
    d.text((W - 90, hy), "".join(random.choice(HANZI) for _ in range(3)) + " 曲", font=cj, fill=ink, anchor="rs")
    lines = [f"1={key} {bpb}/4"]
    # where this font's digits actually sit (tops and bottoms vary by font)
    tops = [f.getbbox(c, anchor="ms")[1] for c in "0123456789"]
    bots = [f.getbbox(c, anchor="ms")[3] for c in "0123456789"]
    t0, b0 = min(tops), max(bots)
    h = b0 - t0
    y = hy + h * 4.2
    lyrics = random.random() < 0.5
    row_gap = h * (5.2 if lyrics else 3.8) + random.uniform(0, h)
    lw = max(1, round(h * random.uniform(0.06, 0.09)))
    slot = h * random.uniform(1.3, 1.9)
    while y < H - 120:
        bars = tune(bpb, random.randint(3, 4) if bpb >= 3 else random.randint(4, 5))
        x = 90.0
        toks = []
        units = sum(len(beat) for bar in bars for beat in bar) + sum(n[4] for bar in bars for beat in bar for n in beat) + len(bars) * 0.6
        slot2 = min(slot, (W - 150) / units)
        for bar in bars:
            for beat in bar:
                # beam: notes with underline>=k joined at level k
                xs = []
                for n in beat:
                    deg, octv, under, dotted, dashes, acc = n
                    cx = x + slot2 * 0.5
                    xs.append((cx, under))
                    if acc:
                        af = ImageFont.truetype(TRAIN_FONTS[0] if fpath in TRAIN_FONTS else fpath, int(h * 0.7))
                        d.text((cx - h * 0.45, y + t0 + h * 0.45), "#" if acc > 0 else "b", font=af, fill=ink, anchor="rs")
                        bb = d.textbbox((cx - h * 0.45, y + t0 + h * 0.45), "#" if acc > 0 else "b", font=af, anchor="rs")
                        boxes.append(((bb[0] + bb[2]) / 2, (bb[1] + bb[3]) / 2, "#" if acc > 0 else "b"))
                    d.text((cx, y), str(deg), font=f, fill=ink, anchor="ms")
                    bb = d.textbbox((cx, y), str(deg), font=f, anchor="ms")
                    boxes.append(((bb[0] + bb[2]) / 2, (bb[1] + bb[3]) / 2, str(deg)))
                    if dotted:
                        r = h * 0.07
                        dx = cx + h * 0.55
                        d.ellipse((dx - r, y + (t0 + b0) / 2 - r, dx + r, y + (t0 + b0) / 2 + r), fill=ink)
                    # octave dots
                    r = max(1.6, h * 0.085)
                    if octv > 0:
                        for k in range(octv):
                            dy = y + t0 - h * 0.3 - k * h * 0.28
                            d.ellipse((cx - r, dy - r, cx + r, dy + r), fill=ink)
                    if octv < 0 and deg != 0:
                        base = y + b0 + h * 0.18 + under * h * 0.2 + h * 0.12
                        for k in range(-octv):
                            dy = base + k * h * 0.28
                            d.ellipse((cx - r, dy - r, cx + r, dy + r), fill=ink)
                    x += slot2
                    for _ in range(dashes):
                        d.line((x + slot2 * 0.3, y + (t0 + b0) / 2, x + slot2 * 0.7, y + (t0 + b0) / 2), fill=ink, width=max(lw, 2))
                        x += slot2
                # underlines: level k spans runs of notes with under >= k
                for k in range(1, 4):
                    run = []
                    for i, (cx, u) in enumerate(xs + [(None, 0)]):
                        if u >= k:
                            run.append(cx)
                        elif run:
                            ly = y + b0 + h * 0.18 + (k - 1) * h * 0.2
                            d.line((run[0] - h * 0.38, ly, run[-1] + h * 0.38, ly), fill=ink, width=lw)
                            run = []
                toks += [tok(n) for n in beat]
            # bar line
            bx = x + slot2 * 0.15
            d.line((bx, y + t0 - h * 0.1, bx, y + b0 + h * 0.3), fill=ink, width=lw)
            x += slot2 * 0.6
            toks.append("|")
        # a slur sometimes
        if random.random() < 0.4:
            a = 90 + random.uniform(0, 400)
            d.arc((a, y - h * 2.0, a + slot2 * 2.2, y - h * 1.2), 200, 340, fill=ink, width=lw)
        if lyrics:
            ly = y + h * 1.6
            lx = 90 + slot2 * 0.5
            for _ in range(int((x - 90) / slot2 * 0.8)):
                d.text((lx, ly), random.choice(HANZI), font=cj, fill=ink, anchor="mt")
                boxes.append((lx, ly + h * 0.5, "other*"))
                lx += slot2 * random.choice([1, 1, 1, 2])
                if lx > x - slot2:
                    break
        lines.append(" ".join(toks))
        y += row_gap
    # degrade
    a = np.array(img).astype(np.float32)
    ang = random.uniform(-0.7, 0.7)
    # where each glyph lands after the page is turned (PIL turns it anticlockwise about the middle)
    th = math.radians(ang)
    mx, my = W / 2, H / 2
    with open(path_txt[:-4] + ".box", "w") as bf:
        for (x, yy, lab) in boxes:
            dx, dy = x - mx, yy - my
            nx = mx + dx * math.cos(th) + dy * math.sin(th)
            ny = my - dx * math.sin(th) + dy * math.cos(th)
            bf.write(f"{nx:.1f}\t{ny:.1f}\t{lab}\t{h}\n")
    im = Image.fromarray(a.astype(np.uint8)).rotate(ang, fillcolor=255, resample=Image.BICUBIC)
    if random.random() < 0.6:
        im = im.filter(ImageFilter.GaussianBlur(random.uniform(0.3, 1.1)))
    a = np.array(im).astype(np.float32)
    a += np.random.normal(0, random.uniform(0, 12), a.shape)
    a = a * random.uniform(0.85, 1.0) + random.uniform(0, 25)
    Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).save(path_png)
    open(path_txt, "w").write("\n".join(lines) + "\n")


if __name__ == "__main__":
    out, n = sys.argv[1], int(sys.argv[2])
    test = "--test" in sys.argv
    seed = int(os.environ.get("SEED", 1234 if test else 99))
    random.seed(seed)
    np.random.seed(seed)
    os.makedirs(out, exist_ok=True)
    for i in range(n):
        render(f"{out}/page_{i:03}.png", f"{out}/page_{i:03}.txt", TEST_FONTS if test else TRAIN_FONTS)
