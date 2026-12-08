#!/bin/sh
# Checks a release build (specs/design/release.md, Build and delivery): sustau.app holds Apple silicon code only
# (ADR 0007), built for the bundle's minimum macOS, carries its licence and the third-party notices, and the whole
# bundle has a valid ad-hoc signature. Takes the .app or the .dmg holding it (mounted read-only, then detached), and
# optionally the version it must be.
#
#   scripts/release/verify.sh target/aarch64-apple-darwin/release/bundle/dmg/sustau-1.0.0.dmg [1.0.0]
set -eu

fail() {
  echo "verify: $*" >&2
  exit 1
}

[ $# -ge 1 ] || fail "usage: scripts/release/verify.sh <sustau.app|sustau-<version>.dmg> [version]"
target=$1
expected=${2:-}

case $target in
  *.dmg)
    mnt=$(mktemp -d)
    hdiutil attach -nobrowse -readonly -noautoopen -mountpoint "$mnt" "$target" >/dev/null
    trap 'hdiutil detach -quiet "$mnt" && rmdir "$mnt"' EXIT
    [ -L "$mnt/Applications" ] || fail "$target has no Applications link to drag the app to"
    app=$mnt/sustau.app
    ;;
  *) app=$target ;;
esac
[ -d "$app" ] || fail "no app at $app"

plist=$app/Contents/Info.plist
bin=$app/Contents/MacOS/sustau
version=$(plutil -extract CFBundleShortVersionString raw "$plist")
minimum=$(plutil -extract LSMinimumSystemVersion raw "$plist")
[ -z "$expected" ] || [ "$version" = "$expected" ] || fail "the app is version $version, expected $expected"

# Apple silicon only, built for the bundle's minimum macOS (not the SDK's).
archs=$(lipo -archs "$bin")
[ "$archs" = arm64 ] || fail "$bin should hold arm64 code only, it has: $archs"
minos=$(vtool -show-build "$bin" | awk '$1 == "minos" { print $2; exit }')
[ "$minos" = "$minimum" ] || fail "the app needs macOS $minos, the bundle says $minimum"

# The licence and the third-party notices the bundled software's licences ask for.
for file in LICENSE NOTICE THIRD_PARTY_NOTICES.md; do
  [ -s "$app/Contents/Resources/$file" ] || fail "$app has no Contents/Resources/$file"
done

# The whole bundle, ad-hoc signed: valid, nothing added or changed since, and no signing identity.
codesign --verify --deep --strict "$app" || fail "the signature of $app doesn't verify"
codesign -dv "$app" 2>&1 | grep -qx 'Signature=adhoc' || fail "$app isn't ad-hoc signed"

echo "verify: sustau $version, $archs (macOS $minimum+), notices included, ad-hoc signed, codesign --verify --deep --strict passes"
