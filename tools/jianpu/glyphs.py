#!/usr/bin/env python3
"""Glyph sheets for training the jianpu reader's symbol classifier.

glyphs.py OUT_DIR N_SHEETS   → sheet_000.png + sheet_000.tsv (cx cy label per cell)
Each cell holds one character; Noodle's own component code cuts them out (so training sees
exactly what the reader will see) and labels each piece by the cell it falls in.
"""
import random, sys, os
from PIL import Image, ImageDraw, ImageFont, ImageFilter
import numpy as np
sys.path.insert(0, os.path.dirname(__file__))
from gen import TRAIN_FONTS, CJK, HANZI

LABELS = list("0123456789#bABCDEFG")
MORE_HANZI = "的一是不了人我在有他这中大来上国个到说们为子和你地出道也时年得就那要下以生会自着去之过家学对可她里后小么心多天而能好都然没日于起还发成事只作当想看文无开手十用主行方又如前所本见经头面公同三已老从动两长知民样现分将外但身些与高意进把法此实回二理美点月明其种声全工己话儿者向情部正名定女问力机给等几很业最间新什打便位因重被走电四第门相次东政海口使教西再平真听世气信北少关并内加化由却代军产入先山五太水万市眼体别处总才场师书比住员九笑性通目华报立马命张活难神数件安表原车白应路期叫死常提感金何更反合放做系计或司利受光王果亲界及今京务制解各任至清物台象记边共风战干接它许八特觉望直服毛林题建南度统色字请交爱让认算论百吃义科怎元社术结六功指思非流每青管夫连远资队跟带花快条院变联言权往展该领传近留红治决周保达办运武半候七必城父强步完革深区"


def sheet(path_png, path_tsv):
    W, H = 1600, 1600
    img = Image.new("L", (W, H), 255)
    d = ImageDraw.Draw(img)
    rows = []
    cell = 80
    ink = random.randint(0, 60)
    for gy in range(H // cell):
        for gx in range(W // cell):
            cx, cy = gx * cell + cell // 2, gy * cell + cell // 2
            h = random.randint(14, 44)
            r = random.random()
            if r < 0.62:
                lab = random.choice(LABELS[:10]) if random.random() < 0.8 else random.choice(LABELS[10:])
                fp = random.choice(TRAIN_FONTS)
                sz = int(h * 1.38) if lab not in "#b" else int(h * random.uniform(0.7, 1.4))
                f = ImageFont.truetype(fp, sz)
                d.text((cx, cy), lab, font=f, fill=ink, anchor="mm")
            elif r < 0.95:
                lab = "other"
                f = ImageFont.truetype(random.choice(CJK), int(h * random.uniform(0.9, 1.3)))
                d.text((cx, cy), random.choice(HANZI + MORE_HANZI), font=f, fill=ink, anchor="mm")
            else:
                lab = "other"
                # letters and marks a page also has: lowercase, punctuation, an arc piece
                f = ImageFont.truetype(random.choice(TRAIN_FONTS), int(h * 1.3))
                d.text((cx, cy), random.choice("acdefghkmnoprstuvwxyzHIJKLMNOPRSTUVWXYZ()%&@?!"), font=f, fill=ink, anchor="mm")
            rows.append(f"{cx}\t{cy}\t{lab}")
    a = np.array(img.rotate(random.uniform(-0.8, 0.8), fillcolor=255, resample=Image.BICUBIC)).astype(np.float32)
    im = Image.fromarray(a.astype(np.uint8))
    if random.random() < 0.7:
        im = im.filter(ImageFilter.GaussianBlur(random.uniform(0.3, 1.2)))
    a = np.array(im).astype(np.float32) + np.random.normal(0, random.uniform(0, 14), (H, W))
    Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).save(path_png)
    open(path_tsv, "w").write("\n".join(rows) + "\n")


if __name__ == "__main__":
    out, n = sys.argv[1], int(sys.argv[2])
    random.seed(7)
    np.random.seed(7)
    os.makedirs(out, exist_ok=True)
    for i in range(n):
        sheet(f"{out}/sheet_{i:03}.png", f"{out}/sheet_{i:03}.tsv")
