# hello-release

```sh
curl -fsSL https://raw.githubusercontent.com/BentonEdmondson/hello-release/main/run.sh | sh
```

Runs the latest release of a tiny interactive terminal app. Nothing is installed.
Linux on x86-64 and ARM64 gets a ready-made program. Other systems, including
macOS, build it on each run, which needs [Rust](https://rustup.rs) 1.89 or newer.
To keep the screen still, end the command with `| HELLO_STILL=1 sh`.

Breakout 3D needs a window of at least 64x22 and a 256 color terminal. It plays
sounds with `afplay`, `paplay`, `pw-play` or `aplay`, and beeps if there is none.
Press `m` in the game to mute, or end the command with `| HELLO_MUTE=1 sh`.

When the owner opens an issue, Claude fixes it and publishes a new release
([workflow](.github/workflows/claude.yml)). To retry an issue, close and reopen it.

The app is written in Rust, with no dependencies and no unsafe code. It uses
`curl` for Hacker News and `stty` for the terminal. `sh test.sh` runs all checks.
