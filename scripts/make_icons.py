"""Redraws the app icon's small sizes (16, 24, 32 px) for legibility, rebuilds icon.ico, and
draws the installer's side and header pictures.

The large artwork (icons/icon.png) stays as drawn; the 48-256 px frames are reduced from it. At small sizes
its thin ring and faint track blur into a target, so these frames use a thicker ring, a
clear gap and a slightly bigger dot, drawn at 8x and reduced. Run from the repository root:

    python scripts/make_icons.py
"""

import math
from pathlib import Path

from PIL import Image, ImageDraw

ICONS = Path(__file__).resolve().parent.parent / "src-tauri" / "icons"
BG = (47, 91, 120, 255)
RING = (251, 252, 252, 255)
TRACK = (103, 135, 156, 255)
DOT = (233, 166, 90, 255)

# size: (margin, corner radius, ring radius to the stroke's centre, stroke, dot radius), px.
SMALL = {
    16: (0.5, 3.5, 4.6, 2.0, 1.6),
    24: (1.0, 5.0, 6.8, 2.6, 2.2),
    32: (1.5, 6.5, 9.0, 3.2, 3.0),
}
SS = 8


def draw(size, params=None, tile=True):
    margin, corner, r, stroke, dot = (v * SS for v in (params or SMALL[size]))
    n = size * SS
    im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    if tile:
        d.rounded_rectangle((margin, margin, n - margin, n - margin), radius=corner, fill=BG)
    c = n / 2
    box = (c - r - stroke / 2, c - r - stroke / 2, c + r + stroke / 2, c + r + stroke / 2)
    # PIL angles: 0 is 3 o'clock, clockwise. The ring runs from 12 o'clock round to 9.
    d.arc(box, 180, 270, fill=TRACK, width=round(stroke))
    d.arc(box, 270, 180 + 360, fill=RING, width=round(stroke))
    for a in (270, 180):  # rounded ends
        x = c + r * math.cos(math.radians(a))
        y = c + r * math.sin(math.radians(a))
        d.ellipse((x - stroke / 2, y - stroke / 2, x + stroke / 2, y + stroke / 2), fill=RING)
    d.ellipse((c - dot, c - dot, c + dot, c + dot), fill=DOT)
    return im.resize((size, size), Image.LANCZOS)


def installer_pictures(big):
    """The Welcome and Finish pages' side picture (164x314) and the other pages' header
    picture (150x57), as 24-bit BMP, which is what the installer reads."""
    side = Image.new("RGB", (164, 314), BG[:3])
    # The ring alone: the tile's own blue would show as a faint square on this blue.
    mark = draw(112, (0, 0, 34, 10, 9), tile=False)
    side.paste(mark, ((164 - 112) // 2, 64), mark)
    side.save(ICONS / "installer-side.bmp")
    head = Image.new("RGB", (150, 57), (255, 255, 255))
    mark = big.resize((40, 40), Image.LANCZOS)
    head.paste(mark, (150 - 40 - 10, (57 - 40) // 2), mark)
    head.save(ICONS / "installer-header.bmp")


def main():
    big = Image.open(ICONS / "icon.png").convert("RGBA")
    frames = {s: draw(s) for s in SMALL}
    frames[32].save(ICONS / "32x32.png")
    for s in (48, 64, 256):
        frames[s] = big.resize((s, s), Image.LANCZOS)
    installer_pictures(big)
    order = [16, 24, 32, 48, 64, 256]
    frames[256].save(
        ICONS / "icon.ico",
        format="ICO",
        sizes=[(s, s) for s in order],
        append_images=[frames[s] for s in order if s != 256],
    )


if __name__ == "__main__":
    main()
