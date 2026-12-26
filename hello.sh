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

# Redraws the main menu.
draw() {
    header "hello $VERSION"
    item "$green" 1 'Say hello'
    item "$yellow" 2 'Show version'
    item "$magenta" 3 'Games'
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
        item "$magenta" 3 'Breakout'
        item "$cyan" 4 'Star catcher'
        item "$green" 5 'Tunnel run'
        item "$red" b 'Back'
        footer
        prompt '❯'
        read -r choice || exit 0
        case "$choice" in
            1) play snake ;;
            2) play invaders ;;
            3) play breakout ;;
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
    printf '\033[?25h'
}
trap restore EXIT
trap 'exit 130' HUP INT TERM

# play <snake|invaders|breakout|catcher|tunnel>
# The games are one awk program. Ten times a second it reads the keys pressed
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
    else if (game == "breakout") breakout_init()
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
    else if (game == "breakout") breakout_press(k)
    else if (game == "catcher") catcher_press(k)
    else tunnel_press(k)
}

function step() {
    if (game == "snake") snake_step()
    else if (game == "invaders") invaders_step()
    else if (game == "breakout") breakout_step()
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
    else if (game == "breakout") { breakout_draw(); name = "BREAKOUT"; help = "left/right move" }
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

# Breakout: clear the bricks without dropping the ball.
function breakout_init() {
    lives = 3; px = 12
    breakout_wall()
    breakout_serve()
}
function breakout_wall(    i, r) {
    for (i = 0; i < 10; i++) for (r = 2; r < 6; r++) brick[i, r] = 1
    bricks = 40
}
function breakout_serve() {
    bx = px + 3; by = H - 2; vy = -1; vx = rand() < 0.5 ? -1 : 1
}
function breakout_press(k) {
    if (k == "a" && px > 0) px -= 2
    if (k == "d" && px < W - 6) px += 2
}
function breakout_step(    nx, ny, i) {
    if (t % 2) return
    if (bx + vx < 0 || bx + vx >= W) vx = -vx
    if (by + vy < 0) vy = 1
    nx = bx + vx; ny = by + vy
    i = int(nx / 3)
    if ((i, ny) in brick) {
        delete brick[i, ny]
        score++; vy = -vy
        if (--bricks == 0) { breakout_wall(); breakout_serve() }
    } else if (ny == H - 1) {
        if (nx >= px && nx < px + 6) { vy = -1; vx = nx < px + 3 ? -1 : 1 }
        else { lose_life(); breakout_serve() }
    } else { bx = nx; by = ny }
}
function breakout_draw(    i, r, j) {
    for (i = 0; i < 10; i++) for (r = 2; r < 6; r++)
        if ((i, r) in brick) {
            for (j = 0; j < 3; j++)
                put(i * 3 + j, r, substr("[=]", j + 1, 1), r == 2 ? red : r == 3 ? yellow : r == 4 ? green : magenta)
        }
    for (j = 0; j < 6; j++) put(px + j, H - 1, "=", cyan)
    put(bx, by, "o", bold)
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
        3) games_menu ;;
        q|Q) printf '%s\n' "${dim}Bye!$reset"; exit 0 ;;
        *) message="${red}Unknown choice: $choice$reset" ;;
    esac
done
