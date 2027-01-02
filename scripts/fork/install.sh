#!/bin/sh
# Copyright (c) 2026-2027, taketnt (https://github.com/taketnt)
# SPDX-License-Identifier: BSD-3-Clause
# Installs this fork: the binary release on macOS, a source build elsewhere.
# `install.sh` installs it; `install.sh build` only builds, for `herdr update`.
# Progress goes to stderr. `build` ends with `binary=` and `package=` lines.
set -eu

REPO="${HERDR_FORK_REPO:-https://github.com/taketnt/herdr}"
BRANCH="${HERDR_FORK_BRANCH:-master}"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}/herdr"
SRC="${HERDR_FORK_SRC:-$DATA/fork-src}"
INSTALL_DIR="${HERDR_INSTALL_DIR:-$HOME/.local/bin}"
ZIG_VERSION="0.16"
MODE="${1:-install}"

err() {
    echo "error: $1" >&2
    exit 1
}

# Macs use the binary release; `build` is never asked of them.
if [ "$(uname -s)" = "Darwin" ]; then
    arch="$(uname -m)"
    [ "$arch" = arm64 ] && arch=aarch64
    url="${HERDR_FORK_MANIFEST_URL:-https://github.com/taketnt/herdr/releases/latest/download/fork-release.json}"
    manifest="$(curl -fsSL --retry 3 "$url")" || err "no release found at $url"
    field() {
        printf '%s' "$manifest" | plutil -extract "assets.macos-$arch.$1" raw -o - -
    }
    mkdir -p "$INSTALL_DIR"
    tmp="$INSTALL_DIR/.herdr-install.tmp"
    curl -fsSL --retry 3 -o "$tmp" "$(field url)"
    [ "$(shasum -a 256 "$tmp" | cut -d ' ' -f 1)" = "$(field sha256)" ] || err "checksum mismatch"
    chmod 755 "$tmp"
    mv -f "$tmp" "$INSTALL_DIR/herdr"
    echo "installed $("$INSTALL_DIR/herdr" --version) to $INSTALL_DIR/herdr" >&2
    exit 0
fi

command -v git >/dev/null 2>&1 || err "git is required"
command -v cargo >/dev/null 2>&1 || PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
command -v cargo >/dev/null 2>&1 || err "cargo is required: install Rust from https://rustup.rs"

if [ -z "${ZIG:-}" ]; then
    if [ -x "$DATA/zig/zig" ]; then
        ZIG="$DATA/zig/zig"
    else
        ZIG="zig"
    fi
fi
case "$("$ZIG" version 2>/dev/null || true)" in
    "$ZIG_VERSION".*) ;;
    *) err "Zig $ZIG_VERSION is required: unpack it to $DATA/zig, or set ZIG to its zig binary" ;;
esac
export ZIG

if [ ! -d "$SRC/.git" ]; then
    echo "cloning $REPO into $SRC..." >&2
    git clone --quiet --no-checkout "$REPO" "$SRC" >&2
fi
echo "fetching $BRANCH from $REPO..." >&2
git -C "$SRC" fetch --quiet "$REPO" "$BRANCH" >&2
git -C "$SRC" checkout --quiet --force --detach FETCH_HEAD >&2

echo "building (the first build takes several minutes)..." >&2
(
    cd "$SRC"
    unset HERDR_BUILD_CHANNEL HERDR_BUILD_ID HERDR_BUILD_COMMIT CARGO_TARGET_DIR CARGO_BUILD_TARGET
    cargo build --release --locked
) >&2

BINARY="$SRC/target/release/herdr"
if [ "$MODE" = "build" ]; then
    echo "binary=$BINARY"
    echo "package=$BINARY"
    exit 0
fi

mkdir -p "$INSTALL_DIR"
cp "$BINARY" "$INSTALL_DIR/.herdr-install.tmp"
mv -f "$INSTALL_DIR/.herdr-install.tmp" "$INSTALL_DIR/herdr"
echo "installed $("$INSTALL_DIR/herdr" --version) to $INSTALL_DIR/herdr" >&2
