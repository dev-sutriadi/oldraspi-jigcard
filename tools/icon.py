#!/usr/bin/env python3
"""Draw the Ruztpi JigCard icon (32x32 grid, Ruztpi colours) into assets/. Needs Pillow."""
import os

from PIL import Image, ImageDraw

OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "assets")
INK, BERRY, LEAF, CREAM, GOLD = "#3a1020", "#c2185b", "#4c9a3c", "#fdf6e3", "#f2b92c"
K = 24  # drawn large, then reduced


def card(d, x, y, fill, mark):
    """One quarter card, 11x13 units, at (x, y)."""
    d.rounded_rectangle([x * K, y * K, (x + 11) * K, (y + 13) * K], 2 * K, fill=INK)
    d.rounded_rectangle([(x + 1) * K, (y + 1) * K, (x + 10) * K, (y + 12) * K], K, fill=fill)
    mark(d, (x + 1) * K, (y + 1) * K, (x + 10) * K, (y + 12) * K)


def quarter(corner):
    """A quarter of a flower; the four quarters meet at the given corner."""

    def mark(d, x0, y0, x1, y1):
        cx, cy = (x1 if corner[0] else x0), (y1 if corner[1] else y0)
        for radius, colour in ((8 * K, BERRY), (3 * K, GOLD)):
            start = {(1, 1): 180, (0, 1): 270, (0, 0): 0, (1, 0): 90}[corner]
            d.pieslice([cx - radius, cy - radius, cx + radius, cy + radius], start, start + 90, fill=colour)

    return mark


def leaf(d, x0, y0, x1, y1):
    d.ellipse([x0 + K, y0 + 2 * K, x1 - K, y1 - 2 * K], fill=LEAF)


big = Image.new("RGBA", (32 * K, 32 * K), (0, 0, 0, 0))
d = ImageDraw.Draw(big)
card(d, 5, 3, CREAM, quarter((1, 1)))
card(d, 16, 3, CREAM, quarter((0, 1)))
card(d, 5, 16, CREAM, quarter((1, 0)))
# The last card is still on its way into place.
card(d, 20, 18, GOLD, leaf)

for size in (16, 32, 48):
    big.resize((size, size), Image.LANCZOS).save(f"{OUT}/ruztpi-jigcard-{size}.png", optimize=True)
for size in (16, 32):
    im = big.resize((size, size), Image.LANCZOS)
    with open(f"{OUT}/icon-{size}.argb", "wb") as f:
        for r, g, b, a in (im.getpixel((x, y)) for y in range(size) for x in range(size)):
            f.write(bytes((b, g, r, a)))
