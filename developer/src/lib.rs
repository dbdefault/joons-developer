// JOONS 3.0 · JOONS Developer 261218

use rmcp::{ServiceExt, model::CallToolRequestParams, transport::TokioChildProcess};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{process::Command, time::timeout};

const REV: &str = "261218";
const MODULE: &str = "JOONS Developer 261218";
const DEFAULT: &str = include_str!("../../contract.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Contract {
    tool: String,
    arguments: Map<String, Value>,
    schema: Value,
    expected: Value,
}

fn sample() -> std::io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name(format!("example{}", std::env::consts::EXE_SUFFIX)))
}
pub fn info() -> Value {
    json!({"product":"JOONS 3.0","module":MODULE,"revision":REV,
        "os":std::env::consts::OS,"arch":std::env::consts::ARCH,
        "sample_present":sample().is_ok_and(|p|p.is_file())})
}
type Stage = &'static str;

async fn probe(path: &Path, c: &Contract) -> Result<(), Stage> {
    if !path.is_file() {
        return Err("SERVER_MISSING");
    }
    let mut cmd = Command::new(path);
    cmd.env_clear().stderr(Stdio::null()).kill_on_drop(true);
    #[cfg(windows)]
    if let Some(root) = std::env::var_os("SystemRoot") {
        cmd.env("SystemRoot", root);
    }
    let io = TokioChildProcess::builder(cmd)
        .stderr(Stdio::null())
        .process_tree_cleanup(true)
        .spawn()
        .map_err(|_| "SPAWN_FAILED")?
        .0;
    let client = ().serve(io).await.map_err(|_| "INITIALIZE_FAILED")?;
    let status = async {
        let tools = client.list_all_tools().await.map_err(|_| "LIST_FAILED")?;
        let entry = tools
            .iter()
            .find(|t| t.name.as_ref() == c.tool)
            .ok_or("TOOL_MISSING")?;
        if entry.annotations.as_ref().and_then(|a| a.read_only_hint) != Some(true) {
            return Err("READ_ONLY_HINT_REQUIRED");
        }
        if c.schema.as_object() != Some(entry.input_schema.as_ref()) {
            return Err("SCHEMA_CHANGED");
        }
        let response = client
            .call_tool(
                CallToolRequestParams::new(c.tool.clone()).with_arguments(c.arguments.clone()),
            )
            .await
            .map_err(|_| "CALL_FAILED")?;
        if response.is_error == Some(true) {
            return Err("TOOL_ERROR");
        }
        if response.structured_content.as_ref() != Some(&c.expected) {
            return Err("RESULT_CHANGED");
        }
        Ok(())
    }
    .await;
    let _ = client.cancel().await;
    status
}

pub async fn report(server: Option<PathBuf>, contract: Option<PathBuf>) -> Value {
    let run = async {
        let path = match server {
            Some(p) => p,
            None => sample().map_err(|_| "SERVER_MISSING")?,
        };
        let bytes = match contract {
            Some(p) => std::fs::read(p).map_err(|_| "CONTRACT_MISSING")?,
            None => DEFAULT.as_bytes().to_vec(),
        };
        let c: Contract = serde_json::from_slice(&bytes).map_err(|_| "INVALID_CONTRACT")?;
        let exe = path.canonicalize().map_err(|_| "SERVER_MISSING")?;
        probe(&exe, &c).await
    };
    let status = timeout(Duration::from_secs(15), run)
        .await
        .unwrap_or(Err("TIMEOUT"));
    json!({"module":MODULE,"revision":REV,"ok":status.is_ok(),"code":status.err().unwrap_or("OK")})
}
