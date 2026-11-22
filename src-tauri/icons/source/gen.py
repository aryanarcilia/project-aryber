import math, sys, os

OUT = os.path.dirname(os.path.abspath(__file__))

LEAF = ("m-90 2030 45-863a95 95 0 0 0-111-98l-859 151 116-320a65 65 0 0 0-20-73l-941-762 212-99"
        "a65 65 0 0 0 34-79l-186-572 542 115a65 65 0 0 0 73-38l105-247 423 454a65 65 0 0 0 111-57"
        "l-204-1052 327 189a65 65 0 0 0 91-27l332-652 332 652a65 65 0 0 0 91 27l327-189-204 1052"
        "a65 65 0 0 0 111 57l423-454 105 247a65 65 0 0 0 73 38l542-115-186 572a65 65 0 0 0 34 79"
        "l212 99-941 762a65 65 0 0 0-20 73l116 320-859-151a95 95 0 0 0-111 98l45 863z")

ARM = [(95, 10), (480, -70), (250, -355)]


def qb(p, t):
    a, b, c = p
    u = 1 - t
    return (u*u*a[0] + 2*u*t*b[0] + t*t*c[0], u*u*a[1] + 2*u*t*b[1] + t*t*c[1])


def qd(p, t):
    a, b, c = p
    return (2*(1-t)*(b[0]-a[0]) + 2*t*(c[0]-b[0]), 2*(1-t)*(b[1]-a[1]) + 2*t*(c[1]-b[1]))


def outline(p, width, peak=0.65, root=0.3, n=48):
    left, right = [], []
    for i in range(n + 1):
        t = i / n
        x, y = qb(p, t)
        dx, dy = qd(p, t)
        l = math.hypot(dx, dy) or 1
        nx, ny = -dy / l, dx / l
        prof = math.sin(math.pi * t ** peak) ** 0.85
        w = width / 2 * max(prof, root * (1 - t) ** 2)
        left.append((x + nx * w, y + ny * w))
        right.append((x - nx * w, y - ny * w))
    pts = left + right[::-1]
    return "M" + " L".join(f"{x:.1f} {y:.1f}" for x, y in pts) + "Z"


def feather_curve(root, angle, length, bend):
    a = math.radians(angle)
    tip = (root[0] + math.cos(a) * length, root[1] + math.sin(a) * length)
    mid = ((root[0] + tip[0]) / 2, (root[1] + tip[1]) / 2)
    nx, ny = -math.sin(a), math.cos(a)
    ctrl = (mid[0] + nx * bend * length, mid[1] + ny * bend * length)
    return [root, ctrl, tip]


ROWS = [
    # (arm positions, angles, lengths, width, bend)
    dict(s=[0.08, 0.18, 0.28, 0.38, 0.48, 0.58, 0.68], a=[96, 82, 66, 50, 35, 21, 8],
         L=[235, 240, 230, 205, 175, 140, 105], w=62, bend=-0.14, shade=0.0),
    dict(s=[0.10, 0.21, 0.32, 0.43, 0.54, 0.64], a=[92, 76, 60, 44, 29, 15],
         L=[160, 165, 155, 140, 118, 95], w=58, bend=-0.13, shade=0.5),
    dict(s=[0.14, 0.26, 0.38, 0.50], a=[86, 66, 48, 32],
         L=[95, 100, 96, 85], w=52, bend=-0.10, shade=1.0),
]


def wing(gid_prefix, defs, pal):
    parts = []
    cres_outer = outline(ARM, 108, peak=0.5, root=0.6)
    inner_arm = [(110, 20), (410, -50), (228, -305)]
    cres_inner = outline(inner_arm, 80, peak=0.5, root=0.6)
    rows_svg = []
    for ri, row in enumerate(ROWS):
        items = []
        for k in reversed(range(len(row["s"]))):
            root = qb(ARM, row["s"][k])
            cur = feather_curve(root, row["a"][k], row["L"][k], row["bend"])
            gid = f"{gid_prefix}r{ri}f{k}"
            (x0, y0), (x1, y1) = cur[0], cur[2]
            defs.append(
                f'<linearGradient id="{gid}" gradientUnits="userSpaceOnUse" x1="{x0:.1f}" y1="{y0:.1f}" x2="{x1:.1f}" y2="{y1:.1f}">'
                f'<stop offset="0" stop-color="{pal["root"]}"/><stop offset="0.55" stop-color="{pal["mid"]}"/>'
                f'<stop offset="1" stop-color="{pal["tip"]}"/></linearGradient>')
            items.append(f'<path d="{outline(cur, row["w"])}" fill="url(#{gid})" stroke="{pal["edge"]}" stroke-width="{pal["sw"]}"/>')
        rows_svg.append(f'<g filter="url(#{gid_prefix}sh)">' + "".join(items) + "</g>")
    cg = f"{gid_prefix}cres"
    defs.append(
        f'<linearGradient id="{cg}" gradientUnits="userSpaceOnUse" x1="120" y1="0" x2="300" y2="-330">'
        f'<stop offset="0" stop-color="{pal["root"]}"/><stop offset="0.5" stop-color="{pal["mid"]}"/>'
        f'<stop offset="1" stop-color="{pal["tip"]}"/></linearGradient>')
    parts.append(rows_svg[0])
    parts.append(f'<g filter="url(#{gid_prefix}sh)"><path d="{cres_outer}" fill="url(#{cg})" stroke="{pal["edge"]}" stroke-width="{pal["sw"]}"/>'
                 f'<path d="{cres_inner}" fill="url(#{cg})" stroke="{pal["edge"]}" stroke-width="{pal["sw"]}"/></g>')
    parts.extend(rows_svg[1:])
    return "".join(parts)


TRACES = [
    ("M0 1150 V-1640", (0, -1640)),
    ("M0 430 L-640 -210 H-1180 L-1480 -510", (-1480, -510)),
    ("M0 430 L640 -210 H1180 L1480 -510", (1480, -510)),
    ("M0 800 L-470 330 H-1300", (-1300, 330)),
    ("M0 800 L470 330 H1300", (1300, 330)),
    ("M0 -260 L-360 -620 V-1180", (-360, -1180)),
    ("M0 -260 L360 -620 V-1180", (360, -1180)),
]


def leaf(prefix, defs, st):
    g = f"{prefix}leafg"
    defs.append(
        f'<radialGradient id="{g}" gradientUnits="userSpaceOnUse" cx="0" cy="700" r="2500">'
        '<stop offset="0" stop-color="#D4361C"/><stop offset="0.35" stop-color="#EC5E1B"/>'
        '<stop offset="0.7" stop-color="#FF8F22"/><stop offset="1" stop-color="#FFC04D"/></radialGradient>')
    defs.append(f'<clipPath id="{prefix}leafclip"><path d="{LEAF}"/></clipPath>')
    defs.append(
        f'<filter id="{prefix}leafglow" x="-30%" y="-30%" width="160%" height="160%">'
        f'<feGaussianBlur in="SourceAlpha" stdDeviation="{st["leafglow"]}" result="blur"/>'
        f'<feFlood flood-color="{st["glowc"]}" flood-opacity="{st["glowop"]}"/><feComposite operator="in" in2="blur"/>'
        '<feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>')
    defs.append(
        f'<filter id="{prefix}trglow" x="-20%" y="-20%" width="140%" height="140%">'
        '<feGaussianBlur stdDeviation="22" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter>')
    tr = "".join(f'<path d="{d}"/>' for d, _ in TRACES)
    nodes = "".join(f'<circle cx="{x}" cy="{y}" r="62"/>' for _, (x, y) in TRACES)
    return (f'<g filter="url(#{prefix}leafglow)"><path d="{LEAF}" fill="url(#{g})"/></g>'
            f'<g clip-path="url(#{prefix}leafclip)">'
            f'<rect x="0" y="-2100" width="2100" height="4300" fill="#6A2200" opacity="0.15"/>'
            f'<g filter="url(#{prefix}trglow)" stroke="{st["trace"]}" stroke-width="30" stroke-linejoin="round" '
            f'stroke-linecap="round" fill="none" opacity="0.92">{tr}</g>'
            f'<g fill="{st["trace"]}" filter="url(#{prefix}trglow)">{nodes}</g></g>'
            f'<path d="{LEAF}" fill="none" stroke="{st["rim"]}" stroke-width="34" stroke-linejoin="round" opacity="0.9"/>')


PIXELS = [(452, -205, 20, 0.95), (482, -168, 15, 0.75), (468, -128, 12, 0.6), (500, -112, 10, 0.45),
          (440, -250, 13, 0.7), (494, -214, 9, 0.5), (478, -64, 9, 0.4), (512, -160, 7, 0.35)]


def mark(prefix, pal, st):
    defs = [
        f'<filter id="{prefix}sh" x="-30%" y="-30%" width="160%" height="160%">'
        f'<feDropShadow dx="0" dy="4" stdDeviation="5" flood-color="{pal["shadow"]}" flood-opacity="{pal["shop"]}"/></filter>',
        f'<filter id="{prefix}halo" x="-30%" y="-30%" width="160%" height="160%">'
        f'<feGaussianBlur in="SourceAlpha" stdDeviation="16" result="blur"/><feFlood flood-color="{st["halo"]}" flood-opacity="{st["haloop"]}"/>'
        '<feComposite operator="in" in2="blur"/><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>',
    ]
    w = wing(prefix, defs, pal)
    px = "".join(f'<rect x="{x - s/2}" y="{y - s/2}" width="{s}" height="{s}" fill="{st["pixel"]}" opacity="{o}"/>' for x, y, s, o in PIXELS)
    lf = leaf(prefix, defs, st)
    one = f'<g filter="url(#{prefix}halo)">{w}</g>{px}'
    body = (f'<g>{one}</g><g transform="scale(-1 1)">{one}</g>'
            f'<g transform="translate(0 25) scale(0.128)">{lf}</g>')
    return "".join(defs), body


LIGHT = dict(root="#D3D6E0", mid="#F1F2F6", tip="#FFFFFF", edge="#C4C8D6", sw=1.6, shadow="#2A2F45", shop=0.22)
DARK = dict(root="#C9CEDC", mid="#EEF0F6", tip="#FFFFFF", edge="#FFFFFF", sw=1.2, shadow="#000000", shop=0.5)
ST_LIGHT = dict(leafglow=10, glowc="#FF7A1A", glowop=0.35, trace="#FFF4DE", rim="#FFB347",
                halo="#FF8A2A", haloop=0.0, pixel="#FF8A2A")
ST_DARK = dict(leafglow=26, glowc="#FF7A1A", glowop=0.75, trace="#FFF4DE", rim="#FFC266",
               halo="#FF8A2A", haloop=0.45, pixel="#FFFFFF")

d1, b1 = mark("m", LIGHT, ST_LIGHT)
mark_svg = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-512 -512 1024 1024" width="1024" height="1024">'
            f'<defs>{d1}</defs><g transform="translate(0 55) scale(0.92)">{b1}</g></svg>')

grid = "".join(f'<path d="M{x} 100V924"/>' for x in range(132, 924, 48)) + \
       "".join(f'<path d="M100 {y}H924"/>' for y in range(132, 924, 48))
hud = ('<path d="M190 250V190H250"/><path d="M774 190H834V250"/>'
       '<path d="M834 774V834H774"/><path d="M250 834H190V774"/>')

d2, b2 = mark("a", DARK, ST_DARK)
icon_svg = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024"><defs>'
    '<linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">'
    '<stop offset="0" stop-color="#1B1A2B"/><stop offset="0.55" stop-color="#0E0F1A"/><stop offset="1" stop-color="#20120E"/></linearGradient>'
    '<radialGradient id="core" cx="0.5" cy="0.52" r="0.5"><stop offset="0" stop-color="#FF6A1A" stop-opacity="0.42"/>'
    '<stop offset="0.55" stop-color="#E2471B" stop-opacity="0.12"/><stop offset="1" stop-color="#E2471B" stop-opacity="0"/></radialGradient>'
    '<radialGradient id="fade" cx="0.5" cy="0.5" r="0.62"><stop offset="0.35" stop-color="#FFFFFF"/><stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/></radialGradient>'
    '<mask id="gridmask"><rect x="100" y="100" width="824" height="824" fill="url(#fade)"/></mask>'
    '<linearGradient id="rim" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#FFB347"/>'
    '<stop offset="0.5" stop-color="#FF7A1A" stop-opacity="0.35"/><stop offset="1" stop-color="#E2471B"/></linearGradient>'
    '<filter id="tile" x="-10%" y="-10%" width="120%" height="125%"><feDropShadow dx="0" dy="12" stdDeviation="14" flood-color="#000000" flood-opacity="0.35"/></filter>'
    '<filter id="neon" x="-10%" y="-10%" width="120%" height="120%"><feGaussianBlur stdDeviation="5" result="b"/>'
    '<feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter>'
    '<clipPath id="tileclip"><rect x="100" y="100" width="824" height="824" rx="185"/></clipPath>'
    f'{d2}</defs>'
    '<rect x="100" y="100" width="824" height="824" rx="185" fill="url(#bg)" filter="url(#tile)"/>'
    '<g clip-path="url(#tileclip)">'
    f'<g mask="url(#gridmask)" stroke="#FF8A2A" stroke-opacity="0.13" stroke-width="1.5">{grid}</g>'
    '<rect x="100" y="100" width="824" height="824" fill="url(#core)"/></g>'
    f'<g stroke="#FF9A3A" stroke-width="5" fill="none" stroke-linecap="square" opacity="0.75" filter="url(#neon)">{hud}</g>'
    f'<g transform="translate(512 548) scale(0.76)">{b2}</g>'
    '<rect x="103" y="103" width="818" height="818" rx="182" fill="none" stroke="url(#rim)" stroke-width="5" filter="url(#neon)" opacity="0.85"/>'
    '</svg>')

open(os.path.join(OUT, "aryber-logo.svg"), "w").write(mark_svg)
open(os.path.join(OUT, "aryber-app-icon.svg"), "w").write(icon_svg)
print("ok", len(mark_svg), len(icon_svg))
