# hello-release

```sh
curl -fsSL https://raw.githubusercontent.com/BentonEdmondson/hello-release/main/run.sh | sh
```

Runs the latest release of a tiny interactive terminal app. Nothing is installed.
Linux on x86-64 and ARM64 gets a ready-made program. Other systems, including
macOS, build it on each run, which needs [Rust](https://rustup.rs) 1.89 or newer.
To keep the screen still, end the command with `| HELLO_STILL=1 sh`.

Solve for x (choice 7) takes a linear or quadratic equation, such as
`5x - 1 = 14`, and answers `x = 3`.

Pittsburgh in 3D (choice 6) is watched in a web browser: thousands of starlings
dodge falcons over the Point, with traffic on the bridges. The app simulates and
draws everything itself, and serves the pictures until you press Enter. The
traffic is simulated, not live. `HELLO_BROWSER` names a different program to open
it with.

It listens on every IPv4 interface, and the address that the app shows uses this
computer's name, so it can be opened from another computer too. If that computer
cannot find the name, put one of this computer's IP addresses in its place.
Anyone who can reach the port and has the link can watch and control it, and the
connection is not encrypted, so use a firewall on networks you do not trust. End the command with `| HELLO_PORT=8000 sh` to choose the
port, or with `| HELLO_HOST=127.0.0.1 sh` to serve this computer only.

Breakout 3D needs a window of at least 64x22 and a 256 color terminal. It plays
sounds with `afplay`, `paplay`, `pw-play` or `aplay`, and beeps if there is none.
Press `m` in the game to mute, or end the command with `| HELLO_MUTE=1 sh`.

When the owner opens an issue, Claude fixes it and publishes a new release
([workflow](.github/workflows/claude.yml)). To retry an issue, close and reopen it.

The app is written in Rust, with no dependencies and no unsafe code. It uses
`curl` for Hacker News and `stty` for the terminal. `sh test.sh` runs all checks.
