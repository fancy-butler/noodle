# Pages with titles over the music (clean, tilted and photo-like), named "<Title>--<how>.png",
# for the title reader's test: python3 titled.py
import os, io, re, random, verovio, cairosvg
from PIL import Image, ImageFilter
random.seed(3)
os.makedirs("testdata/titled", exist_ok=True)
tunes = {"The Silver Spear": "t6_reel", "Kesh Jig": "t3_jig", "Midnight Waltz": "t4_waltz", "Morrison's Jig": "t3_jig"}
for title, src in tunes.items():
    abc = open(f"tunes/{src}.abc").read()
    abc = re.sub(r"^T:.*$", f"T:{title}\nC:Trad.", abc, flags=re.M)
    tk = verovio.toolkit()
    tk.setOptions({"inputFrom": "abc", "pageWidth": 2100, "pageHeight": 2970, "scale": 40, "adjustPageHeight": True, "footer": "none"})
    tk.loadData(abc)
    im = Image.open(io.BytesIO(cairosvg.svg2png(bytestring=tk.renderToSVG(1).encode(), output_width=1700, background_color="white"))).convert("L")
    name = title.replace(" ", "_")
    im.save(f"testdata/titled/{name}--clean.png")
    t = im.rotate(random.choice([-1.2, 1.0]), resample=Image.BICUBIC, expand=True, fillcolor=255)
    t.save(f"testdata/titled/{name}--tilt.png")
    p = t.filter(ImageFilter.GaussianBlur(0.9))
    w, h = p.size
    shade = Image.linear_gradient("L").resize((w, h)).rotate(30)
    px = p.load(); sp = shade.load()
    for y in range(h):
        for x in range(w):
            px[x, y] = max(0, min(255, int(px[x, y] * (0.72 + 0.28 * sp[x, y] / 255) + random.gauss(0, 7))))
    buf = io.BytesIO(); p.save(buf, "JPEG", quality=55)
    Image.open(buf).save(f"testdata/titled/{name}--photo.png")
print(sorted(os.listdir("testdata/titled")))
