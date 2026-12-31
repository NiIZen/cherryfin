"""Entwürfe für das App-Icon: `python zeichnen.py jellyfin` schreibt svg/, png/ und uebersicht.png neben die entwuerfe.py des Ordners."""
import math, os, re, subprocess, sys
RED, DEEP, HOT, LEAF, INK, CREAM, WHITE = '#e2193f', '#8a0a2b', '#ff5a72', '#4fb87a', '#120a0e', '#fff1e6', '#fbf7f8'
ICONS = []
def icon(group, name):
    def add(f): ICONS.append((group, name, f)); return f
    return add
class Draw:
    """Collects definitions with ids of its own, so that all icons can stand on one page."""
    def __init__(s, n): s.n, s.defs = n, []
    def _id(s): return f'i{s.n}d{len(s.defs)}'
    def lin(s, *stops, x1=0, y1=0, x2=0, y2=1, units=None):
        i = s._id(); u = ' gradientUnits="userSpaceOnUse"' if units else ''
        s.defs.append(f'<linearGradient id="{i}" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}"{u}>{s._stops(stops)}</linearGradient>'); return f'url(#{i})'
    def rad(s, *stops, cx=.35, cy=.3, r=.8):
        i = s._id(); s.defs.append(f'<radialGradient id="{i}" cx="{cx}" cy="{cy}" r="{r}">{s._stops(stops)}</radialGradient>'); return f'url(#{i})'
    def _stops(s, st):
        out = ''
        for k, c in enumerate(st):
            o = k / max(len(st) - 1, 1); a = ''
            if isinstance(c, tuple): c, o, *r = c; a = f' stop-opacity="{r[0]}"' if r else ''
            out += f'<stop offset="{o}" stop-color="{c}"{a}/>'
        return out
    def clip(s, body): i = s._id(); s.defs.append(f'<clipPath id="{i}">{body}</clipPath>'); return f'clip-path="url(#{i})"'
    def mask(s, body): i = s._id(); s.defs.append(f'<mask id="{i}" maskUnits="userSpaceOnUse" x="0" y="0" width="512" height="512">{body}</mask>'); return f'mask="url(#{i})"'
    def blur(s, v): i = s._id(); s.defs.append(f'<filter id="{i}" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="{v}"/></filter>'); return f'filter="url(#{i})"'
    def shadow(s, v=10, dy=10, o=.35, c='#000'): i = s._id(); s.defs.append(f'<filter id="{i}" x="-50%" y="-50%" width="200%" height="200%"><feDropShadow dx="0" dy="{dy}" stdDeviation="{v}" flood-color="{c}" flood-opacity="{o}"/></filter>'); return f'filter="url(#{i})"'
def bg(f): return f'<rect width="512" height="512" fill="{f}"/>'
def circ(x, y, r, f, more=''): return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{f}" {more}/>'
def path(d, f='none', more=''): return f'<path d="{d}" fill="{f}" {more}/>'
def line(d, c, w, more=''): return f'<path d="{d}" fill="none" stroke="{c}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round" {more}/>'
def rect(x, y, w, h, r, f, more=''): return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{f}" {more}/>'
def body(x, y, r):
    """Outline of a cherry: round with a dimple where the stem starts."""
    p = lambda a, b: f'{x + a * r:.1f} {y + b * r:.1f}'
    half = lambda m: f'C{p(m*-.2,-1.02)} {p(m*-.54,-.96)} {p(m*-.78,-.68)}C{p(m*-1.08,-.34)} {p(m*-1.05,.24)} {p(m*-.86,.55)}C{p(m*-.66,.86)} {p(m*-.3,1)} {p(0,1)}'
    # Both halves from the dimple down; every fill and clip takes them as one shape.
    right = f'C{p(.3,1)} {p(.66,.86)} {p(.86,.55)}C{p(1.05,.24)} {p(1.08,-.34)} {p(.78,-.68)}C{p(.54,-.96)} {p(.2,-1.02)} {p(0,-.88)}'
    return f'M{p(0,-.88)}{half(1)}{right}Z'
def leaf(x, y, l, deg, f, vein=None, w=.42, more=''):
    s = f'<g transform="translate({x} {y}) rotate({deg})" {more}>' + path(f'M0 0C{.22*l} {-w*l} {.72*l} {-w*l} {l} 0C{.72*l} {w*l*.75} {.22*l} {w*l*.75} 0 0Z', f)
    return s + (line(f'M{.08*l} 0Q{.5*l} {-.05*l} {.8*l} 0', vein, max(l * .035, 3)) if vein else '') + '</g>'
def play(x, y, r, f, more=''):
    """Triangle with round corners, balanced around its centre."""
    return f'<path d="M{x-.46*r} {y-.72*r}L{x+.78*r} {y}L{x-.46*r} {y+.72*r}Z" fill="{f}" stroke="{f}" stroke-width="{.34*r}" stroke-linejoin="round" {more}/>'
def gloss(x, y, r, o=.55): return f'<ellipse cx="{x-.42*r}" cy="{y-.42*r}" rx="{.2*r}" ry="{.32*r}" transform="rotate(38 {x-.42*r} {y-.42*r})" fill="#fff" opacity="{o}"/>'
STEMS = 'M166 268C178 196 226 146 300 112M344 286C350 222 338 158 300 112'
def pair(a, b, stem, lf, w=18, gl=.5, vein=None):
    return line(STEMS, stem, w) + leaf(300, 112, 136, -12, lf, vein) + path(body(166, 344, 92), a) + path(body(344, 362, 92), b) + ((gloss(166, 344, 92, gl) + gloss(344, 362, 92, gl)) if gl else '')

def make():
    """Zeichnet alle Entwürfe des aktuellen Ordners."""
    os.makedirs('svg', exist_ok=True); os.makedirs('png', exist_ok=True); cells = ''; seen = {}
    assert len(ICONS) == 50, len(ICONS)
    for n, (g, name, f) in enumerate(ICONS, 1):
        d = Draw(n); b = f(d); clip = f'<clipPath id="c{n}"><rect width="512" height="512" rx="116"/></clipPath>'
        s = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><defs>{clip}{"".join(d.defs)}</defs><g clip-path="url(#c{n})">{b}</g></svg>'
        slug = re.sub(r'[^a-z0-9]+', '-', name.lower().replace('ü', 'ue').replace('ö', 'oe').replace('ä', 'ae').replace('é', 'e')).strip('-')
        seen[n] = (g, name, f'{n:02}-{slug}'); open(f'svg/{seen[n][2]}.svg', 'w', encoding='utf-8').write(s); cells += s
    open('seite.html', 'w', encoding='utf-8').write('<!DOCTYPE html><meta charset="utf-8"><style>body{margin:0;width:5120px;display:grid;grid-template-columns:repeat(10,512px)}svg{display:block;width:512px;height:512px}</style>' + cells)
    edge = r'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'; here = os.getcwd()
    subprocess.run([edge, '--headless=new', '--disable-gpu', '--hide-scrollbars', '--force-device-scale-factor=1', '--default-background-color=00000000', '--window-size=5120,2560', f'--user-data-dir={os.environ["TEMP"]}\\edge-icons', f'--screenshot={here}\\alle.png', 'file:///' + here.replace('\\', '/') + '/seite.html'], timeout=60, capture_output=True)
    from PIL import Image, ImageDraw, ImageFont
    a = Image.open('alle.png').convert('RGBA'); print(a.size)
    out = Image.new('RGB', (1500, 2360), (24, 20, 23)); t = ImageDraw.Draw(out); F = lambda s, b=0: ImageFont.truetype(f'C:/Windows/Fonts/{"seguisb" if b else "segoeui"}.ttf', s)
    for n in seen:
        i = a.crop(((n - 1) % 10 * 512, (n - 1) // 10 * 512, (n - 1) % 10 * 512 + 512, (n - 1) // 10 * 512 + 512)); i.save(f'png/{seen[n][2]}.png')
        g, r = (n - 1) // 10, (n - 1) % 10; x, y = 50 + r % 5 * 285, 30 + g * 466 + 56 + r // 5 * 204
        if r == 0: t.text((50, y - 50), seen[n][0], font=F(28, 1), fill=(245, 240, 242))
        big = i.resize((150, 150), 3); out.paste(big, (x, y), big); small = i.resize((56, 56), 3); out.paste(small, (x + 166, y + 94), small)
        t.text((x + 166, y + 4), str(n), font=F(34, 1), fill=(255, 110, 132)); t.text((x, y + 156), seen[n][1], font=F(19), fill=(190, 180, 185))
    out.save('uebersicht.png'); os.remove('alle.png'); os.remove('seite.html')

if __name__ == '__main__':
    # python zeichnen.py jellyfin
    here = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [here, os.path.join(here, sys.argv[1])]; os.chdir(sys.path[1])
    import zeichnen, entwuerfe; zeichnen.make()
