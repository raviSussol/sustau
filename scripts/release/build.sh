#!/bin/sh
# The release build (specs/design/release.md, Build and delivery): sustau.app for Apple silicon (ADR 0007), ad-hoc
# signed as a whole, and a .dmg holding it beside a link to Applications, with its SHA-256. The release workflow runs
# this on a tag; it builds the same here.
#
#   npm run release:build
#   → target/aarch64-apple-darwin/release/bundle/dmg/sustau-<version>.dmg and sustau-<version>.dmg.sha256
set -eu
cd "$(dirname "$0")/../.."

node scripts/version.mjs
version=$(node -p 'require("./package.json").version')
bundle=target/aarch64-apple-darwin/release/bundle
app=$bundle/macos/sustau.app
dir=$bundle/dmg
dmg=$dir/sustau-$version.dmg

npx tauri build --target aarch64-apple-darwin --bundles app
scripts/release/verify.sh "$app" "$version"

# The .dmg comes from hdiutil, not Tauri's dmg bundler: that one lays out the window by scripting Finder, which needs
# a permission here and is skipped on CI anyway. This way the image is the same wherever it's built.
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
ditto "$app" "$stage/sustau.app"
ln -s /Applications "$stage/Applications"
mkdir -p "$dir"
hdiutil create -quiet -ov -volname "sustau $version" -srcfolder "$stage" -fs HFS+ -format UDZO "$dmg"
(cd "$dir" && shasum -a 256 "sustau-$version.dmg" >"sustau-$version.dmg.sha256")
scripts/release/verify.sh "$dmg" "$version"
echo "build: $dmg"
cat "$dmg.sha256"
