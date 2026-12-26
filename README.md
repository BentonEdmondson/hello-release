# hello-release

```sh
curl -fsSL https://raw.githubusercontent.com/BentonEdmondson/hello-release/main/run.sh | sh
```

Runs the latest release of a tiny interactive terminal app. Nothing is installed.

## How a change ships

1. The owner opens an issue.
2. `claude.yml`: Claude writes the change, opens a PR, and merges it once CI passes.
3. `release.yml`: the merge is tested again, versioned from the PR title, and published.

To have Claude file the issue as well, as `claude[bot]`:

```sh
gh workflow run claude.yml -f title="Add a goodbye option" -f body="Details..."
```

Close and reopen an issue you opened to retry it. Run `sh test.sh` to test locally (needs `shellcheck`).
