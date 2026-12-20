#!/bin/sh
# Regenerates every platform's icon files from the drawing in make.py.
# iOS, Android, and Windows tiles take the full-bleed art; macOS, Linux, and the Windows .ico
# take the inset squircle, so the app sits on Apple's icon grid next to other apps.
set -e
cd "$(dirname "$0")"
python3 -I make.py
npx tauri icon icon.json -o ..
tmp=$(mktemp -d)
npx tauri icon macos.svg -o "$tmp" > /dev/null
for f in icon.icns icon.ico icon.png 32x32.png 64x64.png 128x128.png 128x128@2x.png; do
  cp "$tmp/$f" "../$f"
done
rm -rf "$tmp"
