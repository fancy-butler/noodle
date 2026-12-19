# Render ABC tunes to staff images with Verovio, for testing Noodle's staff reader.
# python3 render.py tunes/*.abc  → testdata/<name>.png (1700 px wide, white)
import sys, os, verovio, cairosvg
os.makedirs("testdata", exist_ok=True)
for f in sys.argv[1:]:
    tk = verovio.toolkit()
    tk.setOptions({"inputFrom": "abc", "pageWidth": 2100, "pageHeight": 2970, "scale": 40, "adjustPageHeight": True, "header": "none", "footer": "none", "breaks": "auto"})
    tk.loadData(open(f).read())
    svg = tk.renderToSVG(1)
    out = os.path.join("testdata", os.path.basename(f).replace(".abc", ".png"))
    cairosvg.svg2png(bytestring=svg.encode(), write_to=out, output_width=1700, background_color="white")
    print(out)
