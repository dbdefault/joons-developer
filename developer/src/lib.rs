// JOONS 3.0 · JOONS Developer 261230

use rmcp::{ServiceExt, model::CallToolRequestParams, transport::TokioChildProcess};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use tokio::{process::Command, time::timeout};

pub mod context7;

const REV: &str = "261230";
const MODULE: &str = "JOONS Developer 261230";
const DEFAULT: &str = include_str!("../../contract.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Contract {
    tool: String,
    #[serde(default)]
    metadata_only: bool,
    arguments: Map<String, Value>,
    schema: Option<Value>,
    #[serde(default, deserialize_with = "present")]
    expected: Option<Value>,
    output_schema: Option<Value>,
}

fn sample() -> std::io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name(format!("example{}", std::env::consts::EXE_SUFFIX)))
}
pub fn info() -> Value {
    json!({"product":"JOONS 3.0","module":MODULE,"revision":REV,"commit":env!("JOONS_BUILD_COMMIT"),
        "os":std::env::consts::OS,"arch":std::env::consts::ARCH,
        "sample_present":sample().is_ok_and(|p|p.is_file())})
}
pub fn guide(topic: Option<&str>) -> Value {
    match topic {
        Some(t) if !matches!(t, "tools" | "grill-me") => {
            json!({"ok":false,"error_code":"INVALID_ARGUMENT","supported_topics":["grill-me","tools"]})
        }
        Some("tools") => {
            json!({"ok":true,"guide":"tools","when":"stuck choosing or calling a developer tool","text":include_str!("../../docs/dev-tools.md")})
        }
        _ => {
            json!({"ok":true,"guide":"grill-me","when":"medium-or-larger work only; skip small fixes and already-decided work","text":include_str!("../../docs/grill-me.md")})
        }
    }
}

/// Run one external pure program transparently: argv passes through
/// unchanged (no shell), stdout/stderr/exit code return as-is.
/// Program path can be overridden with JOONS_DEVELOPER_<KEY>_CMD.
pub async fn run_external(
    key: &str,
    program: &str,
    prefix: &[&str],
    args: &[String],
    cwd: Option<&str>,
) -> Value {
    let env_key = format!("JOONS_DEVELOPER_{}_CMD", key.to_ascii_uppercase());
    let program = std::env::var(&env_key).unwrap_or_else(|_| program.to_string());
    run_external_program(&program, prefix, args, cwd).await
}

pub async fn run_external_program(
    program: &str,
    prefix: &[&str],
    args: &[String],
    cwd: Option<&str>,
) -> Value {
    let started = std::time::Instant::now();
    let mut cmd = background_async(program);
    cmd.args(prefix).args(args).stdin(Stdio::null());
    if let Some(dir) = cwd {
        if dir.trim().is_empty() {
            let message = "working directory must not be empty or whitespace";
            return json!({
                "ok": false, "program": program, "exit_code": null,
                "phase": "cwd", "stdout": "", "stderr": "", "elapsed_ms": 0,
                "error_code": "INVALID_ARGUMENTS", "field": "cwd",
                "error": message, "message": message,
            });
        }
        if !std::path::Path::new(dir).is_dir() {
            let message = "working directory must point to an existing directory";
            return json!({
                "ok": false, "program": program, "exit_code": null,
                "phase": "cwd", "stdout": "", "stderr": "", "elapsed_ms": 0,
                "error_code": "INVALID_ARGUMENTS", "field": "cwd",
                "message": message,
                "error": format!(
                    "working directory does not exist or is not a directory: {}",
                    cwd_preview(dir)
                ),
            });
        }
        cmd.current_dir(dir);
    }
    let run = timeout(Duration::from_secs(600), cmd.output()).await;
    let elapsed_ms = started.elapsed().as_millis() as u64;
    let cap = |bytes: &[u8]| {
        let text = String::from_utf8_lossy(bytes);
        if text.len() > 65536 {
            let mut end = 65536;
            while end > 0 && !text.is_char_boundary(end) {
                end -= 1;
            }
            format!("{}...[truncated]", &text[..end])
        } else {
            text.into_owned()
        }
    };
    match run {
        Ok(Ok(out)) => json!({
            "ok": out.status.success(), "program": program,
            "argv": prefix.iter().map(|a| a.to_string()).chain(args.iter().cloned()).collect::<Vec<_>>(),
            "exit_code": out.status.code(), "stdout": cap(&out.stdout),
            "stderr": cap(&out.stderr), "elapsed_ms": elapsed_ms,
        }),
        Ok(Err(e)) => {
            let mut result = json!({
                "ok": false, "program": program, "exit_code": null,
                "stdout": "", "stderr": "", "elapsed_ms": elapsed_ms,
                "error": format!("{program} is not installed or not runnable: {e}. See developer.guide topic=tools for install commands."),
            });
            if e.kind() == std::io::ErrorKind::NotFound {
                result["error_code"] = json!("EXECUTABLE_NOT_FOUND");
            }
            result
        }
        Err(_) => json!({
            "ok": false, "program": program, "exit_code": null,
            "stdout": "", "stderr": "", "elapsed_ms": elapsed_ms,
            "error": "timed out after 600s",
        }),
    }
}
type Stage = &'static str;

fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    schema_version: u32,
    #[serde(default)]
    args: Vec<String>,
    contracts: Vec<Contract>,
    #[serde(default)]
    cases: Vec<Contract>,
}
fn validator(schema: &Value) -> Result<jsonschema::Validator, Stage> {
    jsonschema::options()
        .should_validate_formats(true)
        .build(schema)
        .map_err(|_| "INVALID_CONTRACT")
}
impl Suite {
    fn parse(bytes: &[u8]) -> Result<Self, Stage> {
        let v: Value = serde_json::from_slice(bytes).map_err(|_| "INVALID_CONTRACT")?;
        let suite: Self = if v.get("contracts").is_some() {
            serde_json::from_value(v).map_err(|_| "INVALID_CONTRACT")?
        } else {
            Self {
                schema_version: 1,
                args: vec![],
                contracts: vec![serde_json::from_value(v).map_err(|_| "INVALID_CONTRACT")?],
                cases: vec![],
            }
        };
        let mut ids = std::collections::HashSet::new();
        if suite.contracts.iter().all(|c| c.metadata_only)
            || suite.schema_version != 1
            || suite.contracts.is_empty()
            || suite.contracts.iter().any(|c| {
                c.tool.is_empty()
                    || !ids.insert(&c.tool)
                    || if c.metadata_only {
                        !c.arguments.is_empty()
                            || c.expected.is_some()
                            || c.output_schema.is_some()
                            || !c.schema.as_ref().is_some_and(Value::is_object)
                    } else {
                        c.expected.is_some() == c.output_schema.is_some()
                    }
            })
        {
            return Err("INVALID_CONTRACT");
        }
        let runnable_ids: std::collections::HashSet<&str> = suite
            .contracts
            .iter()
            .filter(|c| !c.metadata_only)
            .map(|c| c.tool.as_str())
            .collect();
        if suite.cases.iter().any(|c| {
            c.tool.is_empty()
                || c.metadata_only
                || !runnable_ids.contains(c.tool.as_str())
                || c.expected.is_some() == c.output_schema.is_some()
        }) {
            return Err("INVALID_CONTRACT");
        }
        Ok(suite)
    }
    fn bind(&mut self, module: &Value) -> Result<(), Stage> {
        let schema = serde_json::from_str(include_str!("../module.schema.json")).unwrap();
        if !validator(&schema)?.is_valid(module) {
            return Err("INVALID_MANIFEST");
        }
        let tools = module["tools"].as_array().unwrap();
        let tool_index: std::collections::HashMap<&str, &Value> = tools
            .iter()
            .map(|t| (t["id"].as_str().unwrap(), t))
            .collect();
        let args: Vec<String> = serde_json::from_value(module["args"].clone()).unwrap();
        if tool_index.len() != tools.len()
            || tool_index.len() != self.contracts.len()
            || (!self.args.is_empty() && self.args != args)
        {
            return Err("MANIFEST_MISMATCH");
        }
        for c in &self.contracts {
            let item = *tool_index.get(c.tool.as_str()).ok_or("MANIFEST_MISMATCH")?;
            if c.metadata_only != (item["metadata_only"] == true)
                || (c.metadata_only && c.schema.as_ref() != item.get("input_schema"))
            {
                return Err("MANIFEST_MISMATCH");
            }
        }
        self.args = args;
        Ok(())
    }
}
pub fn argument_validation_message(
    error: &jsonschema::ValidationError<'_>,
    schema: &Value,
) -> String {
    use jsonschema::{
        JsonType,
        error::{TypeKind, ValidationErrorKind},
        paths::LocationSegment,
    };

    let mut path = String::new();
    for segment in error.instance_path() {
        match segment {
            LocationSegment::Property(name) => {
                if !path.is_empty() {
                    path.push('.');
                }
                path.push_str(&name);
            }
            LocationSegment::Index(index) => path.push_str(&format!("[{index}]")),
        }
    }
    let path = if path.is_empty() { "arguments" } else { &path };
    match error.kind() {
        ValidationErrorKind::Required { property } => {
            format!("{} is required", property.as_str().unwrap_or("A property"))
        }
        ValidationErrorKind::Type {
            kind: TypeKind::Single(JsonType::Array),
        } if error
            .schema_path()
            .as_str()
            .strip_suffix("/type")
            .and_then(|location| schema.pointer(location))
            .is_some_and(|array| array["items"]["type"] == "string") =>
        {
            format!("{path} must be an array of strings")
        }
        ValidationErrorKind::Type {
            kind: TypeKind::Single(ty),
        } => {
            let article = if matches!(ty, JsonType::Array | JsonType::Integer | JsonType::Object) {
                "an"
            } else {
                "a"
            };
            if *ty == JsonType::Null {
                format!("{path} must be null")
            } else {
                format!("{path} must be {article} {ty}")
            }
        }
        ValidationErrorKind::Type {
            kind: TypeKind::Multiple(types),
        } if *types == (JsonType::String | JsonType::Null) => {
            format!("{path} must be a string or null")
        }
        _ => format!("{path}: {}", error.masked()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FailureDetail {
    code: Stage,
    tool: Option<String>,
    stage: Option<&'static str>,
    fields: Vec<String>,
    message: Option<String>,
}

impl FailureDetail {
    fn plain(code: Stage) -> Self {
        Self {
            code,
            tool: None,
            stage: None,
            fields: Vec::new(),
            message: None,
        }
    }
    fn for_tool(code: Stage, tool: &str, stage: &'static str, fields: Vec<String>) -> Self {
        Self {
            code,
            tool: Some(tool.to_string()),
            stage: Some(stage),
            fields,
            message: None,
        }
    }

    fn invalid_arguments(
        tool: &str,
        validator: &jsonschema::Validator,
        args: &serde_json::Map<String, Value>,
        schema: &Value,
    ) -> Result<(), Self> {
        validator
            .validate(&Value::Object(args.clone()))
            .map_err(|error| {
                let mut failure =
                    Self::for_tool("INVALID_ARGUMENTS", tool, "arguments", Vec::new());
                failure.message = Some(argument_validation_message(&error, schema));
                failure
            })
    }
}

fn json_type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn check_schema_pin(c: &Contract, input: &Value) -> Result<(), FailureDetail> {
    if let Some(expected_schema) = c.schema.as_ref()
        && expected_schema != input
    {
        let fields = diff_field_summaries(expected_schema, input);
        return Err(FailureDetail::for_tool(
            "SCHEMA_CHANGED",
            &c.tool,
            "input_schema",
            fields,
        ));
    }
    Ok(())
}
fn diff_field_summaries(expected: &Value, actual: &Value) -> Vec<String> {
    let mut out = Vec::new();
    match (expected, actual) {
        (Value::Object(exp), Value::Object(act)) => {
            let mut keys: Vec<&str> = exp.keys().chain(act.keys()).map(String::as_str).collect();
            keys.sort_unstable();
            keys.dedup();
            for k in keys {
                match (exp.get(k), act.get(k)) {
                    (Some(ev), Some(av)) if ev != av => {
                        out.push(format!(
                            "{k}: {} vs {}",
                            json_type_name(ev),
                            json_type_name(av)
                        ));
                    }
                    (Some(ev), None) => {
                        out.push(format!("{k}: missing (expected {})", json_type_name(ev)));
                    }
                    (None, Some(av)) => {
                        out.push(format!("{k}: unexpected ({})", json_type_name(av)));
                    }
                    _ => {}
                }
                if out.len() >= 16 {
                    break;
                }
            }
        }
        _ => {
            out.push(format!(
                "$: {} vs {}",
                json_type_name(expected),
                json_type_name(actual)
            ));
        }
    }
    out
}

/// Keep CLI children off the interactive desktop, including redirected commands.
fn background_async(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    command.kill_on_drop(true);
    #[cfg(windows)]
    {
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        command
    }
    #[cfg(not(windows))]
    command
}

fn cwd_preview(dir: &str) -> String {
    const MAX_CHARS: usize = 120;
    let total = dir.chars().count();
    if total <= MAX_CHARS {
        dir.to_string()
    } else {
        let prefix: String = dir.chars().take(MAX_CHARS).collect();
        format!("{prefix}... ({total} chars)")
    }
}

#[cfg(test)]
async fn probe(path: &Path, suite: &Suite, env: &[String]) -> Result<(), Stage> {
    probe_detailed(path, suite, env).await.map_err(|f| f.code)
}

async fn probe_detailed(path: &Path, suite: &Suite, env: &[String]) -> Result<(), FailureDetail> {
    if !path.is_file() {
        return Err(FailureDetail::plain("SERVER_MISSING"));
    }
    let mut cmd = background_async(path);
    cmd.env_clear();
    cmd.args(&suite.args).env("JOONS_CONTRACT_PROBE", "1");
    for key in env {
        if !matches!(
            key.as_str(),
            "PATH" | "HOME" | "USERPROFILE" | "SSH_AUTH_SOCK" | "XDG_CONFIG_HOME" | "APPDATA"
        ) {
            return Err(FailureDetail::plain("ENV_NOT_ALLOWED"));
        }
        if let Some(value) = std::env::var_os(key) {
            cmd.env(key, value);
        }
    }
    #[cfg(windows)]
    if let Some(root) = std::env::var_os("SystemRoot") {
        cmd.env("SystemRoot", root)
            .env("TEMP", std::env::temp_dir())
            .env("TMP", std::env::temp_dir());
    }
    let io = TokioChildProcess::builder(cmd)
        .stderr(Stdio::null())
        .process_tree_cleanup(true)
        .spawn()
        .map_err(|_| FailureDetail::plain("SPAWN_FAILED"))?
        .0;
    let client = ().serve(io).await.map_err(|_| FailureDetail::plain("INITIALIZE_FAILED"))?;
    let status = async {
        let tools = client
            .list_all_tools()
            .await
            .map_err(|_| FailureDetail::plain("LIST_FAILED"))?;
        if tools.len() != suite.contracts.len() {
            return Err(FailureDetail::plain("CATALOG_CHANGED"));
        }
        let mut validators = Vec::new();
        let mut compiled_cache: HashMap<String, Arc<jsonschema::Validator>> = HashMap::new();
        let mut get_validator = |schema: &Value| -> Result<Arc<jsonschema::Validator>, Stage> {
            let key = serde_json::to_string(schema).unwrap_or_default();
            if let Some(v) = compiled_cache.get(&key) {
                return Ok(Arc::clone(v));
            }
            let v = Arc::new(validator(schema)?);
            compiled_cache.insert(key, Arc::clone(&v));
            Ok(v)
        };
        for c in &suite.contracts {
            let entry = tools
                .iter()
                .find(|t| t.name.as_ref() == c.tool)
                .ok_or_else(|| {
                    FailureDetail::for_tool("TOOL_MISSING", &c.tool, "list_tools", Vec::new())
                })?;
            if c.metadata_only {
                if entry.annotations.as_ref().and_then(|a| a.read_only_hint) != Some(false)
                    || entry.annotations.as_ref().and_then(|a| a.destructive_hint) != Some(true)
                {
                    return Err(FailureDetail::for_tool(
                        "MUTATION_HINT_REQUIRED",
                        &c.tool,
                        "annotations",
                        Vec::new(),
                    ));
                }
            } else if entry.annotations.as_ref().and_then(|a| a.read_only_hint) != Some(true) {
                return Err(FailureDetail::for_tool(
                    "READ_ONLY_HINT_REQUIRED",
                    &c.tool,
                    "annotations",
                    Vec::new(),
                ));
            }
            let input = Value::Object(entry.input_schema.as_ref().clone());
            check_schema_pin(c, &input)?;
            let compiled = get_validator(&input).map_err(|code| {
                FailureDetail::for_tool(code, &c.tool, "input_schema", Vec::new())
            })?;
            if c.metadata_only {
                continue;
            }
            FailureDetail::invalid_arguments(&c.tool, &compiled, &c.arguments, &input)?;
            validators.push((
                c.output_schema
                    .as_ref()
                    .map(&mut get_validator)
                    .transpose()
                    .map_err(|code| {
                        FailureDetail::for_tool(code, &c.tool, "output_schema", Vec::new())
                    })?,
                entry
                    .output_schema
                    .as_ref()
                    .map(|s| get_validator(&Value::Object(s.as_ref().clone())))
                    .transpose()
                    .map_err(|code| {
                        FailureDetail::for_tool(code, &c.tool, "output_schema", Vec::new())
                    })?,
            ));
        }
        for c in &suite.cases {
            let entry = tools
                .iter()
                .find(|t| t.name.as_ref() == c.tool)
                .ok_or_else(|| {
                    FailureDetail::for_tool("TOOL_MISSING", &c.tool, "list_tools", Vec::new())
                })?;
            let input = Value::Object(entry.input_schema.as_ref().clone());
            check_schema_pin(c, &input)?;
            let compiled = get_validator(&input).map_err(|code| {
                FailureDetail::for_tool(code, &c.tool, "input_schema", Vec::new())
            })?;
            FailureDetail::invalid_arguments(&c.tool, &compiled, &c.arguments, &input)?;
            validators.push((
                c.output_schema
                    .as_ref()
                    .map(&mut get_validator)
                    .transpose()
                    .map_err(|code| {
                        FailureDetail::for_tool(code, &c.tool, "output_schema", Vec::new())
                    })?,
                entry
                    .output_schema
                    .as_ref()
                    .map(|s| get_validator(&Value::Object(s.as_ref().clone())))
                    .transpose()
                    .map_err(|code| {
                        FailureDetail::for_tool(code, &c.tool, "output_schema", Vec::new())
                    })?,
            ));
        }
        for (c, (expected, declared)) in suite
            .contracts
            .iter()
            .filter(|c| !c.metadata_only)
            .chain(suite.cases.iter())
            .zip(validators)
        {
            let response = client
                .call_tool(
                    CallToolRequestParams::new(c.tool.clone()).with_arguments(c.arguments.clone()),
                )
                .await
                .map_err(|_| {
                    FailureDetail::for_tool("CALL_FAILED", &c.tool, "call_tool", Vec::new())
                })?;
            if response.is_error == Some(true) {
                return Err(FailureDetail::for_tool(
                    "TOOL_ERROR",
                    &c.tool,
                    "call_tool",
                    Vec::new(),
                ));
            }
            let result = response.structured_content.as_ref().ok_or_else(|| {
                FailureDetail::for_tool("RESULT_MISSING", &c.tool, "result", Vec::new())
            })?;
            let mut schema_paths = Vec::new();
            for v in expected.iter().chain(declared.iter()) {
                if !v.is_valid(result) {
                    for err in v.iter_errors(result).take(8) {
                        let path = err.instance_path().to_string();
                        let label = if path.is_empty() {
                            "$".to_string()
                        } else {
                            path
                        };
                        if !schema_paths.contains(&label) {
                            schema_paths.push(label);
                        }
                    }
                    return Err(FailureDetail::for_tool(
                        "OUTPUT_SCHEMA_CHANGED",
                        &c.tool,
                        "output_schema",
                        schema_paths,
                    ));
                }
            }
            if let Some(expected_result) = c.expected.as_ref()
                && expected_result != result
            {
                let fields = diff_field_summaries(expected_result, result);
                return Err(FailureDetail::for_tool(
                    "RESULT_CHANGED",
                    &c.tool,
                    "result",
                    fields,
                ));
            }
        }
        Ok(())
    }
    .await;
    let _ = client.cancel().await;
    status
}

pub async fn report(server: Option<PathBuf>, contract: Option<PathBuf>) -> Value {
    check(server, contract, None, &[]).await
}
pub async fn check(
    server: Option<PathBuf>,
    contract: Option<PathBuf>,
    module: Option<PathBuf>,
    env: &[String],
) -> Value {
    let run = async {
        let path = match server {
            Some(p) => p,
            None => sample().map_err(|_| FailureDetail::plain("SERVER_MISSING"))?,
        };
        let bytes = match contract {
            Some(p) => std::fs::read(p).map_err(|_| FailureDetail::plain("CONTRACT_MISSING"))?,
            None => DEFAULT.as_bytes().to_vec(),
        };
        let mut suite = Suite::parse(&bytes).map_err(FailureDetail::plain)?;
        if let Some(p) = module {
            let m = std::fs::read(p).map_err(|_| FailureDetail::plain("MANIFEST_MISSING"))?;
            suite
                .bind(
                    &serde_json::from_slice(&m)
                        .map_err(|_| FailureDetail::plain("INVALID_MANIFEST"))?,
                )
                .map_err(FailureDetail::plain)?;
        } else if suite.contracts.iter().any(|c| c.metadata_only) {
            return Err(FailureDetail::plain("MANIFEST_REQUIRED"));
        }
        let exe = path
            .canonicalize()
            .map_err(|_| FailureDetail::plain("SERVER_MISSING"))?;
        probe_detailed(&exe, &suite, env).await
    };
    let status = timeout(Duration::from_secs(15), run)
        .await
        .unwrap_or_else(|_| Err(FailureDetail::plain("TIMEOUT")));
    match status {
        Ok(()) => json!({"module":MODULE,"revision":REV,"ok":true,"code":"OK"}),
        Err(fail) => {
            let mut obj = serde_json::Map::new();
            obj.insert("module".into(), json!(MODULE));
            obj.insert("revision".into(), json!(REV));
            obj.insert("ok".into(), json!(false));
            obj.insert("code".into(), json!(fail.code));
            if let Some(message) = fail.message {
                obj.insert("message".into(), json!(message));
            }
            if let Some(tool) = fail.tool {
                obj.insert("failed_tool".into(), json!(tool));
            }
            if let Some(stage) = fail.stage {
                obj.insert("failed_stage".into(), json!(stage));
            }
            if !fail.fields.is_empty() {
                obj.insert("failed_fields".into(), json!(fail.fields));
            }
            Value::Object(obj)
        }
    }
}

async fn wait_for_jsonrpc_id<R>(
    lines: &mut tokio::io::Lines<R>,
    expected_id: u64,
    timeout_dur: std::time::Duration,
) -> std::result::Result<Option<Value>, tokio::time::error::Elapsed>
where
    R: tokio::io::AsyncBufRead + Unpin,
{
    tokio::time::timeout(timeout_dur, async {
        while let Ok(Some(text)) = lines.next_line().await {
            let Ok(v) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            if v.get("id").and_then(Value::as_u64) == Some(expected_id) {
                return Some(v);
            }
        }
        None
    })
    .await
}

async fn initialized<R: tokio::io::AsyncBufRead + Unpin>(lines: &mut tokio::io::Lines<R>) -> bool {
    matches!(wait_for_jsonrpc_id(lines,1,std::time::Duration::from_secs(30)).await,Ok(Some(v)) if v.get("error").is_none() && v["result"]["protocolVersion"].is_string())
}

const SERENA_MAX_PAGES: usize = 32;

async fn collect_serena_tools<W, R>(
    stdin: &mut W,
    lines: &mut tokio::io::Lines<R>,
    timeout_dur: std::time::Duration,
) -> std::result::Result<(Vec<Value>, usize, bool, Option<String>), String>
where
    W: tokio::io::AsyncWrite + Unpin,
    R: tokio::io::AsyncBufRead + Unpin,
{
    use tokio::io::AsyncWriteExt;
    let mut tools: Vec<Value> = Vec::new();
    let mut cursor: Option<String> = None;
    let mut req_id: u64 = 2;
    let mut pages: usize = 0;
    loop {
        let req = match &cursor {
            Some(c) => {
                json!({"jsonrpc":"2.0","id":req_id,"method":"tools/list","params":{"cursor":c}})
            }
            None => json!({"jsonrpc":"2.0","id":req_id,"method":"tools/list"}),
        };
        let _ = stdin.write_all(format!("{req}\n").as_bytes()).await;
        let _ = stdin.flush().await;
        match wait_for_jsonrpc_id(lines, req_id, timeout_dur).await {
            Ok(Some(v)) => {
                if v.get("error").is_some()
                    || v["result"]
                        .get("nextCursor")
                        .is_some_and(|c| !c.is_string() && !c.is_null())
                {
                    return Err(format!("invalid tools/list page (id={req_id})"));
                }
                let page = v["result"]["tools"]
                    .as_array()
                    .ok_or_else(|| format!("missing tools/list array (id={req_id})"))?;
                for item in page {
                    let name = item["name"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .ok_or_else(|| format!("missing tool name (id={req_id})"))?;
                    tools.push(json!(name));
                }
                pages += 1;
                let next = v["result"]["nextCursor"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                match next {
                    Some(n) => {
                        if pages >= SERENA_MAX_PAGES || cursor.as_deref() == Some(n.as_str()) {
                            return Ok((tools, pages, true, Some(n)));
                        }
                        cursor = Some(n);
                        req_id += 1;
                    }
                    None => return Ok((tools, pages, false, None)),
                }
            }
            Ok(None) => {
                return Err(format!(
                    "stream closed before tools/list response (id={req_id})"
                ));
            }
            Err(_) => {
                return Err("no tools/list response within 30s".to_string());
            }
        }
    }
}

#[test]
fn background_children_are_stopped_on_cancellation() {
    assert!(background_async("serena").get_kill_on_drop());
}

/// List the tools advertised by Serena in its ide-assistant context.
pub async fn serena_probe(project: Option<std::path::PathBuf>) -> Value {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let mut cmd = background_async("serena");
    cmd.args([
        "start-mcp-server",
        "--context",
        "ide-assistant",
        "--agent-interface",
        "tools",
    ]);
    if let Some(p) = &project {
        cmd.arg("--project").arg(p);
    }
    cmd.stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return json!({"ok": false, "program": "serena", "tool_count": 0, "tools": [], "error": format!("serena is not installed or not on PATH: {e}"), "install": "uv tool install --python 3.12 --from git+https://github.com/oraios/serena serena-agent"});
        }
    };
    let mut stdin = child.stdin.take().expect("stdin");
    let mut lines = BufReader::new(child.stdout.take().expect("stdout")).lines();
    let init = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"joons-developer","version":"261230"}}});
    let _ = stdin.write_all(format!("{init}\n").as_bytes()).await;
    if !initialized(&mut lines).await {
        let _ = child.kill().await;
        return json!({"ok":false,"program":"serena","error_code":"INITIALIZE_FAILED","error":"Serena did not return a successful initialization response"});
    }
    let _ = stdin
        .write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n")
        .await;
    let collected =
        collect_serena_tools(&mut stdin, &mut lines, std::time::Duration::from_secs(30)).await;
    let _ = child.kill().await;
    serena_reply(collected, project)
}

fn serena_reply(
    collected: std::result::Result<(Vec<Value>, usize, bool, Option<String>), String>,
    project: Option<std::path::PathBuf>,
) -> Value {
    match collected {
        Ok((tools, pages, truncated, next_cursor)) => {
            let mut out = json!({
                "ok": true,
                "program": "serena",
                "license": "GPL-3.0",
                "context": "ide-assistant",
                "tool_count": tools.len(),
                "tools": tools,
                "pages": pages,
                "complete": !truncated,
                "project": project.map(|p| p.display().to_string())
            });
            if truncated {
                out["truncated"] = json!(true);
                out["next_cursor"] = json!(next_cursor);
            }
            out
        }
        Err(msg) => {
            json!({"ok": false, "program": "serena", "error": msg})
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MULTI: &[u8] = include_bytes!("../../developer.contract.json");

    #[tokio::test]
    async fn serena_pagination_follows_next_cursor_and_flags_stuck_cursor() {
        use tokio::io::{AsyncBufReadExt, BufReader};
        let two_pages = concat!(
            r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"find_symbol"}],"nextCursor":"p2"}}"#,
            "
",
            r#"{"jsonrpc":"2.0","id":3,"result":{"tools":[{"name":"rename_symbol"}]}}"#,
            "
"
        );
        let mut sink: Vec<u8> = Vec::new();
        let mut lines = BufReader::new(two_pages.as_bytes()).lines();
        let (tools, pages, truncated, next_cursor) =
            collect_serena_tools(&mut sink, &mut lines, std::time::Duration::from_secs(2))
                .await
                .unwrap();
        assert_eq!(tools, vec![json!("find_symbol"), json!("rename_symbol")]);
        assert_eq!(pages, 2);
        assert!(!truncated);
        assert!(next_cursor.is_none());
        let sent = String::from_utf8(sink).unwrap();
        assert!(sent.contains(r#""cursor":"p2""#));

        for bad in [
            json!({"error":{"code":-32603}}),
            json!({"result":{}}),
            json!({"result":{"tools":[{}]}}),
            json!({"result":{"tools":[],"nextCursor":true}}),
        ] {
            let mut page = bad;
            page["id"] = json!(3);
            page["jsonrpc"] = json!("2.0");
            let stream = format!("{}\n{}\n", two_pages.lines().next().unwrap(), page);
            let mut broken = BufReader::new(stream.as_bytes()).lines();
            assert!(
                collect_serena_tools(
                    &mut Vec::new(),
                    &mut broken,
                    std::time::Duration::from_secs(2)
                )
                .await
                .is_err()
            );
        }
        let stuck = concat!(
            r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"find_symbol"}],"nextCursor":"same"}}"#,
            "
",
            r#"{"jsonrpc":"2.0","id":3,"result":{"tools":[{"name":"other"}],"nextCursor":"same"}}"#,
            "
"
        );
        let mut sink2: Vec<u8> = Vec::new();
        let mut lines2 = BufReader::new(stuck.as_bytes()).lines();
        let (tools2, pages2, truncated2, next2) =
            collect_serena_tools(&mut sink2, &mut lines2, std::time::Duration::from_secs(2))
                .await
                .unwrap();
        assert_eq!(tools2.len(), 2);
        assert_eq!(pages2, 2);
        assert!(truncated2);
        assert_eq!(next2.as_deref(), Some("same"));
    }

    async fn serena_probe_from(page: &str) -> Value {
        use tokio::io::{AsyncBufReadExt, BufReader};
        let mut lines = BufReader::new(page.as_bytes()).lines();
        let collected = collect_serena_tools(
            &mut Vec::new(),
            &mut lines,
            std::time::Duration::from_secs(2),
        )
        .await;
        serena_reply(collected, None)
    }

    #[tokio::test]
    async fn serena_empty_tools_list_is_ok() {
        let out = serena_probe_from(r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[]}}"#).await;
        assert_eq!(out["ok"], json!(true));
        assert_eq!(out["tool_count"], json!(0));
        assert_eq!(out["tools"], json!([]));
        assert!(out.get("error").is_none());
    }

    #[tokio::test]
    async fn serena_missing_tools_array_is_error() {
        let out = serena_probe_from(r#"{"jsonrpc":"2.0","id":2,"result":{}}"#).await;
        assert_eq!(out["ok"], json!(false));
        assert!(out["error"].is_string());
    }

    #[tokio::test]
    async fn serena_server_error_is_error() {
        let out = serena_probe_from(
            r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32603,"message":"boom"}}"#,
        )
        .await;
        assert_eq!(out["ok"], json!(false));
        assert!(out["error"].is_string());
    }

    #[test]
    fn mixed_requires_matching_manifest() {
        let mut v: Value = serde_json::from_slice(MULTI).unwrap();
        let mut m: Value = serde_json::from_str(include_str!("../../module.json")).unwrap();
        let schema = json!({"type":"object","required":["id"]});
        let id = v["contracts"][1]["tool"].clone();
        v["contracts"][1] = json!({"tool":id,"metadata_only":true,"arguments":{},"schema":schema});
        let mut suite = Suite::parse(&serde_json::to_vec(&v).unwrap()).unwrap();
        assert!(suite.bind(&m).is_err());
        m["tools"][1]["metadata_only"] = json!(true);
        m["tools"][1]["input_schema"] = schema;
        suite.bind(&m).unwrap();
        m["tools"][1]["input_schema"]["required"] = json!(["changed"]);
        assert!(suite.bind(&m).is_err());
        v["contracts"][1]["expected"] = json!(true);
        assert!(Suite::parse(&serde_json::to_vec(&v).unwrap()).is_err());
    }
    #[test]
    fn legacy_and_dynamic_values() {
        assert!(Suite::parse(DEFAULT.as_bytes()).is_ok());
        let valid = validator(&json!({"type":"number","minimum":0,"maximum":100})).unwrap();
        for value in [0.0, 1.2, 100.0] {
            assert!(valid.is_valid(&json!(value)))
        }
        assert!(!valid.is_valid(&json!(101)));
        assert!(!valid.is_valid(&Value::Null));
    }

    #[test]
    fn behavioral_cases_allow_multiple_inputs_per_tool_while_keeping_catalog_unique() {
        let mut v: Value = serde_json::from_slice(MULTI).unwrap();
        let m: Value = serde_json::from_str(include_str!("../../module.json")).unwrap();
        let read_tool = v["contracts"][0]["tool"].clone();
        v["cases"] = json!([
            {
                "tool": read_tool,
                "arguments": {},
                "output_schema": {"type": "object"}
            },
            {
                "tool": read_tool,
                "arguments": {},
                "output_schema": {"type": "object"}
            }
        ]);
        let mut suite = Suite::parse(&serde_json::to_vec(&v).unwrap()).unwrap();
        assert_eq!(suite.cases.len(), 2);
        suite.bind(&m).unwrap();

        // Unknown tool in behavioral cases is rejected.
        v["cases"][0]["tool"] = json!("nonexistent.tool");
        assert!(Suite::parse(&serde_json::to_vec(&v).unwrap()).is_err());
    }

    #[test]
    fn reject_ambiguous_or_duplicate_contracts() {
        let mut v: Value = serde_json::from_slice(MULTI).unwrap();
        let invalid = |v: &Value| Suite::parse(&serde_json::to_vec(v).unwrap()).is_err();
        v["contracts"][0]["expected"] = Value::Null;
        assert!(invalid(&v));
        v["contracts"][0]
            .as_object_mut()
            .unwrap()
            .remove("output_schema");
        assert!(!invalid(&v));
        v["contracts"][1]["tool"] = v["contracts"][0]["tool"].clone();
        assert!(invalid(&v));
    }

    #[test]
    fn case_schema_pin_is_optional_but_exact() {
        let mut s = Suite::parse(MULTI).unwrap();
        let c = &mut s.contracts[0];
        let actual = json!({"type":"object"});
        c.schema = None;
        assert!(check_schema_pin(c, &actual).is_ok());
        c.schema = Some(actual.clone());
        assert!(check_schema_pin(c, &actual).is_ok());
        assert_eq!(
            check_schema_pin(c, &json!({"type":"string"}))
                .unwrap_err()
                .code,
            "SCHEMA_CHANGED"
        );
    }
    #[test]
    fn manifest_binds_catalog_and_launch() {
        let mut suite = Suite::parse(MULTI).unwrap();
        let mut m: Value = serde_json::from_str(include_str!("../../module.json")).unwrap();
        suite.bind(&m).unwrap();
        suite.args = vec!["other".into()];
        assert_eq!(suite.bind(&m), Err("MANIFEST_MISMATCH"));
        suite.args.clear();
        m["tools"][1]["id"] = m["tools"][0]["id"].clone();
        assert_eq!(suite.bind(&m), Err("MANIFEST_MISMATCH"));
        m["tools"][1]["id"] = json!("unknown.read");
        assert_eq!(suite.bind(&m), Err("MANIFEST_MISMATCH"));
    }

    #[tokio::test]
    async fn reject_environment_and_missing_program() {
        let suite = Suite::parse(MULTI).unwrap();
        assert_eq!(
            probe(
                &std::env::current_exe().unwrap(),
                &suite,
                &["SECRET".into()]
            )
            .await,
            Err("ENV_NOT_ALLOWED")
        );
        assert_eq!(
            probe(Path::new(""), &suite, &[]).await,
            Err("SERVER_MISSING")
        );
    }

    #[tokio::test]
    async fn wait_for_jsonrpc_id_skips_progress_notifications() {
        use tokio::io::{AsyncBufReadExt, BufReader};
        let stream = concat!(
            "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\",\"params\":{\"progress\":1}}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"tools\":[{\"name\":\"a\"},{\"name\":\"b\"}]}}\n"
        );
        let mut lines = BufReader::new(stream.as_bytes()).lines();
        let resp = wait_for_jsonrpc_id(&mut lines, 2, std::time::Duration::from_secs(2))
            .await
            .expect("should not time out")
            .expect("should find id=2");
        assert_eq!(resp["result"]["tools"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn diff_field_summaries_reports_names_and_types_without_raw_values() {
        let expected = json!({"status": "secret_expected_token", "count": 1, "removed": true});
        let actual = json!({"status": "secret_actual_token", "count": 1, "added": "leak"});
        let diff = diff_field_summaries(&expected, &actual);
        assert!(diff.iter().any(|s| s == "status: string vs string"));
        assert!(
            diff.iter()
                .any(|s| s == "removed: missing (expected boolean)")
        );
        assert!(diff.iter().any(|s| s == "added: unexpected (string)"));
        assert!(!diff.iter().any(|s| s.contains("secret_expected_token")));
        assert!(!diff.iter().any(|s| s.contains("secret_actual_token")));
        assert!(!diff.iter().any(|s| s.contains("leak")));
    }
}

#[test]
fn only_known_topics_succeed() {
    assert_eq!(guide(None)["guide"], "grill-me");
    assert_eq!(guide(Some("tools"))["ok"], true);
    let text = guide(Some("tools"))["text"].as_str().unwrap().to_owned();
    for term in ["ok:true", "exit_code:0", "null", "probe"] {
        assert!(text.contains(term), "{term}");
    }
    for term in ["underscore", "developer_info", "developer_guide"] {
        assert!(text.contains(term), "{term}");
    }
    assert_eq!(guide(Some("unknown"))["ok"], false);
}
#[tokio::test]
async fn blank_cwd_is_rejected_as_invalid_arguments() {
    for cwd in ["", "   ", "\t\n"] {
        let r = run_external("deny", "cargo", &["deny"], &[], Some(cwd)).await;
        assert_eq!(r["ok"], false);
        assert_eq!(r["phase"], "cwd");
        assert_eq!(r["error_code"], "INVALID_ARGUMENTS");
        assert_eq!(r["field"], "cwd");
        assert_eq!(
            r["message"],
            "working directory must not be empty or whitespace"
        );
    }
}

#[tokio::test]
async fn cwd_error_path_is_bounded_for_long_paths() {
    for n in [500usize, 4005] {
        let long = "x".repeat(n);
        let r = run_external("deny", "cargo", &["deny"], &[], Some(&long)).await;
        assert_eq!(r["ok"], false);
        assert_eq!(r["phase"], "cwd");
        assert_eq!(r["error_code"], "INVALID_ARGUMENTS");
        assert_eq!(r["field"], "cwd");
        assert_eq!(
            r["message"],
            "working directory must point to an existing directory"
        );
        let error = r["error"].as_str().unwrap();
        assert!(!error.contains(&long));
        assert!(error.contains("..."));
        assert!(error.contains(&format!("{n} chars")));
        assert!(error.chars().count() <= 200);
    }
}

#[tokio::test]
async fn initialization_requires_success_with_matching_id() {
    use tokio::io::AsyncBufReadExt;
    for (reply, expected) in [
        (
            json!({"id":1,"result":{"protocolVersion":"2024-11-05"}}),
            true,
        ),
        (json!({"id":1,"error":{"code":-32602}}), false),
        (json!({"id":4,"result":{"protocolVersion":"bad"}}), false),
    ] {
        let buf = format!("{}\n{}\n", json!({"method":"notifications/message"}), reply);
        assert_eq!(initialized(&mut buf.as_bytes().lines()).await, expected);
    }
}
