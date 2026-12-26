#!/bin/sh
# The app.
VERSION="v0.2.0"

# Colors only on a capable terminal. NO_COLOR turns them off, CLICOLOR_FORCE on.
tty=''
[ -t 1 ] && [ "${TERM:-}" != dumb ] && tty=1
bold='' dim='' red='' green='' yellow='' magenta='' cyan='' reset=''
if [ -z "${NO_COLOR:-}" ] && [ -n "${CLICOLOR_FORCE:-}$tty" ]; then
    esc=$(printf '\033')
    bold="${esc}[1m" dim="${esc}[2m" reset="${esc}[0m"
    red="${esc}[31m" green="${esc}[32m" yellow="${esc}[33m"
    magenta="${esc}[35m" cyan="${esc}[36m"
fi

# border <left corner> <right corner>
border() {
    printf '%s%s──────────────────────────────%s%s\n' "$cyan" "$1" "$2" "$reset"
}

# title <style> <ASCII text, at most 26 characters>
title() {
    printf '%s│%s  %s%-26s%s  %s│%s\n' "$cyan" "$reset" "$1" "$2" "$reset" "$cyan" "$reset"
}

# item <key color> <key> <ASCII label, at most 23 characters>
item() {
    printf '%s│%s  %s%s%s  %-23s  %s│%s\n' "$cyan" "$reset" "$bold$1" "$2" "$reset" "$3" "$cyan" "$reset"
}

# Redraws the whole screen on a terminal, with the last result under the menu.
draw() {
    [ -n "$tty" ] && printf '\033[H\033[2J'
    border '╭' '╮'
    title "$bold$magenta" "hello $VERSION"
    border '├' '┤'
    item "$green" 1 'Say hello'
    item "$yellow" 2 'Show version'
    item "$red" q 'Quit'
    border '╰' '╯'
    [ -n "$message" ] && printf '%s\n' "$message"
}

prompt() {
    printf '%s%s%s ' "$bold$cyan" "$1" "$reset"
}

message=''
while :; do
    echo
    draw
    prompt '❯'
    read -r choice || exit 0
    case "$choice" in
        1)
            prompt 'Your name:'
            read -r name || exit 0
            message="$bold${green}Hello, ${name:-world}!$reset"
            ;;
        2) message="${yellow}You are running hello $VERSION$reset" ;;
        q|Q) printf '%s\n' "${dim}Bye!$reset"; exit 0 ;;
        *) message="${red}Unknown choice: $choice$reset" ;;
    esac
done
