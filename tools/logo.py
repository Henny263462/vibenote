from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
ORANGE = "#d9501c"
BIRD = [(9, 12), (32, 23), (55, 12), (32, 55)]
SVG = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><mask id="m"><path fill="#fff" d="M0 0h64v64H0z"/>'
    '<path d="M32 62V36" stroke="#000" stroke-width="4"/><circle cx="32" cy="34" r="4.600"/></mask>'
    '<path mask="url(#m)" d="M9 12 32 23 55 12 32 55z" fill="{0}" stroke="{0}" stroke-width="7" stroke-linejoin="round"/></svg>\n'
)


def picture(size):
    big = max(size * 8, 512)
    scale = big / 64
    mask = Image.new("L", (big, big), 0)
    pen = ImageDraw.Draw(mask)
    spots = [(x * scale, y * scale) for x, y in BIRD]
    pen.polygon(spots, fill=255)
    for (ax, ay), (bx, by) in zip(spots, spots[1:] + spots[:1]):
        pen.line((ax, ay, bx, by), fill=255, width=round(7 * scale))
    for x, y in spots:
        pen.ellipse((x - 3.5 * scale, y - 3.5 * scale, x + 3.5 * scale, y + 3.5 * scale), fill=255)
    slit = 2.0 if size >= 48 else 2.6
    pen.rectangle(((32 - slit) * scale, 36 * scale, (32 + slit) * scale, big), fill=0)
    hole = 4.6 if size >= 48 else 5.4
    pen.ellipse(((32 - hole) * scale, (34 - hole) * scale, (32 + hole) * scale, (34 + hole) * scale), fill=0)
    image = Image.new("RGBA", (big, big), ORANGE)
    image.putalpha(mask)
    return image.resize((size, size), Image.LANCZOS)


sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
pictures = [picture(size) for size in sizes]
pictures[-1].save(ROOT / "crates/app/assets/vibenote.ico", append_images=pictures[:-1], sizes=[(size, size) for size in sizes])
picture(512).save(ROOT / "docs/logo.png")
(ROOT / "docs/logo.svg").write_text(SVG.format(ORANGE), newline="\n")
(ROOT / "crates/app/assets/icons/logo.svg").write_text(SVG.format("#000"), newline="\n")
