#!/bin/sh
# Downloads the pinned restic for this computer into vendor/, after checking its checksum.
set -eu
version=0.20.0
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64)  name=darwin_arm64; sum=0962c515acd9fb6937a658e9d8505200f72a6a0c6a2d334c0290b8002377dfb7 ;;
  Darwin-x86_64) name=darwin_amd64; sum=21f0070ef2bc6f3da2e33c070628e3e026e5237ba5fcddb1f9e0e8cabdd809d5 ;;
  Linux-x86_64)  name=linux_amd64; sum=0ccd9fa7885074a24603b051e01bf9bd8b5e45d6a1791e9d9887e9e9372107f7 ;;
  *) echo "Install restic $version yourself, then set FERNBACK_RESTIC to its path." >&2; exit 1 ;;
esac
vendor="$(cd "$(dirname "$0")/.." && pwd)/vendor"
mkdir -p "$vendor"
temp="$(mktemp -d)"
trap 'rm -rf "$temp"' EXIT
curl -fsSL -o "$temp/restic.bz2" "https://github.com/restic/restic/releases/download/v$version/restic_${version}_$name.bz2"
echo "$sum  $temp/restic.bz2" | shasum -a 256 -c - >/dev/null || { echo "Checksum mismatch, not installed." >&2; exit 1; }
bunzip2 "$temp/restic.bz2"
chmod +x "$temp/restic"
mv "$temp/restic" "$vendor/restic"
echo "$vendor/restic"
