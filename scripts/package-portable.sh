#!/usr/bin/env bash
# Packs an already built release binary as a portable archive with its checksum.
# Usage: cargo build --release -p optimizer-cli && scripts/package-portable.sh
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
target=$(rustc -vV | sed -n 's/^host: //p')
name="optimizer-$version-$target-portable"
case "$target" in
  *windows*) binary=optimizer.exe archive="$name.zip" ;;
  *) binary=optimizer archive="$name.tar.gz" ;;
esac

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/$name"
cp "target/release/$binary" LICENSE README.md README.es.md "$stage/$name/"
node scripts/third-party-licenses.mjs optimizer-cli "$stage/$name/THIRD-PARTY-LICENSES.txt"
# Its presence makes the program keep its data in ./data.
: > "$stage/$name/portable.marker"

mkdir -p dist
rm -f "dist/$archive" "dist/$archive.sha256"
if [[ $archive == *.zip ]]; then
  # The tar included in Windows writes zip files with standard separators,
  # unlike Compress-Archive in Windows PowerShell.
  "$(cygpath -u "$SYSTEMROOT")/System32/tar.exe" -a -cf "$(cygpath -w "$PWD/dist/$archive")" \
    -C "$(cygpath -w "$stage")" "$name"
else
  tar -czf "dist/$archive" -C "$stage" "$name"
fi
(cd dist && sha256sum "$archive" > "$archive.sha256" && cat "$archive.sha256")
