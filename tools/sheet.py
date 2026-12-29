#!/usr/bin/env python3
"""Cut a 10x7 sheet of pictures into the 144x200 (5:7) 256-colour cards embedded in the game.

usage: sheet.py SHEET OUTDIR
Writes 70 files NN.bin (768 bytes of RGB palette + 144*200 indices), row by row. Needs Pillow.
"""
import sys

from PIL import Image

W, H, COLS, ROWS = 144, 200, 10, 7
STRETCH = 1.08  # allowed distortion, so that less of each tile has to be cut off


def cuts(im, count, axis):
    """Return the (start, end) of each tile between the dark separator lines."""
    g = im.convert("L")
    size = g.size[axis]
    mean = g.resize((size, 1) if axis == 0 else (1, size), Image.BOX).tobytes()
    tiles, start = [], None
    for p in range(size + 1):
        dark = p == size or mean[p] < 60
        if not dark and start is None:
            start = p
        elif dark and start is not None:
            if p - start > size // count // 2:
                tiles.append((start + 2, p - 2))
            start = None
    if len(tiles) != count:
        sys.exit(f"found {len(tiles)} tiles on axis {axis}, expected {count}")
    return tiles


def trim(im, x0, y0, x1, y1):
    """Drop what is left of a separator line along the edges of one tile."""
    g = im.convert("L")

    def dark(box):
        b = g.crop(box).tobytes()
        return sum(b) / len(b) < 70

    for _ in range(6):
        x0 += dark((x0, y0, x0 + 1, y1))
        x1 -= dark((x1 - 1, y0, x1, y1))
        y0 += dark((x0, y0, x1, y0 + 1))
        y1 -= dark((x0, y1 - 1, x1, y1))
    return x0, y0, x1, y1


def main(sheet, out):
    im = Image.open(sheet).convert("RGB")
    xs, ys = cuts(im, COLS, 0), cuts(im, ROWS, 1)
    n = 0
    for y0, y1 in ys:
        for left, right in xs:
            x0, top, x1, bottom = trim(im, left, y0, right, y1)
            w, h = x1 - x0, bottom - top
            ratio = w / h
            target = W / H
            if ratio > target * STRETCH:  # too wide: trim the sides
                nw = h * target * STRETCH
                x, y, w = x0 + (w - nw) / 2, top, nw
            elif ratio < target / STRETCH:  # too tall: trim top and bottom
                nh = w / (target / STRETCH)
                x, y, h = x0, top + (h - nh) / 2, nh
            else:
                x, y = x0, top
            small = im.resize((W, H), Image.LANCZOS, box=(x, y, x + w, y + h))
            q = small.quantize(192, method=Image.MEDIANCUT, dither=Image.FLOYDSTEINBERG)
            pal = bytes(q.getpalette()[:768])
            with open(f"{out}/{n:02}.bin", "wb") as f:
                f.write(pal + bytes(768 - len(pal)) + q.tobytes())
            n += 1
    print(n, "cards; tiles", xs, ys)


main(*sys.argv[1:])
