#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
target="${1:?Pass the Rust target triple}"
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)"
app="dist/FluoDex.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/licenses"
install -m 755 "target/$target/release/fluodex" "$app/Contents/MacOS/FluoDex"
cp assets/app.icns "$app/Contents/Resources/app.icns"
cp assets/MAP_DATA_ATTRIBUTION.md assets/NATURAL_EARTH_LICENSE.txt LICENSE "$app/Contents/Resources/"
cp assets/licenses/* "$app/Contents/Resources/licenses/"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleExecutable</key><string>FluoDex</string>
    <key>CFBundleIdentifier</key><string>org.fluodex.desktop</string>
    <key>CFBundleName</key><string>FluoDex</string>
    <key>CFBundleDisplayName</key><string>FluoDex</string>
    <key>CFBundleIconFile</key><string>app.icns</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>LSApplicationCategoryType</key><string>public.app-category.reference</string>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict --verbose=2 "$app"
file "$app/Contents/MacOS/FluoDex"
# Archive the app before upload so executable permissions and bundle structure survive.
ditto -c -k --sequesterRsrc --keepParent "$app" "dist/FluoDex-$target.zip"
