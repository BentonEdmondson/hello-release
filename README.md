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
draws everything itself, and serves the pictures to this computer only, until you
press Enter. The traffic is simulated, not live. To watch from another computer,
end the command with `| HELLO_PORT=8000 sh`, run
`ssh -L 8000:127.0.0.1:8000 <the computer running hello>`, and open the address
that the app shows. `HELLO_BROWSER` names a different program to open it with.

Breakout 3D needs a window of at least 64x22 and a 256 color terminal. It plays
sounds with `afplay`, `paplay`, `pw-play` or `aplay`, and beeps if there is none.
Press `m` in the game to mute, or end the command with `| HELLO_MUTE=1 sh`.

When the owner opens an issue, Claude fixes it and publishes a new release
([workflow](.github/workflows/claude.yml)). To retry an issue, close and reopen it.

The app is written in Rust, with no dependencies and no unsafe code. It uses
`curl` for Hacker News and `stty` for the terminal. `sh test.sh` runs all checks.
