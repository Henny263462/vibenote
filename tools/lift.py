from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.ttLib.scaleUpem import scale_upem
from fontTools.varLib import instancer

FOLDER = Path(__file__).resolve().parent.parent / "crates/app/assets/fonts"
RANGES = [(0x20, 0x17F), (0x391, 0x3C9), (0x410, 0x44F), (0x2010, 0x2030), (0x2190, 0x2193), (0x2200, 0x2265)]
SIZE = 0.64
METRICS = {
    "hhea": ["ascent", "descent", "lineGap"],
    "OS/2": ["sTypoAscender", "sTypoDescender", "sTypoLineGap", "usWinAscent", "usWinDescent"],
}

for name, file, shift in [("VibeNote Raised", "raised.ttf", 730), ("VibeNote Lowered", "lowered.ttf", -300)]:
    font = TTFont(FOLDER / "inter.ttf")
    font = instancer.instantiateVariableFont(font, {"opsz": 14})
    for glyph in font.getGlyphOrder():
        font["gvar"].variations.setdefault(glyph, [])
    options = subset.Options(layout_features=["kern", "ccmp", "mark"], hinting=False, notdef_outline=True, name_IDs=["*"])
    cutter = subset.Subsetter(options)
    cutter.populate(unicodes=[code for first, last in RANGES for code in range(first, last + 1)])
    cutter.subset(font)
    size = font["head"].unitsPerEm
    old = {(table, key): getattr(font[table], key) for table, keys in METRICS.items() for key in keys}
    scale_upem(font, round(size * SIZE))
    font["head"].unitsPerEm = size
    for (table, key), value in old.items():
        setattr(font[table], key, value)
    glyphs = font["glyf"]
    for glyph in font.getGlyphOrder():
        own = glyphs[glyph]
        if own.numberOfContours > 0:
            own.coordinates.translate((0, shift))
            own.recalcBounds(glyphs)
    for record in list(font["name"].names):
        if record.nameID in (1, 3, 4, 6, 16, 25):
            text = name.replace(" ", "") if record.nameID in (6, 25) else name
            font["name"].setName(text, record.nameID, record.platformID, record.platEncID, record.langID)
    del font["STAT"]
    font.save(FOLDER / file)
    print(file, (FOLDER / file).stat().st_size)
