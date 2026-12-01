//! Lets MCP clients discover how to authenticate (RFC 9728), like `Mcp::oauthRoutes()`.

use laravel::config::Section;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde_json::{Value, json};

/// The OAuth settings MCP clients discover.
#[derive(Debug, Clone, laravel::config::Section)]
pub struct McpOAuthConfig {
    /// The authorization server's issuer URL. Defaults to the application itself.
    #[env("MCP_AUTHORIZATION_SERVER")]
    pub authorization_server: Option<String>,
    #[env("MCP_SCOPES", separator = ",", default = vec!["mcp:use".to_owned()])]
    pub scopes: Vec<String>,
}

pub trait McpOAuthRoutes {
    /// Publishes the protected resource metadata that points MCP clients at the authorization server.
    fn mcp_oauth_routes(&mut self);
}

impl McpOAuthRoutes for Router {
    fn mcp_oauth_routes(&mut self) {
        self.get("/.well-known/oauth-protected-resource", resource_metadata);
        self.get("/.well-known/oauth-protected-resource/{*resource}", resource_metadata);
    }
}

/// `GET /.well-known/oauth-protected-resource/{resource}`
pub async fn resource_metadata(config: Section<McpOAuthConfig>, request: Request) -> Json<Value> {
    let app = laravel::url::to("/").trim_end_matches('/').to_owned();
    let resource = request
        .path()
        .trim_start_matches("/.well-known/oauth-protected-resource");

    Json(json!({
        "resource": format!("{app}{resource}"),
        "authorization_servers": [config.authorization_server.clone().unwrap_or_else(|| app.clone())],
        "bearer_methods_supported": ["header"],
        "scopes_supported": config.scopes,
    }))
}

/// Answers unauthenticated MCP requests with a `401` and the `WWW-Authenticate` challenge that
/// tells the client where to start OAuth. Put it before the authentication middleware.
#[middleware]
pub async fn challenge(mut request: Request, next: Next) -> Response {
    // An MCP endpoint is never a browser page, so `Authenticate` must answer `401`, not redirect to
    // the login page. Streamable HTTP clients accept exactly these two types.
    if !request.wants_json() {
        request.headers_mut().insert(
            "accept",
            laravel::http::HeaderValue::from_static("application/json, text/event-stream"),
        );
    }

    let metadata = laravel::url::to(&format!("/.well-known/oauth-protected-resource{}", request.path()));
    let mut response = next.run(request).await;

    if response.status() == 401
        && let Ok(value) = format!(r#"Bearer resource_metadata="{metadata}""#).parse()
    {
        response.headers_mut().insert("www-authenticate", value);
    }

    response
}
