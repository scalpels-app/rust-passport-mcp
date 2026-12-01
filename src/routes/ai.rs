use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use mcp::McpRoutes;
use mcp::oauth::{self, McpOAuthRoutes};
use passport::TokenGuard;

use crate::mcp::servers;
use crate::models::User;

/// MCP servers, like `routes/ai.php`. These routes run neither the `web` nor the `api` group.
pub fn routes(route: &mut Router) {
    route.mcp_oauth_routes();

    route.mcp("/mcp", servers::demo()).middleware((
        oauth::challenge,
        // Before authentication, so floods of bad tokens are capped per IP address...
        Throttle::per_minute(300).bucket("mcp-ip"),
        Authenticate::via::<TokenGuard<User>>(),
        // ...and after it, so each user gets their own allowance across devices and clients.
        Throttle::per_minute(120).bucket("mcp"),
    ));
}
