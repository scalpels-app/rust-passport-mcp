use std::sync::{Arc, OnceLock};

use laravel::context::Context;
use laravel::prelude::*;
use laravel::routing::Route;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use tower::ServiceExt;

use crate::Server;

type Service = StreamableHttpService<Server, LocalSessionManager>;

/// Serves MCP servers from a route file, like `Mcp::web` in Laravel MCP.
pub trait McpRoutes {
    /// Serves `server` over Streamable HTTP at `uri`. Chain `.middleware(..)` to authenticate it.
    fn mcp(&mut self, uri: &str, server: Server) -> &mut Route;
}

impl McpRoutes for Router {
    fn mcp(&mut self, uri: &str, server: Server) -> &mut Route {
        let service: Arc<OnceLock<Service>> = Arc::default();

        self.any(uri, move |request: Request| {
            let server = server.clone();
            let service = service.clone();

            async move {
                let service = service.get_or_init(|| build(server)).clone();
                let mut request = request.into_http();

                // rmcp runs tools on its own tasks, so carry the request's context to them.
                request
                    .extensions_mut()
                    .insert(Context::current().expect("MCP routes run inside a request"));

                service.oneshot(request).await
            }
        })
    }
}

/// Stateless: each POST carries one message and gets its answer in the same response, which suits
/// scale-to-zero hosting and Laravel's request-per-context model. A plain call answers with JSON;
/// a tool that streams progress or logs turns its response into a `text/event-stream`.
fn build(server: Server) -> Service {
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_allowed_hosts(allowed_hosts());

    StreamableHttpService::new(
        move || Ok(server.clone()),
        LocalSessionManager::default().into(),
        config,
    )
}

/// rmcp rejects unexpected `Host` headers to stop DNS rebinding, so allow the application's own host.
fn allowed_hosts() -> Vec<String> {
    let mut hosts = vec!["localhost".to_owned(), "127.0.0.1".to_owned()];

    if let Ok(url) = laravel::url::to("/").parse::<laravel::axum::http::Uri>()
        && let Some(host) = url.host()
    {
        hosts.push(host.to_owned());
    }

    hosts
}
