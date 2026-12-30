use rmcp::{
    ServiceExt,
    model::{CallToolRequestParams, CallToolResult},
    schemars,
    transport::streamable_http_client::{
        StreamableHttpClientTransport, StreamableHttpClientTransportConfig,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

pub const URL: &str = "https://mcp.context7.com/mcp";

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResolveArgs {
    /// Public library name, for example React. Never send confidential information.
    #[serde(rename = "libraryName")]
    pub library_name: String,
    /// Public documentation question. Never send secrets, personal data or private code.
    pub query: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DocsArgs {
    /// Exact Context7 library ID returned by developer.context7_resolve.
    #[serde(rename = "libraryId")]
    pub library_id: String,
    /// Public documentation question. Never send secrets, personal data or private code.
    pub query: String,
    /// Optional programming language used to rank documentation examples.
    #[serde(default)]
    pub language: Option<String>,
    /// Optional library version, passed to Context7 separately from libraryId.
    #[serde(default)]
    pub version: Option<String>,
}

pub enum Request {
    Resolve(ResolveArgs),
    Docs(DocsArgs),
}

impl Request {
    fn parts(&self) -> (&'static str, Value) {
        match self {
            Self::Resolve(a) => (
                "resolve-library-id",
                json!({"libraryName": a.library_name, "query": a.query}),
            ),
            Self::Docs(a) => {
                let mut args = json!({"libraryId": a.library_id, "query": a.query});
                if let Some(language) = &a.language {
                    args["language"] = json!(language);
                }
                if let Some(version) = &a.version {
                    args["version"] = json!(version);
                }
                ("query-docs", args)
            }
        }
    }
}

fn failure(code: &str, stage: &str) -> CallToolResult {
    CallToolResult::structured_error(json!({
        "ok": false, "code": code, "stage": stage,
        "endpoint": URL,
        "note": "Anonymous Context7 only; no credentials or automatic retries. Network, HTTP (including auth/rate limits), and protocol failures are not empty documentation."
    }))
}

fn wrap(name: &str, result: CallToolResult, probe: bool) -> CallToolResult {
    let failed = result.is_error == Some(true);
    let mut value =
        json!({"ok": !failed, "endpoint": URL, "upstream_tool": name, "result": result});
    if probe {
        value["probe"] = json!(true);
    }
    if failed {
        CallToolResult::structured_error(value)
    } else {
        CallToolResult::structured(value)
    }
}

fn probe(name: &str) -> CallToolResult {
    wrap(
        name,
        CallToolResult::structured(json!({
            "synthetic": true, "note": "isolated contract probe; no HTTP request"
        })),
        true,
    )
}

fn http_builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
}

async fn execute(
    transport: StreamableHttpClientTransport<reqwest::Client>,
    name: &'static str,
    arguments: Value,
) -> CallToolResult {
    let Ok(client) = ().serve(transport).await else {
        return failure("UPSTREAM_UNAVAILABLE", "initialize");
    };
    let response = client
        .call_tool(
            CallToolRequestParams::new(name).with_arguments(arguments.as_object().unwrap().clone()),
        )
        .await;
    let _ = client.cancel().await;
    match response {
        Ok(result) => wrap(name, result, false),
        Err(_) => failure("UPSTREAM_UNAVAILABLE", "call"),
    }
}

pub async fn call(request: Request) -> CallToolResult {
    let (name, arguments) = request.parts();
    if std::env::var("JOONS_CONTRACT_PROBE").as_deref() == Ok("1") {
        return probe(name);
    }
    let library_key = if name == "query-docs" {
        "libraryId"
    } else {
        "libraryName"
    };
    let missing: Vec<&str> = [library_key, "query"]
        .into_iter()
        .filter(|key| arguments[*key].as_str().is_none_or(|s| s.trim().is_empty()))
        .collect();
    if !missing.is_empty() {
        return CallToolResult::structured_error(json!({
            "ok": false,
            "code": "INVALID_ARGUMENTS",
            "stage": "validate",
            "missing_fields": missing,
            "message": format!("{} must be non-empty strings", missing.join(", ")),
            "error": format!("missing required field(s): {}", missing.join(", "))
        }));
    }
    let Ok(http) = http_builder().https_only(true).build() else {
        return failure("HTTP_CLIENT_FAILED", "client");
    };
    let mut config = StreamableHttpClientTransportConfig::with_uri(URL);
    config.reinit_on_expired_session = false;
    config.max_error_response_size = 0;
    let transport = StreamableHttpClientTransport::with_client(http, config);
    tokio::time::timeout(Duration::from_secs(30), execute(transport, name, arguments))
        .await
        .unwrap_or_else(|_| failure("TIMEOUT", "request"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_only_the_two_upstream_read_operations() {
        let (name, args) = Request::Resolve(ResolveArgs {
            library_name: "React".into(),
            query: "useState basic example".into(),
        })
        .parts();
        assert_eq!(name, "resolve-library-id");
        assert_eq!(
            args,
            json!({"libraryName":"React","query":"useState basic example"})
        );
        let (name, args) = Request::Docs(DocsArgs {
            library_id: "/facebook/react".into(),
            query: "useState basic example".into(),
            language: None,
            version: None,
        })
        .parts();
        assert_eq!(name, "query-docs");
        assert_eq!(
            args,
            json!({"libraryId":"/facebook/react","query":"useState basic example"})
        );
        let (_, args) = Request::Docs(
            serde_json::from_value(json!({
                "libraryId":"/facebook/react", "query":"useState basic example",
                "language":"TypeScript", "version":"19"
            }))
            .unwrap(),
        )
        .parts();
        assert_eq!(
            args,
            json!({
                "libraryId":"/facebook/react", "query":"useState basic example",
                "language":"TypeScript", "version":"19"
            })
        );
        assert!(
            serde_json::from_value::<DocsArgs>(json!({
                "libraryId":"/facebook/react", "query":"public", "url":"http://localhost"
            }))
            .is_err()
        );
    }

    #[tokio::test]
    async fn rejects_empty_input_before_network() {
        let result = call(Request::Resolve(ResolveArgs {
            library_name: " ".into(),
            query: "public".into(),
        }))
        .await;
        assert_eq!(result.is_error, Some(true));
        assert_eq!(
            result.structured_content.unwrap()["code"],
            "INVALID_ARGUMENTS"
        );
    }

    #[test]
    fn offline_probe_is_explicit_and_preserves_result_envelope() {
        let result = probe("query-docs");
        assert_eq!(
            serde_json::from_str::<Value>(&result.content[0].as_text().unwrap().text).unwrap(),
            *result.structured_content.as_ref().unwrap()
        );
        let value = result.structured_content.unwrap();
        assert_eq!(value["ok"], true);
        assert_eq!(value["probe"], true);
        assert_eq!(value["upstream_tool"], "query-docs");
        assert_eq!(value["result"]["structuredContent"]["synthetic"], true);
    }

    async fn http_case(status: u16, sse: bool, upstream: Value) -> (CallToolResult, Value) {
        use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let uri = format!("http://{}/mcp", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            loop {
                let (socket, _) = listener.accept().await.unwrap();
                let mut reader = BufReader::new(socket);
                let mut line = String::new();
                reader.read_line(&mut line).await.unwrap();
                assert_eq!(line, "POST /mcp HTTP/1.1\r\n");
                let mut length = 0;
                loop {
                    line.clear();
                    reader.read_line(&mut line).await.unwrap();
                    if line == "\r\n" {
                        break;
                    }
                    let lower = line.to_ascii_lowercase();
                    assert!(!lower.starts_with("authorization:"));
                    assert!(!lower.starts_with("context7_api_key:"));
                    if let Some(value) = lower.strip_prefix("content-length:") {
                        length = value.trim().parse::<usize>().unwrap();
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).await.unwrap();
                let request: Value = serde_json::from_slice(&body).unwrap();
                let method = request["method"].as_str().unwrap();
                let (code, kind, body) = if status != 200 {
                    (
                        status,
                        "application/json",
                        r#"{"error":"do not echo diagnostic body"}"#.into(),
                    )
                } else if method == "initialize" {
                    (
                        200,
                        "application/json",
                        json!({
                            "jsonrpc":"2.0", "id":request["id"],
                            "result": {
                                "protocolVersion":"2025-03-26", "capabilities":{"tools":{}},
                                "serverInfo":{"name":"synthetic","version":"1"}
                            }
                        })
                        .to_string(),
                    )
                } else if method == "notifications/initialized" {
                    (202, "application/json", String::new())
                } else {
                    assert_eq!(method, "tools/call");
                    let response = json!({"jsonrpc":"2.0","id":request["id"],"result":upstream});
                    if sse {
                        (200, "text/event-stream", format!("data: {response}\n\n"))
                    } else {
                        (200, "application/json", response.to_string())
                    }
                };
                let wire = format!(
                    "HTTP/1.1 {code} Test\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                reader.get_mut().write_all(wire.as_bytes()).await.unwrap();
                reader.get_mut().shutdown().await.unwrap();
                if status != 200 || method == "tools/call" {
                    return request["params"].clone();
                }
            }
        });
        let http = http_builder().build().unwrap();
        let transport = StreamableHttpClientTransport::with_client(
            http,
            StreamableHttpClientTransportConfig::with_uri(uri),
        );
        let result = tokio::time::timeout(
            Duration::from_secs(10),
            execute(
                transport,
                "query-docs",
                json!({
                    "libraryId":"/synthetic/library", "query":"public documentation"
                }),
            ),
        )
        .await;
        if result.is_err() {
            server.abort();
            let _ = server.await;
            panic!("synthetic HTTP exchange did not finish");
        }
        let request = server.await.unwrap();
        (result.unwrap(), request)
    }

    #[tokio::test]
    async fn forwards_json_and_sse_results_and_upstream_tool_errors() {
        for (sse, is_error) in [(false, false), (true, false), (false, true)] {
            let upstream = json!({
                "content":[{"type":"text","text":"synthetic documentation"}],
                "structuredContent":{"synthetic":true},
                "isError":is_error
            });
            let (response, request) = http_case(200, sse, upstream.clone()).await;
            assert_eq!(request["name"], "query-docs");
            assert_eq!(
                request["arguments"],
                json!({
                    "libraryId":"/synthetic/library","query":"public documentation"
                })
            );
            assert_eq!(response.is_error == Some(true), is_error);
            let value = response.structured_content.unwrap();
            assert!(value.get("probe").is_none());
            assert_eq!(value["ok"], !is_error);
            assert_eq!(value["result"], upstream);
        }
    }

    #[tokio::test]
    async fn http_errors_are_not_successful_empty_documentation() {
        for status in [302, 401, 403, 429, 500] {
            let (response, _) = http_case(status, false, Value::Null).await;
            assert_eq!(response.is_error, Some(true));
            let value = response.structured_content.unwrap();
            assert_eq!(value["code"], "UPSTREAM_UNAVAILABLE");
            assert_eq!(value["stage"], "initialize");
            assert!(!value.to_string().contains("do not echo diagnostic body"));
        }
    }

    #[tokio::test]
    async fn empty_or_partial_inputs_report_only_missing_fields_without_network_note() {
        let both = call(Request::Resolve(ResolveArgs {
            library_name: " ".into(),
            query: "".into(),
        }))
        .await;
        let sc = both.structured_content.as_ref().unwrap();
        assert_eq!(sc["code"], "INVALID_ARGUMENTS");
        assert_eq!(sc["missing_fields"], json!(["libraryName", "query"]));
        assert_eq!(
            sc["message"],
            "libraryName, query must be non-empty strings"
        );
        assert!(sc.get("note").is_none());

        let only_name = call(Request::Resolve(ResolveArgs {
            library_name: "React".into(),
            query: " ".into(),
        }))
        .await;
        assert_eq!(
            only_name.structured_content.as_ref().unwrap()["missing_fields"],
            json!(["query"])
        );

        let only_query = call(Request::Docs(DocsArgs {
            library_id: "".into(),
            query: "hooks".into(),
            language: Some("ts".into()),
            version: None,
        }))
        .await;
        assert_eq!(
            only_query.structured_content.as_ref().unwrap()["missing_fields"],
            json!(["libraryId"])
        );
    }
}
