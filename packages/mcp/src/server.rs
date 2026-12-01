use std::sync::Arc;

use rmcp::ErrorData;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, Implementation, InitializeResult, ListToolsResult, PaginatedRequestParams,
    ServerCapabilities, ServerConfig,
};
use rmcp::service::{RequestContext, RoleServer};

use crate::Request;
use crate::tool::{ErasedTool, Tool};

/// An MCP server and the tools it offers, like a `Server` class in Laravel MCP.
#[derive(Clone)]
pub struct Server {
    name: String,
    version: String,
    instructions: Option<String>,
    tools: Vec<Arc<dyn ErasedTool>>,
}

impl Server {
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            version: version.into(),
            instructions: None,
            tools: Vec::new(),
        }
    }

    pub fn instructions(mut self, instructions: impl Into<String>) -> Self {
        self.instructions = Some(instructions.into());
        self
    }

    pub fn tool(mut self, tool: impl Tool) -> Self {
        self.tools.push(Arc::new(tool));
        self
    }

    /// The tools this request may see, in the order the server lists them.
    async fn visible_tools(&self, request: &Request) -> laravel::Result<Vec<Arc<dyn ErasedTool>>> {
        let mut visible = Vec::new();
        for tool in &self.tools {
            if tool.should_register(request).await? {
                visible.push(tool.clone());
            }
        }
        Ok(visible)
    }
}

fn internal(error: laravel::Error) -> ErrorData {
    ErrorData::internal_error(error.to_string(), None)
}

impl rmcp::ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        let info = InitializeResult::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(&self.name, &self.version));

        match &self.instructions {
            Some(instructions) => info.with_instructions(instructions),
            None => info,
        }
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let request = Request::from_mcp(&context)?;
        let tools = request.scope(self.visible_tools(&request)).await.map_err(internal)?;

        Ok(ListToolsResult::with_all_items(
            tools.iter().map(|tool| tool.definition()).collect(),
        ))
    }

    async fn call_tool(
        &self,
        params: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let request = Request::from_mcp(&context)?;

        request
            .scope(async {
                let tools = self.visible_tools(&request).await.map_err(internal)?;
                let Some(tool) = tools.iter().find(|tool| tool.name() == params.name) else {
                    return Err(ErrorData::invalid_params(
                        format!("Unknown tool `{}`", params.name),
                        None,
                    ));
                };

                tool.call(params.arguments.clone().unwrap_or_default(), request.clone())
                    .await
                    .map(Into::into)
            })
            .await
    }
}
