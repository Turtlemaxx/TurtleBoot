#!/bin/bash
# Builds TurtleBoot.app for Intel and Apple chips and packs it into target/TurtleBoot-mac.dmg. Runs on a Mac.
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=11.0
cargo_home="${CARGO_HOME:-$HOME/.cargo}"
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$cargo_home=cargo"$'\x1f'"--remap-path-prefix=$(rustc --print sysroot)=rust"$'\x1f'"--remap-path-prefix=$PWD=turtleboot"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
for t in aarch64-apple-darwin x86_64-apple-darwin; do rustup target add $t; cargo build --release --bin TurtleBoot --target $t; done

out=target/mac; app="$out/TurtleBoot.app"
rm -rf "$out"; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$out/icon.iconset"
lipo -create -output "$app/Contents/MacOS/TurtleBoot" target/{aarch64,x86_64}-apple-darwin/release/TurtleBoot
for s in 16 32 128 256 512; do
  sips -z $s $s assets/mac.png --out "$out/icon.iconset/icon_${s}x${s}.png" >/dev/null
  sips -z $((s * 2)) $((s * 2)) assets/mac.png --out "$out/icon.iconset/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$out/icon.iconset" -o "$app/Contents/Resources/icon.icns"
cat > "$app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>TurtleBoot</string>
<key>CFBundleExecutable</key><string>TurtleBoot</string>
<key>CFBundleIdentifier</key><string>io.github.turtlemaxx.turtleboot</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
# no Apple certificate, so it is only signed for itself. Apple chips refuse to run it without that.
codesign --force --sign - --identifier io.github.turtlemaxx.turtleboot "$app"
codesign --verify --strict "$app"
mkdir "$out/dmg"; cp -R "$app" "$out/dmg/"; ln -s /Applications "$out/dmg/Applications"
hdiutil create -volname TurtleBoot -srcfolder "$out/dmg" -ov -format UDZO target/TurtleBoot-mac.dmg
