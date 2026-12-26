# hello-release

A tiny interactive terminal app, written in POSIX sh.

- `hello.sh`: the app. Keep the line `VERSION="dev"` exactly as it is; the release workflow replaces it.
- `run.sh`: the bootstrapper people pipe into `sh`. It runs the latest release.
- `test.sh`: all checks. Run `sh test.sh`. Add a case for every behaviour change.

PRs are squash-merged and the PR title decides the release: `fix: ...` patch, `feat: ...` minor,
`feat!: ...` major. Other prefixes (`docs:`, `chore:`, `test:`) don't release.

CI fails on PRs from anyone but the owner that change `.github/`, `.claude/`, `run.sh`, `CLAUDE.md`,
`.mcp.json` or `.gitattributes`. If an issue needs that, leave it for the owner.
