use laravel::auth::Authenticate;
use laravel::prelude::*;
use mcp::McpRoutes;
use mcp::oauth::{self, McpOAuthRoutes};
use passport::TokenGuard;

use crate::mcp::servers;
use crate::models::User;

/// MCP servers, like `routes/ai.php`. These routes run neither the `web` nor the `api` group.
pub fn routes(route: &mut Router) {
    route.mcp_oauth_routes();

    route
        .mcp("/mcp", servers::demo())
        .middleware((oauth::challenge, Authenticate::via::<TokenGuard<User>>()));
}
