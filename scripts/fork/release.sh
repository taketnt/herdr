#!/bin/sh
# Copyright (c) 2026-2027, taketnt (https://github.com/taketnt)
# SPDX-License-Identifier: BSD-3-Clause
# Builds the binary releases of this fork on an Apple Silicon Mac.
# `release.sh build` writes them to target/fork-release/.
# `release.sh publish` also creates the GitHub release for the pushed master commit.
set -eu

REPO="taketnt/herdr"
MODE="${1:-build}"
TARGETS="${HERDR_FORK_TARGETS:-macos macos-intel windows windows-arm}"

err() {
    echo "error: $1" >&2
    exit 1
}

cd "$(dirname "$0")/../.."
ROOT="$PWD"
OUT="$ROOT/target/fork-release"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}/herdr"

case "$MODE" in build | publish) ;; *) err "usage: release.sh [build|publish]" ;; esac
[ "$(uname -s)-$(uname -m)" = "Darwin-arm64" ] || err "releases are built on an Apple Silicon Mac"
[ -n "${ZIG:-}" ] || { [ -x "$DATA/zig/zig" ] && ZIG="$DATA/zig/zig"; } || ZIG="zig"
case "$("$ZIG" version)" in 0.16.*) ;; *) err "Zig 0.16 is required: set ZIG" ;; esac
export ZIG
unset HERDR_BUILD_CHANNEL HERDR_BUILD_ID HERDR_BUILD_COMMIT CARGO_TARGET_DIR CARGO_BUILD_TARGET

[ -z "$(git status --porcelain)" ] || [ "$MODE" = build ] || err "commit or stash your changes first"
COMMIT="$(git rev-parse HEAD)"
SHORT="$(printf '%s' "$COMMIT" | cut -c1-8)"
if [ "$MODE" = publish ]; then
    [ "$TARGETS" = "macos macos-intel windows windows-arm" ] || err "publish needs every target"
    git fetch --quiet origin master
    [ "$COMMIT" = "$(git rev-parse FETCH_HEAD)" ] || err "HEAD must be the pushed master of $REPO"
fi

sha256() {
    shasum -a 256 "$1" | cut -d ' ' -f 1
}

rm -rf "$OUT"
mkdir -p "$OUT"

# The macOS build also reports the version and protocols of this commit.
cargo build --release --locked
cp target/release/herdr "$OUT/herdr-macos-aarch64"
STATUS="$("$OUT/herdr-macos-aarch64" status client --json)"
field() {
    printf '%s' "$STATUS" | plutil -extract "$1" raw -o - -
}

# $1: x86_64 or aarch64
build_windows() {
    arch="$1"
    target="$arch-pc-windows-msvc"
    [ "${XWIN_ACCEPT_LICENSE:-}" = 1 ] ||
        err "set XWIN_ACCEPT_LICENSE=1 after accepting Microsoft's SDK license (https://go.microsoft.com/fwlink/?LinkId=2086102)"
    command -v cargo-xwin >/dev/null 2>&1 || PATH="$PATH:${CARGO_HOME:-$HOME/.cargo}/bin"
    command -v cargo-xwin >/dev/null 2>&1 || err "install it with: cargo install cargo-xwin --locked"
    rustup target add "$target" >/dev/null
    cargo xwin cache xwin

    # Zig needs the SDK location to compile libghostty-vt.
    sdk="${XWIN_CACHE_DIR:-$HOME/Library/Caches/cargo-xwin}/xwin"
    libc="$OUT/windows-libc.txt"
    lib_arch="$arch"
    [ -d "$sdk/crt/lib/$lib_arch" ] || lib_arch=arm64
    # Zig looks for the macOS SDK two levels above the libc file's headers, and
    # needs it to build its host tools.
    shim="$OUT/zig-libc"
    mkdir -p "$shim/crt"
    ln -sfn "$sdk/crt/include" "$shim/crt/include"
    ln -sfn "$(xcrun --show-sdk-path)/usr" "$shim/usr"
    cat >"$libc" <<LIBC
include_dir=$sdk/sdk/include/ucrt
sys_include_dir=$shim/crt/include
crt_dir=$sdk/sdk/lib/ucrt/$lib_arch
msvc_lib_dir=$sdk/crt/lib/$lib_arch
kernel32_lib_dir=$sdk/sdk/lib/um/$lib_arch
gcc_dir=
LIBC
    LIBGHOSTTY_VT_WINDOWS_LIBC="$libc" cargo xwin build --release --locked --target "$target"

    # Package herdr.exe with the pinned ConPTY runtime, as upstream archives do.
    meta="packaging/windows/conpty.json"
    get() {
        plutil -extract "$1" raw -o - "$meta"
    }
    work="$OUT/windows-$arch"
    stage="$work/stage"
    mkdir -p "$stage/conpty"
    curl -fsSL --retry 3 -o "$work/conpty.nupkg" "$(get package.url)"
    [ "$(sha256 "$work/conpty.nupkg")" = "$(get package.sha256)" ] || err "ConPTY package checksum mismatch"
    unzip -q "$work/conpty.nupkg" -d "$work/nupkg"
    cp "target/$target/release/herdr.exe" "$stage/herdr.exe"
    cp LICENSE LICENSE-BSD-3-Clause "$stage/"

    add() {
        [ "$(sha256 "$1")" = "$3" ] || err "checksum mismatch: $1"
        mkdir -p "$stage/$(dirname "$2")"
        cp "$1" "$stage/$2"
    }
    files=""
    i=0
    while [ "$i" -lt "$(get bundles.$arch.files)" ]; do
        file="bundles.$arch.files.$i"
        destination="$(get "$file.destination")"
        digest="$(get "$file.sha256")"
        add "$work/nupkg/$(get "$file.source")" "$destination" "$digest"
        files="$files${files:+,}\"$destination\":\"$digest\""
        i=$((i + 1))
    done
    i=0
    while [ "$i" -lt "$(get notices)" ]; do
        add "$(get "notices.$i.source")" "$(get "notices.$i.destination")" "$(get "notices.$i.sha256")"
        i=$((i + 1))
    done
    printf '{"schema_version":1,"package":"%s","version":"%s","architecture":"%s","files":{%s}}\n' \
        "$(get package.id)" "$(get package.version)" "$arch" "$files" >"$stage/conpty/herdr-conpty.json"
    (cd "$stage" && zip -qr "$OUT/herdr-windows-$arch.zip" .)
    rm -rf "$work" "$libc" "$shim"
}

case " $TARGETS " in *" macos-intel "*)
    rustup target add x86_64-apple-darwin >/dev/null
    cargo build --release --locked --target x86_64-apple-darwin
    cp target/x86_64-apple-darwin/release/herdr "$OUT/herdr-macos-x86_64"
    ;;
esac
case " $TARGETS " in *" windows "*) build_windows x86_64 ;; esac
case " $TARGETS " in *" windows-arm "*) build_windows aarch64 ;; esac

TAG="fork-$SHORT"
asset() {
    [ -f "$OUT/$2" ] || return 0
    printf '%s\n    "%s": {"url": "https://github.com/%s/releases/download/%s/%s", "sha256": "%s"}' \
        "$SEPARATOR" "$1" "$REPO" "$TAG" "$2" "$(sha256 "$OUT/$2")"
    SEPARATOR=","
}
{
    printf '{\n  "version": "%s",\n  "commit": "%s",\n' "$(field version)" "$COMMIT"
    printf '  "protocol": %s,\n  "endpoint_protocol_generation": %s,\n' \
        "$(field protocol)" "$(field endpoint_protocol_generation)"
    printf '  "assets": {'
    SEPARATOR=""
    asset_entries="$(
        asset macos-aarch64 herdr-macos-aarch64
        asset macos-x86_64 herdr-macos-x86_64
        asset windows-x86_64 herdr-windows-x86_64.zip
        asset windows-aarch64 herdr-windows-aarch64.zip
    )"
    printf '%s\n  }\n}\n' "$asset_entries"
} >"$OUT/fork-release.json"
plutil -convert json -o /dev/null "$OUT/fork-release.json" || err "invalid manifest"
echo "built in $OUT" >&2

[ "$MODE" = publish ] || exit 0
gh release create "$TAG" --repo "$REPO" --target "$COMMIT" --latest \
    --title "$(field version)" --notes "Unofficial build of https://github.com/$REPO (modified from herdrdev/herdr), Apache-2.0 and BSD-3-Clause. Source: https://github.com/$REPO/tree/$COMMIT" \
    "$OUT/herdr-macos-aarch64" "$OUT/herdr-macos-x86_64" \
    "$OUT/herdr-windows-x86_64.zip" "$OUT/herdr-windows-aarch64.zip" "$OUT/fork-release.json" \
    LICENSE LICENSE-BSD-3-Clause
