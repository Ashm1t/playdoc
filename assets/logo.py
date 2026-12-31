"""Draws the Playdoc wordmark and icon. Letterforms are original strokes, so no font is involved."""
import math, random, pathlib
here = pathlib.Path(__file__).parent

LETTERS = {  # (path on a 200-unit-tall grid, advance width, tilt, lift)
    'P': ('M0 200V0H58A56 56 0 0 1 58 112H0', 112, -9, 6),
    'L': ('M0 0V172Q0 200 28 200H86', 86, 6, -14),
    'A': ('M0 200V62A60 62 0 0 1 120 62V200M0 128H120', 120, -5, 4),
    'Y': ('M0 0V42Q0 104 58 104Q116 104 116 42V0M58 104V200', 116, 9, -12),
    'D': ('M0 0H36C158 0 158 200 36 200H0Z', 127, -6, 8),
    'O': ('M62 0C145 0 145 200 62 200C-21 200 -21 0 62 0Z', 124, 5, -10),
    'C': ('M112 34C96 10 80 0 62 0C-21 0 -21 200 62 200C80 200 96 190 112 166', 112, -8, 4),
}

def letter(ch, x, y, grad, shine=True):
    d, w, tilt, lift = LETTERS[ch]
    t = f'translate({x} {y + lift}) rotate({tilt} {w/2} 100)'
    path = lambda dx, dy, colour, width, extra='': (
        f'<path d="{d}" transform="translate({dx} {dy}) {t}" fill="none" stroke="{colour}" stroke-width="{width}" '
        f'stroke-linecap="round" stroke-linejoin="round" {extra}/>')
    out = [path(0, 0, '#ff2a1f', 100, 'opacity=".45" filter="url(#glow)"')]
    out += [path(i * .7, i, '#000', 80) for i in (26, 23)]
    out += [path(i * .7, i, f'rgb({70 + (22 - i) * 6},4,4)', 62) for i in range(22, 0, -2)]   # extrusion
    out.append(path(0, 0, '#0a0001', 76))
    out.append(path(0, 0, '#ffd9d4', 62))
    out.append(path(0, 0, f'url(#{grad})', 52))
    if shine:
        out.append(path(-9, -10, '#fff', 8, 'opacity=".85" stroke-dasharray="70 46 14 400"'))
    return ''.join(out)

def star(x, y, r, o=1):
    k = r * .12
    return (f'<path d="M{x} {y-r}C{x+k} {y-k} {x+k} {y-k} {x+r} {y}C{x+k} {y+k} {x+k} {y+k} {x} {y+r}'
            f'C{x-k} {y+k} {x-k} {y+k} {x-r} {y}C{x-k} {y-k} {x-k} {y-k} {x} {y-r}Z" fill="#fff" opacity="{o}"/>')

def defs(top, bottom):
    return f'''<defs>
  <linearGradient id="chrome" gradientUnits="userSpaceOnUse" x1="0" y1="{top}" x2="0" y2="{bottom}">
    <stop offset="0" stop-color="#fff"/><stop offset=".3" stop-color="#ffc2bb"/><stop offset=".49" stop-color="#ff4a3d"/>
    <stop offset=".5" stop-color="#5c0000"/><stop offset=".72" stop-color="#d9150a"/><stop offset="1" stop-color="#ff9a80"/></linearGradient>
  <radialGradient id="bg" cx="50%" cy="46%" r="65%"><stop offset="0" stop-color="#4a0805"/><stop offset=".55" stop-color="#160203"/><stop offset="1" stop-color="#030001"/></radialGradient>
  <filter id="glow" filterUnits="userSpaceOnUse" x="-200" y="-200" width="1900" height="1200"><feGaussianBlur stdDeviation="22"/></filter>
  <pattern id="dots" width="14" height="14" patternUnits="userSpaceOnUse" patternTransform="rotate(30)"><circle cx="7" cy="7" r="3.2" fill="#ff3b30"/></pattern>
  <linearGradient id="fade" x1="0" y1="0" x2="1" y2="1"><stop offset=".45" stop-color="#000"/><stop offset="1" stop-color="#fff"/></linearGradient>
  <mask id="corner"><rect width="100%" height="100%" fill="url(#fade)"/></mask>
  <pattern id="scan" width="4" height="4" patternUnits="userSpaceOnUse"><rect width="4" height="1.6" fill="#000"/></pattern>
</defs>'''

def banner():
    W, H, gap = 1600, 800, 74
    word = 'PLAYDOC'
    total = sum(LETTERS[c][1] for c in word) + gap * (len(word) - 1)
    x, y = (W - total) / 2, 262
    body = [f'<rect width="{W}" height="{H}" fill="url(#bg)"/>',
            f'<rect width="{W}" height="{H}" fill="url(#dots)" mask="url(#corner)" opacity=".34"/>']
    for c in word:
        body.append(letter(c, x, y, 'chrome', shine=False))
        x += LETTERS[c][1] + gap
    body.append(star(1452, 470, 34))   # one glint, where the light would catch
    # The line sits under the end of the word like a signature, in plain lowercase.
    body.append('<text x="1446" y="604" text-anchor="end" font-family="Franklin Gothic Medium, sans-serif" font-style="italic" '
                'font-size="44" letter-spacing="-.5" fill="#f4e4e1">today, ashtop. tomorrow, the world.</text>')
    body.append(f'<rect width="{W}" height="{H}" fill="url(#scan)" opacity=".16"/>')
    return W, H, f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}">{defs(-20, 225)}{"".join(body)}</svg>'

def icon():
    S = 1024
    body = [f'<rect width="{S}" height="{S}" fill="url(#bg)"/>',
            f'<rect width="{S}" height="{S}" fill="url(#dots)" mask="url(#corner)" opacity=".4"/>']
    for r in (300, 390, 500):
        body.append(f'<circle cx="0" cy="{S}" r="{r*1.6}" fill="none" stroke="#ff3b30" stroke-width="5" opacity=".28"/>')
    body.append(f'<g transform="translate(338 236) scale(2.75)">{letter("P", 0, 0, "chrome2")}</g>')
    body.append(star(268, 270, 84)); body.append(star(790, 735, 46, .9))
    extra = defs(0, 200).replace('</defs>', '<linearGradient id="chrome2" gradientUnits="userSpaceOnUse" x1="0" y1="-30" x2="0" y2="235"><stop offset="0" stop-color="#fff"/><stop offset=".3" stop-color="#ffc2bb"/><stop offset=".49" stop-color="#ff4a3d"/><stop offset=".5" stop-color="#5c0000"/><stop offset=".72" stop-color="#d9150a"/><stop offset="1" stop-color="#ff9a80"/></linearGradient></defs>')
    return S, S, f'<svg xmlns="http://www.w3.org/2000/svg" width="{S}" height="{S}">{extra}{"".join(body)}</svg>'

for name, make in (('logo', banner), ('icon', icon)):
    W, H, svg = make()
    (here / f'{name}.svg').write_text(svg, encoding='utf-8')
    print(name, W, H)
