#!/usr/bin/env python3
"""Draws the made-up till receipts plenty-ocr is tested on (crates/plenty-ocr/tests/receipts/): five Australian
shops, each in three states a phone gives the reader after the scanner (clean; pale, faded thermal paper; a
photo: soft, a little crooked, uneven light, JPEG), with what's on each receipt in <name>.json for scoring.
Every shop, item and amount is made up. Needs Pillow and a monospaced font. Run from the repo root:

    python3 tools/ocr-receipts.py
"""
import json
import random
from PIL import Image, ImageDraw, ImageFilter, ImageFont

OUT = "crates/plenty-ocr/tests/receipts"
FONT = "/usr/share/fonts/google-noto/NotoSansMono-Regular.ttf"
WIDTH, COLS = 560, 40

RECEIPTS = {
    "woolworths": ("WOOLWORTHS TOWNSVILLE", "07/12/2026 10:41", [
        ("MILK 2L", 340), ("BREAD WHITE", 280), ("CHEESE BLOCK 500G", 750), ("BANANAS 1.2KG", 420),
        ("PASTA PENNE", 210), ("DOG TREATS", 995)], ["ABN 88 000 014 675", "Tax Invoice"]),
    "coles": ("COLES KIRWAN", "12/12/2026 17:05", [
        ("APPLES PINK LADY", 550), ("CHICKEN BREAST", 1240), ("RICE 1KG", 300), ("YOGHURT", 475),
        ("TOMATOES", 389)], ["Tax Invoice", "Store 4321"]),
    "bunnings": ("BUNNINGS WAREHOUSE", "05/12/2026 09:12", [
        ("GARDEN HOSE 20M", 2400), ("HOSE FITTING", 698), ("POTTING MIX 25L", 1150), ("GLOVES", 899)],
        ["Tax Invoice", "Lowest prices are just the beginning"]),
    "bp": ("BP CONNECT ANNANDALE", "10/12/2026 07:48", [
        ("UNLEADED 91 42.1L", 8165), ("COFFEE LARGE", 520)], ["ABN 12 345 678 901", "Pump 4"]),
    "priceline": ("PRICELINE PHARMACY", "11/12/2026 13:30", [
        ("PARACETAMOL 20", 450), ("SUNSCREEN 50+", 1599), ("TOOTHPASTE", 399)], ["Tax Invoice"]),
}


def lines_of(shop, when, items, extra):
    total = sum(c for _, c in items)
    out = [shop.center(COLS)] + [e.center(COLS) for e in extra] + ["", when, ""]
    for name, cents in items:
        price = "%d.%02d" % divmod(cents, 100)
        out.append(name + " " * (COLS - len(name) - len(price)) + price)
    gst = (total + 5) // 11
    for word, cents in [("SUBTOTAL", total), ("GST INCLUDED", gst), ("TOTAL", total), ("EFTPOS", total)]:
        price = "%d.%02d" % divmod(cents, 100)
        out.append(word + " " * (COLS - len(word) - len(price)) + price)
    out += ["", "Thank you for shopping".center(COLS)]
    return out, total


def draw(lines, ink, paper, rng):
    font = ImageFont.truetype(FONT, 22)
    step = 30
    img = Image.new("L", (WIDTH, 40 + step * len(lines) + 40), paper)
    d = ImageDraw.Draw(img)
    for i, l in enumerate(lines):
        d.text((14, 30 + i * step), l, font=font, fill=ink)
    return img


def noise(img, rng, amount):
    px = img.load()
    for y in range(img.height):
        for x in range(img.width):
            px[x, y] = max(0, min(255, px[x, y] + rng.randint(-amount, amount)))
    return img


def main():
    rng = random.Random(15122026)
    for key, (shop, when, items, extra) in RECEIPTS.items():
        lines, total = lines_of(shop, when, items, extra)
        day, month, year = when.split()[0].split("/")
        truth = {"shop": shop, "date": "%s-%s-%s" % (year, month, day), "total": total,
                 "items": [{"name": n, "cents": c} for n, c in items], "text": lines}
        with open("%s/%s.json" % (OUT, key), "w") as f:
            json.dump(truth, f, indent=1)
        clean = draw(lines, 20, 250, rng)
        clean.convert("RGB").save("%s/%s-clean.jpg" % (OUT, key), quality=88)
        pale = noise(draw(lines, 135, 225, rng).filter(ImageFilter.GaussianBlur(0.6)), rng, 10)
        pale.convert("RGB").save("%s/%s-pale.jpg" % (OUT, key), quality=82)
        photo = draw(lines, 60, 235, rng).filter(ImageFilter.GaussianBlur(1.1))
        shade = Image.linear_gradient("L").resize(photo.size).point(lambda v: 255 - v // 4)
        photo = Image.composite(photo, Image.new("L", photo.size, 0), shade)
        photo = noise(photo.rotate(rng.choice([-1.6, 1.3, -0.9, 1.8, -1.2]), resample=Image.BICUBIC, expand=True, fillcolor=200), rng, 6)
        photo.convert("RGB").save("%s/%s-photo.jpg" % (OUT, key), quality=72)


if __name__ == "__main__":
    main()
