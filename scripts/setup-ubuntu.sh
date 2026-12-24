#!/bin/sh
# Installs everything the full Aye suite needs on Ubuntu 24.04 (arm64 or
# amd64): `cargo build --release`, `cargo test --release` and
# `scripts/downstream.sh` (the dweller browser; the libcurl, FreeType and
# SDL2 packages below are for it). libturbojpeg is for `encodeJpeg` of
# kit/image; it, libpng-dev and zlib1g-dev are the C libraries the Zig
# reference of `thumb` links. libvips-tools (`vips`, `vipsthumbnail`) makes and checks
# the inputs of the `thumb` comparison (docs/decisions.md, P5). Run as root or with sudo access.
# Used by the Containerfile (scripts/linux.sh) and by the cloud VM.
#
#     sh scripts/setup-ubuntu.sh
#
# Rust comes from rustup into /usr/local (RUSTUP_HOME, CARGO_HOME), with
# the tools linked in /usr/local/bin, so every user finds them.
#
# The WASI toolchain (wasm32-wasip1 goldens and conformance) is the
# wasi-sdk release in /opt/wasi-sdk: its clang, wasm-ld, sysroot and
# wasm32 builtins, the same wasi-libc as Homebrew's on macOS. apt's
# wasi-libc is a 2023 snapshot (no inet_ntoa, no single-threaded pthread
# stubs), and apt's lld 18 cannot link wasi-sdk's libc. src/driver.rs
# finds it through AYE_WASI_CLANG, AYE_WASI_SYSROOT and
# AYE_WASI_RESOURCE_DIR: the Containerfile sets them; on a VM
# /etc/profile.d/aye-wasi.sh does, for login shells.

set -eu

if [ "$(id -u)" -eq 0 ]; then
    SUDO=
else
    SUDO=sudo
fi

export DEBIAN_FRONTEND=noninteractive
$SUDO apt-get update
$SUDO apt-get install -y --no-install-recommends \
    ca-certificates curl git gnupg build-essential pkg-config xz-utils \
    clang lld libclang-dev libclang-rt-18-dev \
    libcurl4-openssl-dev libfreetype-dev libsdl2-dev libsqlite3-dev \
    libturbojpeg0-dev libpng-dev zlib1g-dev libvips-tools libopenblas-dev \
    fonts-dejavu-core python3 python3-venv apache2-utils wrk

openblas_headers=$(pkg-config --variable=includedir openblas)
$SUDO install -d /opt/aye-eval/openblas
$SUDO install -m 644 "$openblas_headers/cblas.h" "$openblas_headers/openblas_config.h" /opt/aye-eval/openblas/

# wasi-sdk (see the header). /opt/wasi-sdk/resource is its clang
# resource directory under a name without the clang version.
WASI_SDK=34
if [ ! -x /opt/wasi-sdk/bin/clang ]; then
    case "$(uname -m)" in aarch64) arch=arm64 ;; *) arch=x86_64 ;; esac
    curl -fsSL "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-$WASI_SDK/wasi-sdk-$WASI_SDK.0-$arch-linux.tar.gz" \
        -o /tmp/wasi-sdk.tar.gz
    $SUDO rm -rf /opt/wasi-sdk "/opt/wasi-sdk-$WASI_SDK.0-$arch-linux"
    $SUDO tar -xzf /tmp/wasi-sdk.tar.gz -C /opt
    $SUDO mv "/opt/wasi-sdk-$WASI_SDK.0-$arch-linux" /opt/wasi-sdk
    rm -f /tmp/wasi-sdk.tar.gz
    $SUDO ln -sfn "$(ls -d /opt/wasi-sdk/lib/clang/* | head -n 1)" /opt/wasi-sdk/resource
fi
printf 'export AYE_WASI_CLANG=/opt/wasi-sdk/bin/clang\nexport AYE_WASI_SYSROOT=/opt/wasi-sdk/share/wasi-sysroot\nexport AYE_WASI_RESOURCE_DIR=/opt/wasi-sdk/resource\n' \
    | $SUDO tee /etc/profile.d/aye-wasi.sh >/dev/null

# Zig, for the eval's language comparison (tests/eval/build.sh): the
# release tarball from ziglang.org in /opt/zig, pinned by version and
# SHA-256 (from ziglang.org/download/index.json), zig in /usr/local/bin.
ZIG=0.17.1
if ! [ -x /opt/zig/zig ] || [ "$(/opt/zig/zig version)" != "$ZIG" ]; then
    case "$(uname -m)" in
    aarch64) arch=aarch64 sum=a1546d5646eb184437918d6635ca6b762a0e889eac09cef720ee7a1ed3fe7795 ;;
    *) arch=x86_64 sum=3581863e3cbcfd0fce0efc682ce7e9e93da96668a977791d356a26d2a7e9b17a ;;
    esac
    curl -fsSL "https://ziglang.org/download/$ZIG/zig-$arch-linux-$ZIG.tar.xz" -o /tmp/zig.tar.xz
    echo "$sum  /tmp/zig.tar.xz" | sha256sum -c -
    $SUDO rm -rf /opt/zig "/opt/zig-$arch-linux-$ZIG"
    $SUDO tar -xJf /tmp/zig.tar.xz -C /opt
    $SUDO mv "/opt/zig-$arch-linux-$ZIG" /opt/zig
    rm -f /tmp/zig.tar.xz
    $SUDO ln -sf /opt/zig/zig /usr/local/bin/zig
fi

# Go, for the eval's language comparison: the current stable release
# from go.dev in /usr/local/go, pinned by version and SHA-256 (from
# go.dev/dl/?mode=json), go and gofmt in /usr/local/bin. apt's golang-go
# (1.22) is too old for golang.org/x/image@latest, and an older go with
# GOTOOLCHAIN=auto downloads a newer toolchain on `go get ...@latest`.
GO=1.27.4
if ! [ -x /usr/local/go/bin/go ] || [ "$(/usr/local/go/bin/go env GOVERSION)" != "go$GO" ]; then
    case "$(uname -m)" in
    aarch64) arch=arm64 sum=3392582988a273a87ab5043ee1b2c9c17a2c3c00580bf9326c47a2e0aaaeac92 ;;
    *) arch=amd64 sum=7226736c2339719cda28fbf3a54d71aa63bcefe376e98cef00034268dab24840 ;;
    esac
    curl -fsSL "https://go.dev/dl/go$GO.linux-$arch.tar.gz" -o /tmp/go.tar.gz
    echo "$sum  /tmp/go.tar.gz" | sha256sum -c -
    $SUDO rm -rf /usr/local/go
    $SUDO tar -xzf /tmp/go.tar.gz -C /usr/local
    rm -f /tmp/go.tar.gz
    $SUDO ln -sf /usr/local/go/bin/go /usr/local/bin/go
    $SUDO ln -sf /usr/local/go/bin/gofmt /usr/local/bin/gofmt
fi

# Node 22 (apt's nodejs is older).
if ! command -v node >/dev/null 2>&1 || ! node --version | grep -q '^v22\.'; then
    curl -fsSL https://deb.nodesource.com/setup_22.x -o /tmp/nodesource.sh
    $SUDO sh /tmp/nodesource.sh
    rm -f /tmp/nodesource.sh
    $SUDO apt-get install -y --no-install-recommends nodejs
fi

# Rust from rustup (Cargo.toml needs edition 2024).
build_user_rust() {
    if [ -z "$SUDO" ] && [ "${SUDO_USER:-root}" != root ]; then
        sudo -H -u "$SUDO_USER" sh -c '
            PATH="$HOME/.cargo/bin:$1"
            export PATH
            shift
            exec "$@"
        ' sh "$PATH" "$@"
    elif ! command -v cargo >/dev/null && [ -x "$HOME/.cargo/bin/cargo" ]; then
        env PATH="$HOME/.cargo/bin:$PATH" "$@"
    else
        "$@"
    fi
}
if ! build_user_rust sh -c 'command -v cargo' >/dev/null; then
    export RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo
    curl -fsSL https://sh.rustup.rs -o /tmp/rustup-init.sh
    $SUDO env RUSTUP_HOME="$RUSTUP_HOME" CARGO_HOME="$CARGO_HOME" \
        sh /tmp/rustup-init.sh -y --profile minimal --component rust-src --no-modify-path
    rm -f /tmp/rustup-init.sh
    for t in cargo rustc rustup; do
        $SUDO ln -sf "$CARGO_HOME/bin/$t" "/usr/local/bin/$t"
    done
elif build_user_rust sh -c 'command -v rustup' >/dev/null; then
    build_user_rust rustup component add rust-src
fi

$SUDO apt-get clean
$SUDO rm -rf /var/lib/apt/lists/*
echo "setup-ubuntu: done"
