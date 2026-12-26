"""Makes web/src/card-sounds/*.wav from Kenney's Casino Audio pack. Needs ffmpeg.

    python3 scripts/card-sounds.py <folder the pack was unzipped to>

Each recording is cut down to the card landing, since the quiet before it would feel like lag,
and all are made equally loud. They stay uncompressed, which every browser plays with no delay.
"""
import math
import struct
import subprocess
import sys
import wave
from pathlib import Path

RATE = 32000
BEFORE, LENGTH = 0.022, 0.17  # seconds: kept before the loudest point, and in all
FADE_IN, FADE_OUT = 0.006, 0.07
LOUD = 0.2  # over the loudest 20 ms
# Not place-1, which sounds more like a finger snap than a card.
USED = [f"card-{k}" for k in ("place-2", "place-3", "place-4", "slide-1", "slide-2", "slide-3", "slide-6")]

out = Path(__file__).parent.parent / "web/src/card-sounds"
for name in USED:
    source = Path(sys.argv[1]) / "Audio" / f"{name}.ogg"
    command = ["ffmpeg", "-v", "error", "-i", str(source), "-ac", "1", "-ar", str(RATE), "-f", "s16le", "-"]
    raw = subprocess.run(command, capture_output=True, check=True).stdout
    data = [x / 32768 for x in struct.unpack(f"<{len(raw) // 2}h", raw)]
    span, step = RATE // 50, RATE // 500
    power = {i: math.sqrt(sum(x * x for x in data[i : i + span]) / span) for i in range(0, len(data) - span, step)}
    top = max(power, key=power.get)
    peak = max(range(top, top + span), key=lambda i: abs(data[i]))
    start = max(0, peak - int(BEFORE * RATE))
    cut = data[start : start + int(LENGTH * RATE)]
    gain = min(LOUD / power[top], 0.95 / max(map(abs, cut)))
    ramp = lambda i: min(1, i / (FADE_IN * RATE), (len(cut) - i) / (FADE_OUT * RATE))
    samples = [round(32767 * gain * ramp(i) * x) for i, x in enumerate(cut)]
    with wave.open(str(out / f"{name.removeprefix('card-')}.wav"), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(struct.pack(f"<{len(samples)}h", *samples))
    print(f"{name}: peak {max(map(abs, samples)) / 32767:.2f}, loudness {gain * power[top]:.2f}, {len(samples) / RATE * 1000:.0f} ms")
