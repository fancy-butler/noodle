#!/usr/bin/env python3
"""Turn generated pages into phone-photo-like ones: uneven light, a slight tilt and keystone,
softness, JPEG. photo.py IN_DIR OUT_DIR"""
import sys, os, glob, random, shutil
import numpy as np
from PIL import Image, ImageFilter

random.seed(3)
src, out = sys.argv[1], sys.argv[2]
os.makedirs(out, exist_ok=True)
for png in sorted(glob.glob(f"{src}/page_*.png")):
    im = Image.open(png).convert("L")
    W, H = im.size
    # keystone: the top a little narrower than the bottom
    k = random.uniform(0.0, 0.04) * W
    coeffs = None
    im = im.transform((W, H), Image.QUAD, (k, 0, 0, H, W, H, W - k, 0), resample=Image.BICUBIC, fillcolor=255)
    im = im.rotate(random.uniform(-1.5, 1.5), resample=Image.BICUBIC, fillcolor=255)
    a = np.asarray(im).astype(np.float32)
    yy, xx = np.mgrid[0:H, 0:W]
    # light falls off to one corner, and a soft shadow band
    cx, cy = random.uniform(0, W), random.uniform(0, H)
    d = np.sqrt((xx - cx) ** 2 + (yy - cy) ** 2) / np.hypot(W, H)
    light = 1.0 - random.uniform(0.25, 0.45) * d
    band = 1.0 - random.uniform(0.0, 0.2) * np.exp(-((xx - random.uniform(0, W)) / (W * 0.15)) ** 2)
    paper = random.uniform(200, 240)
    a = (a / 255.0) * paper * light * band
    a += np.random.normal(0, 4, a.shape)
    im = Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(random.uniform(0.5, 1.2)))
    base = os.path.basename(png)[:-4]
    im.save(f"{out}/{base}.jpg", quality=random.randint(70, 88))
    # score.py wants .png names: keep a png copy too
    im.save(f"{out}/{base}.png")
    shutil.copy(png[:-4] + ".txt", f"{out}/{base}.txt")
