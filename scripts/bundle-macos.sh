#!/usr/bin/env bash
# Crea ElectrON.app (universale: Apple Silicon + Intel) e lo comprime in dist/ElectrON-macOS.zip.
# Da eseguire su macOS dalla radice del repository.
set -euo pipefail

APP="dist/ElectrON.app"
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)

rustup target add aarch64-apple-darwin x86_64-apple-darwin
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  MACOSX_DEPLOYMENT_TARGET=11.0 cargo build --release -p electron-app --target "$target"
done

rm -rf dist && mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
lipo -create \
  target/aarch64-apple-darwin/release/electron \
  target/x86_64-apple-darwin/release/electron \
  -output "$APP/Contents/MacOS/electron"

# Icona: dal PNG 1024×1024 a .icns.
ICONSET=$(mktemp -d)/icona.iconset
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
  sips -z $size $size assets/icona.png --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z $double $double assets/icona.png --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/icona.icns"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>ElectrON</string>
  <key>CFBundleDisplayName</key><string>ElectrON</string>
  <key>CFBundleIdentifier</key><string>it.michelebrugnara.electron</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleExecutable</key><string>electron</string>
  <key>CFBundleIconFile</key><string>icona</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.education</string>
</dict>
</plist>
PLIST

# Firma "ad hoc": non sostituisce la firma di uno sviluppatore Apple, ma è necessaria
# perché il binario universale parta su Apple Silicon.
codesign --force --deep --sign - "$APP"

ditto -c -k --keepParent "$APP" dist/ElectrON-macOS.zip
echo "Creato dist/ElectrON-macOS.zip"
