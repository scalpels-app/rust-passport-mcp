use rmcp::model::{CallToolResult, ContentBlock as Content};
use serde::Serialize;

/// What a tool returns to the client.
pub struct Response(CallToolResult);

impl Response {
    pub fn text(text: impl Into<String>) -> Self {
        Self(CallToolResult::success(vec![Content::text(text)]))
    }

    /// Structured content, which clients receive as JSON alongside a text copy.
    pub fn json(value: impl Serialize) -> laravel::Result<Self> {
        let value = serde_json::to_value(value)?;

        Ok(Self(CallToolResult::structured(value)))
    }

    /// A failed call the model can read, such as an unknown record.
    pub fn error(message: impl Into<String>) -> Self {
        Self(CallToolResult::error(vec![Content::text(message)]))
    }

    pub(crate) fn into_result(self) -> CallToolResult {
        self.0
    }
}
