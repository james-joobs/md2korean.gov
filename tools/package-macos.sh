#!/bin/sh
set -eu
cargo build --release --locked
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
bundle="dist/문서로 ${version}.app"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
cp target/release/md2gov "$bundle/Contents/MacOS/"
cp -L "$(command -v rhwp)" "$bundle/Contents/MacOS/"
cp "${RHWP_LICENSE:-$HOME/.local/share/rhwp/v0.8.6/LICENSE}" "$bundle/Contents/Resources/LICENSE-rhwp"
cp LICENSE "$bundle/Contents/Resources/"
if command -v rsvg-convert >/dev/null; then
    icons=target/AppIcon.iconset
    mkdir -p "$icons"
    for size in 16 32 128 256 512; do
        rsvg-convert -w "$size" ui/icon.svg -o "$icons/icon_${size}x${size}.png"
        rsvg-convert -w "$((size*2))" ui/icon.svg -o "$icons/icon_${size}x${size}@2x.png"
    done
    iconutil -c icns "$icons" -o "$bundle/Contents/Resources/AppIcon.icns"
else
    cp ui/AppIcon.icns "$bundle/Contents/Resources/"
fi
cat > "$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>CFBundleName</key><string>문서로</string>
<key>CFBundleIdentifier</key><string>local.md2gov.desktop.v9</string>
<key>CFBundleExecutable</key><string>md2gov</string>
<key>CFBundleShortVersionString</key><string>${version}</string>
<key>CFBundleVersion</key><string>${version}</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --deep --sign - "$bundle"
codesign --verify --deep --strict "$bundle"
ditto -c -k --keepParent "$bundle" "dist/md2gov-${version}-mac-$(uname -m).zip"
