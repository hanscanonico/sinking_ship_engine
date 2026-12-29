#!/bin/sh
# sh scripts/mac_app.sh: builds "dist/Last One Dry.app", opened from the Finder or the Dock. It is
# for this Mac: it reads assets/, data/ and target/asset-cache from this checkout, which must stay.
set -e
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || export PATH="$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:$PATH"

cargo build --profile play -p last_one_dry
target/play/last_one_dry --bake

version=$(sed -n 's/^version = "\(.*\)"/\1/p' game/client/Cargo.toml | head -n 1)
app="dist/Last One Dry.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp target/play/last_one_dry "$app/Contents/MacOS/"
# A game in the system's eyes: in fullscreen, Game Mode gives it the GPU first.
cat >"$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Last One Dry</string>
    <key>CFBundleIdentifier</key><string>stilldry.last-one-dry</string>
    <key>CFBundleExecutable</key><string>last_one_dry</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.action-games</string>
    <key>LSSupportsGameMode</key><true/>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
codesign --force --sign - "$app"
echo "$app: open it from the Finder, or keep it in the Dock"
