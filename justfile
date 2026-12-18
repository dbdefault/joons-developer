# JOONS Developer 261218 — local development only
set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]
suffix := if os() == "windows" { ".exe" } else { "" }
dev := "./target/release/joons-developer" + suffix

default:
    @just --list

build:
    cargo build --release --locked --workspace

doctor:
    {{dev}} doctor

book:
    {{dev}} book

check:
    {{dev}} check

new name='demo-module':
    cargo generate --path template --name {{quote(name)}} --vcs none --silent --destination ../

inspect:
    mcp-inspector --cli ./target/release/example{{suffix}} --method tools/call --tool-name sample.read --tool-arg key=demo

package: build
    {{dev}} check
    tar -czf joons-developer-261218-{{os()}}-{{arch()}}.tar.gz LICENSE README.md module.json contract.json -C target/release joons-developer{{suffix}} example{{suffix}}

ci: build check
    cargo test --locked --workspace
