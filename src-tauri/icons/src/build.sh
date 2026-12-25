#!/bin/sh
# Regenerates every platform's icon files, and the web's, from the drawing in make.py.
# iOS, Android, and Windows tiles take the art on its cream ground. macOS takes the inset
# squircle, so the app sits on Apple's icon grid next to other apps. Linux, the Windows .ico,
# and browser tabs take the marble alone, which stays clear at 16px.
set -e
cd "$(dirname "$0")"
web=../../../web/public/icons
python3 -I make.py
npx tauri icon icon.json -o ..
tmp=$(mktemp -d)
npx tauri icon macos.svg -o "$tmp/macos" > /dev/null
cp "$tmp/macos/icon.icns" ..
npx tauri icon marble.svg -o "$tmp/marble" > /dev/null
for f in icon.ico icon.png 32x32.png 64x64.png 128x128.png 128x128@2x.png; do
  cp "$tmp/marble/$f" "../$f"
done
npx tauri icon marble.svg -o "$tmp/any" -p 192 -p 512 > /dev/null
npx tauri icon icon.svg -o "$tmp/full" -p 180 -p 192 -p 512 > /dev/null
for s in 192 512; do
  cp "$tmp/any/${s}x$s.png" "$web/icon-$s.png"
  cp "$tmp/full/${s}x$s.png" "$web/maskable-$s.png"
done
cp "$tmp/full/180x180.png" "$web/apple-touch-icon.png"
rm -rf "$tmp"
