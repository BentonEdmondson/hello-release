#!/bin/sh
# The app.
VERSION="v0.6.0"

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

# Starts a screen: clears the terminal and draws the title box.
header() {
    [ -n "$tty" ] && printf '\033[H\033[2J'
    border '╭' '╮'
    title "$bold$magenta" "$1"
    border '├' '┤'
}

# Ends a screen, with the last result under the menu.
footer() {
    border '╰' '╯'
    [ -n "$message" ] && printf '%s\n' "$message"
}

# Live motion, drawn by a background job while the app waits. It is on only when
# someone is watching. HELLO_STILL turns it off, HELLO_MOTION on.
anim_pid=''

# moving <terminal rows needed>
moving() {
    [ -z "${HELLO_STILL:-}" ] || return 1
    [ -z "${HELLO_MOTION:-}" ] || return 0
    [ -n "$tty" ] && [ -t 0 ] || return 1
    size=$(stty size 2>/dev/null)
    size=${size:-0 0}
    [ "${size% *}" -ge "$1" ] && [ "${size#* }" -ge 34 ]
}

# motion <menu|spin> <ASCII text> [row of the menu's bottom border]
# A menu frame draws over the box, then puts the cursor back where typing happens.
motion() {
    exec env LC_ALL=C awk -v mode="$1" -v text="$2" -v bottom="${3:-0}" -v parent="$$" \
        -v bold="$bold" -v dim="$dim" -v yellow="$yellow" -v magenta="$magenta" \
        -v cyan="$cyan" -v reset="$reset" '
# A border with a comet on it, head cells along. step is -1 to fly leftwards.
function comet(head, step,    i, age, out) {
    for (i = 0; i < 30; i++) {
        age = ((head - i) * step + 60) % 30
        if (age < 2) out = out reset bold yellow "━"
        else if (age < 6) out = out reset magenta "━"
        else out = out reset cyan "─"
    }
    return out reset
}

# The title, with a glint sweeping across it.
function shine(f,    i, at, out) {
    at = f % (length(text) + 12) - 2
    for (i = 1; i <= length(text); i++)
        out = out reset bold (i >= at && i < at + 3 ? yellow : magenta) substr(text, i, 1)
    return out reset
}

BEGIN {
    esc = sprintf("%c", 27)
    split("⠋ ⠙ ⠹ ⠸ ⠼ ⠴ ⠦ ⠧ ⠇ ⠏", spinner, " ")
    for (f = 0; ; f++) {
        if (mode == "spin")
            printf "\r%s%s%s %s%s%s", magenta, spinner[f % 10 + 1], reset, dim, text, reset
        else
            printf "%s7%s[1;2H%s%s[2;4H%s%s[%d;2H%s%s8", esc, esc, comet(f % 30, 1), \
                esc, shine(f), esc, bottom, comet(29 - f % 30, -1), esc
        fflush()
        # Stop if the app is gone.
        if (system("sleep 0.1; kill -0 " parent " 2>/dev/null")) exit
    }
}'
}

# animate <menu items> <title>: brings the menu on screen to life.
animate() {
    moving $(($1 + 7)) || return 0
    motion menu "$2" $(($1 + 4)) &
    anim_pid=$!
}

# Ends any motion, and waits so that nothing is drawn after this.
still() {
    [ -n "$anim_pid" ] || return 0
    # KILL, because a TERM sent just after the job starts can be lost.
    kill -9 "$anim_pid" 2>/dev/null
    wait "$anim_pid" 2>/dev/null
    anim_pid=''
}

# Redraws the main menu.
draw() {
    header "hello $VERSION"
    item "$green" 1 'Say hello'
    item "$yellow" 2 'Show version'
    item "$magenta" 3 'Games'
    item "$cyan" 4 'Hacker News'
    item "$green" 5 'Old OS translator'
    item "$red" q 'Quit'
    footer
}

prompt() {
    printf '%s%s%s ' "$bold$cyan" "$1" "$reset"
}

games_menu() {
    message=''
    while :; do
        echo
        header 'games'
        item "$green" 1 'Snake'
        item "$yellow" 2 'Space invaders'
        item "$magenta" 3 'Breakout 3D'
        item "$cyan" 4 'Star catcher'
        item "$green" 5 'Tunnel run'
        item "$red" b 'Back'
        footer
        prompt '❯'
        animate 6 'games'
        read -r choice || exit 0
        still
        case "$choice" in
            1) play snake ;;
            2) play invaders ;;
            3) breakout ;;
            4) play catcher ;;
            5) play tunnel ;;
            b|B|q|Q) message=''; return ;;
            *) message="${red}Unknown choice: $choice$reset" ;;
        esac
    done
}

# Puts the terminal back the way it was after a game.
stty_saved=''
restore() {
    [ -n "$stty_saved" ] || return 0
    stty "$stty_saved"
    stty_saved=''
    printf '\033[0m\033[?25h'
}
# Where Hacker News downloads go while they are being read.
hn_dir=''
cleanup() {
    still
    restore
    [ -z "$hn_dir" ] || rm -rf "$hn_dir"
    [ -z "$snd_dir" ] || rm -rf "$snd_dir"
}
trap cleanup EXIT
trap 'exit 130' HUP INT TERM

# play <snake|invaders|catcher|tunnel>
# These games are one awk program. Ten times a second it reads the keys pressed
# since the last tick. With HELLO_TEST set, each input line is one tick instead.
play() {
    if [ -z "${HELLO_TEST:-}" ]; then
        if [ -z "$tty" ] || [ ! -t 0 ]; then
            message="${red}Games need a terminal.$reset"
            return
        fi
        stty_saved=$(stty -g)
        stty -icanon -echo min 0 time 0
        printf '\033[?25l\033[H\033[2J'
    fi
    LC_ALL=C awk -v game="$1" -v testing="${HELLO_TEST:-}" -v bold="$bold" -v dim="$dim" \
        -v red="$red" -v green="$green" -v yellow="$yellow" -v magenta="$magenta" \
        -v cyan="$cyan" -v reset="$reset" '
BEGIN {
    W = 30; H = 15
    if (testing) srand(1); else srand()
    score = 0; lives = 0; over = 0; t = 0
    for (i = 0; i < W; i++) bar = bar "─"
    if (game == "snake") snake_init()
    else if (game == "invaders") invaders_init()
    else if (game == "catcher") catcher_init()
    else tunnel_init()
    draw()
    while (read_keys()) {
        quit = 0
        n = length(keys)
        for (i = 1; i <= n; i++) {
            k = substr(keys, i, 1)
            if (k == "q") quit = 1
            else if (!over) press(k)
        }
        if (quit) break
        if (!over) { t++; step(); draw() }
    }
}

function read_keys(    cmd, line) {
    if (testing) {
        if ((getline keys) <= 0) return 0
    } else {
        cmd = "sleep 0.1; dd bs=64 count=1 2>/dev/null"
        keys = ""
        while ((cmd | getline line) > 0) keys = keys line
        close(cmd)
    }
    # Arrow keys act like WASD.
    gsub(/\033(\[|O)A/, "w", keys)
    gsub(/\033(\[|O)B/, "s", keys)
    gsub(/\033(\[|O)C/, "d", keys)
    gsub(/\033(\[|O)D/, "a", keys)
    keys = tolower(keys)
    return 1
}

function press(k) {
    if (game == "snake") snake_press(k)
    else if (game == "invaders") invaders_press(k)
    else if (game == "catcher") catcher_press(k)
    else tunnel_press(k)
}

function step() {
    if (game == "snake") snake_step()
    else if (game == "invaders") invaders_step()
    else if (game == "catcher") catcher_step()
    else tunnel_step()
}

function put(x, y, ch, color) {
    cell[x, y] = color ch reset
}

function draw(    x, y, out, eol, name, help) {
    split("", cell)
    if (game == "snake") { snake_draw(); name = "SNAKE"; help = "arrows/WASD turn" }
    else if (game == "invaders") { invaders_draw(); name = "SPACE INVADERS"; help = "left/right move, space fire" }
    else if (game == "catcher") { catcher_draw(); name = "STAR CATCHER"; help = "catch *, dodge @" }
    else { tunnel_draw(); name = "TUNNEL RUN"; help = "left/right steer" }
    eol = testing ? "\n" : "\033[K\n"
    out = testing ? "" : "\033[H"
    out = out bold magenta name reset "  Score: " score
    if (lives) out = out "  Lives: " lives
    out = out eol cyan "╭" bar "╮" reset eol
    for (y = 0; y < H; y++) {
        out = out cyan "│" reset
        for (x = 0; x < W; x++) out = out (((x, y) in cell) ? cell[x, y] : " ")
        out = out cyan "│" reset eol
    }
    out = out cyan "╰" bar "╯" reset eol
    if (over) out = out bold red "Game over!" reset " Press q to go back." eol
    else out = out dim help ", q quit" reset eol
    printf "%s", out
    fflush()
}

function lose_life() {
    if (--lives <= 0) { lives = 0; over = 1 }
}

# Snake: eat the food, avoid the walls and yourself.
function snake_init(    i) {
    for (i = 1; i <= 3; i++) { sx[i] = 11 + i; sy[i] = 7; body[11 + i, 7] = 1 }
    tail = 1; head = 3; vx = 1; vy = 0; turns = ""
    snake_food()
}
function snake_food() {
    if (head - tail + 1 >= W * H) { over = 1; return }
    do { fx = int(rand() * W); fy = int(rand() * H) } while ((fx, fy) in body)
}
function snake_press(k) {
    if (index("wasd", k) && length(turns) < 2) turns = turns k
}
function snake_step(    k, nx, ny, grow) {
    if (t % 2) return
    while (turns != "") {
        k = substr(turns, 1, 1)
        turns = substr(turns, 2)
        if (k == "w" && vy == 0) { vx = 0; vy = -1; break }
        if (k == "s" && vy == 0) { vx = 0; vy = 1; break }
        if (k == "a" && vx == 0) { vx = -1; vy = 0; break }
        if (k == "d" && vx == 0) { vx = 1; vy = 0; break }
    }
    nx = sx[head] + vx; ny = sy[head] + vy
    if (nx < 0 || nx >= W || ny < 0 || ny >= H) { over = 1; return }
    grow = (nx == fx && ny == fy)
    if (!grow) { delete body[sx[tail], sy[tail]]; delete sx[tail]; delete sy[tail]; tail++ }
    if ((nx, ny) in body) { over = 1; return }
    head++; sx[head] = nx; sy[head] = ny; body[nx, ny] = 1
    if (grow) { score++; snake_food() }
}
function snake_draw(    i) {
    put(fx, fy, "*", red)
    for (i = tail; i <= head; i++) put(sx[i], sy[i], i == head ? "@" : "o", green)
}

# Space invaders: shoot the aliens before they land.
function invaders_init() {
    lives = 3; px = 14; shot = 0; nbombs = 0
    invaders_wave()
}
function invaders_wave(    c, r) {
    for (c = 0; c < 7; c++) for (r = 0; r < 3; r++) alien[c, r] = 1
    left = 21; ax = 5; ay = 1; adir = 1; shot = 0
}
function invaders_press(k) {
    if (k == "a" && px > 0) px--
    if (k == "d" && px < W - 1) px++
    if (k == " " && !shot) { shot = 1; bx = px; by = H - 1 }
}
function invaders_hit(    c, r) {
    if (!shot || bx < ax || (bx - ax) % 3) return
    c = (bx - ax) / 3; r = by - ay
    if ((c, r) in alien) { delete alien[c, r]; left--; score += 10; shot = 0 }
}
function invaders_step(    c, r, i, n, pick) {
    if (shot) {
        invaders_hit()
        if (shot) { by--; if (by < 0) shot = 0; invaders_hit() }
    }
    if (t % (2 + int(left / 3)) == 0) {
        if (ax + adir < 0 || ax + adir > W - 19) { adir = -adir; ay++ }
        else ax += adir
        invaders_hit()
    }
    if (t % 2 == 0) {
        for (i in bomb_x) {
            if (++bomb_y[i] == H - 1 && bomb_x[i] == px) lose_life()
            if (bomb_y[i] >= H - 1) { delete bomb_x[i]; delete bomb_y[i]; nbombs-- }
        }
    }
    if (left && nbombs < 3 && rand() < 0.08) {
        pick = int(rand() * left)
        n = 0
        for (c = 0; c < 7; c++) for (r = 0; r < 3; r++)
            if ((c, r) in alien && n++ == pick) { bomb_x[t] = ax + c * 3; bomb_y[t] = ay + r; nbombs++ }
    }
    for (c = 0; c < 7; c++) for (r = 0; r < 3; r++)
        if ((c, r) in alien && ay + r >= H - 1) over = 1
    if (!left) invaders_wave()
}
function invaders_draw(    c, r, i) {
    for (c = 0; c < 7; c++) for (r = 0; r < 3; r++)
        if ((c, r) in alien) put(ax + c * 3, ay + r, "W", green)
    for (i in bomb_x) put(bomb_x[i], bomb_y[i], "!", red)
    if (shot && by < H - 1) put(bx, by, "|", yellow)
    put(px, H - 1, "A", cyan)
}

# Star catcher: catch the stars, dodge the bombs.
function catcher_init() {
    lives = 3; px = 13; falls = 0
}
function catcher_press(k) {
    if (k == "a" && px > 0) px--
    if (k == "d" && px < W - 3) px++
}
function catcher_step(    i) {
    if (t % (score < 15 ? 3 : 2)) return
    for (i in item_x) {
        if (++item_y[i] < H - 1) continue
        if (item_x[i] >= px && item_x[i] < px + 3) {
            if (item_bomb[i]) lose_life(); else score++
        }
        delete item_x[i]; delete item_y[i]; delete item_bomb[i]
    }
    if (falls++ % 4 == 0) {
        item_x[t] = int(rand() * W); item_y[t] = 0; item_bomb[t] = rand() < 0.3
    }
}
function catcher_draw(    i) {
    for (i in item_x) put(item_x[i], item_y[i], item_bomb[i] ? "@" : "*", item_bomb[i] ? red : yellow)
    put(px, H - 1, "\\", cyan); put(px + 1, H - 1, "_", cyan); put(px + 2, H - 1, "/", cyan)
}

# Tunnel run: stay between the walls as the tunnel winds and narrows.
function tunnel_init(    y) {
    for (y = 0; y < H; y++) { wall[y] = 8; gap[y] = 14 }
    px = 15
}
function tunnel_press(k) {
    if (k == "a" && px > 0) px--
    if (k == "d" && px < W - 1) px++
}
function tunnel_step(    y, w, x) {
    if (t % 2 == 0) {
        for (y = H - 1; y > 0; y--) { wall[y] = wall[y - 1]; gap[y] = gap[y - 1] }
        w = 14 - int(score / 30)
        if (w < 6) w = 6
        x = wall[0] + int(rand() * 3) - 1
        if (x < 1) x = 1
        if (x > W - w - 1) x = W - w - 1
        wall[0] = x; gap[0] = w
        score++
    }
    if (px < wall[H - 3] || px >= wall[H - 3] + gap[H - 3]) over = 1
}
function tunnel_draw(    x, y) {
    for (y = 0; y < H; y++) for (x = 0; x < W; x++)
        if (x < wall[y] || x >= wall[y] + gap[y]) put(x, y, "#", magenta)
    put(px, H - 3, over ? "X" : "A", over ? red : cyan)
}
'
    restore
    message=''
}

# Breakout 3D has its own awk program. It draws the table in perspective into a
# picture two pixels per character cell, and sends only the cells that changed.

# Where the sound effects are while the game runs.
snd_dir=''

# Prints "<name> <printf escapes>" lines, one 8-bit mono WAV file each.
breakout_wavs() {
    LC_ALL=C awk '
function byte(n) { wav = wav sprintf("\\%03o", n) }
function text(s,    i) { for (i = 1; i <= length(s); i++) byte(code[substr(s, i, 1)]) }
function le(n, size,    i) { for (i = 0; i < size; i++) { byte(n % 256); n = int(n / 256) } }

# A square wave through the notes, sliding by slide, mixed with noise, fading out.
function sound(name, notes, secs, slide, noise,    f, nn, n, i, j, hz, phase, v, vol) {
    nn = split(notes, f, " ")
    n = int(secs * 8000)
    wav = ""
    text("RIFF"); le(36 + n, 4); text("WAVEfmt "); le(16, 4); le(1, 2); le(1, 2)
    le(8000, 4); le(8000, 4); le(1, 2); le(8, 2); text("data"); le(n, 4)
    for (i = 0; i < n; i++) {
        j = int(i * nn / n)
        hz = f[j + 1] * (1 + slide * i / n)
        phase += hz / 8000
        v = (phase - int(phase) < 0.5) ? 1 : -1
        v = v * (1 - noise) + (rand() * 2 - 1) * noise
        vol = 48 * (1 - i / n)
        byte(int(128 + v * vol))
    }
    print name, wav
}

BEGIN {
    srand(7)
    for (i = 32; i < 127; i++) code[sprintf("%c", i)] = i
    sound("wall", "220", 0.05, -0.2, 0)
    sound("paddle", "330 440", 0.08, 0, 0)
    sound("brick", "660 990", 0.09, 0, 0.25)
    sound("armor", "1500 1100", 0.07, 0, 0.1)
    sound("steel", "1900", 0.05, 0, 0.4)
    sound("lose", "440 330 220 110", 0.45, -0.3, 0.1)
    sound("level", "523 659 784 1047", 0.45, 0, 0)
    sound("win", "523 659 784 1047 784 1047 1319 1568", 0.9, 0, 0)
    sound("over", "392 311 262 196", 0.8, -0.1, 0.05)
}'
}

# Picks a sound player and writes the sounds. With no player, the bell is used.
breakout_sound() {
    player=${HELLO_PLAYER:-}
    if [ -z "$player" ] && [ -z "${HELLO_TEST:-}" ]; then
        if command -v afplay >/dev/null 2>&1; then player=afplay
        elif command -v paplay >/dev/null 2>&1; then player=paplay
        elif command -v pw-play >/dev/null 2>&1; then player=pw-play
        elif command -v aplay >/dev/null 2>&1; then player='aplay -q'
        fi
    fi
    [ -n "$player" ] && [ -z "${HELLO_MUTE:-}" ] || return 0
    snd_dir=$(mktemp -d) || { player=''; return 0; }
    breakout_wavs | while read -r name bytes; do
        # shellcheck disable=SC2059 # the bytes are printf escapes
        printf "$bytes" >"$snd_dir/$name.wav"
    done
}

breakout() {
    if [ -z "${HELLO_TEST:-}" ]; then
        if [ -z "$tty" ] || [ ! -t 0 ]; then
            message="${red}Games need a terminal.$reset"
            return
        fi
        size=$(stty size 2>/dev/null)
    else
        size=${HELLO_SIZE:-}
    fi
    size=${size:-24 80}
    rows=${size% *} cols=${size#* }
    # Some terminals do not say how big they are.
    [ "$rows" -gt 0 ] && [ "$cols" -gt 0 ] || { rows=24 cols=80; }
    if [ "$cols" -lt 64 ] || [ "$rows" -lt 22 ]; then
        message="${red}Breakout 3D needs a 64x22 window.$reset"
        return
    fi
    breakout_sound
    if [ -z "${HELLO_TEST:-}" ]; then
        stty_saved=$(stty -g)
        stty -icanon -echo min 0 time 0
        printf '\033[?25l\033[H\033[2J'
    fi
    HELLO_SND=$snd_dir LC_ALL=C awk -v testing="${HELLO_TEST:-}" -v cols="$cols" -v rows="$rows" \
        -v color="${reset:+1}" -v player="${player:-}" -v muted="${HELLO_MUTE:+1}" \
        -v calm="${HELLO_STILL:+1}" -v start="${HELLO_LEVEL:-1}" -v auto="${HELLO_AUTO:-}" '
# World: x runs 0..40 across the table, z from 0 (near) to FZ (far), y is up.
BEGIN {
    if (testing) srand(1); else srand()
    FZ = 46; HW = 4; D0 = 50
    VW = cols > 100 ? 100 : cols
    VR = rows - 2
    if (VR > int(VW * 0.34)) VR = int(VW * 0.34)
    VH = VR * 2
    left = int((cols - VW) / 2)
    near = 0.9 * VW / 40
    FL = near * D0
    ynear = VH - 2; yfar = VH * 0.12
    CH = (ynear - yfar) / (near - FL / (FZ + D0))
    HY = ynear - CH * near

    palette()
    backdrop()
    levels()
    score = 0; lives = 3; over = 0; t = 0; pad = 20; target = 20
    level = int(start)
    if (level < 1 || level > nlevels) level = 1
    load_level()
    draw()
    while (read_keys()) {
        quit = 0
        n = length(keys)
        for (i = 1; i <= n; i++) {
            k = substr(keys, i, 1)
            if (k == "q") quit = 1
            else press(k)
        }
        if (quit) break
        t++
        was = over " " level
        if (!over) step()
        effects()
        # Tests only look at the first frame, new levels, the end and the last one.
        if (!testing || over " " level != was) draw()
    }
    if (testing) draw()
    if (color) printf "\033[0m"
}

function read_keys(    cmd, line) {
    if (testing) {
        if ((getline keys) <= 0) return 0
    } else {
        cmd = "sleep 0.05; dd bs=64 count=1 2>/dev/null"
        keys = ""
        while ((cmd | getline line) > 0) keys = keys line
        close(cmd)
    }
    gsub(/\033(\[|O)C/, "d", keys)
    gsub(/\033(\[|O)D/, "a", keys)
    gsub(/\033(\[|O)[AB]/, "", keys)
    keys = tolower(keys)
    return 1
}

function press(k) {
    if (k == "m") muted = !muted
    if (over) return
    # Turning around forgets the rest of the old move.
    if (k == "a") target = (target > pad ? pad : target) - 4
    if (k == "d") target = (target < pad ? pad : target) + 4
    if (target < HW) target = HW
    if (target > 40 - HW) target = 40 - HW
    if (k == " " && hold) launch()
}

# ---------------------------------------------------------------- game

function level_row(n, s) { layout[n, ++depth[n]] = s }

function level_name(s) { names[++nlevels] = s }

# Rows are listed far to near. Letters are colors, S takes two hits, G three,
# and # is steel that never breaks.
function levels(    n) {
    level_name("NEON GATE"); n = nlevels
    level_row(n, "mmmmmmmm"); level_row(n, "bbbbbbbb"); level_row(n, "gggggggg"); level_row(n, "yyyyyyyy")
    level_name("PYRAMID"); n = nlevels
    level_row(n, "...SS..."); level_row(n, "..rrrr.."); level_row(n, ".oooooo."); level_row(n, "yyyyyyyy")
    level_name("CHECKERS"); n = nlevels
    level_row(n, "m.m.m.m."); level_row(n, ".b.b.b.b"); level_row(n, "g.g.g.g."); level_row(n, ".y.y.y.y"); level_row(n, "r.r.r.r.")
    level_name("FORTRESS"); n = nlevels
    level_row(n, "SSSSSSSS"); level_row(n, "bbbbbbbb"); level_row(n, "bbGGGGbb"); level_row(n, "........"); level_row(n, "#..##..#")
    level_name("THE CORE"); n = nlevels
    level_row(n, "SSSSSSSS"); level_row(n, "rrrrrrrr"); level_row(n, "#mmGGmm#"); level_row(n, "#mGGGGm#"); level_row(n, "#oooooo#"); level_row(n, ".#....#.")
}

function load_level(    r, c, ch) {
    split("", kind); split("", hp); split("", flash)
    bricks = 0
    for (r = 1; r <= depth[level]; r++)
        for (c = 0; c < 8; c++) {
            ch = substr(layout[level, r], c + 1, 1)
            if (ch == ".") continue
            kind[c, r] = ch
            hp[c, r] = ch == "G" ? 3 : ch == "S" ? 2 : 1
            if (ch != "#") bricks++
        }
    dirty = 1
    banner = 40
    serve()
}

function serve() {
    hold = 40; bx = pad; bz = 4; vx = 0; vz = 0
    split("", trail_x); split("", trail_z)
}

# Sets the ball moving away at angle a, at most 1.1 either side of straight. Some
# awks are built without sin and cos, so these are their first few terms.
function aim_ball(a) {
    vx = pace * a * (1 - a * a / 6 + a * a * a * a / 120)
    vz = pace * (1 - a * a / 2 + a * a * a * a / 24)
}

function launch(    a) {
    pace = 0.95 + 0.1 * level
    a = (0.2 + rand() * 0.4) * (rand() < 0.5 ? -1 : 1)
    aim_ball(a)
    hold = 0; banner = 0
    sfx("paddle")
}

# The near edge of row r.
function row_z(r) { return 20 + (6 - r) * 4 }

# The row and column of the brick at a point go in hit_c and hit_r.
function brick_at(x, z) {
    if (z < 20 || z >= 20 + 6 * 4) return 0
    hit_c = int(x / 5)
    hit_r = 6 - int((z - 20) / 4)
    return (hit_c, hit_r) in kind
}

function strike(c, r) {
    dirty = 1
    flash[c, r] = 3
    if (kind[c, r] == "#") { sfx("steel"); return }
    if (--hp[c, r] > 0) { score += 5; sfx("armor"); burst(c, r, 4); return }
    burst(c, r, 14)
    delete kind[c, r]; delete hp[c, r]; delete flash[c, r]
    score += 10; bricks--
    shake = 2
    sfx("brick")
}

function step(    i, n, s, nx, nz, off) {
    # The test player keeps the paddle under the ball, a little off center.
    if (auto) { if (t % 50 == 0) aim = rand() * 8 - 4; target = pad = clamp(bx + aim, HW, 40 - HW) }
    pad += clamp(target - pad, -2.5, 2.5)
    if (hold) {
        bx = pad
        if (--hold == 0) launch()
        return
    }
    for (i = 5; i > 1; i--) if ((i - 1) in trail_x) { trail_x[i] = trail_x[i - 1]; trail_z[i] = trail_z[i - 1] }
    trail_x[1] = bx; trail_z[1] = bz

    n = int(pace / 0.4) + 1
    for (s = 0; s < n; s++) {
        nx = bx + vx / n
        if (nx < 0.6 || nx > 39.4) { vx = -vx; sfx("wall") }
        else if (brick_at(nx, bz)) { strike(hit_c, hit_r); vx = -vx }
        else bx = nx

        nz = bz + vz / n
        if (nz > FZ - 0.6) { vz = -vz; sfx("wall") }
        else if (brick_at(bx, nz)) { strike(hit_c, hit_r); vz = -vz }
        else if (vz < 0 && nz <= 3.4 && nz >= 1.5 && bx >= pad - HW - 0.8 && bx <= pad + HW + 0.8) {
            # Where it lands on the paddle decides where it goes.
            off = clamp((bx - pad) / (HW + 0.8), -1, 1)
            aim_ball(off * 1.1)
            glow = 4
            sfx("paddle")
        } else bz = nz

        if (bz < -1) {
            shake = 8
            if (--lives <= 0) { lives = 0; over = 1; sfx("over") }
            else { sfx("lose"); serve() }
            return
        }
        if (!bricks) {
            if (level == nlevels) { over = 2; sfx("win") }
            else { level++; sfx("level"); load_level() }
            return
        }
    }
}

function clamp(v, lo, hi) { return v < lo ? lo : v > hi ? hi : v }

# Debris that flies out of a brick.
function burst(c, r, n,    i, p, ch) {
    ch = kind[c, r]
    for (i = 0; i < n; i++) {
        p = spark++ % 60
        qx[p] = c * 5 + rand() * 5; qy[p] = 2 + rand() * 2; qz[p] = row_z(r) + rand() * 2.8
        ux[p] = rand() * 1.6 - 0.8; uy[p] = 0.4 + rand(); uz[p] = rand() * 1.6 - 1
        life[p] = 8 + int(rand() * 10)
        tint[p] = i % 4 ? top[ch] : white
    }
}

function effects(    p, key) {
    for (p in life) {
        qx[p] += ux[p]; qy[p] += uy[p]; qz[p] += uz[p]; uy[p] -= 0.16
        if (qy[p] < 0) { qy[p] = 0; uy[p] = -uy[p] / 2 }
        if (--life[p] <= 0) delete life[p]
    }
    for (key in flash) if (--flash[key] <= 0) { delete flash[key]; dirty = 1 }
    if (shake) shake--
    if (glow) glow--
    if (banner) banner--
}

function sfx(name) {
    if (muted) return
    if (player != "") {
        # One bounce sound per tick is enough.
        if ((name == "wall" || name == "paddle") && sounded == t) return
        sounded = t
        system(player " \"$HELLO_SND\"/" name ".wav >/dev/null 2>&1 </dev/null &")
    } else if (!testing && name != "wall" && name != "paddle" && name != "steel") {
        printf "\a"
    }
}

# ---------------------------------------------------------------- picture

# A color from levels 0..5 of red, green and blue, and its character without color.
function rgb(r, g, b, ch) {
    ncolors++
    ansi[ncolors] = 16 + 36 * r + 6 * g + b
    glyph[ncolors] = ch
    return ncolors
}

function gray(n, ch) {
    ncolors++
    ansi[ncolors] = 232 + n
    glyph[ncolors] = ch
    return ncolors
}

function material(ch, t1, f1, s1) {
    top[ch] = t1; front[ch] = f1; side[ch] = s1
}

function palette() {
    white = rgb(5, 5, 5, "O")
    ball_mid = rgb(4, 4, 5, "O")
    ball_dark = rgb(2, 2, 4, "O")
    trail[1] = rgb(3, 4, 5, "o"); trail[2] = rgb(1, 3, 5, ".")
    trail[3] = rgb(1, 2, 4, "."); trail[4] = rgb(0, 1, 3, "."); trail[5] = rgb(0, 0, 2, ".")
    shadow = gray(0, " ")

    material("r", rgb(5, 2, 2, "#"), rgb(4, 0, 0, "%"), rgb(2, 0, 0, ":"))
    material("o", rgb(5, 4, 1, "#"), rgb(5, 2, 0, "%"), rgb(3, 1, 0, ":"))
    material("y", rgb(5, 5, 2, "#"), rgb(4, 4, 0, "%"), rgb(2, 2, 0, ":"))
    material("g", rgb(2, 5, 2, "#"), rgb(0, 4, 0, "%"), rgb(0, 2, 0, ":"))
    material("b", rgb(2, 4, 5, "#"), rgb(0, 2, 5, "%"), rgb(0, 1, 3, ":"))
    material("m", rgb(5, 2, 5, "#"), rgb(4, 0, 4, "%"), rgb(2, 0, 2, ":"))
    material("S", gray(22, "#"), gray(17, "%"), gray(11, ":"))
    material("G", rgb(5, 5, 3, "#"), rgb(4, 3, 0, "%"), rgb(2, 1, 0, ":"))
    material("#", gray(13, "X"), gray(8, "X"), gray(5, "x"))
    material("wall", rgb(1, 4, 5, "|"), rgb(0, 2, 3, "|"), rgb(0, 1, 2, "|"))
    material("pad", rgb(3, 5, 5, "="), rgb(0, 4, 5, "="), rgb(0, 2, 3, "="))
    material("hot", white, rgb(3, 5, 5, "="), rgb(1, 4, 5, "="))
    crack = gray(3, " ")
    star = gray(20, "."); dimstar = gray(12, " ")
    floor1 = gray(1, " "); floor2 = gray(2, " "); floor3 = gray(3, " ")
    grid1 = rgb(1, 0, 2, " "); grid2 = rgb(2, 0, 3, " ")
    sky[0] = gray(0, " "); sky[1] = rgb(0, 0, 1, " "); sky[2] = rgb(1, 0, 1, " ")
    sky[3] = rgb(2, 0, 2, " "); sky[4] = rgb(3, 0, 2, " ")
}

# The sky and the floor never move, so they are worked out once.
function backdrop(    i, j, s, x, z, c, horizon) {
    horizon = HY + CH * FL / (FZ + D0)
    for (j = 0; j < VH; j++)
        for (i = 0; i < VW; i++) {
            c = sky[int(clamp(j / horizon, 0, 0.99) * 5)]
            if (j + 0.5 >= horizon) {
                # Dark ground around the table, with neon lines running away.
                c = sky[0]
                if (j % 6 == 0) c = sky[1]
                s = (j + 0.5 - HY) / CH
                z = FL / s - D0
                x = (i + 0.5 - VW / 2) / s + 20
                if (x >= 0 && x <= 40 && z >= 0) {
                    c = z > 30 ? floor1 : z > 14 ? floor2 : floor3
                    if (z % 8 < 0.9 / s || (x + 0.5 / s) % 10 < 1 / s) c = z > 20 ? grid1 : grid2
                }
            }
            back[j * VW + i] = c
        }
}

function scale(z) { return FL / (z + D0) }
function sx(x, z) { return VW / 2 + (x - 20) * scale(z) }
function sy(y, z) { return HY + (CH - y) * scale(z) }

function dot(i, j, c) {
    if (i >= 0 && i < VW && j >= 0 && j < VH) fb[j * VW + i] = c
}

# A quad with level top and bottom edges.
function flat(y0, y1, l0, r0, l1, r1, c,    j, i, f, a, b) {
    for (j = int(y0 + 0.5); j + 0.5 < y1; j++) {
        f = (j + 0.5 - y0) / (y1 - y0)
        a = l0 + (l1 - l0) * f; b = r0 + (r1 - r0) * f
        for (i = int(a + 0.5); i + 0.5 < b; i++) dot(i, j, c)
    }
}

# A quad with upright left and right edges.
function upright(x0, x1, t0, b0, t1, b1, c,    i, j, f, a, b) {
    for (i = int(x0 + 0.5); i + 0.5 < x1; i++) {
        f = (i + 0.5 - x0) / (x1 - x0)
        a = t0 + (t1 - t0) * f; b = b0 + (b1 - b0) * f
        for (j = int(a + 0.5); j + 0.5 < b; j++) dot(i, j, c)
    }
}

# A block standing on the table. The camera sees its top, front and inner side.
function box(x0, x1, z0, z1, h, ct, cf, cs,    l, r, y) {
    if (x1 < 20) upright(sx(x1, z0), sx(x1, z1), sy(h, z0), sy(0, z0), sy(h, z1), sy(0, z1), cs)
    if (x0 > 20) upright(sx(x0, z1), sx(x0, z0), sy(h, z1), sy(0, z1), sy(h, z0), sy(0, z0), cs)
    flat(sy(h, z1), sy(h, z0), sx(x0, z1), sx(x1, z1), sx(x0, z0), sx(x1, z0), ct)
    l = sx(x0, z0); r = sx(x1, z0); y = sy(h, z0)
    flat(y, sy(0, z0), l, r, l, r, cf)
}

function brick(c, r,    ch, x0, z0, ct, cf, l, y) {
    if (!((c, r) in kind)) return
    ch = kind[c, r]
    x0 = c * 5 + 0.4; z0 = row_z(r)
    ct = top[ch]; cf = front[ch]
    if ((c, r) in flash) { ct = white; cf = top[ch] }
    box(x0, x0 + 4.2, z0, z0 + 2.8, 2, ct, cf, side[ch])
    # A dark edge keeps neighbors apart.
    l = sx(x0, z0); y = sy(2, z0)
    flat(y, sy(0, z0), l, l + 1, l, l + 1, crack)
    flat(sy(2, z0 + 2.8), y, sx(x0, z0 + 2.8), sx(x0, z0 + 2.8) + 1, l, l + 1, side[ch])
    # Damaged armor shows cracks.
    if ((ch == "S" && hp[c, r] < 2) || (ch == "G" && hp[c, r] < 3)) {
        dot(int(sx(x0 + 1.4, z0)), int(sy(1.6, z0)), crack)
        dot(int(sx(x0 + 2.2, z0)), int(sy(0.8, z0)), crack)
        if (hp[c, r] < 2) dot(int(sx(x0 + 3.2, z0)), int(sy(1.6, z0)), crack)
    }
}

# Everything that only changes when a brick does: far things first, and in each
# row the outside before the middle, so that nearer blocks cover farther ones.
function build(    i, r, c, N) {
    N = VW * VH
    for (i = 0; i < N; i++) scene[i] = fb[i] = back[i]
    box(-1.6, 41.6, FZ, FZ + 1.5, 3, top["wall"], front["wall"], side["wall"])
    box(-1.6, 0, 0, FZ, 2, top["wall"], front["wall"], side["wall"])
    box(40, 41.6, 0, FZ, 2, top["wall"], front["wall"], side["wall"])
    for (r = 1; r <= 6; r++)
        for (c = 0; c < 4; c++) { brick(c, r); brick(7 - c, r) }
    for (i = 0; i < N; i++) scene[i] = fb[i]
    dirty = 0
}

# A lit sphere, or its shadow when flat.
function ball(x, y, z,    i, j, cx, cy, r, dx, dy, c) {
    r = 1.2 * scale(z)
    cx = sx(x, z); cy = sy(y, z)
    for (j = int(cy - r); j <= cy + r; j++)
        for (i = int(cx - r); i <= cx + r; i++) {
            dx = (i + 0.5 - cx) / r; dy = (j + 0.5 - cy) / r
            if (dx * dx + dy * dy > 1) continue
            c = dx + dy > 0.6 ? ball_dark : dx + dy > -0.4 ? ball_mid : white
            dot(i, j, c)
        }
    dot(int(cx), int(cy), white)
}

function paint(    i, p, N, m, cx, cy, w) {
    if (dirty) build()
    N = VW * VH
    for (i = 0; i < N; i++) fb[i] = scene[i]
    # Twinkling stars.
    if (!calm) for (i = 0; i < 3; i++) dot((int(t / 6) * 37 + i * 29) % VW, (int(t / 6) * 3 + i * 2) % int(VH / 10 + 1), star)

    cx = sx(bx, bz); cy = sy(0, bz); w = 1.1 * scale(bz)
    flat(cy - 1, cy + 1, cx - w, cx + w, cx - w, cx + w, shadow)
    for (i = 5; i >= 1; i--)
        if (i in trail_x) dot(int(sx(trail_x[i], trail_z[i])), int(sy(1.4, trail_z[i])), trail[i])

    m = glow ? "hot" : "pad"
    # A ball that has passed the paddle is drawn in front of it.
    if (bz >= 2) ball(bx, 1.4, bz)
    box(pad - HW, pad + HW, 0.8, 2.8, 2, top[m], front[m], side[m])
    if (bz < 2) ball(bx, 1.4, bz)

    for (p in life) dot(int(sx(qx[p], qz[p])), int(sy(qy[p], qz[p])), tint[p])
}

# Text laid over the middle of the picture.
function label(row, s,    i, at) {
    s = " " s " "
    at = int((VW - length(s)) / 2)
    for (i = 1; i <= length(s); i++) over_text[row * VW + at + i - 1] = substr(s, i, 1)
}

function draw(    i, j, c, a, b, key, ch, sgr, last, out, line, ox, next_i, hud) {
    paint()
    split("", over_text)
    if (over == 1) { label(int(VR / 2) - 1, "G A M E   O V E R"); label(int(VR / 2) + 1, "final score " score) }
    else if (over == 2) { label(int(VR / 2) - 1, "Y O U   W I N !"); label(int(VR / 2) + 1, "final score " score) }
    else if (banner) { label(int(VR / 2), "LEVEL " level " - " names[level]); label(int(VR / 2) + 2, "space to launch") }
    ox = (shake && !calm) ? (shake % 2 ? 1 : -1) : 0

    hud = "BREAKOUT 3D  Score: " score "  Lives: " lives "  Level " level "/" nlevels "  " names[level]
    if (color) hud = "\033[0;1;35m" hud "\033[0m"
    out = testing ? hud "\n" : "\033[H" hud "\033[K"

    for (j = 0; j < VR; j++) {
        last = ""; next_i = -1
        for (i = 0; i < VW; i++) {
            c = j * VW + i
            a = 2 * c - i + (i + ox < 0 || i + ox >= VW ? 0 : ox)
            b = a + VW
            a = fb[a]; b = fb[b]
            if (c in over_text) { key = "T" over_text[c]; ch = over_text[c]; sgr = "0;1;97" }
            else {
                key = a " " b
                if (!color) { ch = glyph[b] == " " ? glyph[a] : glyph[b]; sgr = "" }
                else if (a == b) { ch = " "; sgr = "0;48;5;" ansi[a] }
                else { ch = "▀"; sgr = "0;38;5;" ansi[a] ";48;5;" ansi[b] }
            }
            if (!testing) {
                if (shown[c] == key) continue
                shown[c] = key
                if (i != next_i) out = out "\033[" (j + 2) ";" (left + i + 1) "H"
                next_i = i + 1
            }
            if (color && sgr != last) { out = out "\033[" sgr "m"; last = sgr }
            out = out ch
        }
        if (color) out = out "\033[0m"
        if (testing) out = out "\n"
    }

    line = over == 1 ? "Game over! Press q to go back." : over == 2 ? "You win! Press q to go back." : \
        "left/right or A/D move, space launch, m " (muted ? "unmute" : "mute") ", q quit"
    if (testing) out = out line "\n"
    else out = out "\033[" (VR + 2) ";1H" line "\033[K"
    printf "%s", out
    fflush()
}
'
    restore
    [ -z "$snd_dir" ] || rm -rf "$snd_dir"
    snd_dir=''
    message=''
}

# Hacker News, from its official API. HELLO_HN_API points the tests elsewhere.
hn_api=${HELLO_HN_API:-https://hacker-news.firebaseio.com/v0}

# hn_get <name> <API path>: downloads to $hn_dir/<name>.
hn_get() {
    curl -fsS --max-time 10 -o "$hn_dir/$1" "$hn_api/$2" 2>/dev/null
}

# hn_parse <kids|story|comment> <file>
# Reads one item from the API. kids lists its comment ids, best first. story and
# comment print it as text, with anything that could control the terminal removed.
hn_parse() {
    [ -f "$2" ] || return 0
    LC_ALL=C awk -v mode="$1" -v bold="$bold" -v dim="$dim" -v yellow="$yellow" -v reset="$reset" '
{ json = json $0 " " }

END {
    parse()
    if (mode == "kids") {
        n = split(value["kids"], ids, /[^0-9]+/)
        for (i = 1; i <= n; i++) if (ids[i] != "") print ids[i]
    } else if (("deleted" in value) || ("dead" in value)) {
        exit
    } else if (mode == "story" && ("title" in value)) {
        print bold clean(entities(value["title"])) reset
        print dim number("score") " points by " clean(value["by"]) ", " number("descendants") " comments" reset
        if ("url" in value) print dim clean(value["url"]) reset
    } else if (mode == "comment" && ("text" in value)) {
        print yellow clean(value["by"]) reset
        body(value["text"])
    }
}

# Fills value[key] from a flat JSON object. Arrays are kept as their source text.
function parse(    key, c) {
    while (match(json, /"/)) {
        json = substr(json, RSTART + 1)
        key = string()
        sub(/^[ \t]*:[ \t]*/, "", json)
        c = substr(json, 1, 1)
        if (c == "\"") {
            json = substr(json, 2)
            value[key] = string()
        } else if (c == "[") {
            match(json, /^\[[^]]*\]/)
            value[key] = substr(json, 1, RLENGTH)
            json = substr(json, RLENGTH + 1)
        } else {
            match(json, /^[^,}]*/)
            value[key] = substr(json, 1, RLENGTH)
            json = substr(json, RLENGTH + 1)
        }
    }
}

# Takes the rest of a JSON string off the front of json and decodes it.
function string(    out, c, code, low) {
    while (match(json, /["\\]/)) {
        out = out substr(json, 1, RSTART - 1)
        c = substr(json, RSTART, 1)
        json = substr(json, RSTART + 1)
        if (c == "\"") return out
        c = substr(json, 1, 1)
        json = substr(json, 2)
        if (c == "u") {
            code = hex(substr(json, 1, 4))
            json = substr(json, 5)
            if (code >= 55296 && code < 56320 && substr(json, 1, 2) == "\\u") {
                low = hex(substr(json, 3, 4))
                json = substr(json, 7)
                code = 65536 + (code - 55296) * 1024 + low - 56320
            }
            out = out utf8(code)
        } else if (c == "n" || c == "t" || c == "r" || c == "b" || c == "f") out = out " "
        else out = out c
    }
    return out
}

function hex(s,    i, n) {
    s = tolower(s)
    for (i = 1; i <= length(s); i++) n = n * 16 + index("0123456789abcdef", substr(s, i, 1)) - 1
    return n
}

# Control characters become spaces.
function utf8(c) {
    if (c < 32 || (c >= 127 && c < 160)) return " "
    if (c < 128) return sprintf("%c", c)
    if (c < 2048) return sprintf("%c%c", 192 + int(c / 64), 128 + c % 64)
    if (c < 65536) return sprintf("%c%c%c", 224 + int(c / 4096), 128 + int(c / 64) % 64, 128 + c % 64)
    return sprintf("%c%c%c%c", 240 + int(c / 262144), 128 + int(c / 4096) % 64, 128 + int(c / 64) % 64, 128 + c % 64)
}

# Decodes HTML entities.
function entities(s,    out, e) {
    while (match(s, /&(#[0-9]+|#x[0-9a-fA-F]+|amp|lt|gt|quot|apos);/)) {
        out = out substr(s, 1, RSTART - 1)
        e = substr(s, RSTART + 1, RLENGTH - 2)
        s = substr(s, RSTART + RLENGTH)
        if (e == "amp") out = out "&"
        else if (e == "lt") out = out "<"
        else if (e == "gt") out = out ">"
        else if (e == "quot") out = out "\""
        else if (e == "apos") out = out sprintf("%c", 39)
        else if (substr(e, 2, 1) == "x") out = out utf8(hex(substr(e, 3)))
        else out = out utf8(substr(e, 2) + 0)
    }
    return out s
}

function clean(s) {
    gsub(/[\001-\037\177]/, " ", s)
    gsub(/\302[\200-\237]/, " ", s)
    return s
}

function number(key) {
    return value[key] + 0
}

# Prints comment HTML as wrapped plain text, cut off after 8 lines.
function body(html,    paragraphs, words, np, nw, p, w, line, lines) {
    gsub(/<p>/, "\n", html)
    gsub(/<[^>]*>/, "", html)
    np = split(html, paragraphs, "\n")
    for (p = 1; p <= np; p++) {
        nw = split(clean(entities(paragraphs[p])), words, " ")
        line = ""
        for (w = 1; w <= nw; w++) {
            if (line != "" && length(line) + length(words[w]) >= 72) {
                if (++lines > 8) { print "  " dim "[...]" reset; return }
                print "  " line
                line = ""
            }
            line = line (line == "" ? "" : " ") words[w]
        }
        if (line != "") {
            if (++lines > 8) { print "  " dim "[...]" reset; return }
            print "  " line
        }
    }
}
' "$2"
}

# Downloads the top 5 posts and the first comments of each, all at once per step.
hn_load() {
    if moving 1; then
        motion spin 'Loading Hacker News...' &
        anim_pid=$!
    else
        printf '%s\n' "${dim}Loading Hacker News...$reset"
    fi
    hn_fetch
    loaded=$?
    if [ -n "$anim_pid" ]; then
        still
        echo
    fi
    return "$loaded"
}

hn_fetch() {
    [ -z "$hn_dir" ] || rm -rf "$hn_dir"
    hn_dir=$(mktemp -d) || return 1
    hn_get top topstories.json || return 1
    hn_ids=$(tr -cs '0-9' '\n' <"$hn_dir/top" | grep . | head -n 5)
    [ -n "$hn_ids" ] || return 1
    pids=''
    for id in $hn_ids; do
        hn_get "$id" "item/$id.json" &
        pids="$pids $!"
    done
    # Not a bare wait, which would also wait for the spinner.
    # shellcheck disable=SC2086 # one word per process
    wait $pids
    pids=''
    # A few spares, since deleted comments are skipped.
    for id in $hn_ids; do
        for kid in $(hn_parse kids "$hn_dir/$id" | head -n 10); do
            hn_get "$kid" "item/$kid.json" &
            pids="$pids $!"
        done
    done
    # shellcheck disable=SC2086
    [ -z "$pids" ] || wait $pids
}

# hn_post <id>: one post and its top 5 comments.
hn_post() {
    echo
    hn_parse story "$hn_dir/$1"
    printf '%s\n' "${dim}https://news.ycombinator.com/item?id=$1$reset"
    shown=0
    for kid in $(hn_parse kids "$hn_dir/$1" | head -n 10); do
        text=$(hn_parse comment "$hn_dir/$kid")
        [ -n "$text" ] || continue
        printf '\n%s\n' "$text"
        shown=$((shown + 1))
        [ "$shown" -lt 5 ] || break
    done
    [ "$shown" -gt 0 ] || printf '\n%s\n' 'No comments yet.'
}

# The top 5 posts.
hn_list() {
    [ -n "$tty" ] && printf '\033[H\033[2J'
    printf '%s\n' "$bold${magenta}Top posts on Hacker News$reset"
    n=0
    for id in $hn_ids; do
        n=$((n + 1))
        story=$(hn_parse story "$hn_dir/$id")
        printf '\n%s %s\n' "$bold$green$n$reset" "${story:-Could not load this post.}"
    done
    echo
}

hn_menu() {
    message=''
    hn_load || { message="${red}Could not load Hacker News.$reset"; return; }
    hn_list
    while :; do
        printf '%s\n' "${dim}1-5 read comments, r reload, l list, b back$reset"
        prompt '❯'
        read -r choice || exit 0
        case "$choice" in
            [1-5])
                # shellcheck disable=SC2086 # one word per id
                set -- $hn_ids
                if [ "$choice" -le $# ]; then
                    shift $((choice - 1))
                    hn_post "$1"
                    echo
                fi
                ;;
            r|R)
                hn_load || { message="${red}Could not load Hacker News.$reset"; return; }
                hn_list
                ;;
            l|L) hn_list ;;
            b|B|q|Q) return ;;
            *) printf '%s\n' "${red}Unknown choice: $choice$reset" ;;
        esac
    done
}

# old_translate <Linux command line>: how older systems would have said it.
old_translate() {
    HELLO_CMD=$1 LC_ALL=C awk -v bold="$bold" -v dim="$dim" -v yellow="$yellow" -v cyan="$cyan" -v reset="$reset" '
# row <command> <AIX> <Solaris> <HP-UX> <MS-DOS> <Windows XP> <OpenVMS> <CP/M>
# "-" means there was nothing like it. In a template, @1 and @2 are the first and
# second name typed, @+ all from the second, @* all of them, @e one line for
# each, @s and @d one line per source and the destination, @p a quoted search
# pattern, @n a file name pattern, and @0 everything as typed.
function row(key, a, s, h, d, w, v, c) {
    t[key, 1] = a; t[key, 2] = s; t[key, 3] = h; t[key, 4] = d
    t[key, 5] = w; t[key, 6] = v; t[key, 7] = c
}
function unix(key, u, d, w, v, c) { row(key, u, u, u, d, w, v, c) }

function book() {
    unix("ls", "ls @*", "DIR @*", "DIR @*", "DIRECTORY @*", "DIR @*")
    unix("ls -a", "ls -a @*", "DIR /A @*", "DIR /A @*", "DIRECTORY @*", "STAT *.*")
    row("ls -l", "ls -l @*", "ls -l @*", "ll @*", "DIR @*", "DIR @*", "DIRECTORY/SIZE/DATE/PROTECTION @*", "STAT *.*")
    row("ls -al", "ls -al @*", "ls -al @*", "ll -a @*", "DIR /A @*", "DIR /A @*", "DIRECTORY/SIZE/DATE/PROTECTION @*", "STAT *.*")
    unix("ls -R", "ls -R @*", "DIR /S @*", "DIR /S @*", "DIRECTORY [...]", "-")
    unix("cd", "cd @*", "CD @*", "CD @*", "SET DEFAULT @1", "-")
    unix("pwd", "pwd", "CD", "CD", "SHOW DEFAULT", "-")
    unix("cp", "cp @*", "COPY @s @d", "COPY @s @d", "COPY @s @d", "PIP @d=@s")
    unix("cp -r", "cp -r @*", "XCOPY @s @d /S /E", "XCOPY @s @d /E /I", "BACKUP [.@s...] [.@d...]", "-")
    unix("mv", "mv @*", "MOVE @s @d", "MOVE @s @d", "RENAME @s @d", "REN @d=@s")
    unix("rm", "rm @*", "DEL @e", "DEL @e", "DELETE @e;*", "ERA @e")
    unix("rm -r", "rm -r @*", "DELTREE @e", "RMDIR /S @e", "DELETE [.@e...]*.*;*", "-")
    unix("mkdir", "mkdir @*", "MD @e", "MKDIR @e", "CREATE/DIRECTORY [.@e]", "-")
    unix("rmdir", "rmdir @*", "RD @e", "RMDIR @e", "DELETE @e.DIR;1", "-")
    unix("touch", "touch @*", "COPY /B @e+,,", "COPY /B @e+,,", "APPEND/NEW_VERSION NL: @e", "SAVE 0 @e")
    unix("cat", "cat @*", "TYPE @e", "TYPE @e", "TYPE @e", "TYPE @e")
    unix("more", "more @*", "MORE < @e", "MORE @e", "TYPE/PAGE @e", "TYPE @e  (Ctrl-S pauses)")
    unix("head", "head @*", "-", "-", "-", "-")
    unix("tail", "tail @*", "-", "-", "TYPE/TAIL @e", "-")
    unix("tail -f", "tail -f @*", "-", "-", "TYPE/TAIL/CONTINUOUS @e", "-")
    unix("grep", "grep @*", "FIND @p @+", "FINDSTR /C:@p @+", "SEARCH @+ @p", "-")
    unix("grep -i", "grep -i @*", "FIND /I @p @+", "FINDSTR /I /C:@p @+", "SEARCH @+ @p", "-")
    unix("grep -r", "find @2 -type f | xargs grep @1", "-", "FINDSTR /S /C:@p @2\\*", "SEARCH [...]*.* @p", "-")
    unix("grep -ir", "find @2 -type f | xargs grep -i @1", "-", "FINDSTR /S /I /C:@p @2\\*", "SEARCH [...]*.* @p", "-")
    unix("find", "find @0", "DIR @n /S /B", "DIR @n /S /B", "DIRECTORY [...]@n", "-")
    unix("wc", "wc @*", "FIND /V /C \"\" @e  (lines only)", "FIND /V /C \"\" @e  (lines only)", "-", "-")
    unix("sort", "sort @*", "SORT < @1", "SORT @1", "SORT @1 SYS$OUTPUT", "-")
    unix("diff", "diff @*", "FC @1 @2", "FC @1 @2", "DIFFERENCES @1 @2", "-")
    unix("echo", "echo @*", "ECHO @*", "ECHO @*", "WRITE SYS$OUTPUT \"@*\"", "-")
    unix("clear", "clear", "CLS", "CLS", "-", "-")
    unix("man", "man @*", "HELP @*", "HELP @*", "HELP @*", "-")
    unix("history", "fc -l", "DOSKEY /HISTORY", "DOSKEY /HISTORY", "RECALL/ALL", "-")
    unix("env", "env", "SET", "SET", "SHOW SYMBOL *", "-")
    unix("date", "date", "DATE  (and TIME)", "DATE /T  (and TIME /T)", "SHOW TIME", "-")
    unix("chmod", "chmod @*", "ATTRIB +R @+  (read-only is all)", "ATTRIB +R @+  (read-only flag)", "SET PROTECTION=(O:RWED,G:RE,W) @+  (adjust to suit)", "STAT @+ $R/O  (read-only is all)")
    unix("chmod +w", "chmod @*", "ATTRIB -R @+", "ATTRIB -R @+", "SET PROTECTION=(O:RWED) @+", "STAT @+ $R/W")
    unix("chmod =w", "chmod @*", "ATTRIB -R @+", "ATTRIB -R @+", "SET PROTECTION=@v @+", "STAT @+ $R/W")
    unix("chmod =r", "chmod @*", "ATTRIB +R @+", "ATTRIB +R @+", "SET PROTECTION=@v @+", "STAT @+ $R/O")
    unix("chmod +x", "chmod @*", "Name it .BAT, .COM or .EXE", "Name it .BAT, .CMD or .EXE", "SET PROTECTION=(O:RWED) @+", "Name it .COM")
    unix("ps", "ps", "MEM /C", "TASKLIST", "SHOW PROCESS", "-")
    unix("ps all", "ps -ef", "MEM /C", "TASKLIST /V", "SHOW SYSTEM", "-")
    row("top", "topas", "prstat", "top", "-", "TASKMGR", "MONITOR PROCESSES/TOPCPU", "-")
    unix("kill", "kill @*", "-", "TASKKILL /PID @e", "STOP/IDENTIFICATION=@e", "-")
    unix("kill -9", "kill -9 @*", "-", "TASKKILL /F /PID @e", "STOP/IDENTIFICATION=@e", "-")
    row("df", "df -k", "df -k", "bdf", "CHKDSK", "CHKDSK", "SHOW DEVICE D", "STAT")
    row("df -h", "df -g", "df -k", "bdf", "CHKDSK", "CHKDSK", "SHOW DEVICE D", "STAT")
    unix("du", "du -k @*", "DIR /S @*", "DIR /S @*", "DIRECTORY/SIZE/TOTAL [...]", "STAT *.*")
    unix("du -s", "du -sk @*", "DIR /S @*", "DIR /S @*", "DIRECTORY/SIZE/GRAND_TOTAL [...]", "STAT *.*")
    row("free", "svmon -G", "vmstat", "swapinfo -tm", "MEM", "SYSTEMINFO", "SHOW MEMORY", "-")
    row("uname", "uname", "uname", "uname", "VER", "VER", "WRITE SYS$OUTPUT F$GETSYI(\"VERSION\")", "-")
    row("uname -a", "oslevel", "uname -a", "uname -a", "VER", "VER", "WRITE SYS$OUTPUT F$GETSYI(\"VERSION\")", "-")
    row("whoami", "whoami", "who am i", "whoami", "-", "ECHO %USERNAME%", "WRITE SYS$OUTPUT F$GETJPI(\"\",\"USERNAME\")", "-")
    unix("who", "who", "-", "QUERY USER", "SHOW USERS", "-")
    row("ifconfig", "ifconfig -a", "ifconfig -a", "lanscan, then ifconfig lan0", "-", "IPCONFIG", "TCPIP SHOW INTERFACE", "-")
    row("ping", "ping @*", "ping -s @*", "ping @*", "-", "PING @*", "TCPIP PING @*", "-")
    unix("netstat", "netstat -an", "-", "NETSTAT -AN", "TCPIP SHOW DEVICE", "-")
    unix("traceroute", "traceroute @*", "-", "TRACERT @*", "TCPIP TRACEROUTE @*", "-")
    row("shutdown", "shutdown -F", "shutdown -y -i5 -g0", "shutdown -h -y 0", "Flip the power switch", "SHUTDOWN -S -T 0", "@SYS$SYSTEM:SHUTDOWN", "Flip the power switch")
    row("reboot", "shutdown -Fr", "shutdown -y -i6 -g0", "shutdown -r -y 0", "Press Ctrl+Alt+Del", "SHUTDOWN -R -T 0", "@SYS$SYSTEM:SHUTDOWN", "Press the reset button")
    unix("tar x", "tar xf @1 @+", "-", "-", "-", "-")
    unix("tar xz", "gzip -dc @1 | tar xf - @+", "-", "-", "-", "-")
    unix("tar c", "tar cf @1 @+", "-", "-", "-", "-")
    unix("tar cz", "tar cf - @+ | gzip > @1", "-", "-", "-", "-")

    # Options that change the answer, and options the answer already covers.
    vary["ls"] = "alR"; vary["cp"] = "r"; vary["rm"] = "r"; vary["grep"] = "ir"
    vary["tail"] = "f"; vary["kill"] = "9"; vary["df"] = "h"; vary["du"] = "s"
    vary["uname"] = "a"
    same["du"] = "hk"; same["df"] = "k"; same["netstat"] = "an"; same["ifconfig"] = "a"
    same["cp"] = "R"; same["rm"] = "R"

    # Names shown when none were typed.
    def["cd"] = "DIR"; def["cp"] = "FILE NEWFILE"; def["mv"] = "OLD NEW"
    def["rm"] = def["cat"] = def["more"] = def["head"] = def["tail"] = "FILE"
    def["touch"] = def["wc"] = def["sort"] = "FILE"
    def["mkdir"] = def["rmdir"] = "DIR"; def["grep"] = "TEXT FILE"
    def["diff"] = "FILE1 FILE2"; def["chmod"] = "MODE FILE"; def["kill"] = "PID"
    def["ping"] = def["traceroute"] = "HOST"; def["tar"] = "archive.tar FILES"
}

# Splits a command line into word[1..], keeping quoted text together.
function split_words(s,    n) {
    while (1) {
        sub(/^ +/, "", s)
        if (s == "" || !match(s, /^([^ "\047]|"[^"]*"|\047[^\047]*\047|["\047])+/)) return n
        word[++n] = substr(s, 1, RLENGTH)
        s = substr(s, RLENGTH + 1)
    }
}

function unquote(s) {
    if (s ~ /^".*"$/ || s ~ /^\047.*\047$/) return substr(s, 2, length(s) - 2)
    return s
}

# The i-th name typed, or a stand-in.
function arg(i) { return i <= nop ? op[i] : dflt[i] }

function join(i,    out) {
    if (i > nop) return i == 1 ? alld : dflt[i]
    for (out = op[i++]; i <= nop; i++) out = out " " op[i]
    return out
}

# Fills in a template. i says which name @e and @s stand for.
function fill(s, i,    out, c, v) {
    while (match(s, /@[0-9*+esdpnv]/)) {
        out = out substr(s, 1, RSTART - 1)
        c = substr(s, RSTART + 1, 1)
        s = substr(s, RSTART + RLENGTH)
        if (c == "0") v = typed
        else if (c == "*") v = join(1)
        else if (c == "+") v = join(2)
        else if (c == "e" || c == "s") v = arg(i)
        else if (c == "d") v = nop > 1 ? op[nop] : dflt[2]
        else if (c == "p") v = "\"" unquote(arg(1)) "\""
        else if (c == "n") v = pattern
        else if (c == "v") v = protection
        else v = arg(c + 0)
        out = out v
    }
    out = out s
    sub(/ +$/, "", out)
    return out
}

function skip(option) { skipped = skipped " " option }

# Sorts the words after the command into names (op) and options (has).
function options(    i, j, w, c, known) {
    known = vary[cmd] same[cmd]
    for (i = first + 1; i <= nwords; i++) {
        w = word[i]
        if (cmd == "ps" && w ~ /^(aux|ax|-ef|-e|-A)$/) key = "ps all"
        else if (cmd == "kill" && w ~ /^-(9|KILL|SIGKILL)$/) has["9"] = 1
        else if (cmd ~ /^(head|tail|ping)$/ && w ~ /^-[nci]$/ && i < nwords) skip(w " " word[++i])
        else if (cmd == "find" && w == "-name" && i < nwords) pattern = unquote(word[++i])
        else if (cmd == "find" && w ~ /^-./) skip(w)
        else if (w ~ /^--|^-[0-9]+$/ || (cmd == "chmod" && w ~ /^-[Rvfc]+$/)) skip(w)
        else if (cmd != "chmod" && w ~ /^-./) {
            for (j = 2; j <= length(w); j++) {
                c = substr(w, j, 1)
                if (index(known, c)) has[c] = 1; else skip("-" c)
            }
        } else op[++nop] = w
    }
    if (has["R"] && (cmd == "cp" || cmd == "rm")) has["r"] = 1
}

# tar takes its options with or without a dash.
function tar_key(    mode, i, c) {
    mode = word[first + 1]
    sub(/^-/, "", mode)
    if (!index(mode, "f") || mode !~ /[xc]/) return ""
    for (i = 1; i <= length(mode); i++) {
        c = substr(mode, i, 1)
        if (c !~ /[xcfz]/) skip("-" c)
    }
    for (i = first + 2; i <= nwords; i++) op[++nop] = word[i]
    return "tar " (index(mode, "x") ? "x" : "c") (index(mode, "z") ? "z" : "")
}

function note(s) { print dim s reset }

# An octal mode such as 750 as OpenVMS protection, (O:RWED,G:RE,W).
function vms(mode,    i, n, p, out) {
    for (i = 1; i <= 3; i++) {
        n = substr(mode, i, 1) + 0
        p = (n >= 4 ? "R" : "") (int(n / 2) % 2 ? "W" : "") (n % 2 ? "E" : "") (int(n / 2) % 2 ? "D" : "")
        out = out (i > 1 ? "," : "") substr("OGW", i, 1) (p == "" ? "" : ":" p)
    }
    return "(" out ")"
}

BEGIN {
    book()
    line = ENVIRON["HELLO_CMD"]
    gsub(/[\001-\037\177]/, " ", line)
    bare = line
    gsub(/"[^"]*"|\047[^\047]*\047/, "", bare)
    if (bare ~ /[|;&<>`]|[$][(]/) {
        print "One command at a time, without pipes or redirects."
        exit
    }
    nwords = split_words(line)
    first = 1
    if (word[1] == "sudo" && nwords > 1) { first = 2; sudo = 1 }
    cmd = word[first]
    sub(/.*\//, "", cmd)
    if (cmd == "less") cmd = "more"
    if (cmd == "ll") { cmd = "ls"; has["l"] = 1 }
    if (cmd == "ip" && word[first + 1] ~ /^(a|addr|address)$/) { cmd = "ifconfig"; first++ }

    if (cmd == "tar") key = tar_key()
    else {
        options()
        if (key == "") {
            # Drop options from the end until the book has an entry.
            letters = ""
            for (i = 1; i <= length(vary[cmd]); i++)
                if (has[substr(vary[cmd], i, 1)]) letters = letters substr(vary[cmd], i, 1)
            while (letters != "" && !((cmd " -" letters, 1) in t)) {
                skip("-" substr(letters, length(letters)))
                letters = substr(letters, 1, length(letters) - 1)
            }
            key = cmd (letters == "" ? "" : " -" letters)
        }
        # DOS and CP/M had no execute bit, only a read-only flag.
        if (cmd == "chmod" && op[1] ~ /^[ugoa]*[+][rwX]*x/) key = "chmod +x"
        else if (cmd == "chmod" && op[1] ~ /^[ugoa]*[+]w$/) key = "chmod +w"
        else if (cmd == "chmod" && op[1] ~ /^0?[0-7][0-7][0-7]$/) {
            protection = vms(substr(op[1], length(op[1]) - 2))
            key = int(substr(op[1], length(op[1]) - 2, 1) / 2) % 2 ? "chmod =w" : "chmod =r"
        }
    }
    if (!((key, 1) in t)) {
        print "Not in the book: " line
        note("Try: ls cp mv rm cat grep find ps kill top df du free")
        note("     tar ping chmod uname man, and other everyday ones")
        exit
    }

    alld = def[cmd]
    split(def[cmd], dflt, " ")
    if (cmd == "grep" && has["r"]) dflt[2] = "."
    if (cmd == "find") {
        for (i = first + 1; i <= nwords; i++) typed = typed (typed == "" ? "" : " ") word[i]
        if (typed == "") typed = "."
        if (pattern == "") pattern = "*.*"
    }

    split("AIX,Solaris,HP-UX,MS-DOS,Windows XP,OpenVMS,CP/M", os, ",")
    print ""
    for (o = 1; o <= 7; o++) {
        tpl = t[key, o]
        count = 1
        if (index(tpl, "@e") && nop > 1) count = nop
        if (index(tpl, "@s") && nop > 2) count = nop - 1
        for (i = 1; i <= count; i++) {
            text = tpl == "-" ? dim "(nothing like it)" reset : bold fill(tpl, i) reset
            printf "  %s%-12s%s%s\n", yellow, i == 1 ? os[o] : "", reset, text
        }
    }
    print ""
    if (sudo) note("None of these had sudo: log in as root or an administrator.")
    if (skipped != "") note("Options not translated:" skipped)
    for (i = 1; i <= nop; i++)
        if (op[i] ~ /\/|^[.][.]/) { note("Paths are shown as typed; each system wrote them its own way."); break }
}
'
}

old_menu() {
    message=''
    [ -n "$tty" ] && printf '\033[H\033[2J'
    printf '%s\n' "$bold${magenta}Old OS translator$reset"
    printf '%s\n' 'Type a Linux command to see it on older systems.'
    while :; do
        echo
        printf '%s\n' "${dim}for example: ls -la, or b to go back$reset"
        prompt '$'
        read -r line || exit 0
        case "$line" in
            '') ;;
            b|B|q|Q) return ;;
            *) old_translate "$line" ;;
        esac
    done
}

message=''
while :; do
    echo
    draw
    prompt '❯'
    animate 6 "hello $VERSION"
    read -r choice || exit 0
    still
    case "$choice" in
        1)
            prompt 'Your name:'
            read -r name || exit 0
            message="$bold${green}Hello, ${name:-world}!$reset"
            ;;
        2) message="${yellow}You are running hello $VERSION$reset" ;;
        3) games_menu ;;
        4) hn_menu ;;
        5) old_menu ;;
        q|Q) printf '%s\n' "${dim}Bye!$reset"; exit 0 ;;
        *) message="${red}Unknown choice: $choice$reset" ;;
    esac
done
