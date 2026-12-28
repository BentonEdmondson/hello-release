#!/bin/sh
# Runs all checks. Usage: sh test.sh
set -eu
cd "$(dirname "$0")"
unset NO_COLOR CLICOLOR_FORCE HELLO_STILL HELLO_MOTION HELLO_BROWSER HELLO_PORT HELLO_HOST

shellcheck run.sh release.sh test.sh
cargo fmt --check
cargo clippy --quiet --all-targets -- -D warnings
cargo test --quiet
cargo build --quiet --release
hello=$PWD/target/release/hello
version=v$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)

# No dependencies: the lock file lists this package and nothing else.
[ "$(grep -c '^name = ' Cargo.lock)" = 1 ] || { echo 'FAIL: there are dependencies'; exit 1; }
echo 'ok: no dependencies'
# No unsafe code: the compiler refuses it.
grep -q '^unsafe_code = "forbid"' Cargo.toml || { echo 'FAIL: unsafe code is not forbidden'; exit 1; }
echo 'ok: unsafe code is forbidden'

# expect <input> <text that must appear in the output>
expect() {
    # shellcheck disable=SC2059 # the input contains \n escapes
    out=$(printf "$1" | "$hello")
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
expect '3\n3\nq\n' 'BREAKOUT 3D  Score: 0  Lives: 3  Level 1/5'
expect '3\n4\nq\n' 'STAR CATCHER  Score: 0  Lives: 3'
expect '3\n5\nq\n' 'TUNNEL RUN  Score: 0'
expect "3\n1\n$(ticks 60 '')\nq\n" 'Game over!'
expect "3\n1\nw\n$(ticks 20 '')\nq\n" 'Game over!'
expect "3\n2\n$(ticks 100 ' ')\nq\n" 'Score: 10'
expect "3\n2\n$(ticks 1500 '')\nq\n" 'Game over!'
expect "3\n3\n$(ticks 100 '')\nq\n" 'Score: 10'
expect "3\n3\n$(ticks 2000 a)\nq\n" 'Game over!'
expect "3\n4\n$(ticks 6000 '')\nq\n" 'Game over!'
expect "3\n5\n$(ticks 20 a)\nq\n" 'Game over!'

# Breakout 3D: the levels, the picture and the sounds.
expect '3\n3\nq\n' 'LEVEL 1 - NEON GATE'
HELLO_LEVEL=5 expect '3\n3\nq\n' 'Level 5/5  THE CORE'
HELLO_SIZE='22 64' expect '3\n3\nq\n' 'BREAKOUT 3D'
HELLO_SIZE='50 200' expect '3\n3\nq\n' 'BREAKOUT 3D'
HELLO_SIZE='0 0' expect '3\n3\nq\n' 'BREAKOUT 3D'
HELLO_SIZE='24 63' expect '3\n3\nq\n' 'Breakout 3D needs a 64x22 window.'
HELLO_SIZE='21 80' expect '3\n3\nq\n' 'Breakout 3D needs a 64x22 window.'
CLICOLOR_FORCE=1 expect '3\n3\nq\n' '38;5;'
expect '3\n3\nm\nq\n' 'm unmute'
# The test player follows the ball, so every level can be cleared.
for level in 1 2 3 4; do
    HELLO_AUTO=1 HELLO_LEVEL=$level expect "3\n3\n$(ticks 4000 '')\nq\n" "Level $((level + 1))/5"
done
HELLO_AUTO=1 expect "3\n3\n$(ticks 20000 '')\nq\n" 'Y O U   W I N !'

sounds=$(mktemp -d)
# shellcheck disable=SC2016 # the player expands these, not this script
printf '#!/bin/sh\necho "${1##*/} $(head -c 4 "$1" 2>/dev/null)" >>"%s/heard"\n' "$sounds" >"$sounds/player"
chmod +x "$sounds/player"
# heard <text the player must have been given> <env assignment>
heard() {
    rm -f "$sounds/heard"
    # shellcheck disable=SC2059 # the input contains \n escapes
    printf "3\n3\n$(ticks 2000 a)\nq\n" | env "$2" HELLO_PLAYER="$sounds/player" "$hello" >/dev/null
    sleep 1
    if [ -z "$1" ]; then
        [ ! -e "$sounds/heard" ] || { echo "FAIL: sound played with $2"; exit 1; }
    else
        grep -q "$1" "$sounds/heard" || { echo "FAIL: did not hear $1"; exit 1; }
    fi
    echo "ok: heard '$1' with $2"
}
# The game may be gone before the last player opens its file, so only the first
# sound is checked for being a WAV file.
heard 'paddle.wav RIFF' TERM=dumb
for sound in wall brick lose over; do
    heard "$sound.wav" TERM=dumb
done
heard '' HELLO_MUTE=1
rm -rf "$sounds"
unset HELLO_TEST
expect '3\n1\nb\nq\n' 'Games need a terminal.'
expect '3\n3\nb\nq\n' 'Games need a terminal.'

# Old OS translator.
expect 'q\n' 'Old OS translator'
expect '5\nb\nq\n' 'Bye!'
expect '5\nls -la\nb\nq\n' 'll -a'
expect '5\nls -la\nb\nq\n' 'DIR /A'
expect '5\nll /tmp\nb\nq\n' 'DIRECTORY/SIZE/DATE/PROTECTION /tmp'
expect '5\nps aux\nb\nq\n' 'ps -ef'
expect '5\ncp a.txt b.txt\nb\nq\n' 'PIP b.txt=a.txt'
expect '5\ncp a b dir\nb\nq\n' 'COPY b dir'
expect '5\ncp -R src dst\nb\nq\n' 'XCOPY src dst /E /I'
expect '5\nrm one two\nb\nq\n' 'ERA two'
expect '5\nrm -rf junk\nb\nq\n' 'DELTREE junk'
expect '5\nrm -rf junk\nb\nq\n' 'Options not translated: -f'
expect '5\ngrep "two words" notes\nb\nq\n' 'FIND "two words" notes'
expect '5\ngrep -ri todo\nb\nq\n' 'find . -type f | xargs grep -i todo'
expect "5\nfind . -name '*.c'\nb\nq\n" 'DIR *.c /S /B'
expect '5\ntar -xzf a.tgz\nb\nq\n' 'gzip -dc a.tgz | tar xf -'
expect '5\nsudo /sbin/reboot\nb\nq\n' 'shutdown -Fr'
expect '5\nsudo /sbin/reboot\nb\nq\n' 'None of these had sudo'
expect '5\nip addr\nb\nq\n' 'IPCONFIG'
expect '5\nkill -9 42\nb\nq\n' 'TASKKILL /F /PID 42'
expect '5\nhead -n 5 log\nb\nq\n' 'Options not translated: -n 5'
expect '5\necho a&b\nb\nq\n' 'One command at a time'
expect '5\nls|wc\nb\nq\n' 'One command at a time'
expect '5\ngrep "a|b" f\nb\nq\n' 'FIND "a|b" f'
expect '5\nfrobnicate\nb\nq\n' 'Not in the book: frobnicate'
expect '5\ntar\nb\nq\n' 'Not in the book: tar'
expect '5\nchmod -R 755 site\nb\nq\n' '(O:RWED,G:RE,W:RE) site'
expect '5\nchmod +x a.sh\nb\nq\n' 'Name it .COM'
expect '5\nchmod 644 a\nb\nq\n' 'ATTRIB -R a'
expect '5\nchmod 400 a\nb\nq\n' 'ATTRIB +R a'
expect '5\nchmod 750 a\nb\nq\n' '(O:RWED,G:RE,W) a'
expect '5\ncd ..\nb\nq\n' 'Paths are shown as typed'
expect '5\n\nb\nq\n' 'Bye!'

# Solve for x.
expect 'q\n' 'Solve for x'
expect '7\n5x - 1 = 14\nb\nq\n' 'x = 3'
expect '7\nx^2 - 5x + 6 = 0\nb\nq\n' 'x = 2 or x = 3'
expect '7\nhello\nb\nq\n' 'An equation needs one = sign.'
expect '7\n\nb\nq\n' 'Bye!'

# Pittsburgh in 3D, served to a web browser.
expect 'q\n' 'Pittsburgh in 3D'
expect '6\n\nq\n' 'Pittsburgh in 3D is live at:'
# The address shown uses this computer's name.
name=$(uname -n | tr '[:upper:]' '[:lower:]')
expect '6\n\nq\n' "http://$name:"
HELLO_HOST=127.0.0.1 expect '6\n\nq\n' 'http://127.0.0.1:'
expect '6\n\nq\n' 'Bye!'

web=$(mktemp -d)
mkfifo "$web/keys"
# shellcheck disable=SC2016 # the browser expands this, not this script
printf '#!/bin/sh\necho "$1" >"%s/opened"\n' "$web" >"$web/browser"
chmod +x "$web/browser"
HELLO_BROWSER="$web/browser" "$hello" <"$web/keys" >"$web/out" &
app=$!
exec 3>"$web/keys"
printf '6\n' >&3
tries=0
until [ -s "$web/opened" ]; do
    tries=$((tries + 1))
    [ "$tries" -lt 100 ] || { echo 'FAIL: no browser was opened'; exit 1; }
    sleep 0.1
done
url=$(cat "$web/opened")
# get <curl arguments>: fetches from the app, going through no proxy.
get() {
    curl -s --noproxy '*' --max-time 20 "$@"
}
# check <what> <command>...
check() {
    what=$1
    shift
    "$@" || { echo "FAIL: $what"; exit 1; }
    echo "ok: $what"
}
# status <code> <curl arguments>
status() {
    want=$1
    shift
    # curl fails when nothing answers, and then the code is 000.
    got=$(get -o /dev/null -w '%{http_code}' "$@") || :
    [ "$got" = "$want" ] || { echo "FAIL: status $got, expected $want for $*"; exit 1; }
    echo "ok: status $want"
}
# The browser here gets the loopback address; the screen names this computer.
shown=$(echo "$url" | sed "s/127\.0\.0\.1/$name/")
check 'the screen names this computer' grep -qF "$shown" "$web/out"
check 'the screen shows no IP address' [ "$(grep -cE 'http://([0-9]+\.){3}[0-9]+' "$web/out")" = 0 ]
get "$url" >"$web/page"
check 'the page is served' grep -q '<title>Pittsburgh in 3D</title>' "$web/page"
get "${url}frame?w=320&h=180&hour=night" >"$web/frame"
check 'a picture has four bytes a pixel' [ "$(wc -c <"$web/frame")" -eq $((320 * 180 * 4)) ]
sleep 1
get "${url}frame?w=320&h=180&hour=night" >"$web/later"
check 'things move' [ "$(cksum <"$web/frame")" != "$(cksum <"$web/later")" ]
status 200 -X POST "${url}set?birds=800&falcons=1&pause=1"
sleep 0.2
get "${url}frame?w=320&h=180" >"$web/frame"
sleep 0.5
get "${url}frame?w=320&h=180" >"$web/later"
check 'pause holds everything still' cmp -s "$web/frame" "$web/later"
status 404 "${url%/*/}/"
status 404 "${url%/*/}/00000000000000000000000000000000/"
status 404 -H 'Host: example.com' "$url"
# It listens on every interface: 127.0.0.2 is another of this computer's addresses.
other=$(echo "$url" | sed 's/127\.0\.0\.1/127.0.0.2/')
status 200 "$other"
status 200 -H "Host: $(uname -n):8000" "$url"
printf '\nq\n' >&3
exec 3>&-
check 'the app ends normally' wait "$app"
status 000 "$url"

# HELLO_HOST chooses the one address to listen on.
rm "$web/opened"
HELLO_HOST=127.0.0.1 HELLO_BROWSER="$web/browser" "$hello" <"$web/keys" >"$web/out" &
app=$!
exec 3>"$web/keys"
printf '6\n' >&3
tries=0
until [ -s "$web/opened" ]; do
    tries=$((tries + 1))
    [ "$tries" -lt 100 ] || { echo 'FAIL: no browser was opened'; exit 1; }
    sleep 0.1
done
url=$(cat "$web/opened")
check 'the chosen address is shown' grep -qF "$url" "$web/out"
status 200 "$url"
status 000 "$(echo "$url" | sed 's/127\.0\.0\.1/127.0.0.2/')"
check 'it says who can watch' grep -q 'web browser on this computer' "$web/out"
printf '\nq\n' >&3
exec 3>&-
check 'the app ends normally' wait "$app"
rm -rf "$web"
HELLO_HOST=nowhere expect '6\nq\n' 'HELLO_HOST must be an IP address.'

# Hacker News, read from fixture files instead of the network.
api=$(mktemp -d)
trap 'rm -rf "$api"' EXIT
mkdir "$api/item"
export HELLO_HN_API="file://$api"

expect '4\nq\n' 'Could not load Hacker News.'

echo '[11,12,13,14,15,16]' >"$api/topstories.json"
cat >"$api/item/11.json" <<'EOF'
{"by":"ann","descendants":8,"id":11,"kids":[101,102,103,104,105,106,107],"score":42,"title":"First \"quoted\" post","url":"https://example.com/a?b=1&c=2"}
EOF
for id in 12 13 14 15 16; do
    echo "{\"by\":\"bo\",\"id\":$id,\"score\":1,\"title\":\"Post number $id\"}" >"$api/item/$id.json"
done
cat >"$api/item/101.json" <<'EOF'
{"by":"cy","id":101,"text":"It&#x27;s &gt; that &amp;lt; <a href=\"https:&#x2F;&#x2F;x.test\">link<\/a><p>Caf\u00e9 \ud83d\ude00"}
EOF
echo '{"deleted":true,"id":102}' >"$api/item/102.json"
echo '{"by":"evil","id":103,"text":"a\u001b]0;x\u0007b&#27;[2Jc\u009bd"}' >"$api/item/103.json"
for id in 104 105 106 107; do
    echo "{\"by\":\"dee\",\"id\":$id,\"text\":\"Comment $id\"}" >"$api/item/$id.json"
done

expect '4\nb\nq\n' 'First "quoted" post'
expect '4\nb\nq\n' '42 points by ann, 8 comments'
expect '4\nb\nq\n' 'https://example.com/a?b=1&c=2'
expect '4\nb\nq\n' 'Post number 15'
expect '4\n1\nb\nq\n' "It's > that &lt; link"
expect '4\n1\nb\nq\n' 'Café 😀'
expect '4\n1\nb\nq\n' 'a ]0;x b [2Jc d'
expect '4\n1\nb\nq\n' 'Comment 106'
expect '4\n2\nb\nq\n' 'No comments yet.'
expect '4\nr\nl\nb\nq\n' 'Bye!'

# absent <input> <text that must not appear in the output>
absent() {
    # shellcheck disable=SC2059 # the input contains \n escapes
    case "$(printf "$1" | "$hello")" in
        *"$2"*) echo "FAIL: did not expect '$2'"; exit 1 ;;
        *) echo "ok: no $2" ;;
    esac
}
absent '4\nb\nq\n' 'Post number 16'
absent '4\n1\nb\nq\n' 'Comment 107'
absent '4\n1\nb\nq\n' "$(printf '\033')"
unset HELLO_HN_API

# Live motion. Input arrives late, so that there is time to draw some frames.
# motion <yes|no> <text> <input> <env assignment>...
motion() {
    want=$1 text=$2 input=$3
    shift 3
    got=no
    # shellcheck disable=SC2059 # the input contains \n escapes
    case "$( (sleep 1; printf "$input") | env "$@" "$hello")" in *"$text"*) got=yes ;; esac
    [ "$got" = "$want" ] || { echo "FAIL: '$text' shown=$got, expected $want with $*"; exit 1; }
    echo "ok: '$text' shown=$want with $1"
}
motion yes '━' 'q\n' HELLO_MOTION=1
motion yes "$(printf '\0337\033[1;2H')" 'q\n' HELLO_MOTION=1
motion yes "$(printf '\033[12;2H')" 'q\n' HELLO_MOTION=1
motion yes 'Bye!' 'q\n' HELLO_MOTION=1
motion yes 'Tunnel run' '3\nb\nq\n' HELLO_MOTION=1
# Typed-ahead input stops each animation just as it starts, which must not hang.
many=$(awk 'BEGIN { for (i = 0; i < 200; i++) printf "2\\n" }')
motion yes 'Bye!' "${many}q\n" HELLO_MOTION=1
motion no '━' 'q\n' HELLO_MOTION=1 HELLO_STILL=1
motion no '━' 'q\n' TERM=xterm

# The spinner, with downloads slow enough to watch. It must not stop the load.
mkdir "$api/bin"
printf '#!/bin/sh\nsleep 0.5\nexec %s "$@"\n' "$(command -v curl)" >"$api/bin/curl"
chmod +x "$api/bin/curl"
export HELLO_HN_API="file://$api"
motion yes '⠙ Loading Hacker News...' '4\nb\nq\n' HELLO_MOTION=1 PATH="$api/bin:$PATH"
motion yes 'Post number 15' '4\nb\nq\n' HELLO_MOTION=1 PATH="$api/bin:$PATH"
motion no '⠙' '4\nb\nq\n' HELLO_STILL=1 PATH="$api/bin:$PATH"
unset HELLO_HN_API

# color <yes|no> <env assignment>...
esc=$(printf '\033')
color() {
    want=$1
    shift
    got=no
    case "$(printf 'q\n' | env "$@" "$hello")" in *"${esc}["*) got=yes ;; esac
    [ "$got" = "$want" ] || { echo "FAIL: color=$got, expected $want with $*"; exit 1; }
    echo "ok: color=$want with $*"
}
color no TERM=xterm
color yes CLICOLOR_FORCE=1
color no CLICOLOR_FORCE=1 NO_COLOR=1

# run.sh, against a local release. script gives it the terminal it reads from.
release=$api/release
mkdir "$release"
cp "$hello" "$release/hello-x86_64-linux"
cp "$hello" "$release/hello-aarch64-linux"
tar -czf "$release/hello-source.tar.gz" Cargo.toml Cargo.lock src
# launch <text that must appear> <env assignment>...
launch() {
    text=$1
    shift
    out=$( (sleep 1; printf '2\n'; sleep 1; printf 'q\n') |
        env HELLO_RELEASES="file://$release" HELLO_STILL=1 "$@" script -qec 'sh run.sh' /dev/null)
    case "$out" in
        *"$text"*) echo "ok: run.sh showed '$text'" ;;
        *) echo "FAIL: run.sh did not show '$text':"; echo "$out"; exit 1 ;;
    esac
}
launch "You are running hello $version"
# Other systems build from the source.
printf '#!/bin/sh\necho Darwin arm64\n' >"$api/bin/uname"
chmod +x "$api/bin/uname"
launch 'Building hello...' PATH="$api/bin:$PATH"
launch "You are running hello $version" PATH="$api/bin:$PATH"

# The first comment on an issue describes the planned change, not only a fixed phrase.
grep -q 'never post that phrase alone' CLAUDE.md || { echo 'FAIL: CLAUDE.md does not ask for a summary comment'; exit 1; }
echo 'ok: the first issue comment has a summary'
