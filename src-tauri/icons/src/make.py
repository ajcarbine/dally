"""© 2026 We Deftly LLC. All rights reserved. Not covered by Dally's MIT license: see ../LICENSE.

Draws Dally's icon, the orange marble from Windfall's Marbles set (web/src/bubble-sets/marbles.svg),
and writes each framing as SVG.

  marble.svg        the marble alone: the web favicon (web/public/icon.svg), Linux, and the Windows .ico
  icon.svg          on a full-bleed cream square: iOS, Windows tiles, and the web's home screen icons
  macos.svg         on the Big Sur grid: an 824px squircle inset 100px, with a drop shadow
  android-fg.svg    the marble, sized for the adaptive icon's safe zone
  android-bg.svg    the cream ground alone

Run ./build.sh to regenerate every platform's icon files.
"""

from pathlib import Path

HERE = Path(__file__).parent
NOTICE = "<!-- © 2026 We Deftly LLC. All rights reserved. Not covered by Dally's MIT license: see src-tauri/icons/LICENSE. -->"

MARBLE_DEFS = """<radialGradient id="glass" cx=".38" cy=".3" r=".78">
      <stop offset="0" stop-color="#fca775"/>
      <stop offset=".45" stop-color="#fa7120"/>
      <stop offset="1" stop-color="#823b11"/>
    </radialGradient>
    <radialGradient id="rim" cx=".42" cy=".38" r=".62">
      <stop offset=".55" stop-color="#000" stop-opacity="0"/>
      <stop offset="1" stop-color="#000" stop-opacity=".42"/>
    </radialGradient>
    <clipPath id="ball"><circle r="46"/></clipPath>"""

SHADOW_DEFS = """<radialGradient id="shadow">
      <stop offset="0" stop-color="#4a1d05" stop-opacity=".5"/>
      <stop offset=".6" stop-color="#4a1d05" stop-opacity=".28"/>
      <stop offset="1" stop-color="#4a1d05" stop-opacity="0"/>
    </radialGradient>"""

GROUND_DEFS = """<linearGradient id="ground" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#fffaf0"/>
      <stop offset="1" stop-color="#ecdcc0"/>
    </linearGradient>"""

DROP_DEFS = """<filter id="drop" x="-10%" y="-10%" width="120%" height="125%">
      <feDropShadow dx="0" dy="10" stdDeviation="14" flood-color="#000" flood-opacity=".3"/>
    </filter>"""

# Windfall's marble has a radius of 46. Its ribbons are turned here, to clear the highlight.
MARBLE = """<circle r="46" fill="url(#glass)"/>
    <g clip-path="url(#ball)">
      <g transform="rotate(82)" fill="none" stroke="#fee5d7" stroke-linecap="round">
        <path d="M-30-34C30-26-30 26 30 34" stroke-width="15"/>
        <path d="M-10-44C44-20-14 10 44 16" stroke-width="5" opacity=".7"/>
      </g>
    </g>
    <circle r="46" fill="url(#rim)"/>
    <ellipse cx="-17" cy="-24" rx="13" ry="7.5" transform="rotate(-38 -17 -24)" fill="#fff" opacity=".88"/>
    <path d="M35.7 13A38 38 0 0 1 9.8 36.7" fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" opacity=".45"/>"""


def marble(radius, shadow=True):
    """The marble in the middle of the 1024px canvas, resting on a soft shadow."""
    under = '<ellipse cx="2" cy="46" rx="38" ry="7" fill="url(#shadow)"/>\n    ' if shadow else ""
    # The shadow hangs below, so the marble sits a little high to look centered.
    y = 512 - (radius * 0.04 if shadow else 0)
    return f'<g transform="translate(512 {y:g}) scale({radius / 46:.5f})">\n    {under}{MARBLE}\n  </g>'


def svg(body, *defs):
    defs = "\n    ".join(defs)
    return f"""{NOTICE}
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
  <defs>
    {defs}
  </defs>
  {body}
</svg>
"""


GROUND = '<rect width="1024" height="1024" fill="url(#ground)"/>'
SQUIRCLE = '<rect x="100" y="100" width="824" height="824" rx="185" fill="url(#ground)" filter="url(#drop)"/>'

files = {
    "marble.svg": svg(marble(500, shadow=False), MARBLE_DEFS),
    "icon.svg": svg(f"{GROUND}\n  {marble(350)}", GROUND_DEFS, SHADOW_DEFS, MARBLE_DEFS),
    "macos.svg": svg(f"{SQUIRCLE}\n  {marble(285)}", GROUND_DEFS, DROP_DEFS, SHADOW_DEFS, MARBLE_DEFS),
    # Android shows about the central two thirds of the canvas, and may mask that to a circle.
    "android-fg.svg": svg(marble(245), SHADOW_DEFS, MARBLE_DEFS),
    "android-bg.svg": svg(GROUND, GROUND_DEFS),
}
for name, text in files.items():
    (HERE / name).write_text(text)
(HERE.parents[2] / "web/public/icon.svg").write_text(files["marble.svg"])
print("wrote", ", ".join(files), "and web/public/icon.svg")
