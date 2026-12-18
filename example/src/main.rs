use rmcp::{
    ServerHandler, ServiceExt, handler::server::router::tool::ToolRouter,
    handler::server::wrapper::Parameters, model::*, tool, tool_handler, tool_router,
};
use serde_json::json;

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Input {
    key: String,
}

#[derive(Clone)]
struct Sample {
    tool_router: ToolRouter<Self>,
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Sample {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(env!("CARGO_PKG_NAME"), "261218"))
    }
}

#[tool_router]
impl Sample {
    #[tool(
        name = "sample.read",
        description = "Read the public demo record using key demo.",
        annotations(read_only_hint = true)
    )]
    async fn read(&self, Parameters(input): Parameters<Input>) -> CallToolResult {
        if input.key != "demo" {
            return CallToolResult::structured_error(json!({"code":"NOT_FOUND"}));
        }
        CallToolResult::structured(json!({"key":"demo","value":"JOONS 3.0"}))
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    Sample {
        tool_router: Sample::tool_router(),
    }
    .serve(rmcp::transport::stdio())
    .await?
    .waiting()
    .await?;
    Ok(())
}
