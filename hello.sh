#!/bin/sh
# The app. "dev" is replaced with the real version when a release is built.
VERSION="dev"

echo "=== hello $VERSION ==="
while :; do
    echo
    echo "1) Say hello"
    echo "2) Show version"
    echo "q) Quit"
    printf '> '
    read -r choice || exit 0
    case "$choice" in
        1)
            printf 'Your name: '
            read -r name || exit 0
            echo "Hello, ${name:-world}!"
            ;;
        2) echo "hello $VERSION" ;;
        q) echo "Bye!"; exit 0 ;;
        *) echo "Unknown choice: $choice" ;;
    esac
done
# protection probe
