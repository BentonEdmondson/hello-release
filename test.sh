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

# Games. With HELLO_TEST set, each input line is one tick of a game.
export HELLO_TEST=1
# ticks <count> <keys pressed on each tick>
ticks() {
    awk -v n="$1" -v k="$2" 'BEGIN { for (i = 0; i < n; i++) printf "%s\\n", k }'
}

expect '3\nb\nq\n' 'Tunnel run'
expect '3\nb\nq\n' 'Bye!'
expect '3\nx\nb\nq\n' 'Unknown choice: x'
expect '3\n1\nq\n' 'SNAKE  Score: 0'
expect '3\n2\nq\n' 'SPACE INVADERS  Score: 0  Lives: 3'
expect '3\n3\nq\n' 'BREAKOUT  Score: 0  Lives: 3'
expect '3\n4\nq\n' 'STAR CATCHER  Score: 0  Lives: 3'
expect '3\n5\nq\n' 'TUNNEL RUN  Score: 0'
expect "3\n1\n$(ticks 60 '')\nq\n" 'Game over!'
expect "3\n1\nw\n$(ticks 20 '')\nq\n" 'Game over!'
expect "3\n2\n$(ticks 100 ' ')\nq\n" 'Score: 10'
expect "3\n2\n$(ticks 1500 '')\nq\n" 'Game over!'
expect "3\n3\n$(ticks 100 '')\nq\n" 'Score: 1'
expect "3\n3\n$(ticks 2000 a)\nq\n" 'Game over!'
expect "3\n4\n$(ticks 6000 '')\nq\n" 'Game over!'
expect "3\n5\n$(ticks 20 a)\nq\n" 'Game over!'
unset HELLO_TEST
expect '3\n1\nb\nq\n' 'Games need a terminal.'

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
