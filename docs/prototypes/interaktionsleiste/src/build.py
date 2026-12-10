#!/usr/bin/env python3
"""Baut v3/mockup.html aus mockup.src.html: Inter (Teilmenge, WOFF, base64) und die
Lucide-Symbole aus TorroWorkplace (crates/torro-gui/assets/icons) werden eingebettet,
damit die Datei eigenständig ladbar ist. Aufruf: python3 build.py [Pfad zum TorroWorkplace-Klon]"""
import base64, io, re, sys, pathlib
from fontTools import subset
from fontTools.ttLib import TTFont

HERE = pathlib.Path(__file__).resolve().parent
TW = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "/workspace/torroworkplace-899-src/tw")
ASSETS = TW / "crates/torro-gui/assets"

def font(name):
    opts = subset.Options(); opts.flavor = "woff"; opts.layout_features = ["kern", "liga", "tnum"]
    f = TTFont(ASSETS / "fonts" / name)
    s = subset.Subsetter(opts)
    s.populate(unicodes=list(range(0x20, 0x7F)) + list(range(0xA0, 0x180)) + [0x2013, 0x2014, 0x2018, 0x2019, 0x201A, 0x201C, 0x201D, 0x201E, 0x2026, 0x2022, 0x2190, 0x2191, 0x2192, 0x2193, 0x21E7, 0x2318, 0x2325, 0x2715, 0x2713, 0x00B7, 0x2212, 0x2009, 0x202F, 0x2039, 0x203A, 0x20AC, 0x2190, 0x21B5, 0x232B, 0x238B])
    s.subset(f)
    b = io.BytesIO(); f.flavor = "woff"; f.save(b)
    return base64.b64encode(b.getvalue()).decode()

src = (HERE / "mockup.src.html").read_text()
faces = []
for w, n in [(400, "Inter-Regular.ttf"), (500, "Inter-Medium.ttf"), (600, "Inter-SemiBold.ttf")]:
    faces.append(f"@font-face{{font-family:Inter;font-weight:{w};font-display:block;src:url(data:font/woff;base64,{font(n)}) format('woff')}}")
faces.append(f"@font-face{{font-family:'Inter Tabular';font-weight:400;src:url(data:font/woff;base64,{font('InterTabular-Regular.ttf')}) format('woff')}}")

EXTRA = {"clock", "send", "building-2", "calendar-range", "inbox", "star", "users", "calendar-days", "calendar"}  # Symbole aus Listen im Skript
used = sorted(EXTRA | set(re.findall(r"ic\('([a-z0-9-]+)'", src)) | set(re.findall(r"icon:'([a-z0-9-]+)'", src)) | set(re.findall(r'data-ic="([a-z0-9-]+)"', src)))
symbols = []
missing = []
for name in used:
    p = ASSETS / "icons" / f"{name}.svg"
    if not p.exists():
        missing.append(name); continue
    svg = p.read_text()
    inner = re.search(r"<svg[^>]*>(.*)</svg>", svg, re.S).group(1)
    inner = re.sub(r"\s+", " ", inner).strip()
    symbols.append(f'<symbol id="i-{name}" viewBox="0 0 24 24">{inner}</symbol>')
if missing:
    sys.exit("Symbole fehlen im TorroWorkplace-Satz: " + ", ".join(missing))
sprite = '<svg xmlns="http://www.w3.org/2000/svg" style="display:none" aria-hidden="true">' + "".join(symbols) + "</svg>"
out = src.replace("/*@FONTS@*/", "\n".join(faces)).replace("<!--@SPRITE@-->", sprite)
(HERE.parent / "mockup.html").write_text(out)
print(f"mockup.html: {len(out)//1024} KB, {len(symbols)} Symbole: {' '.join(used)}")
