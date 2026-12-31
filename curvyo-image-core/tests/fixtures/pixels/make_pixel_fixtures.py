#!/usr/bin/env python3
"""Builds the pixel hash fixtures of `curvyo-image-core/tests/pixel_hashes.rs` in this folder
(`specs/s3ax-same-bytes-everywhere`, criterion 17, ADR vtqk decision 12).

Needs Pillow with libjpeg-turbo and libwebp, and ImageMagick 7 (`magick`, for the interlaced PNG,
which Pillow cannot write). Run: `python3 -I make_pixel_fixtures.py`. The pictures are made from
integers only (a gradient, soft discs, hard edges and grain), 97 x 61 pixels so that no side is a
multiple of a block, an MCU or a SIMD width. The encoded files are committed; the test never
re-encodes them, so a different encoder version here changes the fixtures, not the hashes of a
committed fixture. Do not rerun it without a reason: every hash in `pixel_hashes.rs` is then new.
"""

import os
import subprocess

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
W, H = 97, 61


def out(name):
    return os.path.join(HERE, name)


def grain(state):
    state[0] = (state[0] * 1664525 + 1013904223) & 0xFFFFFFFF
    return (state[0] >> 16) % 21 - 10


def clamp(v):
    return max(0, min(255, v))


def rgb():
    """A photo-like picture: gradient, a lit disc, hard edges, grain."""
    state = [7]
    img = Image.new("RGB", (W, H))
    for y in range(H):
        for x in range(W):
            base = 50 + x + y // 2
            d2 = (x - 55) ** 2 + (y - 28) ** 2
            if d2 < 300:
                base += 80 - d2 // 5
            if x > 70 and y > 40:
                base = 230 if (x // 4 + y // 4) % 2 == 0 else 20
            n = grain(state)
            img.putpixel((x, y), (clamp(base + 25 + n), clamp(base + n), clamp(base - 30 + n)))
    return img


def alpha_of(img):
    a = Image.new("L", img.size)
    for y in range(H):
        for x in range(W):
            a.putpixel((x, y), clamp((x * 255) // (W - 1) if (x + y) % 11 else 255 - y))
    return a


def main():
    img = rgb()
    img.save(out("jpeg_baseline_420.jpg"), quality=85, subsampling=2)
    img.save(out("jpeg_baseline_444.jpg"), quality=85, subsampling=0)
    img.save(out("jpeg_progressive_420.jpg"), quality=80, subsampling=2, progressive=True)
    img.save(out("jpeg_progressive_444.jpg"), quality=80, subsampling=0, progressive=True)
    # EXIF orientation 6 (rotate 90 clockwise to display), written by Pillow.
    exif = Image.Exif()
    exif[0x0112] = 6
    img.save(out("jpeg_exif_6_420.jpg"), quality=85, subsampling=2, exif=exif)
    img.convert("CMYK").save(out("jpeg_cmyk.jpg"), quality=85)

    img.save(out("png_rgb8.png"))
    rgba = img.convert("RGBA")
    rgba.putalpha(alpha_of(img))
    rgba.save(out("png_rgba8.png"))
    img.convert("L").save(out("png_grey8.png"))
    img.convert("P", palette=Image.ADAPTIVE, colors=64).save(out("png_palette.png"))
    # 16 bits: the grey plane scaled to 0..65535 (Pillow writes mode I;16).
    g16 = Image.new("I;16", (W, H))
    for y in range(H):
        for x in range(W):
            g16.putpixel((x, y), img.getpixel((x, y))[1] * 257 + x)
    g16.save(out("png_grey16.png"))
    subprocess.run(["magick", out("png_rgb8.png"), "-interlace", "PNG", "PNG24:" + out("png_interlaced.png")], check=True)

    img.save(out("webp_lossy.webp"), quality=80, method=4)
    img.save(out("webp_lossless.webp"), lossless=True)
    rgba.save(out("webp_lossy_alpha.webp"), quality=80, method=4)
    rgba.save(out("webp_lossless_alpha.webp"), lossless=True)


if __name__ == "__main__":
    main()
