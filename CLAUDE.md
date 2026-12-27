# hello-release

A tiny interactive terminal app, written in Rust.

- `src/`: the app. No dependencies and no unsafe code; keep it that way.
- `run.sh`: what people pipe into `sh`, written in POSIX sh. It runs the program from the latest release,
  or builds it from the release's source.
- `release.sh`: builds the release files into `dist/`.
- `test.sh`: all checks. Run `sh test.sh`, and add a case for every behaviour change.

To release: bump `version` in `Cargo.toml` (semver), run `sh test.sh` (which also updates `Cargo.lock`),
commit, push to `main`, run `sh release.sh`, then run
`gh release create vX.Y.Z dist/* --target main --notes "<what changed>"`.

When you comment "Working on this" on an issue, never post that phrase alone. Follow it in the same comment
with a short summary, in your own words, of what you are about to change for that issue.
