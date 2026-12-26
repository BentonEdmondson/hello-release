#!/bin/sh
# Downloads the latest release of hello and runs it:
#   curl -fsSL https://raw.githubusercontent.com/BentonEdmondson/hello-release/main/run.sh | sh
set -eu

# Everything is in a function so a partial download never runs.
main() {
    tmp=$(mktemp)
    trap 'rm -f "$tmp"' EXIT
    trap 'exit 130' INT TERM
    curl -fsSL -o "$tmp" https://github.com/BentonEdmondson/hello-release/releases/latest/download/hello.sh
    # stdin is the pipe from curl, so take keyboard input from the terminal.
    sh "$tmp" </dev/tty
}

main
# protection probe
