# Makes assets/app_icon.ico and assets/window_icon.png from assets/app_icon.png.
# Needs Pillow. Run from the project folder: python tools/make-icon.py
import math
from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter

SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
source = Image.open("assets/app_icon.png").convert("RGB").crop((132, 102, 892, 862))


def small(n, s):
    """Small sizes are redrawn with fewer, thicker cubes, so they stay readable."""
    line = int(s * (1.6 if n <= 24 else 2.2) / n)

    def cube(image, k, width, colour, spokes):
        d = ImageDraw.Draw(image)
        p = [(s / 2 + s * k * math.cos(math.radians(a)), s / 2 + s * k * math.sin(math.radians(a))) for a in range(-90, 270, 60)]
        lines = [(p[i], p[(i + 1) % 6]) for i in range(6)]
        if spokes:
            lines += [(p[i], (s / 2, s / 2)) for i in (1, 3, 5)]
        for a, b in lines:
            d.line([a, b], fill=colour, width=width)
            for x, y in (a, b):
                d.ellipse([x - width / 2, y - width / 2, x + width / 2, y + width / 2], fill=colour)

    image, glow = Image.new("RGB", (s, s), (3, 10, 24)), Image.new("RGB", (s, s))
    for layer in (image, glow):
        if n >= 32:
            cube(layer, 0.21, line * 2 // 3, (30, 170, 215), False)
        cube(layer, 0.41, line, (120, 240, 255), True)
    glow = ImageEnhance.Brightness(glow.filter(ImageFilter.GaussianBlur(s * 0.04))).enhance(0.5)
    return ImageChops.screen(image, glow)


def tile(n):
    s = max(n * 4, 512)
    image = small(n, s) if n < 64 else source.resize((s, s), Image.LANCZOS)
    mask = Image.new("L", (s, s))
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, s - 1, s - 1], s * 0.19, fill=255)
    image = image.convert("RGBA")
    image.putalpha(mask)
    return image.resize((n, n), Image.LANCZOS)


tiles = [tile(n) for n in SIZES]
tiles[-1].save("assets/app_icon.ico", append_images=tiles[:-1], sizes=[(n, n) for n in SIZES])
tiles[-1].save("assets/window_icon.png", optimize=True)
