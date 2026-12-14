#!/usr/bin/env python3
"""Setzt die Übersichtsgrafiken aus den Einzelbildern zusammen (maßstabsgetreu, gleicher Faktor)."""
from PIL import Image, ImageDraw, ImageFont
import pathlib
D = pathlib.Path(__file__).resolve().parent / "png"
FONT = "/workspace/torroworkplace-899-src/tw/crates/torro-gui/assets/fonts/Inter-Medium.ttf"
def sheet(items, out, theme, scale, cols=None, title=""):
    bg, fg, sub = ((244,245,246),(24,25,27),(98,102,109)) if theme=="hell" else ((8,9,10),(237,238,240),(138,143,152))
    f = ImageFont.truetype(FONT, 22); fs = ImageFont.truetype(FONT, 16); ft = ImageFont.truetype(FONT, 28)
    ims = [(Image.open(D/f"{n}-{theme}.png"), lab, note) for n, lab, note in items]
    ims = [(im.resize((round(im.width*scale), round(im.height*scale)), Image.LANCZOS), lab, note) for im, lab, note in ims]
    gap, pad, head = 40, 40, 90
    rows = [ims] if not cols else [ims[i:i+cols] for i in range(0, len(ims), cols)]
    W = max(sum(im.width for im,_,_ in r) + gap*(len(r)-1) for r in rows) + 2*pad
    rh = [max(im.height for im,_,_ in r) + 70 for r in rows]
    H = head + sum(rh) + gap*(len(rows)-1) + pad
    c = Image.new("RGB", (W, H), bg); d = ImageDraw.Draw(c)
    d.text((pad, 30), title, font=ft, fill=fg)
    y = head
    for r, h in zip(rows, rh):
        x = pad
        for im, lab, note in r:
            d.text((x, y), lab, font=f, fill=fg); d.text((x, y+30), note, font=fs, fill=sub)
            c.paste(im, (x, y+62)); d.rectangle([x-1, y+61, x+im.width, y+62+im.height], outline=sub)
            x += im.width + gap
        y += h + gap
    c.save(D/out)
for t in ("hell", "dunkel"):
    sheet([("breite-390","390 × 844","Schmal · Leiste 48 px"),("breite-768","768 × 1024","Mittel · Detail statt Liste"),("breite-1024","1024 × 768","Breit · Leiste zu"),("breite-1440","1440 × 900","Breit · Leiste zu (Start)"),("breite-1920","1920 × 1080","Breit · Leiste offen (Start)")],
          f"uebersicht-breiten-{t}.png", t, 0.5, title="Interaktionsleiste v3 · alle Breiten im selben Maßstab (50 %)")
    sheet([("hoehe-1440x560","1440 × 560","2 Symbole in „Mehr“ (+2)"),("hoehe-1440x400","1440 × 400","6 Symbole in „Mehr“ (+6)"),("hoehe-1440x400-mehr","1440 × 400, „Mehr“ offen","Ausgeblendetes steht oben, mit Grund"),
           ("flach-1200x240","1200 × 240 (flache Leiste)","Variante A + Leiste rechts"),("flach-1200x120","1200 × 120","nur „Mehr“ und KI"),("schmal-390x480","390 × 480","3 Symbole in „Mehr“"),("mini-340x600","340 × 600 (Mini)","Leiste 48 px, alles passt")],
          f"uebersicht-hoehen-{t}.png", t, 0.5, cols=3, title="Interaktionsleiste v3 · niedrige Fenster (50 %)")
print("Übersichten fertig")
