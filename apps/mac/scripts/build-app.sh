#!/bin/sh
# Builds build/Fernback.app. Usage: build-app.sh [debug|release]
# Bundles the agent and restic if they've been built or fetched. See README.md.
set -eu
configuration="${1:-release}"
cd "$(dirname "$0")/.."
root="$(cd ../.. && pwd)"
agent="${FERNBACK_AGENT:-$root/agent/target/release/fernback}"
restic="${FERNBACK_RESTIC:-$root/vendor/restic}"
# "-" signs for this Mac only.
identity="${CODESIGN_IDENTITY:--}"

swift build -c "$configuration"
products="$(swift build -c "$configuration" --show-bin-path)"

app=build/Fernback.app
contents="$app/Contents"
rm -rf "$app"
mkdir -p "$contents/MacOS" "$contents/Helpers" "$contents/Resources" "$contents/Library/LaunchAgents"
cp "$products/Fernback" "$contents/MacOS/"
cp Resources/Info.plist "$contents/"
cp Resources/io.github.zacharyk812.fernback.plist "$contents/Library/LaunchAgents/"
xcrun actool Resources/AppIcon.icon Resources/Assets.xcassets --compile "$contents/Resources" \
  --platform macosx --minimum-deployment-target 26.0 --app-icon AppIcon --accent-color AccentColor \
  --output-partial-info-plist build/assets.plist --output-format human-readable-text --warnings --errors

for tool in "$agent:fernback" "$restic:restic"; do
  if [ -x "${tool%:*}" ]; then
    cp "${tool%:*}" "$contents/Helpers/${tool##*:}"
    codesign --force --options runtime --identifier "io.github.zacharyk812.fernback.${tool##*:}" \
      --sign "$identity" "$contents/Helpers/${tool##*:}"
  else
    echo "Left out ${tool##*:}: ${tool%:*} not found. Only the demo and development modes will work." >&2
  fi
done

codesign --force --options runtime --sign "$identity" "$app"
codesign --verify --deep --strict "$app"
echo "$PWD/$app"
