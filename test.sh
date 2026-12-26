#!/bin/sh
# Runs all checks. Usage: sh test.sh
set -eu
cd "$(dirname "$0")"
unset NO_COLOR CLICOLOR_FORCE

shellcheck hello.sh run.sh test.sh
version=$(sed -n 's/^VERSION="\(.*\)"$/\1/p' hello.sh)

# expect <input> <text that must appear in the output>
expect() {
    # shellcheck disable=SC2059 # the input contains \n escapes
    out=$(printf "$1" | sh hello.sh)
    case "$out" in
        *"$2"*) echo "ok: $2" ;;
        *) echo "FAIL: expected '$2' in:"; echo "$out"; exit 1 ;;
    esac
}

expect 'q\n' 'Bye!'
expect 'Q\n' 'Bye!'
expect '1\nAda\nq\n' 'Hello, Ada!'
expect '1\n\nq\n' 'Hello, world!'
expect '2\nq\n' "You are running hello $version"
expect 'x\nq\n' 'Unknown choice: x'
expect '' "│  hello $version"
expect '' '╰──────────────────────────────╯'
expect '1\na\\nb\nq\n' 'Hello, a\nb!'

# color <yes|no> <env assignment>...
esc=$(printf '\033')
color() {
    want=$1
    shift
    got=no
    case "$(printf 'q\n' | env "$@" sh hello.sh)" in *"${esc}["*) got=yes ;; esac
    [ "$got" = "$want" ] || { echo "FAIL: color=$got, expected $want with $*"; exit 1; }
    echo "ok: color=$want with $*"
}
color no TERM=xterm
color yes CLICOLOR_FORCE=1
color no CLICOLOR_FORCE=1 NO_COLOR=1
