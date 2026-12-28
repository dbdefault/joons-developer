//! Availability checks for the stock external programs wrapped by this module.
//! These probes look up executables and runtime versions only. They do not
//! install software or run the tools' write/control actions.

use serde_json::{Map, Value, json};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
};

/// promptfoo currently requires this Node.js range (see its startup error).
pub const PROMPTFOO_NODE_REQUIREMENT: &str = "^22.22.2 || ^24.15.0 || >=26";

#[derive(Clone, Copy)]
pub struct ToolSpec {
    pub key: &'static str,
    pub program: &'static str,
    pub prefix: &'static [&'static str],
    pub dependency: &'static str,
}

#[cfg(windows)]
const NPX: &str = "npx.cmd";
#[cfg(not(windows))]
const NPX: &str = "npx";

pub fn spec(key: &str) -> Option<ToolSpec> {
    match key {
        "generate" => Some(ToolSpec {
            key: "generate",
            program: "cargo",
            prefix: &["generate"],
            dependency: "cargo-generate",
        }),
        "forecall" => Some(ToolSpec {
            key: "forecall",
            program: NPX,
            prefix: &["-y", "forecall"],
            dependency: "npx",
        }),
        "promptfoo" => Some(ToolSpec {
            key: "promptfoo",
            program: NPX,
            prefix: &["-y", "promptfoo"],
            dependency: "npx",
        }),
        "prek" => Some(ToolSpec {
            key: "prek",
            program: "prek",
            prefix: &[],
            dependency: "prek",
        }),
        "just" => Some(ToolSpec {
            key: "just",
            program: "just",
            prefix: &[],
            dependency: "just",
        }),
        "nextest" => Some(ToolSpec {
            key: "nextest",
            program: "cargo",
            prefix: &["nextest"],
            dependency: "cargo-nextest",
        }),
        "deny" => Some(ToolSpec {
            key: "deny",
            program: "cargo",
            prefix: &["deny"],
            dependency: "cargo-deny",
        }),
        _ => None,
    }
}

pub fn resolve_program(key: &str, default: &str) -> String {
    let env_key = format!("JOONS_DEVELOPER_{}_CMD", key.to_ascii_uppercase());
    std::env::var(&env_key).unwrap_or_else(|_| default.to_string())
}

fn is_executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn candidate_names(name: &str) -> Vec<String> {
    let names = vec![name.to_string()];
    #[cfg(windows)]
    let mut names = names;
    #[cfg(windows)]
    {
        if Path::new(name).extension().is_none() {
            let pathext =
                std::env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".to_string());
            for ext in pathext.split(';').filter(|e| !e.is_empty()) {
                names.push(format!("{name}{ext}"));
            }
        }
    }
    names
}

/// Locate a stock executable on PATH, or as an explicit path.
pub fn find_program(name: &str) -> Option<PathBuf> {
    let as_path = Path::new(name);
    if as_path.is_absolute()
        || name.contains('/')
        || name.contains('\\')
        || name.contains(std::path::MAIN_SEPARATOR)
    {
        return candidate_names(name)
            .into_iter()
            .map(PathBuf::from)
            .find(|p| is_executable(p));
    }
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        for candidate in candidate_names(name) {
            let path = dir.join(candidate);
            if is_executable(&path) {
                return Some(path);
            }
        }
    }
    None
}

fn found(program: &str, path: &Path) -> Value {
    json!({
        "status": "found",
        "program": program,
        "path": path.display().to_string(),
    })
}

fn missing(program: &str, reason: impl Into<String>) -> Value {
    json!({
        "status": "not_installed",
        "program": program,
        "reason": reason.into(),
    })
}

fn incompatible(program: &str, reason: impl Into<String>, extra: Value) -> Value {
    let mut obj = extra.as_object().cloned().unwrap_or_default();
    obj.insert("status".into(), json!("incompatible"));
    obj.insert("program".into(), json!(program));
    obj.insert("reason".into(), json!(reason.into()));
    Value::Object(obj)
}

pub fn parse_node_version(text: &str) -> Option<(u64, u64, u64)> {
    let trimmed = text.trim().trim_start_matches('v');
    let mut parts = trimmed.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch_raw = parts.next().unwrap_or("0");
    let patch = patch_raw
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .unwrap_or("0")
        .parse()
        .ok()?;
    Some((major, minor, patch))
}

/// Match promptfoo's documented Node.js range: ^22.22.2 || ^24.15.0 || >=26
pub fn node_supports_promptfoo(version: (u64, u64, u64)) -> bool {
    let (major, minor, patch) = version;
    match major {
        22 => (minor, patch) >= (22, 2),
        24 => (minor, patch) >= (15, 0),
        m if m >= 26 => true,
        _ => false,
    }
}

fn node_version() -> Option<String> {
    let node = find_program("node")?;
    let output = std::process::Command::new(node)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

fn node_status() -> Value {
    match find_program("node") {
        None => missing("node", "node is not installed or not on PATH"),
        Some(path) => match node_version().as_deref().and_then(parse_node_version) {
            Some(ver) if node_supports_promptfoo(ver) => {
                let mut v = found("node", &path);
                v["version"] = json!(node_version());
                v
            }
            Some(_) => {
                let detected = node_version().unwrap_or_else(|| "unknown".into());
                incompatible(
                    "node",
                    format!(
                        "Node.js {detected} is outside the promptfoo requirement {PROMPTFOO_NODE_REQUIREMENT}"
                    ),
                    json!({"version": detected, "required": PROMPTFOO_NODE_REQUIREMENT, "path": path.display().to_string()}),
                )
            }
            None => incompatible(
                "node",
                "node is on PATH but --version did not return a parseable version",
                json!({"path": path.display().to_string()}),
            ),
        },
    }
}

fn cargo_subcommand_status(subcommand: &str, binary: &str) -> Value {
    match find_program("cargo") {
        None => missing(
            binary,
            format!("cargo is not installed or not on PATH; {binary} requires cargo"),
        ),
        Some(_) => match find_program(binary) {
            Some(path) => found(binary, &path),
            None => missing(
                binary,
                format!(
                    "{binary} is not installed or not on PATH (cargo {subcommand} is unavailable)"
                ),
            ),
        },
    }
}

fn launcher_status(program: &str) -> Value {
    match find_program(program) {
        Some(path) => found(program, &path),
        None => missing(
            program,
            format!("{program} is not installed or not on PATH"),
        ),
    }
}

fn promptfoo_status() -> Value {
    let npx = resolve_program("promptfoo", NPX);
    let node = node_status();
    if node["status"] == "not_installed" {
        return missing(
            "promptfoo",
            "node is not installed or not on PATH; promptfoo requires Node.js",
        );
    }
    if node["status"] == "incompatible" {
        return incompatible(
            "promptfoo",
            node["reason"]
                .as_str()
                .unwrap_or("Node.js runtime is incompatible with promptfoo"),
            json!({
                "detected_node": node.get("version").cloned().unwrap_or(Value::Null),
                "required_node": PROMPTFOO_NODE_REQUIREMENT,
            }),
        );
    }
    match find_program(&npx) {
        Some(path) => {
            let mut v = found("promptfoo", &path);
            v["launcher"] = json!(npx);
            v["node"] = node.get("version").cloned().unwrap_or(Value::Null);
            v
        }
        None => missing(
            "promptfoo",
            format!("{npx} is not installed or not on PATH; promptfoo is launched with npx"),
        ),
    }
}

fn serena_status() -> Value {
    let program = resolve_program("serena", "serena");
    match find_program(&program) {
        Some(path) => found("serena", &path),
        None => missing(
            "serena",
            format!("{program} is not installed or not on PATH"),
        ),
    }
}

fn tool_status(key: &str) -> Value {
    let Some(spec) = spec(key) else {
        return missing(key, "unknown developer tool");
    };
    let program = resolve_program(key, spec.program);
    match key {
        "nextest" => cargo_subcommand_status("nextest", "cargo-nextest"),
        "generate" => cargo_subcommand_status("generate", "cargo-generate"),
        "deny" => cargo_subcommand_status("deny", "cargo-deny"),
        "promptfoo" => promptfoo_status(),
        "forecall" => {
            let node = node_status();
            if node["status"] == "not_installed" {
                missing("forecall", "node is not installed or not on PATH")
            } else {
                match find_program(&program) {
                    Some(path) => found("forecall", &path),
                    None => missing(
                        &program,
                        format!("{program} is not installed or not on PATH"),
                    ),
                }
            }
        }
        _ => launcher_status(&program),
    }
}

#[cfg(test)]
pub(crate) static TEST_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

const CHECK_TOOLS: &[(&str, &str)] = &[
    ("serena", "developer.serena"),
    ("cargo", "developer.nextest"),
    ("nextest", "developer.nextest"),
    ("generate", "developer.generate"),
    ("deny", "developer.deny"),
    ("prek", "developer.prek"),
    ("just", "developer.just"),
    ("node", "developer.promptfoo"),
    ("npx", "developer.promptfoo"),
    ("promptfoo", "developer.promptfoo"),
    ("forecall", "developer.forecall"),
];

fn named_status(name: &str) -> Value {
    match name {
        "cargo" => launcher_status("cargo"),
        "node" => node_status(),
        "npx" => launcher_status(NPX),
        "serena" => serena_status(),
        other => tool_status(other),
    }
}

/// Per-program availability for `developer.check`.
pub fn availability() -> Value {
    let mut programs = Map::new();
    let mut missing_tools = Vec::new();
    for (name, tool) in CHECK_TOOLS {
        let mut status = named_status(name);
        status["tool"] = json!(tool);
        let ready = status["status"] == "found";
        if !ready {
            missing_tools.push((*name).to_string());
        }
        programs.insert((*name).to_string(), status);
    }
    json!({
        "programs": programs,
        "missing": missing_tools,
        "ready": missing_tools.is_empty(),
    })
}

fn unavailable_result(program: &str, dependency: &str, status: &Value) -> Value {
    let state = status["status"].as_str().unwrap_or("not_installed");
    let reason = status["reason"]
        .as_str()
        .unwrap_or("required program is not available");
    json!({
        "ok": false,
        "program": program,
        "dependency": dependency,
        "status": state,
        "error_code": "NOT_CONFIGURED",
        "exit_code": null,
        "stdout": "",
        "stderr": "",
        "elapsed_ms": 0,
        "error": format!("{reason}. See developer.guide topic=tools for install commands."),
        "reason": reason,
    })
}

/// Return a structured NOT_CONFIGURED result when a wrapper cannot run.
pub fn preflight(key: &str) -> Option<Value> {
    let spec = spec(key)?;
    let program = resolve_program(key, spec.program);
    if find_program(&program).is_none() {
        let status = missing(
            &program,
            format!("{program} is not installed or not runnable"),
        );
        return Some(unavailable_result(&program, spec.dependency, &status));
    }
    match key {
        "nextest" | "generate" | "deny" => {
            if find_program(spec.dependency).is_none() {
                let status = cargo_subcommand_status(spec.prefix[0], spec.dependency);
                return Some(unavailable_result(&program, spec.dependency, &status));
            }
        }
        "promptfoo" => {
            let status = promptfoo_status();
            if status["status"] != "found" {
                return Some(unavailable_result(&program, "promptfoo", &status));
            }
        }
        "forecall" => {
            let node = node_status();
            if node["status"] == "not_installed" {
                return Some(unavailable_result(&program, "node", &node));
            }
        }
        _ => {}
    }
    None
}

pub fn serena_preflight() -> Option<Value> {
    let status = serena_status();
    if status["status"] == "found" {
        None
    } else {
        Some(json!({
            "ok": false,
            "program": "serena",
            "status": "not_installed",
            "error_code": "NOT_CONFIGURED",
            "tool_count": 0,
            "tools": [],
            "error": status["reason"].as_str().unwrap_or("serena is not installed or not on PATH"),
            "install": "uv tool install --python 3.12 --from git+https://github.com/oraios/serena serena-agent",
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::TEST_ENV_LOCK as ENV_LOCK;
    use super::*;

    struct EnvGuard {
        key: &'static str,
        old: Option<std::ffi::OsString>,
    }
    impl EnvGuard {
        fn set(key: &'static str, value: &str) -> Self {
            let old = std::env::var_os(key);
            unsafe { std::env::set_var(key, value) };
            Self { key, old }
        }
        fn remove(key: &'static str) -> Self {
            let old = std::env::var_os(key);
            unsafe { std::env::remove_var(key) };
            Self { key, old }
        }
    }
    impl Drop for EnvGuard {
        fn drop(&mut self) {
            match &self.old {
                Some(v) => unsafe { std::env::set_var(self.key, v) },
                None => unsafe { std::env::remove_var(self.key) },
            }
        }
    }

    fn write_exe(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, body).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&path).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&path, perms).unwrap();
        }
        path
    }

    #[test]
    fn parse_and_range_check_promptfoo_node_versions() {
        assert_eq!(parse_node_version("v22.21.1\n"), Some((22, 21, 1)));
        assert!(!node_supports_promptfoo((22, 21, 1)));
        assert!(node_supports_promptfoo((22, 22, 2)));
        assert!(node_supports_promptfoo((22, 24, 0)));
        assert!(!node_supports_promptfoo((23, 0, 0)));
        assert!(!node_supports_promptfoo((24, 14, 9)));
        assert!(node_supports_promptfoo((24, 15, 0)));
        assert!(!node_supports_promptfoo((25, 0, 0)));
        assert!(node_supports_promptfoo((26, 0, 0)));
    }

    #[test]
    fn availability_reports_missing_stock_programs() {
        let _lock = ENV_LOCK.lock().unwrap();
        let dir = tempfile_dir();
        let _path = EnvGuard::set("PATH", dir.path().to_str().unwrap());
        let _prek = EnvGuard::remove("JOONS_DEVELOPER_PREK_CMD");
        let report = availability();
        assert_eq!(report["ready"], false);
        for name in [
            "serena",
            "cargo",
            "nextest",
            "generate",
            "deny",
            "prek",
            "promptfoo",
        ] {
            assert_eq!(
                report["programs"][name]["status"], "not_installed",
                "{name}: {}",
                report["programs"][name]
            );
            assert_ne!(
                report["programs"][name]["reason"], "unknown developer tool",
                "{name}: {}",
                report["programs"][name]
            );
            assert!(
                report["missing"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| v == name),
                "{name} should be listed missing"
            );
        }
        let pre = preflight("prek").expect("prek missing");
        assert_eq!(pre["ok"], false);
        assert_eq!(pre["error_code"], "NOT_CONFIGURED");
        assert_eq!(pre["status"], "not_installed");
        let nextest = preflight("nextest").expect("nextest missing");
        assert_eq!(nextest["error_code"], "NOT_CONFIGURED");
        assert_eq!(nextest["status"], "not_installed");
    }

    #[test]
    fn cargo_without_subcommand_is_not_installed() {
        let _lock = ENV_LOCK.lock().unwrap();
        let dir = tempfile_dir();
        write_exe(dir.path(), "cargo", "#!/bin/sh\nexit 0\n");
        let _path = EnvGuard::set("PATH", dir.path().to_str().unwrap());
        let report = availability();
        assert_eq!(report["programs"]["cargo"]["status"], "found");
        assert_eq!(report["programs"]["nextest"]["status"], "not_installed");
        assert_eq!(report["programs"]["generate"]["status"], "not_installed");
        assert_eq!(report["programs"]["deny"]["status"], "not_installed");
        let nextest = preflight("nextest").unwrap();
        assert_eq!(nextest["dependency"], "cargo-nextest");
        assert_eq!(nextest["status"], "not_installed");
        assert!(nextest["error"].as_str().unwrap().contains("cargo-nextest"));
    }

    #[test]
    fn old_node_marks_promptfoo_incompatible() {
        let _lock = ENV_LOCK.lock().unwrap();
        let dir = tempfile_dir();
        write_exe(dir.path(), "node", "#!/bin/sh\necho v22.21.1\n");
        write_exe(dir.path(), "npx", "#!/bin/sh\nexit 0\n");
        let _path = EnvGuard::set("PATH", dir.path().to_str().unwrap());
        let report = availability();
        assert_eq!(report["programs"]["node"]["status"], "incompatible");
        assert_eq!(report["programs"]["promptfoo"]["status"], "incompatible");
        let pre = preflight("promptfoo").unwrap();
        assert_eq!(pre["ok"], false);
        assert_eq!(pre["status"], "incompatible");
        assert_eq!(pre["error_code"], "NOT_CONFIGURED");
        assert!(pre["error"].as_str().unwrap().contains("22.21.1"));
    }

    #[test]
    fn found_prek_passes_preflight() {
        let _lock = ENV_LOCK.lock().unwrap();
        let dir = tempfile_dir();
        write_exe(dir.path(), "prek", "#!/bin/sh\nexit 0\n");
        let _path = EnvGuard::set("PATH", dir.path().to_str().unwrap());
        assert!(preflight("prek").is_none());
        assert_eq!(availability()["programs"]["prek"]["status"], "found");
    }

    fn tempfile_dir() -> TempDir {
        TempDir::new()
    }

    struct TempDir {
        path: PathBuf,
    }
    impl TempDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "joons-developer-programs-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self { path }
        }
        fn path(&self) -> &Path {
            &self.path
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}
