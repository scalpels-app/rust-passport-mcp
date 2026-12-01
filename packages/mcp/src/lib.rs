//! Laravel-style MCP servers for Laravel Rust, on the official Rust SDK (`rmcp`).
//!
//! A [`Server`] lists its [`Tool`]s, and a route file serves it with
//! [`route.mcp("/mcp", server)`](McpRoutes::mcp), like `Mcp::web` in `routes/ai.php`. Tools run in
//! the request's application context, so they can query models, resolve services, and read the
//! user that the route's middleware authenticated.

pub mod oauth;
mod request;
mod response;
mod routing;
mod server;
mod tool;

pub use request::Request;
pub use response::Response;
pub use rmcp::model::ToolAnnotations as Annotations;
pub use routing::McpRoutes;
pub use server::Server;
pub use tool::Tool;

use laravel::config::{Config, Env};
use laravel::foundation::ServiceProvider;

/// Loads the package's configuration, such as the scopes [`oauth`] advertises.
pub struct McpServiceProvider;

impl ServiceProvider for McpServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }
}
