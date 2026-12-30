#!/usr/bin/env python3
"""Cut a contact sheet (pictures separated by dark lines) into the 144x200 (5:7)
256-colour card pictures embedded in the game.

usage: photos.py SHEET OUTDIR [FIRST [COLSxROWS]]
Writes NN.bin, numbered from FIRST (default 0), (768 bytes of RGB palette + 144*200 indices), left to right, top to
bottom. Needs Pillow and numpy. No metadata is kept.
Give COLSxROWS when the pictures are as dark as the separators: the sheet is then cut into equal
cells.
"""
import sys

import numpy as np
from PIL import Image

W, H = 144, 200


def spans(dark_fraction):
    """Runs of at least 50 pixels that are not a separator line."""
    out, start = [], None
    for i, v in enumerate(list(dark_fraction) + [1.0]):
        if v < 0.75 and start is None:
            start = i
        elif v >= 0.75 and start is not None:
            if i - start >= 50:
                out.append((start, i))
            start = None
    return out


def card(sheet, x0, x1, y0, y1):
    # Trim the anti-aliased rim of the separators, then centre crop to 5:7.
    x0, y0, x1, y1 = x0 + 3, y0 + 3, x1 - 3, y1 - 3
    w, h = x1 - x0, y1 - y0
    cw, ch = min(w, h * W / H), min(h, w * H / W)
    x, y = x0 + (w - cw) / 2, y0 + (h - ch) / 2
    return sheet.resize((W, H), Image.LANCZOS, box=(x, y, x + cw, y + ch))


def main(path, out, first="0", grid=None):
    sheet = Image.open(path).convert("RGB")
    dark = np.asarray(sheet.convert("L")) < 70
    if grid:
        across, down = (int(v) for v in grid.split("x"))
        cols = [(sheet.width * i // across + 1, sheet.width * (i + 1) // across - 1) for i in range(across)]
        rows = [(sheet.height * i // down + 1, sheet.height * (i + 1) // down - 1) for i in range(down)]
    else:
        cols, rows = spans(dark.mean(axis=0)), spans(dark.mean(axis=1))
    cards = [card(sheet, *c, *r) for r in rows for c in cols]
    for n, im in enumerate(cards, int(first)):
        q = im.quantize(192, method=Image.MEDIANCUT, dither=Image.FLOYDSTEINBERG)
        pal = bytes(q.getpalette()[:768])
        with open(f"{out}/{n:02}.bin", "wb") as f:
            f.write(pal + bytes(768 - len(pal)) + q.tobytes())
    print(f"{len(rows)} rows x {len(cols)} columns = {len(cards)} cards")


main(*sys.argv[1:])
