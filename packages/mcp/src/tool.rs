use std::future::Future;
use std::pin::Pin;

use rmcp::ErrorData;
use rmcp::handler::server::common::schema_for_type;
use rmcp::model::{CallToolResult, JsonObject};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;

use crate::{Annotations, Request, Response};

/// A tool an MCP client may call, like a `Tool` class in Laravel MCP.
///
/// The input is a struct: its JSON Schema, which clients see, comes from `JsonSchema`, and the
/// client's arguments are deserialized into it before `handle` runs.
pub trait Tool: Send + Sync + 'static {
    type Input: DeserializeOwned + JsonSchema + Send + 'static;

    const NAME: &'static str;
    const DESCRIPTION: &'static str;

    /// Hints such as `read_only` and `destructive`, like Laravel MCP's `#[IsReadOnly]`.
    fn annotations(&self) -> Option<Annotations> {
        None
    }

    /// Whether the request may see and call this tool, like `shouldRegister`.
    fn should_register(&self, request: &Request) -> impl Future<Output = laravel::Result<bool>> + Send {
        let _ = request;
        std::future::ready(Ok(true))
    }

    fn handle(&self, input: Self::Input, request: Request) -> impl Future<Output = laravel::Result<Response>> + Send;
}

type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A [`Tool`] without its input type, so a server can hold tools of different types.
pub(crate) trait ErasedTool: Send + Sync {
    fn name(&self) -> &'static str;
    fn definition(&self) -> rmcp::model::Tool;
    fn should_register<'a>(&'a self, request: &'a Request) -> BoxFuture<'a, laravel::Result<bool>>;
    fn call(&self, arguments: JsonObject, request: Request) -> BoxFuture<'_, Result<CallToolResult, ErrorData>>;
}

impl<T: Tool> ErasedTool for T {
    fn name(&self) -> &'static str {
        T::NAME
    }

    fn definition(&self) -> rmcp::model::Tool {
        let tool = rmcp::model::Tool::new(T::NAME, T::DESCRIPTION, schema_for_type::<T::Input>());

        match self.annotations() {
            Some(annotations) => tool.with_annotations(annotations),
            None => tool,
        }
    }

    fn should_register<'a>(&'a self, request: &'a Request) -> BoxFuture<'a, laravel::Result<bool>> {
        Box::pin(Tool::should_register(self, request))
    }

    fn call(&self, arguments: JsonObject, request: Request) -> BoxFuture<'_, Result<CallToolResult, ErrorData>> {
        Box::pin(async move {
            let input: T::Input = serde_json::from_value(arguments.into()).map_err(|error| {
                ErrorData::invalid_params(format!("Invalid arguments for `{}`: {error}", T::NAME), None)
            })?;

            // A tool's own failure is a result the model can read and recover from, not a protocol error.
            Ok(match self.handle(input, request).await {
                Ok(response) => response.into_result(),
                Err(error) => Response::error(error.to_string()).into_result(),
            })
        })
    }
}
