#!/usr/bin/env python3
"""Turn photos into the 144x200 (5:7) 256-colour card pictures embedded in the game.

usage: photos.py LIST OUTDIR    LIST lines: path cx cy zoom (fractions of the photo)
Writes 60 files NN.bin (768 bytes of RGB palette + 144*200 indices), each a photo in one
style. Needs Pillow and numpy. No EXIF or location data is kept.
"""
import sys

import numpy as np
from PIL import Image, ImageChops, ImageEnhance, ImageFilter, ImageOps

W, H, TOTAL = 144, 200, 60
BIG = (W * 2, H * 2)  # effects work at twice the card size, then shrink


def crop(path, cx, cy, zoom):
    im = ImageOps.exif_transpose(Image.open(path)).convert("RGB")
    iw, ih = im.size
    ch = min(ih, iw * H / W) * zoom
    cw = ch * W / H
    x = min(max(cx * iw - cw / 2, 0), iw - cw)
    y = min(max(cy * ih - ch / 2, 0), ih - ch)
    return im.resize(BIG, Image.LANCZOS, box=(x, y, x + cw, y + ch))


def punch(im, colour=1.4, contrast=1.15):
    return ImageEnhance.Contrast(ImageEnhance.Color(im).enhance(colour)).enhance(contrast)


def smooth(im, size=7, times=2):
    for _ in range(times):
        im = im.filter(ImageFilter.MedianFilter(size))
    return im


def luma(im):
    return np.asarray(im.convert("L"), dtype=np.float32)


def rgb(a):
    return Image.fromarray(np.clip(a, 0, 255).astype(np.uint8))


def cartoon(im):
    flat = smooth(punch(im, 1.6), 7, 2)
    flat = flat.quantize(10, method=Image.MEDIANCUT, dither=Image.NONE).convert("RGB")
    edges = smooth(im, 5, 1).convert("L").filter(ImageFilter.FIND_EDGES)
    ink = edges.point(lambda v: 0 if v > 38 else 255).filter(ImageFilter.MinFilter(3))
    ink = ImageOps.expand(ink.crop((3, 3, BIG[0] - 3, BIG[1] - 3)), 3, 255)
    return ImageChops.multiply(flat, ink.convert("RGB"))


def clay(im):
    """Playdough: a few soft blobs, each rounded and lit from the top left."""
    flat = smooth(punch(im, 1.7, 1.1), 11, 2)
    flat = flat.quantize(8, method=Image.MEDIANCUT, dither=Image.NONE).filter(ImageFilter.ModeFilter(9))
    idx = np.asarray(flat)
    flat = flat.convert("RGB")
    seam = np.zeros(idx.shape, np.uint8)
    seam[1:, :] |= (idx[1:, :] != idx[:-1, :]).astype(np.uint8)
    seam[:, 1:] |= (idx[:, 1:] != idx[:, :-1]).astype(np.uint8)
    inside = Image.fromarray((255 * (1 - seam)).astype(np.uint8))
    height = np.asarray(inside.filter(ImageFilter.GaussianBlur(6)), dtype=np.float32)
    dy, dx = np.gradient(height)
    light = (dx + dy)[..., None] * 9.0
    grain = np.random.default_rng(1).normal(0, 1, idx.shape)
    grain = np.asarray(rgb(grain * 40 + 128).convert("L").filter(ImageFilter.GaussianBlur(1.2)), np.float32)
    body = np.asarray(flat, np.float32) * (0.62 + 0.38 * height[..., None] / 255)
    return rgb(body + light + (grain[..., None] - 128) * 0.5 + 18)


def popart(im):
    """Screen print: brightness bands in loud colours, with halftone dots."""
    g = np.asarray(ImageOps.autocontrast(smooth(im, 5, 1).convert("L")), np.float32)
    colours = np.array([(36, 12, 96), (222, 28, 122), (255, 140, 0), (255, 232, 40), (190, 250, 250)], np.float32)
    edges = np.quantile(g, [0.22, 0.45, 0.68, 0.87])
    out = colours[np.digitize(g, edges)]
    y, x = np.mgrid[0 : BIG[1], 0 : BIG[0]]
    dot = ((x % 10 - 5) ** 2 + (y % 10 - 5) ** 2) < (1 - g / 255) * 14
    out[dot] *= 0.6
    return rgb(out)


def stained(im):
    """Stained glass: irregular panes of one colour with lead lines."""
    a = np.asarray(punch(im, 1.8, 1.2), np.float32)
    rng = np.random.default_rng(7)
    step = 26
    pts = np.array(
        [(x + rng.uniform(0, step), y + rng.uniform(0, step)) for y in range(-step, BIG[1], step) for x in range(-step, BIG[0], step)]
    )
    y, x = np.mgrid[0 : BIG[1], 0 : BIG[0]]
    best = np.full(x.shape, 1e9)
    second = np.full(x.shape, 1e9)
    cell = np.zeros(x.shape, int)
    for i, (px, py) in enumerate(pts):
        d = np.hypot(x - px, y - py)
        nearer = d < best
        second = np.where(nearer, best, np.minimum(second, d))
        cell[nearer] = i
        best = np.minimum(best, d)
    n = np.bincount(cell.ravel(), minlength=len(pts)).clip(1)
    out = np.stack([np.bincount(cell.ravel(), a[..., k].ravel(), len(pts)) / n for k in range(3)], 1)[cell]
    out *= (1.15 - best / 90)[..., None]
    out[second - best < 3] = (20, 18, 26)
    return rgb(out)


def neon(im):
    """Glowing outlines on a dark ground."""
    soft = smooth(im, 5, 1)
    e = luma(soft.filter(ImageFilter.GaussianBlur(1)).filter(ImageFilter.FIND_EDGES))
    e[:3, :] = e[-3:, :] = e[:, :3] = e[:, -3:] = 0
    e = np.clip((e - 8) * 9, 0, 255) / 255
    hue = np.asarray(soft.convert("HSV")).copy()
    hue[..., 1] = 255
    hue[..., 2] = 255
    colour = np.asarray(Image.fromarray(hue, "HSV").convert("RGB"), np.float32)
    lines = rgb(colour * e[..., None])
    glow = np.asarray(lines.filter(ImageFilter.GaussianBlur(6)), np.float32)
    dark = np.asarray(soft, np.float32) * 0.18 + (8, 6, 30)
    return rgb(dark + np.asarray(lines, np.float32) + glow * 1.6)


def pencil(im):
    """Coloured pencil on paper."""
    g = im.convert("L")
    blur = ImageOps.invert(g).filter(ImageFilter.GaussianBlur(7))
    d = np.clip(luma(g) * 255 / (256 - luma(blur)), 0, 255) / 255
    colour = np.asarray(punch(smooth(im, 7, 1), 1.8, 1.0), np.float32)
    y, x = np.mgrid[0 : BIG[1], 0 : BIG[0]]
    hatch = ((x + y) % 6 < 3)[..., None] * 0.18
    paper = np.array((252, 246, 230), np.float32)
    wash = paper * 0.35 + colour * 0.65
    wash = wash + (paper - wash) * hatch
    return rgb(wash * (d[..., None] ** 2.2))


def blocks(im):
    """Toy bricks."""
    bx, by = 18, 25
    small = punch(im, 1.6).resize((bx, by), Image.BOX)
    a = np.asarray(small.resize(BIG, Image.NEAREST), np.float32)
    y, x = np.mgrid[0 : BIG[1], 0 : BIG[0]]
    u, v = x % 16 - 8, y % 16 - 8
    r = np.hypot(u, v)
    shade = np.where(r < 5, 1.12, 1.0) + np.where((r >= 5) & (r < 7), -(u + v) / 22, 0)
    a = a * shade[..., None]
    a[(x % 16 == 0) | (y % 16 == 0)] *= 0.55
    return rgb(a)


def swap(im):
    """RGB channels rotated."""
    r, g, b = punch(im, 1.5).split()
    return Image.merge("RGB", (b, r, g))


def swap_cold(im):
    r, g, b = punch(im, 1.5).split()
    return Image.merge("RGB", (g, b, r))


def hue(im):
    """Hue turned half way round the wheel."""
    a = np.asarray(punch(im, 1.7).convert("HSV")).copy()
    a[..., 0] = (a[..., 0].astype(int) + 128) % 256
    return Image.fromarray(a, "HSV").convert("RGB")


def duotone(im, dark=(60, 10, 90), light=(255, 214, 90)):
    g = luma(ImageOps.autocontrast(im.convert("L"), cutoff=1))[..., None] / 255
    return rgb(np.array(dark) * (1 - g) + np.array(light) * g)


def teal(im):
    return duotone(im, (4, 52, 66), (255, 170, 160))


def thermal(im):
    g = luma(ImageOps.autocontrast(smooth(im, 5, 1).convert("L"), cutoff=1)) / 255
    stops = [0.0, 0.25, 0.5, 0.75, 1.0]
    colours = [(10, 0, 60), (130, 0, 160), (235, 40, 40), (255, 200, 0), (255, 255, 230)]
    return rgb(np.stack([np.interp(g, stops, [c[k] for c in colours]) for k in range(3)], -1))


def emboss(im):
    relief = luma(im.filter(ImageFilter.GaussianBlur(1)).filter(ImageFilter.EMBOSS)) - 128
    colour = np.asarray(punch(smooth(im, 7, 1), 1.5), np.float32)
    return rgb(colour + relief[..., None] * 2.2)


def oil(im):
    """Short thick brush dabs."""
    a = punch(im, 1.6).filter(ImageFilter.ModeFilter(9)).filter(ImageFilter.ModeFilter(7))
    return a.filter(ImageFilter.EDGE_ENHANCE_MORE)


def swirl(im):
    a = np.asarray(punch(im, 1.3))
    h, w = a.shape[:2]
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    dx, dy = x - w / 2, y - h / 2
    r = np.hypot(dx, dy)
    t = np.arctan2(dy, dx) + 3.2 * np.clip(1 - r / (h * 0.55), 0, 1) ** 2
    sx = np.clip(w / 2 + r * np.cos(t), 0, w - 1).astype(int)
    sy = np.clip(h / 2 + r * np.sin(t), 0, h - 1).astype(int)
    return Image.fromarray(a[sy, sx])


STYLES = [
    cartoon, clay, popart, stained, neon, pencil, blocks,
    swap, swap_cold, hue, duotone, teal, thermal, emboss, oil, swirl,
]


def main(listing, out):
    photos = [line.split() for line in open(listing) if line.strip()]
    count = len(photos)
    for n in range(TOTAL):
        turn, i = divmod(n, count)
        path, cx, cy, zoom = photos[i]
        im = crop(path, float(cx), float(cy), float(zoom) * [1.0, 0.9, 0.95, 0.82, 0.86][turn])
        if turn % 2:
            im = ImageOps.mirror(im)
        # 14 photos and 16 styles stepped by 5 never pair up the same way twice in 60.
        style = STYLES[n * 5 % len(STYLES)]
        small = style(im).resize((W, H), Image.LANCZOS)
        q = small.quantize(192, method=Image.MEDIANCUT, dither=Image.FLOYDSTEINBERG)
        pal = bytes(q.getpalette()[:768])
        with open(f"{out}/{n:02}.bin", "wb") as f:
            f.write(pal + bytes(768 - len(pal)) + q.tobytes())


main(*sys.argv[1:])
