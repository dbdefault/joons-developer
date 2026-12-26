// JOONS 3.0 · JOONS Developer 261218
use anyhow::Result;
use clap::{Parser, Subcommand};
use rmcp::{
    ServerHandler, ServiceExt,
    handler::server::router::tool::ToolRouter,
    model::{CallToolResult, Implementation, ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router,
    transport::stdio,
};

use rmcp::{handler::server::wrapper::Parameters, schemars};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{path::PathBuf, process::ExitCode};

const REV: &str = "261218";
const MODULE: &str = "JOONS Developer 261218";

#[derive(Parser)]
#[command(name="joons-developer", version=REV, about=MODULE)]
struct Cli {
    #[command(subcommand)]
    action: Action,
}
#[derive(Subcommand)]
enum Action {
    /// Print identity and local sample availability.
    Doctor,
    /// Print a JOONS 3.0 menu fragment for the current installation.
    Book,
    /// Run one read-only probe against a trusted local stdio executable.
    Check {
        #[arg(long)]
        server: Option<PathBuf>,
        #[arg(long)]
        contract: Option<PathBuf>,
        #[arg(long, requires = "server", requires = "contract")]
        module: Option<PathBuf>,
        #[arg(long, requires = "server")]
        pass_env: Vec<String>,
    },
    /// Print the grill-me planning guide for medium-or-larger work.
    Guide,
    /// Run an external pure developer program (generate/forecall/promptfoo/prek/nextest/just/deny).
    Run {
        /// Tool key: generate, forecall, promptfoo, prek, nextest, just, deny.
        tool: String,
        #[arg(long)]
        cwd: Option<String>,
        /// Arguments passed to the program unchanged.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Probe the external Serena MCP (semantic code search/edit) tools list.
    Serena {
        #[arg(long)]
        project: Option<PathBuf>,
    },
    /// Expose developer tools on stdio.
    Serve,
    /// Resolve a public library name with anonymous Context7.
    Context7Resolve {
        #[arg(long)]
        library_name: String,
        #[arg(long)]
        query: String,
    },
    /// Query public Context7 documentation with a resolved library ID.
    Context7Docs {
        #[arg(long)]
        library_id: String,
        #[arg(long)]
        query: String,
        #[arg(long)]
        language: Option<String>,
        #[arg(long)]
        version: Option<String>,
    },
}

use joons_developer::context7::{self, DocsArgs, Request, ResolveArgs};
use joons_developer::{guide, info, report, run_external};

#[derive(Deserialize, schemars::JsonSchema)]
struct RunArgs {
    /// Arguments passed to the program unchanged, one argv entry each.
    #[serde(default)]
    args: Vec<String>,
    /// Working directory for the program.
    #[serde(default)]
    cwd: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct GuideArgs {
    /// Omit for the grill-me planning guide; use "tools" for the developer-tools guide.
    #[serde(default)]
    topic: Option<String>,
}

#[cfg(windows)]
const NPX: &str = "npx.cmd";
#[cfg(not(windows))]
const NPX: &str = "npx";
fn spec(key: &str) -> Option<(&'static str, &'static [&'static str])> {
    match key {
        "generate" => Some(("cargo", &["generate"])),
        "forecall" => Some((NPX, &["-y", "forecall"])),
        "promptfoo" => Some((NPX, &["-y", "promptfoo"])),
        "prek" => Some(("prek", &[])),
        "just" => Some(("just", &[])),
        "nextest" => Some(("cargo", &["nextest"])),
        "deny" => Some(("cargo", &["deny"])),
        _ => None,
    }
}

async fn run_tool(key: &str, a: RunArgs) -> CallToolResult {
    if std::env::var("JOONS_CONTRACT_PROBE").as_deref() == Ok("1") {
        return CallToolResult::structured(json!({
            "ok": true, "probe": true, "tool": format!("developer.{key}"),
            "program": spec(key).map(|s| s.0).unwrap_or(""),
            "note": "isolated contract probe; no live program executed"
        }));
    }
    let (program, prefix) = spec(key).expect("known tool");
    let r = run_external(key, program, prefix, &a.args, a.cwd.as_deref()).await;
    if r["ok"] == true {
        CallToolResult::structured(r)
    } else {
        CallToolResult::structured_error(r)
    }
}
#[derive(Clone)]
struct Developer {
    tool_router: ToolRouter<Self>,
}
#[tool_handler(router=self.tool_router)]
impl ServerHandler for Developer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("joons-developer", REV).with_title(MODULE))
    }
}
#[tool_router]
impl Developer {
    #[tool(
        name = "developer.context7_resolve",
        description = "Resolve a public library name to Context7 IDs anonymously. Public queries only; no secrets or private code.",
        annotations(read_only_hint = true, open_world_hint = true)
    )]
    async fn context7_resolve(&self, Parameters(a): Parameters<ResolveArgs>) -> CallToolResult {
        context7::call(Request::Resolve(a)).await
    }

    #[tool(
        name = "developer.context7_docs",
        description = "Query public Context7 docs by libraryId from context7_resolve, with optional language/version. Public queries only; no secrets or private code.",
        annotations(read_only_hint = true, open_world_hint = true)
    )]
    async fn context7_docs(&self, Parameters(a): Parameters<DocsArgs>) -> CallToolResult {
        context7::call(Request::Docs(a)).await
    }

    #[tool(
        name = "developer.info",
        description = "Read the JOONS Developer revision, build commit and platform.",
        annotations(read_only_hint = true)
    )]
    async fn info_tool(&self) -> CallToolResult {
        CallToolResult::structured(info())
    }
    #[tool(
        name = "developer.serena",
        description = "List the tools advertised by the external Serena MCP server in its ide-assistant context. The probe calls tools/list only after initialization.",
        annotations(read_only_hint = true)
    )]
    async fn serena_tool(&self) -> CallToolResult {
        if std::env::var("JOONS_CONTRACT_PROBE").as_deref() == Ok("1") {
            return CallToolResult::structured(serde_json::json!({
                "ok": true, "probe": true, "tool": "developer.serena",
                "program": "serena", "tool_count": 0,
                "note": "isolated contract probe; no live program executed"
            }));
        }
        let r = joons_developer::serena_probe(None).await;
        if r["ok"] == true {
            CallToolResult::structured(r)
        } else {
            CallToolResult::structured_error(r)
        }
    }
    #[tool(
        name = "developer.guide",
        description = "Read a guide. Default: grill-me planning for medium-or-larger work. topic=tools: developer tools detail when stuck.",
        annotations(read_only_hint = true)
    )]
    async fn guide_tool(&self, Parameters(a): Parameters<GuideArgs>) -> CallToolResult {
        let r = guide(a.topic.as_deref());
        if r["ok"] == true {
            CallToolResult::structured(r)
        } else {
            CallToolResult::structured_error(r)
        }
    }

    #[tool(
        name = "developer.generate",
        description = "Scaffold a new module from a template with cargo-generate. Writes files; approval required. Detail: developer.guide topic=tools.",
        annotations(read_only_hint = false, destructive_hint = true)
    )]
    async fn generate_tool(&self, Parameters(a): Parameters<RunArgs>) -> CallToolResult {
        run_tool("generate", a).await
    }
    #[tool(
        name = "developer.forecall",
        description = "Score MCP tool descriptions with Forecall CLI (lint a tools JSON). Read-only. Detail: developer.guide topic=tools.",
        annotations(read_only_hint = true)
    )]
    async fn forecall_tool(&self, Parameters(a): Parameters<RunArgs>) -> CallToolResult {
        run_tool("forecall", a).await
    }
    #[tool(
        name = "developer.promptfoo",
        description = "Measure whether a model picks the right tool with promptfoo eval. May call model APIs; approval required. Detail: developer.guide topic=tools.",
        annotations(read_only_hint = false, destructive_hint = true)
    )]
    async fn promptfoo_tool(&self, Parameters(a): Parameters<RunArgs>) -> CallToolResult {
        run_tool("promptfoo", a).await
    }
    #[tool(
        name = "developer.prek",
        description = "Run pre-commit hooks with prek (fmt/clippy/test gate). Hooks may fix files; approval required. Detail: developer.guide topic=tools.",
        annotations(read_only_hint = false, destructive_hint = true)
    )]
    async fn prek_tool(&self, Parameters(a): Parameters<RunArgs>) -> CallToolResult {
        run_tool("prek", a).await
    }
    #[tool(
        name = "developer.just",
        description = "Run just in a trusted project. Supply an absolute cwd and args such as [\"--list\"] or [\"check\"]. Recipes execute code and may modify files.",
        annotations(read_only_hint = false, destructive_hint = true)
    )]
    async fn just_tool(&self, Parameters(a): Parameters<RunArgs>) -> CallToolResult {
        if !a
            .cwd
            .as_deref()
            .is_some_and(|d| std::path::Path::new(d).is_absolute())
            || a.args.first().is_none_or(|v| v.trim().is_empty())
        {
            return CallToolResult::structured_error(
                json!({"ok":false,"error_code":"INVALID_ARGUMENT","error":"Provide an absolute cwd and explicit just arguments."}),
            );
        }
        run_tool("just", a).await
    }
    #[tool(
        name = "developer.nextest",
        description = "Run Rust tests fast with cargo-nextest. Executes test code; approval required. Detail: developer.guide topic=tools.",
        annotations(read_only_hint = false, destructive_hint = true)
    )]
    async fn nextest_tool(&self, Parameters(a): Parameters<RunArgs>) -> CallToolResult {
        run_tool("nextest", a).await
    }
    #[tool(
        name = "developer.deny",
        description = "Check dependency licenses and advisories with cargo-deny. Read-only. Detail: developer.guide topic=tools.",
        annotations(read_only_hint = true)
    )]
    async fn deny_tool(&self, Parameters(a): Parameters<RunArgs>) -> CallToolResult {
        run_tool("deny", a).await
    }
    #[tool(
        name = "developer.check",
        description = "Probe only the bundled public sample MCP.",
        annotations(read_only_hint = true)
    )]
    async fn check_tool(&self) -> CallToolResult {
        let r = report(None, None).await;
        if r["ok"] == true {
            CallToolResult::structured(r)
        } else {
            CallToolResult::structured_error(r)
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<ExitCode> {
    match Cli::parse().action {
        Action::Context7Resolve {
            library_name,
            query,
        } => {
            let result = context7::call(Request::Resolve(ResolveArgs {
                library_name,
                query,
            }))
            .await;
            println!("{}", serde_json::to_string(&result)?);
            if result.is_error == Some(true) {
                return Ok(ExitCode::FAILURE);
            }
        }
        Action::Context7Docs {
            library_id,
            query,
            language,
            version,
        } => {
            let result = context7::call(Request::Docs(DocsArgs {
                library_id,
                query,
                language,
                version,
            }))
            .await;
            println!("{}", serde_json::to_string(&result)?);
            if result.is_error == Some(true) {
                return Ok(ExitCode::FAILURE);
            }
        }
        Action::Book => {
            let exe = std::env::current_exe()?;
            let module: Value = serde_json::from_str(include_str!("../../module.json"))?;
            let entries: Vec<_> = module["tools"]
                .as_array()
                .expect("embedded tools")
                .iter()
                .map(|t| {
                    let mut item = t.clone();
                    item["program"] = json!(exe);
                    item["argv"] = json!(book_argv(t["id"].as_str().expect("embedded tool id"),));
                    item["confirmation"] = json!(matches!(
                        t["id"].as_str(),
                        Some(
                            "developer.generate"
                                | "developer.promptfoo"
                                | "developer.prek"
                                | "developer.nextest"
                        )
                    ));
                    item
                })
                .collect();
            println!("{}", serde_json::to_string_pretty(&entries)?);
        }
        Action::Guide => {
            println!("{}", guide(None)["text"].as_str().unwrap_or_default());
        }
        Action::Doctor => {
            let r = info();
            println!("{r}");
            if r["sample_present"] != true {
                return Ok(ExitCode::FAILURE);
            }
        }
        Action::Check {
            server,
            contract,
            module,
            pass_env,
        } => {
            let r = joons_developer::check(server, contract, module, &pass_env).await;
            println!("{r}");
            if r["ok"] != true {
                return Ok(ExitCode::FAILURE);
            }
        }
        Action::Run { tool, cwd, args } => {
            let Some((program, prefix)) = spec(&tool) else {
                eprintln!("unknown tool: {tool}");
                return Ok(ExitCode::FAILURE);
            };
            let r = run_external(&tool, program, prefix, &args, cwd.as_deref()).await;
            println!("{r}");
            if r["ok"] != true {
                return Ok(ExitCode::FAILURE);
            }
        }
        Action::Serena { project } => {
            let r = joons_developer::serena_probe(project).await;
            println!("{r}");
            if r["ok"] != true {
                return Ok(ExitCode::FAILURE);
            }
        }
        Action::Serve => {
            Developer {
                tool_router: Developer::tool_router(),
            }
            .serve(stdio())
            .await?
            .waiting()
            .await?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn book_argv(id: &str) -> &'static [&'static str] {
    match id {
        "developer.info" => &["doctor"],
        "developer.check" => &["check"],
        "developer.serena" => &["serena"],
        "developer.guide" => &["guide"],
        "developer.context7_resolve" => &["context7-resolve"],
        "developer.context7_docs" => &["context7-docs"],
        "developer.generate" => &["run", "generate"],
        "developer.forecall" => &["run", "forecall"],
        "developer.promptfoo" => &["run", "promptfoo"],
        "developer.prek" => &["run", "prek"],
        "developer.just" => &["run", "just"],
        "developer.nextest" => &["run", "nextest"],
        "developer.deny" => &["run", "deny"],
        _ => unreachable!("unknown embedded action"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guide_arguments_validate_names_and_types() {
        for args in [json!({}), json!({"topic": null})] {
            assert!(
                serde_json::from_value::<GuideArgs>(args)
                    .unwrap()
                    .topic
                    .is_none()
            );
        }
        assert_eq!(
            serde_json::from_value::<GuideArgs>(json!({"topic": "tools"}))
                .unwrap()
                .topic
                .as_deref(),
            Some("tools")
        );
        for args in [json!({"topci": "tools"}), json!({"topic": 7})] {
            assert!(serde_json::from_value::<GuideArgs>(args).is_err());
        }
    }

    #[test]
    fn book_argv_entries_parse_directly_with_cli_without_shell_splitting() {
        let module: Value = serde_json::from_str(include_str!("../../module.json")).unwrap();
        let tools = module["tools"].as_array().unwrap();
        assert!(!tools.is_empty());
        for t in tools {
            let id = t["id"].as_str().unwrap();
            let argv = book_argv(id);
            for arg in argv {
                assert!(
                    !arg.contains(' '),
                    "book argv token for {id} must not bundle spaces: {arg:?}"
                );
            }
            let mut full: Vec<&str> = vec!["joons-developer"];
            full.extend_from_slice(argv);
            match id {
                "developer.context7_resolve" => {
                    full.extend_from_slice(&["--library-name", "serde", "--query", "derive"]);
                }
                "developer.context7_docs" => {
                    full.extend_from_slice(&["--library-id", "/serde/serde", "--query", "derive"]);
                }
                _ => {}
            }
            let parsed = Cli::try_parse_from(&full)
                .unwrap_or_else(|e| panic!("CLI failed to parse book argv for {id}: {e}"));
            if let Some(expected_tool) = id.strip_prefix("developer.").filter(|k| {
                matches!(
                    *k,
                    "generate" | "forecall" | "promptfoo" | "prek" | "nextest" | "deny"
                )
            }) {
                match parsed.action {
                    Action::Run { tool, .. } => assert_eq!(tool, expected_tool),
                    _ => panic!("expected Action::Run for {id}"),
                }
            }
        }
    }
}
