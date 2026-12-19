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
    /// Probe the external Serena MCP (semantic code search/edit) tools list.
    Serena {
        #[arg(long)]
        project: Option<PathBuf>,
    },
    /// Expose developer tools on stdio.
    Serve,
}

use joons_developer::{guide, info, report};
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
        name = "developer.info",
        description = "Read the JOONS Developer revision and platform.",
        annotations(read_only_hint = true)
    )]
    async fn info_tool(&self) -> CallToolResult {
        CallToolResult::structured(info())
    }
    #[tool(
        name = "developer.serena",
        description = "Probe external Serena MCP (oraios/serena, GPL-3.0) semantic code tools: find_symbol, find_referencing_symbols, rename_symbol. File/shell tools stay off via ide-assistant context.",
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
        description = "Read the grill-me planning guide. For medium-or-larger work, read this before planning; skip for small fixes.",
        annotations(read_only_hint = true)
    )]
    async fn guide_tool(&self) -> CallToolResult {
        CallToolResult::structured(guide())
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
                    item["argv"] = json!([match t["id"].as_str() {
                        Some("developer.info") => "doctor",
                        Some("developer.check") => "check",
                        Some("developer.serena") => "serena",
                        Some("developer.guide") => "guide",
                        _ => unreachable!("unknown embedded action"),
                    }]);
                    item["confirmation"] = json!(false);
                    item
                })
                .collect();
            println!("{}", serde_json::to_string_pretty(&entries)?);
        }
        Action::Guide => {
            println!("{}", guide()["text"].as_str().unwrap_or_default());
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
