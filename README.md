# JOONS Developer

Build a small MCP server and check its behavior from a Rust CLI. The included server reads a synthetic record. You can run the entire example locally without an API key or any other JOONS module.

**Source release 261218** · [MIT license](LICENSE) · [Tool manifest](module.json) · [Contract](contract.json) · [Contributor guide](AGENTS.md)

Maintainers: start with the [maintenance manual](MAINTENANCE.md) for source maps, contract failures, safe local probes and compatibility boundaries. For a missing bundled example run `doctor`; for a changed tool or result inspect the contract before updating it.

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
| developer.info | {} | Revision, build commit, platform and example availability |
| developer.guide | {} | Grill-me planning guide for medium-or-larger work |
| developer.check | {} | Bundled example contract plus external program availability on this computer |
| developer.context7_resolve | {"libraryName":"React","query":"useState basic example"} | Public library IDs from anonymous Context7 |
| developer.context7_docs | {"libraryId":"ID from resolve","query":"useState basic example"}; optional language, version | Public documentation from Context7 |

The info, guide, check, serena and Context7 tools are read-only; the external
tool wrappers below require approval for write/control work. The
client cannot supply an arbitrary executable for the bundled example. MCP
`developer.check` still probes that example, and also reports whether `serena`,
`cargo`, `cargo-nextest`, `cargo-generate`, `cargo-deny`, `prek`, `just`,
Node.js/`npx` and the promptfoo Node requirement are available. Missing or
incompatible programs make the MCP check return `NOT_CONFIGURED` instead of a
bare `OK`. The CLI `check` command remains the bundled-example contract probe.
The serve command waits for an MCP client. Use check for an immediate result. The book command prints a menu fragment containing local absolute paths. Regenerate it if you move the binary and keep it out of public commits.

## Create and test a new server

Install cargo-generate to use the [template](template). Choose an unused folder name and run the commands from the repository root.

```sh
cargo generate --path template --name hello-module --vcs none --silent --destination ../
cargo build --release --manifest-path ../hello-module/Cargo.toml
./target/release/joons-developer check --server ../hello-module/target/release/hello-module --contract ../hello-module/contract.json
```

Append .exe to both executable paths on Windows. Edit the generated tool and its contract together. A contract contains the tool name, JSON arguments, exact input schema and expected structuredContent. The CLI checks the read-only hint and compares the schema and response as JSON values. Use stable fixtures without generated timestamps or random IDs.

## Multi-tool modules

Run this after building the whole workspace. The bundled example must be next to the server.

```sh
./target/release/joons-developer check --server ./target/release/joons-developer --module module.json --contract developer.contract.json
```

Use [developer.contract.json](developer.contract.json) for a version 1 suite. Set args to an array of literal process arguments. With --module, the [module schema](developer/module.schema.json) supplies the serve argument and binds the complete set of tool IDs. The selected executable always comes from --server. Only use trusted contracts. Each entry requires tool, arguments and exactly one of expected (exact structured JSON) or output_schema (a self-contained JSON Schema with format validation). The optional schema pins the exact advertised input schema. The probe validates the arguments and checks any advertised output schema. File and network schema retrieval are disabled.

The suite must cover every advertised tool. The checker calls read-only cases. Mark write-capable tools such as developer.just metadata_only with empty arguments and their pinned schema so the checker validates the declaration without running the action. Use a separate suite per scenario. For a live snapshot constrain CPU to a number between 0 and 100 and use date-time for timestamps. Check relationships such as available bytes versus total bytes in module tests. Keep the original single-tool contract for the no-argument example.

Repeat --pass-env KEY on the trusted CLI to inherit selected PATH, HOME, USERPROFILE, SSH_AUTH_SOCK, XDG_CONFIG_HOME or APPDATA values. Avoid passing SSH access during fixture tests. The MCP interface always runs the bundled example with no extra environment.

Only pass a trusted local executable. It runs with your operating system permissions. The read-only hint is a server declaration, not an operating system sandbox. The probe clears inherited environment variables by default except SystemRoot on Windows and times out after 15 seconds.

## Troubleshooting

| Result | Next step |
|---|---|
| SERVER_MISSING or SPAWN_FAILED | Check the path and execution permissions. |
| INITIALIZE_FAILED or LIST_FAILED | Verify that stdout carries only MCP messages. |
| CONTRACT_MISSING or INVALID_CONTRACT | Check the file path and JSON fields. |
| TOOL_MISSING or READ_ONLY_HINT_REQUIRED | Inspect the tool catalog and annotations. |
| SCHEMA_CHANGED or RESULT_CHANGED | Review the observed contract before changing the fixture. |
| INVALID_MANIFEST or MANIFEST_MISMATCH | Check the module version, tool set and arguments. |
| CATALOG_CHANGED or OUTPUT_SCHEMA_CHANGED | Compare the complete catalog and live result with the suite. |
| CALL_FAILED, TOOL_ERROR or TIMEOUT | Inspect the server separately and check the request. |

A failed check exits with code 1. Invalid CLI arguments exit with code 2. The optional justfile provides build, check, ci, inspect, new and package commands. The inspect recipe requires the MCP Inspector CLI. The package recipe uses tar to create a local archive.


## Mixed tool contracts

A version 1 manifest defaults to read-only calls. Require at least one safe call.
For each state-changing tool declare `"metadata_only": true` and an exact
`input_schema` object. The live annotations must explicitly set readOnlyHint
to false and destructiveHint to true. Both probes validate the full catalog
before calling only read-only tools. Neither probe authorizes changes.
Older checkers reject the extended manifest. Upgrade both before use.

Developer requires --module and a matching contract entry with metadata_only
set to true, the same schema in schema, empty arguments and no expected or
output_schema field. Release records skipped mutation IDs in the receipt.
JOONS_CONTRACT_PROBE=1 selects an isolated stdio test configuration on
supporting servers. This does not validate a live deployment or OAuth.


## External developer tools

`developer.generate` (cargo-generate), `developer.forecall` (Forecall CLI),
`developer.promptfoo` (promptfoo), `developer.prek` (prek),
`developer.nextest` (cargo-nextest) and `developer.deny` (cargo-deny) wrap
external programs without a shell: arguments are passed through, but output is
not byte-transparent. Each buffered stdout and stderr stream is decoded with
lossy UTF-8 and, if its decoded byte length exceeds 65,536, sliced at byte
65,536 and suffixed with `...[truncated]`. Invalid bytes are replaced; slicing
through a multibyte character can panic. The exit code is reported separately.
Write/control tools require user approval at the gateway. Short descriptions
only; detail lives in `docs/dev-tools.md`, read via `developer.guide`
with `topic=tools` when stuck.

## Anonymous Context7 documentation

Resolve a library first, then pass a returned ID to docs. These tools send
only the supplied public library name/ID and question to the fixed official
`https://mcp.context7.com/mcp` endpoint over MCP Streamable HTTP. No account,
API key, configurable URL or shell is used. Never send secrets, personal data,
private code or confidential project details. Redirects and inherited proxies
are disabled; TLS verification stays enabled.

Results preserve the upstream MCP result inside `{ok, endpoint, upstream_tool,
result}`. Network, HTTP auth/rate-limit and protocol errors fail explicitly;
requests have a 30-second total deadline and no application retries.
See `developer.guide` with `topic=tools` for exact errors and CLI equivalents.
Anonymous service availability/limits are external and not guaranteed.
Existing local functions still work without network. The complete module-bound
contract check sets `JOONS_CONTRACT_PROBE=1` internally and exercises synthetic
Context7 results without HTTP; it is not evidence of a live query.
