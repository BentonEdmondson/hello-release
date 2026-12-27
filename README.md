# hello-release

```sh
curl -fsSL https://raw.githubusercontent.com/BentonEdmondson/hello-release/main/run.sh | sh
```

Runs the latest release of a tiny interactive terminal app. Nothing is installed.
To keep the screen still, end the command with `| HELLO_STILL=1 sh`.

When the owner opens an issue, Claude fixes it and publishes a new release
([workflow](.github/workflows/claude.yml)). To retry an issue, close and reopen it.
