# JOONS Developer

Build a small MCP server and check its behavior from a Rust CLI. The included server reads a synthetic record. You can run the entire example locally without an API key or any other JOONS module.

**Source release 261218** · [MIT license](LICENSE) · [Tool manifest](module.json) · [Contract](contract.json) · [Contributor guide](AGENTS.md)

## Quick start

Install Git, a Rust toolchain supporting edition 2024, Cargo and a native linker. Run these commands from a terminal.

```sh
git clone https://github.com/dbdefault/joons-developer.git
cd joons-developer
cargo build --workspace --release --locked
./target/release/joons-developer doctor
./target/release/joons-developer check
```

On Windows, use the same Git and Cargo commands, then run these commands in PowerShell.

```powershell
.\target\release\joons-developer.exe doctor
.\target\release\joons-developer.exe check
```

Keep the example executable next to joons-developer if you move them. The doctor command reports the platform and whether the example is present. The check command starts the example over stdio, lists its tools and calls sample.read with the key demo. A successful check exits with code 0 and prints this JSON, with field order subject to change.

```json
{"module":"JOONS Developer 261218","revision":"261218","ok":true,"code":"OK"}
```

## Connect an MCP client

Merge this entry into your client's MCP settings. Use an absolute path. On Windows, use the .exe suffix and double the backslashes inside JSON strings. Restart the connection after changing the path.

```json
{
  "mcpServers": {
    "joons-developer": {
      "command": "/absolute/path/joons-developer/target/release/joons-developer",
      "args": ["serve"]
    }
  }
}
```

| Tool | Arguments | Result |
|---|---|---|
| developer.info | {} | Revision, platform and example availability |
| developer.check | {} | Contract check for the bundled example |

Both tools are read-only. The client cannot supply an arbitrary executable. The serve command waits for an MCP client. Use check for an immediate result. The book command prints a menu fragment containing local absolute paths. Regenerate it if you move the binary and keep it out of public commits.

## Create and test a new server

Install cargo-generate to use the [template](template). Choose an unused folder name and run the commands from the repository root.

```sh
cargo generate --path template --name hello-module --vcs none --silent --destination ../
cargo build --release --manifest-path ../hello-module/Cargo.toml
./target/release/joons-developer check --server ../hello-module/target/release/hello-module --contract ../hello-module/contract.json
```

Append .exe to both executable paths on Windows. Edit the generated tool and its contract together. A contract contains the tool name, JSON arguments, exact input schema and expected structuredContent. The CLI checks the read-only hint and compares the schema and response as JSON values. Use stable fixtures without generated timestamps or random IDs.

Only pass a trusted local executable that starts a stdio MCP server without arguments. It runs with your operating system permissions. The read-only hint is a server declaration, not an operating system sandbox. The probe clears inherited environment variables except SystemRoot on Windows and times out after 15 seconds.

## Troubleshooting

| Result | Next step |
|---|---|
| SERVER_MISSING or SPAWN_FAILED | Check the path and execution permissions. |
| INITIALIZE_FAILED or LIST_FAILED | Verify that stdout carries only MCP messages. |
| CONTRACT_MISSING or INVALID_CONTRACT | Check the file path and JSON fields. |
| TOOL_MISSING or READ_ONLY_HINT_REQUIRED | Inspect the tool catalog and annotations. |
| SCHEMA_CHANGED or RESULT_CHANGED | Review the observed contract before changing the fixture. |
| CALL_FAILED, TOOL_ERROR or TIMEOUT | Inspect the server separately and check the request. |

A failed check exits with code 1. Invalid CLI arguments exit with code 2. The optional justfile provides build, check, ci, inspect, new and package commands. The inspect recipe requires the MCP Inspector CLI. The package recipe uses tar to create a local archive.
