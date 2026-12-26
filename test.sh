#!/bin/sh
# Runs all checks. Usage: sh test.sh
set -eu
cd "$(dirname "$0")"

shellcheck hello.sh run.sh test.sh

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
expect '2\nq\n' 'hello dev'
expect 'x\nq\n' 'Unknown choice: x'
expect '' '=== hello dev ==='

# The release workflow replaces this exact line.
grep -qx 'VERSION="dev"' hello.sh
