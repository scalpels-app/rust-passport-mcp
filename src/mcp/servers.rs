use mcp::Server;

use super::tools::{CurrentWeather, TeamStats, WhoAmI};

pub fn demo() -> Server {
    Server::new("Laravel Rust Demo", "0.1.0")
        .instructions("Tools for the signed-in user of the Laravel Rust MCP proof of concept.")
        .tool(WhoAmI)
        .tool(CurrentWeather)
        .tool(TeamStats)
}
