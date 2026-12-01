use mcp::Server;

use super::tools::{ReadDoc, SearchDocs, TeamStats, WhoAmI};
use crate::docs;

pub fn demo() -> Server {
    Server::new("Laravel Rust Docs", "0.1.0")
        .instructions(format!(
            "Answers questions about Laravel Rust {} from its official documentation. Use search-docs to \
             find sections, then read-doc to read one before answering.",
            docs::LARAVEL_RUST_VERSION
        ))
        .tool(SearchDocs)
        .tool(ReadDoc)
        .tool(WhoAmI)
        .tool(TeamStats)
}
