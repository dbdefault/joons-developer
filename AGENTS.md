# Contributor guide

Keep the CLI, example, template and contract independently usable in this repository. Write the documentation and tool descriptions in English. Keep real user files, paths, credentials and build outputs out of commits.

Work on a separate branch. Run cargo fmt --all --check, cargo test --workspace --locked, cargo build --workspace --release --locked and the bundled check from the README. When changing the template, generate a new project outside this repository and run its contract check. Review schema changes explicitly. Preserve the boundary between the trusted CLI and the two read-only MCP tools.

Include [skip ci] in commit messages. Report the commit, platform and test results. Only maintainers publish.
