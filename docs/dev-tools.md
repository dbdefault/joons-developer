# Developer tools guide

Six external pure programs, wrapped transparently, plus the
Serena probe. Wrapper arguments pass through unchanged, one argv
entry each; stdout, stderr and exit code return as-is. Nothing is ranked, filtered or summarized. If a program
is missing, the error names it; install it, do not work around it.
Program path override: `JOONS_DEVELOPER_<KEY>_CMD`. For `forecall` and `promptfoo` (default launcher: `npx`), this override replaces only the launcher executable and preserves the `npx` prefix arguments, so provide an `npx`-compatible launcher rather than a standalone CLI.

## Standard order for new-module work

1. `developer.generate` — scaffold from the template.
2. Write code. Contract test first for new tools.
3. `developer.prek` — fmt/clippy/test gate before commit.
4. `developer.nextest` — full test run, fast.
5. `developer.deny` — license/advisory check before release.
6. `developer.forecall` — tool-description quality before deploy.
7. `developer.promptfoo` — only when measuring tool-choice accuracy.

## Each tool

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
Dependency license, duplicate and advisory checks.
Example args: `["check"]` with cwd = repo root.
Install: `cargo install cargo-deny --locked`

### developer.serena (Serena MCP probe, read-only)
Probe the external Serena MCP server (oraios/serena, GPL-3.0) over
stdio with the ide-assistant context and list its tools. Optional
project path argument.
Install: `uv tool install --python 3.12 --from git+https://github.com/oraios/serena serena-agent`

## Rules for weaker models

- Read the short tool description first. Read this guide only when stuck.
- One tool at a time. Read its exit code before the next step.
- A non-zero exit code means stop and report, not retry blindly.
- Never invent flags. If unsure, run the tool with `["--help"]` first
  (read-only tools) or ask.
