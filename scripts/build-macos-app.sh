#!/usr/bin/env bash
#
# Build a macOS .app bundle for Coontext.
#
# Produces:  target/release/Coontext.app
#
# Usage:
#   ./scripts/build-macos-app.sh          # build the bundle
#   ./scripts/build-macos-app.sh --install # build + copy to /Applications
#   ./scripts/build-macos-app.sh --run     # build + open the app immediately
#
set -euo pipefail

# Move to repo root regardless of where the script was invoked from.
cd "$(dirname "$0")/.."

APP_NAME="Coontext"
BUNDLE_ID="dev.coontext.app"
VERSION="0.1.0"
MIN_MACOS="12.0"

APP_DIR="target/release/${APP_NAME}.app"
MACOS_DIR="${APP_DIR}/Contents/MacOS"
RESOURCES_DIR="${APP_DIR}/Contents/Resources"

echo "==> Building release binary..."
cargo build --release

echo "==> Creating bundle skeleton at ${APP_DIR}"
rm -rf "${APP_DIR}"
mkdir -p "${MACOS_DIR}" "${RESOURCES_DIR}"

echo "==> Copying binary"
cp "target/release/coontext" "${MACOS_DIR}/coontext"
chmod +x "${MACOS_DIR}/coontext"

echo "==> Copying icon"
cp "assets/icons/icon.icns" "${RESOURCES_DIR}/icon.icns"

echo "==> Writing Info.plist"
cat > "${APP_DIR}/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleExecutable</key>
    <string>coontext</string>
    <key>CFBundleIconFile</key>
    <string>icon.icns</string>
    <key>CFBundleIdentifier</key>
    <string>${BUNDLE_ID}</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.developer-tools</string>
    <key>LSMinimumSystemVersion</key>
    <string>${MIN_MACOS}</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
    <key>NSScreenCaptureUsageDescription</key>
    <string>Coontext captures screenshots to insert into your markdown notes for AI agents.</string>
    <key>NSAppleEventsUsageDescription</key>
    <string>Coontext uses system events to invoke the native screenshot selector.</string>
</dict>
</plist>
PLIST

echo "==> Ad-hoc signing the bundle"
# Ad-hoc signing ("-" identity) is required on Apple Silicon for the binary
# to launch. It doesn't prove identity, but it satisfies macOS's "sealed
# binary" check. For App Store / notarized distribution you would pass a
# Developer ID Application certificate here instead.
codesign --force --deep --sign - "${APP_DIR}"

echo "==> Stripping quarantine attributes"
xattr -cr "${APP_DIR}" || true

# Reset the macOS TCC (Transparency, Consent & Control) grant for Screen
# Recording. Ad-hoc signing gives the binary a new code-directory hash on
# every rebuild, which silently invalidates any previous grant macOS had
# associated with this bundle id — the toggle still appears "on" in
# System Settings but captures fail with empty files. Resetting here
# forces macOS to re-prompt on the next launch so the grant matches the
# fresh binary's hash.
#
# Requires no extra permissions: tccutil reset is allowed for bundle ids
# the current user owns.
echo "==> Resetting TCC Screen Recording grant for ${BUNDLE_ID}"
tccutil reset ScreenCapture "${BUNDLE_ID}" >/dev/null 2>&1 || true

SIZE=$(du -sh "${APP_DIR}" | awk '{print $1}')
echo ""
echo "Built ${APP_DIR} (${SIZE})"
echo ""

case "${1:-}" in
    --install)
        DEST="/Applications/${APP_NAME}.app"
        echo "==> Installing to ${DEST}"
        rm -rf "${DEST}"
        cp -R "${APP_DIR}" "${DEST}"
        echo "Installed. Launch from Launchpad or Spotlight."
        ;;
    --run)
        echo "==> Launching..."
        open "${APP_DIR}"
        ;;
    "")
        cat <<EOF
Next steps:
  • Double-click target/release/${APP_NAME}.app in Finder
  • Or run:        open ${APP_DIR}
  • Or install:    ./scripts/build-macos-app.sh --install
  • Or run-after:  ./scripts/build-macos-app.sh --run

First launch notes:
  • macOS will show "Coontext can't be opened because Apple cannot check it
    for malicious software" (Gatekeeper). Right-click the app → Open → Open,
    or run:    xattr -cr "${APP_DIR}"    then try again.
  • On first capture attempt, macOS will ask for Screen Recording permission.
    Click Allow. If the prompt does not appear, grant it manually in
    System Settings → Privacy & Security → Screen Recording → Coontext.
EOF
        ;;
    *)
        echo "Unknown option: $1" >&2
        echo "Usage: $0 [--install|--run]" >&2
        exit 1
        ;;
esac
