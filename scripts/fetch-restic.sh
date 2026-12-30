#!/bin/sh
# Downloads the pinned restic for this computer into vendor/, after checking its checksum.
set -eu
version=0.20.0
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64)  name=darwin_arm64; sum=0962c515acd9fb6937a658e9d8505200f72a6a0c6a2d334c0290b8002377dfb7 ;;
  Darwin-x86_64) name=darwin_amd64; sum=21f0070ef2bc6f3da2e33c070628e3e026e5237ba5fcddb1f9e0e8cabdd809d5 ;;
  MINGW*-x86_64) name=windows_amd64; sum=bba9061c3dce081701ab353ec8cb73a78be73b71a538aad560f2d1067602b7fe ;;
  Linux-x86_64)  name=linux_amd64; sum=0ccd9fa7885074a24603b051e01bf9bd8b5e45d6a1791e9d9887e9e9372107f7 ;;
  *) echo "Install restic $version yourself, then set FERNBACK_RESTIC to its path." >&2; exit 1 ;;
esac
vendor="$(cd "$(dirname "$0")/.." && pwd)/vendor"
mkdir -p "$vendor"
temp="$(mktemp -d)"
trap 'rm -rf "$temp"' EXIT
case "$name" in windows*) kind=zip ;; *) kind=bz2 ;; esac
curl -fsSL -o "$temp/restic.$kind" "https://github.com/restic/restic/releases/download/v$version/restic_${version}_$name.$kind"
if command -v sha256sum >/dev/null; then check="sha256sum"; else check="shasum -a 256"; fi
[ "$($check < "$temp/restic.$kind" | cut -c1-64)" = "$sum" ] || { echo "Checksum mismatch, not installed." >&2; exit 1; }
if [ "$kind" = zip ]; then
  # Git's shell has no unzip, but Windows' own tar reads zip files.
  "$(cygpath "$SYSTEMROOT")/System32/tar.exe" -xf "$(cygpath -w "$temp/restic.zip")" -C "$(cygpath -w "$temp")"
  mv "$temp/restic_${version}_$name.exe" "$vendor/restic.exe"
  cygpath -m "$vendor/restic.exe"
  exit
fi
bunzip2 "$temp/restic.bz2"
chmod +x "$temp/restic"
mv "$temp/restic" "$vendor/restic"
echo "$vendor/restic"
