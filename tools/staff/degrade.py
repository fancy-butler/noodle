# Make photo-like versions of the rendered tunes (and other music fonts), to keep the staff
# reader honest: python3 degrade.py → testdata/photo/<name>-<how>.png
import os, random, io, verovio, cairosvg
from PIL import Image, ImageFilter, ImageDraw
random.seed(7)
os.makedirs("testdata/photo", exist_ok=True)
names = sorted(f[:-4] for f in os.listdir("tunes") if f.endswith(".abc"))
def render(abc, font, scale, width):
    tk = verovio.toolkit()
    tk.setOptions({"inputFrom": "abc", "pageWidth": 2100, "pageHeight": 2970, "scale": scale, "adjustPageHeight": True, "header": "none", "footer": "none", "font": font})
    tk.loadData(abc)
    png = cairosvg.svg2png(bytestring=tk.renderToSVG(1).encode(), output_width=width, background_color="white")
    return Image.open(io.BytesIO(png)).convert("L")
for n in names:
    abc = open(f"tunes/{n}.abc").read()
    for how in ["tilt", "photo", "petaluma", "bravura", "small"]:
        if how == "petaluma":
            im = render(abc, "Petaluma", 40, 1700)
        elif how == "bravura":
            im = render(abc, "Bravura", 45, 1900)
        elif how == "small":
            im = render(abc, "Leipzig", 40, 1300)
        else:
            im = render(abc, "Leipzig", 40, 1700)
        if how in ("tilt", "photo"):
            im = im.rotate(random.choice([-1.4, -0.8, 0.9, 1.5]), resample=Image.BICUBIC, expand=True, fillcolor=255)
        if how == "photo":
            # soft focus, uneven light, grain, JPEG
            im = im.filter(ImageFilter.GaussianBlur(0.9))
            w, h = im.size
            shade = Image.linear_gradient("L").resize((w, h)).rotate(30)
            im = Image.blend(im, Image.new("L", (w, h), 190), 0.0)
            px = im.load(); sp = shade.load()
            for y in range(h):
                for x in range(w):
                    v = px[x, y] * (0.72 + 0.28 * sp[x, y] / 255) + random.gauss(0, 7)
                    px[x, y] = max(0, min(255, int(v)))
            buf = io.BytesIO(); im.save(buf, "JPEG", quality=55); im = Image.open(buf)
        im.save(f"testdata/photo/{n}-{how}.png")
        print(n, how, im.size)
