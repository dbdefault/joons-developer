# JOONS Developer maintainer manual

This manual describes source revision 261218. Start with [AGENTS.md](AGENTS.md) and the [README](README.md); commands below are maintenance examples, not evidence that any check has run. Never commit credentials, real user paths or generated outputs. Only maintainers publish.

## Architecture and boundaries

The [workspace](Cargo.toml) contains the CLI/server and example; the [template](template) is independently usable. [developer/src/main.rs](developer/src/main.rs) defines `Action`, the stdio MCP tools and external-program wrappers. [developer/src/lib.rs](developer/src/lib.rs) implements contracts, probing and reports. [example/src/main.rs](example/src/main.rs) implements the synthetic `sample.read` server. The [single contract](contract.json), [suite](developer.contract.json), [manifest](module.json), and [module schema](developer/module.schema.json) are separate inputs.

Developer checks a trusted local server's declared MCP catalog and behavior; it does not package, authenticate or activate it. A read-only annotation is a declaration, not an OS sandbox. The selected executable runs with the caller's privileges. Release owns packaging, receipts and local activation; Deploy coordinates hosts. A passing isolated contract probe does not prove a live deployment, service integration or OAuth.

## Setup and invocation

Install Git, Rust supporting edition 2024, Cargo and a native linker. In a trusted checkout, the README bootstrap is `cargo build --workspace --release --locked`. The following examples assume the resulting binaries exist; use `.exe` on Windows and keep `example` beside `joons-developer`.

```sh
./target/release/joons-developer doctor
./target/release/joons-developer check
./target/release/joons-developer check --server ./target/release/joons-developer --module module.json --contract developer.contract.json
./target/release/joons-developer serve
```

`doctor` reports platform and example availability. The default `check` starts the example over stdio, lists its tools and calls `sample.read` with `{"key":"demo"}`; the synthetic record contains `JOONS 3.0`. Success reports `module`, `revision`, `ok` and `code`; failed checks exit 1 and invalid CLI arguments exit 2. `serve` waits for an MCP client, not a one-shot check. `developer.info` and `developer.check` accept `{}`; MCP `developer.check` also returns per-program availability. `developer.guide` accepts `{}`, `{"topic":"tools"}` and optional `target_pc`. External wrappers pass argv through without a shell and report exit status, but their output is lossy and bounded as described below; access differs by tool, and write/control tools require gateway approval. See [tool details](docs/dev-tools.md).

## Contract repair walkthrough

1. Use the bundled synthetic check above, without private files, credentials or passed environment. Compare its JSON and exit status with the README, not a generated example presented as a test result.
2. For a trusted server, use `check --server PATH --contract PATH`; add `--module module.json` for a suite bound to the complete manifest tool set. The server path selects the executable. Single contracts pin the tool, arguments, input schema and structured result.
3. Suite version 1 requires entries with a tool and arguments, and exactly one of `expected` or `output_schema` for a called tool. Optional `schema` pins advertised input schema. Literal process arguments are in `args`. Schemas are self-contained; remote and file schema retrieval are disabled. The full tool set and declared access are checked before calls.
4. For a mixed manifest, mutation entries use `metadata_only: true`, an exact `input_schema`, and matching suite entries with `metadata_only: true`, identical `schema`, empty arguments and neither result field. The server must advertise `readOnlyHint=false` and `destructiveHint=true`; at least one safe tool must actually be called. No mutation is authorized by this check.

Environment is cleared; on Windows the probe supplies `SystemRoot` when available and sets `TEMP` and `TMP` to the system temporary directory. Repeat `--pass-env KEY` only for supported keys deliberately needed by a trusted fixture. Timeout is 15 seconds. Avoid passing SSH access to fixture probes. `book` prints local absolute paths: regenerate after moving and do not commit its output.

## Failure matrix

| Symptom | Inspect and repair |
|---|---|
| `SERVER_MISSING`, `SPAWN_FAILED` | Executable location, companion placement and permissions. |
| `INITIALIZE_FAILED`, `LIST_FAILED` | Stdio framing; stdout must carry MCP messages only. |
| `CONTRACT_MISSING`, `INVALID_CONTRACT` | Path, JSON, suite version and required fields; no empty, duplicate or entirely metadata-only suite. |
| `TOOL_MISSING`, `READ_ONLY_HINT_REQUIRED` | Catalog and annotations before changing a fixture. |
| `SCHEMA_CHANGED`, `RESULT_CHANGED`, `OUTPUT_SCHEMA_CHANGED` | Compare the live schema or structured result to the reviewed contract; decide whether behavior or contract is wrong. |
| `INVALID_MANIFEST`, `MANIFEST_MISMATCH`, `CATALOG_CHANGED` | Manifest version, complete IDs, process arguments and matching suite. |
| `CALL_FAILED`, `TOOL_ERROR`, `TIMEOUT` | Request and server behavior; reproduce separately with a safe input. |

## Versions, upgrades and checks

The embedded revision is `261218`; the suite schema is version 1. Older Developer and Release checkers reject extended mixed contracts, so upgrade both to compatible builds before relying on metadata-only entries. Release's default empty-object smoke probe is narrower than Developer's argument and result checks; neither proves live OAuth or activation.

For an actual code repair follow [AGENTS.md](AGENTS.md): reproduce, inspect the failing path, state a root-cause hypothesis, repair and rerun the reproduction and affected tests. Its contributor checks include `cargo fmt --all --check`, `cargo test --workspace --locked`, `cargo build --workspace --release --locked` and the bundled check; template changes additionally require a generated project outside the repository and its contract check. Review schema changes explicitly. On an incompatible upgrade, preserve the previous trusted binaries and matching contracts and return to that matched set rather than silently weakening checks. Report exact revision, platform, commands, results and anything not verified.

## Complete MCP catalog

These are all thirteen IDs in [module.json](module.json). The annotations are in `Developer` in [developer/src/main.rs](developer/src/main.rs). `args` is an array of literal strings, not a shell command; `cwd` is an optional working-directory string or null. The default input is `{"args":[],"cwd":null}` for wrappers. Individual tools can require explicit values, as described below.

| ID | Input and behavior | Access and external dependency |
|---|---|---|
| `developer.info` | `{}`; identity, commit, OS, architecture and `sample_present`. | Read-only; no external program. |
| `developer.check` | `{}`; bundled example plus per-program availability (`found` / `not_installed` / `incompatible`). Missing tools yield `NOT_CONFIGURED`, not a bare `OK`. Isolated `JOONS_CONTRACT_PROBE=1` keeps the sample-only OK shape. | Read-only declaration; executes bundled example and looks up stock programs. |
| `developer.serena` | `{}`; starts Serena and returns its tools list. | Read-only declaration; external `serena` on PATH, GPL-3.0, `ide-assistant` context. Missing `serena` returns `NOT_CONFIGURED`. |
| `developer.guide` | `{}`, `{"topic":"tools"}` or optional `target_pc`; embedded planning or tools guide. Unknown fields return structured `INVALID_ARGUMENT` with `allowed_arguments` `topic`, `target_pc`. | Read-only, no external program. |
| `developer.context7_resolve` | Nonempty `libraryName`, `query` strings for live calls; upstream `resolve-library-id`. | Read-only, open-world; anonymous official Context7 HTTP. |
| `developer.context7_docs` | Nonempty `libraryId`, `query` strings for live calls; optional `language`, `version` forwarded when supplied; upstream `query-docs`. | Read-only, open-world; anonymous official Context7 HTTP. |
| `developer.generate` | `args`, `cwd`; passes arguments to `cargo generate`. | Metadata-only in manifest; writes files and requires approval, cargo and cargo-generate required. Missing programs return `NOT_CONFIGURED`. |
| `developer.forecall` | `args`, `cwd`; passes to `npx -y forecall`. | Read-only annotation; `npx`/Node required; `npx -y` can obtain a package. |
| `developer.promptfoo` | `args`, `cwd`; passes to `npx -y promptfoo`. | Metadata-only; approval required; may call model APIs and incur external effects. Requires Node.js `^22.22.2 \|\| ^24.15.0 \|\| >=26`; older Node returns `incompatible`. |
| `developer.prek` | `args`, `cwd`; passes to `prek`. | Metadata-only; approval required; hooks may modify files. Missing `prek` returns `NOT_CONFIGURED`. |
| `developer.just` | Absolute `cwd` and explicit `args` with a nonblank first argument, such as `["--list"]`. | Metadata-only. Requires approval and a trusted project. The local CLI passes arguments through and does not enforce the MCP absolute working directory and first argument checks. Recipes can run code and modify files. |
| `developer.nextest` | `args`, `cwd`; passes to `cargo nextest`. | Metadata-only; approval required; runs test code. Requires cargo and cargo-nextest; otherwise `NOT_CONFIGURED`. |
| `developer.deny` | `args`, `cwd`; passes to `cargo deny`. | Read-only annotation; cargo and cargo-deny required. |

The wrapper implementation `spec`, `run_tool` and `run_external` selects the program without a shell. `JOONS_DEVELOPER_<UPPERCASE_KEY>_CMD` overrides its program, not its prefix arguments. Its result contains `ok`, `program`, `argv`, `exit_code`, `stdout`, `stderr`, `elapsed_ms` on execution; spawn errors include `error` and a null exit code. `run_external` buffers each stream to completion, converts it with `String::from_utf8_lossy` (invalid UTF-8 is replaced), and independently checks the decoded string's byte length. For a decoded stream longer than 65,536 bytes, it keeps the longest prefix ending on a UTF-8 character boundary at or before byte 65,536 and appends `...[truncated]`. The marker adds bytes beyond the retained prefix. The process buffers the full stream before truncation, so this limit does not bound memory use. The exit code is separate from the truncated text. The wrapper timeout is 600 seconds, distinct from the 15-second MCP contract probe. With `JOONS_CONTRACT_PROBE=1`, wrappers return isolated synthetic output instead of running external programs; Serena likewise reports zero synthetic tools. Do not claim a dependency was exercised on that basis. See [docs/dev-tools.md](docs/dev-tools.md) for tool-specific usage.

## Exact CLI reference

Run `joons-developer --help` on the actual binary for the installed parser version. Revision 261218 defines:

```text
joons-developer doctor
joons-developer book
joons-developer check [--server PATH] [--contract PATH] [--module PATH] [--pass-env KEY ...]
joons-developer guide
joons-developer run TOOL [--cwd DIR] [ARGS ...]
joons-developer serena [--project PATH]
joons-developer context7-resolve --library-name NAME --query PUBLIC_QUESTION
joons-developer context7-docs --library-id ID --query PUBLIC_QUESTION [--language LANGUAGE] [--version VERSION]
joons-developer serve
```

`--module` requires both `--server` and `--contract`; `--pass-env` requires `--server`. Permitted keys are `PATH`, `HOME`, `USERPROFILE`, `SSH_AUTH_SOCK`, `XDG_CONFIG_HOME`, and `APPDATA`; other keys return `ENV_NOT_ALLOWED`. `run` accepts `generate`, `forecall`, `promptfoo`, `prek`, `nextest`, or `deny`; an unknown key fails. `serena --project` is CLI-only; the MCP `developer.serena` takes no project argument. Build dependencies include `rmcp`, `serde`, `tokio`, `serde_json`, `clap`, `anyhow` and `jsonschema`; see [developer/Cargo.toml](developer/Cargo.toml) and [Cargo.toml](Cargo.toml).

## Worked synthetic failure and repair

### Context7 transport maintenance

`developer/src/context7.rs` owns the typed arguments, fixed endpoint,
validation, isolated probe, HTTP transport and result/error envelope.
The guide describes privacy and failure behavior. Only these two tools create
HTTP clients; registration, guides, bundled checks and other local functions
must remain usable offline. Contract probes return `probe:true` and synthetic
upstream-shaped results before any HTTP client is constructed.
Argument fields default to empty strings to support Release's empty-object
offline probes; live calls reject missing/blank values before connecting.

The implementation enables rmcp's Streamable HTTP reqwest transport and adds
reqwest 0.13 with rustls TLS and its default AWS-LC provider. Default reqwest
features are off: no cookies, automatic proxy inheritance or OAuth support is
enabled. Certificate verification uses platform trust. Windows and Linux
share the same Rust implementation; no curl, Node or shell command is involved.
Cargo.lock pins the transitive HTTP/TLS dependencies.

Run `cargo test -p joons-developer --locked context7::tests` for synthetic
request mapping, empty-input rejection, offline probe marking, JSON/SSE
responses, upstream tool errors and HTTP rejection coverage. Local mock HTTP
servers bind ephemeral loopback ports and are joined; tests use no public
network. Run the full suite and module-bound contract after a catalog change.
For a live check use only a generic public query and a library ID returned
by resolve; do not send source files or environment values. A live failure
never justifies adding credentials, changing the endpoint or weakening TLS.
HTTP diagnostic bodies are deliberately omitted from local error results.

The following are source-derived expectations, not a recorded execution. With the bundled example alongside the checker, [contract.json](contract.json) supplies:

```json
{"tool":"sample.read","arguments":{"key":"demo"},"expected":{"key":"demo","value":"JOONS 3.0"}}
```

The actual contract also pins the complete input schema: object, required string `key`, no additional properties. `Sample::read` in [example/src/main.rs](example/src/main.rs) returns structured content `{"key":"demo","value":"JOONS 3.0"}` for this input. `check` should report `{"module":"JOONS Developer 261218","revision":"261218","ok":true,"code":"OK"}` and exit 0. For `{"key":"other"}`, the example instead returns structured error `{"code":"NOT_FOUND"}`; the checker would report `TOOL_ERROR`, not a successful negative-test assertion.

Suppose a reviewed synthetic fixture accidentally expects `{"key":"demo","value":"changed"}`. Evidence is `RESULT_CHANGED` with exit 1. Trace `probe` in [developer/src/lib.rs](developer/src/lib.rs): it compares the returned structured JSON to `expected` after the call. Compare `Sample::read` and the intended contract; if the fixture is wrong, repair its expected value, not the server. Regression: with authorization rerun the exact trusted check, then the affected locked tests; confirm `OK`, and retain a negative test proving an incorrect expected result still fails. If the intended API really changed, review and update the implementation and consumers rather than automatically accepting observed output.

## Evidence-to-repair map

Each regression command below is a future authorized check, not an assertion it passed here.

| Evidence | Source and cause to investigate | Repair and regression |
|---|---|---|
| `sample_present:false` or `SERVER_MISSING` | `sample` / `info` and `check` in [developer/src/lib.rs](developer/src/lib.rs) resolve the sibling executable. | Restore the trusted matching companion beside the CLI. Run `doctor` and default `check`; verify both exit 0. |
| `INVALID_CONTRACT` | `Suite::parse`: duplicate IDs, invalid version, ambiguous `expected`/`output_schema`, malformed metadata or no safe call. | Correct the reviewed contract. Run its exact `check` and `cargo test --workspace --locked`; preserve rejection coverage. |
| `MANIFEST_REQUIRED`, `MANIFEST_MISSING`, `MANIFEST_MISMATCH` | `check` / `Suite::bind` require a matching manifest for metadata-only entries. | Supply the intended manifest and reconcile exact IDs, args and schemas. Rerun the module-bound check, including a mismatched-schema negative case. |
| `MUTATION_HINT_REQUIRED` or `READ_ONLY_HINT_REQUIRED` | `probe` validates live annotations before calling anything. | Correct the server annotation or reviewed classification; never mark a mutating operation safe just to pass. Check both good and bad annotations. |
| `INVALID_ARGUMENTS`, `SCHEMA_CHANGED`, `OUTPUT_SCHEMA_CHANGED` | `probe` validates arguments, pinned input schema and declared/expected output schemas. | Fix actual schema or fixture according to the intended API; rerun both valid and invalid synthetic cases. |
| `RESULT_MISSING`, `TOOL_ERROR`, `CALL_FAILED` | `probe` requires structured content and a non-error tool response. | Inspect server response and transport; fix the actual server or safe fixture, then run the exact call and full catalog check. |
| `ENV_NOT_ALLOWED` | `probe` rejects pass-through names outside its allowlist. | Remove the unsupported request or deliberately revise the reviewed interface; check no unintended secrets reach the child. |
| `timed out after 600s` or program not runnable | `run_external` spawn/timeout path; this is not the 15-second `check` timeout. | Diagnose external executable, PATH, arguments and working directory; rerun a safe synthetic invocation and missing-program regression. Do not silently install software. |

## Handoff for release and rollback

Package Developer with its `example` companion via Release's `ci --include-bin example`; otherwise doctor/default check cannot find the sibling after installation. Release validates the declared catalog with empty safe calls and records metadata-only IDs, but the Developer suite additionally pins schemas and results. Deploy distributes a trusted Release package and verifies activation; it does not repair this contract. On a failed upgrade, retain the prior trusted Developer binary, companion, suite and manifest as a matched set; an operator uses the installation system's documented rollback, then reconnects and reruns doctor, default check and the appropriate full suite on the restored target. A successful synthetic suite is not live external-program, API, OAuth or deployment evidence.

## GitHub branch, review, evidence and revert

For an authorized change, use GitHub's branch selector to create a separate branch from the intended base; edit only the intended files, review the diff and commit with `[skip ci]` as [AGENTS.md](AGENTS.md) requires. Open a pull request against the intended base, describe the contract impact, and request review. Do not merge or publish without the relevant authorization.

On the PR's Checks and conversation pages inspect the actual check names, commit SHA, conclusions and logs; a missing, skipped or pending check is not a pass. No GitHub workflow is present in this source snapshot, and `[skip ci]` may prevent checks, so do not assume a hosted runner performed the required checks. GitHub-only editing and review cannot by themselves establish the native `fmt`, locked test/build, bundled check or template check required by AGENTS; obtain and report their actual platform, command, exit status and tested commit from an authorized native runner, or mark them unverified.

If a merged change must be undone and the authorized maintainer permits it, use the merged PR's GitHub **Revert** button when available to create a revert PR; review its diff and check evidence before merging. If GitHub cannot create that revert, request an authorized maintainer to prepare a revert branch and PR; do not rewrite shared history. Reverting source does not roll back an installed Developer binary: use the operator rollback procedure and verify the restored target separately.
