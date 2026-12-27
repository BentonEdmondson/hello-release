# hello-release

A tiny interactive terminal app, written in POSIX sh.

- `hello.sh`: the app.
- `run.sh`: what people pipe into `sh`. It downloads and runs `hello.sh` from the latest release.
- `test.sh`: all checks. Run `sh test.sh`, and add a case for every behaviour change.

To release: bump `VERSION` in `hello.sh` (semver), commit, push to `main`, then run
`gh release create vX.Y.Z hello.sh --target main --notes "<what changed>"`.

When you comment "Working on this" on an issue, never post that phrase alone. Follow it in the same comment
with a short summary, in your own words, of what you are about to change for that issue.
