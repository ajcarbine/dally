"""Draws Dally's icon in the Dalliance palette and writes each framing as SVG.

  icon.svg          full-bleed square: iOS, Windows tiles, the web favicon (web/public/icon.svg)
  macos.svg         Big Sur grid: an 824px squircle inset 100px, with a drop shadow
  android-fg.svg    the tiles alone, sized for the adaptive-icon safe zone
  android-bg.svg    the taupe ground alone

Run it, then ./build.sh to regenerate every platform's icon files.
"""

from pathlib import Path

HERE = Path(__file__).parent

# Dalliance (web/src/themes/dalliance.css)
INK = "#2c2825"
PAPER = "#fdfcf8"
GOLD = "#b8860b"
ROSE = "#c36860"  # Dally's --danger in Dalliance: the theme's rose, sharpened

GROUND = """<linearGradient id="ground" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#9c8468"/>
      <stop offset="1" stop-color="#76604a"/>
    </linearGradient>
    <radialGradient id="glow" cx=".3" cy=".18" r=".75">
      <stop offset="0" stop-color="#fff" stop-opacity=".16"/>
      <stop offset="1" stop-color="#fff" stop-opacity="0"/>
    </radialGradient>"""

DEFS = """<linearGradient id="face" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#ddd2c3"/>
      <stop offset="1" stop-color="#c9bba7"/>
    </linearGradient>
    <linearGradient id="gloss" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#fff" stop-opacity=".5"/>
      <stop offset=".45" stop-color="#fff" stop-opacity="0"/>
    </linearGradient>
    <filter id="lift" x="-20%%" y="-20%%" width="140%%" height="150%%">
      <feDropShadow dx="0" dy="14" stdDeviation="16" flood-color="#2c2825" flood-opacity=".28"/>
    </filter>"""

T = 340  # tile
R = 78   # tile corner
LIP = 22  # raised tile's edge


def raised(x, y, glyph=""):
    return f"""<g transform="translate({x} {y})" filter="url(#lift)">
      <rect y="{LIP}" width="{T}" height="{T}" rx="{R}" fill="#5e4b36"/>
      <rect width="{T}" height="{T}" rx="{R}" fill="url(#face)"/>
      <rect width="{T}" height="{T}" rx="{R}" fill="url(#gloss)"/>
      {glyph}
    </g>"""


def opened(x, y, glyph=""):
    # Opened squares sit level with the raised tiles' base and show a shaded rim at the top,
    # so they read as pressed in.
    return f"""<g transform="translate({x} {y + LIP})">
      <rect width="{T}" height="{T}" rx="{R}" fill="#4f3f2d" opacity=".55"/>
      <rect y="12" width="{T}" height="{T - 12}" rx="{R - 4}" fill="{PAPER}"/>
      {glyph}
    </g>"""


ONE = f'<path d="M128 116 L190 78 V262" fill="none" stroke="{GOLD}" stroke-width="46" stroke-linecap="round" stroke-linejoin="round"/>'

FLAG = f"""<ellipse cx="122" cy="266" rx="56" ry="13" fill="{INK}" opacity=".22"/>
      <path d="M122 78 V262" stroke="{INK}" stroke-width="26" stroke-linecap="round"/>
      <path d="M140 84 L252 132 L140 180 Z" fill="{ROSE}" stroke="{ROSE}" stroke-width="18" stroke-linejoin="round"/>"""

CLUB = f"""<g fill="{INK}">
        <circle cx="170" cy="116" r="50"/>
        <circle cx="113" cy="190" r="50"/>
        <circle cx="227" cy="190" r="50"/>
        <circle cx="170" cy="172" r="34"/>
        <path d="M170 160 C172 222 186 250 216 266 Q220 270 214 270 H126 Q120 270 124 266 C154 250 168 222 170 160 Z"/>
      </g>"""


def tiles(size):
    """The 2x2 tile group, centered in a size x size box and scaled to fit `size`."""
    gap = 44
    span = 2 * T + gap
    s = size / span
    a, b = 0, T + gap
    # Raised tiles stand LIP above their base, so nudge the group down to center it optically.
    return f"""<g transform="scale({s:.5f}) translate(0 {-LIP / 2})">
    {opened(a, a, ONE)}
    {raised(b, a, FLAG)}
    {raised(a, b)}
    {opened(b, b, CLUB)}
  </g>"""


def svg(body, defs=DEFS):
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
  <defs>
    {defs}
  </defs>
  {body}
</svg>
"""


def placed(size):
    off = (1024 - size) / 2
    return f'<g transform="translate({off:.2f} {off:.2f})">{tiles(size)}</g>'


full = svg(f'<rect width="1024" height="1024" fill="url(#ground)"/>\n  <rect width="1024" height="1024" fill="url(#glow)"/>\n  {placed(700)}', GROUND + DEFS)

# Web favicon and wordmark: the same art, with rounded corners so it isn't a hard square on a page.
web = full.replace('<rect width="1024" height="1024" fill="url(#', '<rect width="1024" height="1024" rx="230" fill="url(#')

DROP = """<filter id="drop" x="-10%" y="-10%" width="120%" height="125%">
      <feDropShadow dx="0" dy="10" stdDeviation="14" flood-color="#000" flood-opacity=".3"/>
    </filter>"""
macos = svg(
    f"""<rect x="100" y="100" width="824" height="824" rx="185" fill="url(#ground)" filter="url(#drop)"/>
  <rect x="100" y="100" width="824" height="824" rx="185" fill="url(#glow)"/>
  {placed(570)}""",
    GROUND + DEFS + DROP,
)

# Android masks the adaptive icon to as little as the central 66%; keep the tiles inside ~60%.
android_fg = svg(placed(600))
android_bg = svg('<rect width="1024" height="1024" fill="url(#ground)"/>\n  <rect width="1024" height="1024" fill="url(#glow)"/>', GROUND)

for name, text in {
    "icon.svg": full,
    "macos.svg": macos,
    "android-fg.svg": android_fg,
    "android-bg.svg": android_bg,
}.items():
    (HERE / name).write_text(text)
(HERE.parents[2] / "web/public/icon.svg").write_text(web)
print("wrote", ", ".join(p.name for p in sorted(HERE.glob("*.svg"))), "and web/public/icon.svg")
