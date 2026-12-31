"""Builds fonts/*.ttf (Inter, SIL Open Font License) from the web fonts: fonts.py <folder of @fontsource-variable/inter/files>"""
import sys
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.merge import Merger
src, out = Path(sys.argv[1]), Path(__file__).parent / 'fonts'
out.mkdir(exist_ok=True)
for name, weight in (('regular', 450), ('semibold', 600), ('bold', 720)):
    parts = []
    for part in ('latin', 'latin-ext'):
        f = TTFont(src / f'inter-{part}-wght-normal.woff2'); f.flavor = None
        f = instantiateVariableFont(f, {'wght': weight})
        for t in ('GSUB', 'GPOS', 'GDEF', 'STAT', 'HVAR', 'MVAR', 'avar'):
            if t in f: del f[t]
        p = out / f'{part}.tmp'; f.save(p); parts.append(str(p))
    m = Merger().merge(parts); m.save(out / f'{name}.ttf')
    for p in parts: Path(p).unlink()
    c = TTFont(out / f'{name}.ttf').getBestCmap()
    print(name, (out / f'{name}.ttf').stat().st_size, 'missing:', [x for x in 'äöüß„“…·–čłŞ’é×•' if ord(x) not in c])
