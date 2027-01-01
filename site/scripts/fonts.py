"""The letters of the pages, cut out of the Inter that the program carries: py scripts/fonts.py (needs fonttools and brotli).

English is in the files inter-400..700 and inter-display-600..700 that the drawn window uses. Beside them stand the Cyrillic (cyr) and the letters
of the other languages of Europe with a few signs (ext). src/i18n/fonts.ts says which file is used for what."""
from pathlib import Path
from fontTools import subset

here = Path(__file__).resolve().parent.parent
fonts, out = here.parent / 'crates/bolttorrent_desktop/assets/fonts', here / 'public/fonts'
CYRILLIC = [*range(0x0400, 0x0460), 0x0490, 0x0491, 0x2116, 0x201E, 0x20BD]
EXT = [*range(0xA1, 0x180), 0x2009, 0x200A, 0x2013, 0x2014, *range(0x2018, 0x201E), 0x2022, 0x2026, 0x2030, 0x20AC, *range(0x2190, 0x2194), 0x2212, 0x2248, 0x2264, 0x2265, 0x2318, 0x2325, 0x21E7, 0x232B, 0x21A9]


def cut(source: str, name: str, letters: list[int]) -> None:
    o = subset.Options(flavor='woff2', layout_features=['kern', 'tnum', 'calt', 'case', 'mark', 'ccmp'], hinting=False, desubroutinize=True, notdef_outline=True)
    font = subset.load_font(str(fonts / source), o)
    s = subset.Subsetter(o); s.populate(unicodes=letters); s.subset(font)
    subset.save_font(font, str(out / name), o)
    print(f'{name:28}{(out / name).stat().st_size / 1024:6.1f} KB  {len(font.getBestCmap())} characters')


for weight, source in {400: 'Regular', 500: 'Medium', 600: 'SemiBold', 700: 'Bold'}.items():
    cut(f'Inter-{source}.ttf', f'inter-cyr-{weight}.woff2', CYRILLIC)
    cut(f'Inter-{source}.ttf', f'inter-ext-{weight}.woff2', EXT)
for weight, source in {600: 'SemiBold', 700: 'Bold'}.items():
    cut(f'InterDisplay-{source}.ttf', f'inter-display-cyr-{weight}.woff2', CYRILLIC)
    cut(f'InterDisplay-{source}.ttf', f'inter-display-ext-{weight}.woff2', EXT)
