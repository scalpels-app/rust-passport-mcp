use laravel::auth::Authenticatable;
use laravel::axum::body::Body;
use laravel::axum::http::{self, request::Parts};
use laravel::context::Context;
use rmcp::ErrorData;
use rmcp::model::{ProgressNotificationParam, ProgressToken};
use rmcp::service::{Peer, RequestContext, RoleServer};

/// The HTTP request that carried an MCP message, as a tool sees it.
#[derive(Clone)]
pub struct Request {
    parts: Parts,
    context: Context,
    peer: Peer<RoleServer>,
    progress_token: Option<ProgressToken>,
}

impl Request {
    pub(crate) fn from_mcp(mcp: &RequestContext<RoleServer>) -> Result<Self, ErrorData> {
        let parts = mcp
            .extensions
            .get::<Parts>()
            .cloned()
            .ok_or_else(|| ErrorData::internal_error("MCP request arrived without its HTTP request", None))?;

        let context =
            parts.extensions.get::<Context>().cloned().ok_or_else(|| {
                ErrorData::internal_error("MCP request arrived outside the application context", None)
            })?;

        Ok(Self {
            parts,
            context,
            peer: mcp.peer.clone(),
            progress_token: mcp.meta.get_progress_token(),
        })
    }

    /// Streams a progress update to the client while the tool runs. Clients that didn't ask for
    /// progress (no `progressToken`) don't get one, as the spec requires.
    pub async fn progress(&self, done: u64, total: Option<u64>, message: impl Into<String>) {
        let Some(token) = self.progress_token.clone() else {
            return;
        };
        let mut params = ProgressNotificationParam::new(token, done as f64).with_message(message);
        if let Some(total) = total {
            params = params.with_total(total as f64);
        }
        // A client that went away can't see progress anyway, so a failed send isn't the tool's error.
        let _ = self.peer.notify_progress(params).await;
    }

    /// The user the route's middleware authenticated, such as by an OAuth access token.
    pub async fn user<U: Authenticatable>(&self) -> laravel::Result<Option<U>> {
        self.http().user::<U>().await
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.parts.headers.get(name).and_then(|value| value.to_str().ok())
    }

    /// The request as a Laravel request, for helpers that take one, such as `passport::access_token`.
    pub fn http(&self) -> laravel::http::Request {
        laravel::http::Request::from_http(http::Request::from_parts(self.parts.clone(), Body::empty()))
    }

    /// Runs `future` in the request's application context, so Laravel's helpers work inside it.
    pub(crate) fn scope<F: Future>(&self, future: F) -> impl Future<Output = F::Output> {
        self.context.clone().scope(future)
    }
}
