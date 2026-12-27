#!/bin/sh
# Downloads the latest release of hello and runs it:
#   curl -fsSL https://raw.githubusercontent.com/BentonEdmondson/hello-release/main/run.sh | sh
# Linux on x86-64 and ARM64 gets a ready-made program. Other systems build it
# from the release's source, which needs Rust.
set -eu

releases=${HELLO_RELEASES:-https://github.com/BentonEdmondson/hello-release/releases/latest/download}

# Everything is in a function so a partial download never runs.
main() {
    dir=$(mktemp -d)
    # What the terminal was like, in case the app is killed before restoring it.
    saved=$( (stty -g </dev/tty) 2>/dev/null) || saved=''
    trap cleanup EXIT
    trap 'exit 130' HUP INT TERM

    case "$(uname -s) $(uname -m)" in
        'Linux x86_64') download hello-x86_64-linux ;;
        'Linux aarch64' | 'Linux arm64') download hello-aarch64-linux ;;
        *) build ;;
    esac
    chmod +x "$dir/hello"

    # stdin is the pipe from curl, so take keyboard input from the terminal.
    "$dir/hello" </dev/tty
}

cleanup() {
    [ -z "$saved" ] || stty "$saved" </dev/tty 2>/dev/null || :
    rm -rf "$dir"
}

# download <release file>: saves it as the program.
download() {
    curl -fsSL -o "$dir/hello" "$releases/$1"
}

build() {
    command -v rustc >/dev/null 2>&1 || {
        echo 'hello has to be built on this system. Install Rust from https://rustup.rs and try again.' >&2
        exit 1
    }
    echo 'Building hello...' >&2
    curl -fsSL -o "$dir/source.tar.gz" "$releases/hello-source.tar.gz"
    tar -xzf "$dir/source.tar.gz" -C "$dir"
    # Cargo.toml holds the version, which the app shows.
    version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$dir/Cargo.toml")
    CARGO_PKG_VERSION=$version rustc --edition 2024 --crate-name hello -C opt-level=3 \
        -o "$dir/hello" "$dir/src/main.rs"
}

main
