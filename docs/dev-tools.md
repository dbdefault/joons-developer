# Developer tools guide

Eight external pure programs, wrapped transparently, plus the
Serena probe and two anonymous Context7 documentation tools. Generic wrapper arguments pass through unchanged, one argv
entry each; stdout, stderr and exit code return as-is. Nothing is ranked, filtered or summarized. If a program
is missing, the error names it; install it, do not work around it.
Program path override: `JOONS_DEVELOPER_<KEY>_CMD`. For `forecall` and `promptfoo` (default launcher: `npx`), this override replaces only the launcher executable and preserves the `npx` prefix arguments, so provide an `npx`-compatible launcher rather than a standalone CLI.

## Tool names

Tool names are dot-separated (`developer.info`, `developer.guide`). The JOONS 3.0 gateway also exposes an underscore alias for every tool (`developer_info`, `developer_guide`) for clients that require underscores. Both names call the same tool with the same arguments; use the dotted name in docs, contracts and this guide.

## Standard order for new-module work

1. `developer.generate` — scaffold from the template.
2. Write code. Contract test first for new tools.
3. `developer.prek` — fmt/clippy/test gate before commit.
4. `developer.nextest` — full test run, fast.
5. `developer.deny` — license/advisory check before release.
6. `developer.forecall` — tool-description quality before deploy.
7. `developer.promptfoo` — only when measuring tool-choice accuracy.

## Each tool

### developer.context7_resolve / developer.context7_docs (Context7, read-only)
Resolve first with `{"libraryName":"React","query":"useState basic example"}`.
Choose a returned ID, then query docs with
`{"libraryId":"/facebook/react","query":"useState basic example"}`.
The ID above is illustrative; use the actual resolve result.
Docs also accepts optional `language` and `version` strings and forwards them
unchanged when supplied (omitted values are not sent). For example add
`"language":"TypeScript","version":"19"`; do not append the version to the ID.
Only public documentation questions may be sent. Never include credentials,
personal data, proprietary code or confidential project context. These tools
send the supplied strings to the external Context7 service; they cannot
determine whether your text is confidential.

The fixed endpoint is `https://mcp.context7.com/mcp`, using MCP Streamable HTTP
with no accounts, keys, Authorization header, shell or configurable URL.
Redirects and proxy inheritance are disabled. TLS certificates are verified.
Resolve calls upstream `resolve-library-id`; docs calls `query-docs`.
Each result has `ok`, `endpoint`, `upstream_tool` and the unchanged upstream
MCP `result` (including text content and structured content when supplied).
Upstream tool errors remain MCP errors. Local failures have `ok:false`,
`code`, `stage`, `endpoint` and a generic note; upstream HTTP diagnostic
bodies are not echoed. Empty inputs fail with `INVALID_ARGUMENTS`.
Initialization/call failures (network, HTTP auth/rate limits, malformed
protocol responses) return `UPSTREAM_UNAVAILABLE`, not empty docs.
There are no application retries or automatic session-expiry replays;
the SDK may reconnect interrupted SSE streams. The whole operation is bounded
to 30 seconds (`TIMEOUT`), including a 10-second connection deadline.
Do not sign in, add keys or repeatedly retry a rejected anonymous request.
Existing local tools do not contact Context7.

`JOONS_CONTRACT_PROBE=1` returns an explicitly marked synthetic result before
creating an HTTP client; it proves offline compatibility, not live availability.
Supply the required strings even for offline probes. Use `{"libraryName":"React","query":"useState"}` for resolve and `{"libraryId":"/facebook/react","query":"useState"}` for docs.
CLI equivalents: `context7-resolve --library-name React --query "useState basic example"`
and `context7-docs --library-id ID --query "useState basic example"`.
The docs CLI also accepts `--language LANGUAGE` and `--version VERSION`.

### developer.generate (cargo-generate, write, approval)
Scaffold a project from a git template.
Example args: `["--git", "<template-repo>", "--name", "joons-xxx"]`
Install: `cargo install cargo-generate`

### developer.forecall (Forecall CLI, read-only)
Score MCP tool descriptions; finds confusing tool pairs.
Example args: `["lint", "tools.json", "--fail-under", "60", "--json"]`
Runs via `npx -y forecall`; needs Node.

### developer.promptfoo (promptfoo, approval)
Measure whether a model picks the right tool from representative tasks.
Example args: `["eval", "-c", "promptfooconfig.yaml"]`
May call model APIs and spend credits; that is why approval is required.
Runs via `npx -y promptfoo`; needs Node.

### developer.prek (prek, approval)
Pre-commit hooks, Rust implementation, reads `.pre-commit-config.yaml`.
Example args: `["run", "--all-files"]` with cwd = repo root.
Hooks may auto-fix files; check `git diff` after.
Install: `cargo install prek` or the official release binary.

### developer.nextest (cargo-nextest, approval)
Parallel Rust test runner.
Example args: `["run", "--locked"]` with cwd = repo root.
Install: `cargo install cargo-nextest --locked`

### developer.deny (cargo-deny, read-only)
Dependency license, duplicate and advisory checks. This command may fetch advisory data and write to its cache even though it leaves project sources unchanged.
Example args: `["check"]` with cwd = repo root.
Install: `cargo install cargo-deny --locked`

### developer.mergiraf_solve (Mergiraf, write, approval)
Run `mergiraf solve` on demand for one conflicted file, which it may rewrite in
place. This does not install a merge driver or edit Git configuration or attributes.
Example: `{"path":"src/lib.rs","cwd":"/work/project","keep_backup":true}`.
`cwd` is optional. `keep_backup` defaults to `false`; set it to `true` to retain
the original as an `.orig` file. Use a Mergiraf version whose `solve --help`
lists `--keep-backup`. Set `MERGIRAF_BIN` to override `mergiraf` on `PATH`.
A missing executable returns `EXECUTABLE_NOT_FOUND`. Review the file after use,
even if Mergiraf reports remaining conflicts.

### developer.serena (Serena MCP probe, read-only)
Probe the external Serena MCP server (oraios/serena, GPL-3.0) over
stdio with the ide-assistant context. The probe lists the tools advertised by
the installed Serena version, which may include file-editing tools. It does
not invoke them. The optional project path is CLI-only. The MCP probe takes
no arguments.
Install: `uv tool install --python 3.12 --from git+https://github.com/oraios/serena serena-agent`

## Rules for weaker models

- Read the short tool description first. Read this guide only when stuck.
- One tool at a time. Read its exit code before the next step.
- Count a real command as successful only with `ok:true` and `exit_code:0`.
  Stop and report a nonzero, null or missing exit code. Check for a timeout
  or launch failure before retrying. An isolated probe does not run the
  command and cannot establish success.
- Never invent flags. If unsure, run the tool with `["--help"]` first
  (read-only tools) or ask.


### developer.just (write)

Install [just](https://github.com/casey/just) on the selected computer. Use an absolute project directory on that computer and one argument per array entry. Only run trusted justfiles. Even listing recipes may evaluate project settings.

- List recipes with `{"cwd":"/work/project","args":["--list"]}`.
- Run a recipe with `{"cwd":"/work/project","args":["check"]}`.
- Override the executable with `JOONS_DEVELOPER_JUST_CMD` if necessary.
