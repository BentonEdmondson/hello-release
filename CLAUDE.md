# hello-release

A tiny interactive terminal app, written in POSIX sh.

- `hello.sh`: the app.
- `run.sh`: what people pipe into `sh`. It downloads and runs `hello.sh` from the latest release.
- `test.sh`: all checks. Run `sh test.sh`, and add a case for every behaviour change.

To release: bump `VERSION` in `hello.sh` (semver), commit, push to `main`, then run
`gh release create vX.Y.Z hello.sh --target main --notes "<what changed>"`.
