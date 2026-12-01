# Laravel Rust: Passport-style OAuth + MCP proof of concept

A Laravel Rust 0.1.3 app with two inline packages under `packages/`, laid out so `kibble:split` could later mirror each one to its own repository:

| Package | Crate | What it does |
|---|---|---|
| `packages/passport` | `artisan-passport` (`use passport::…`) | OAuth 2.1 authorization server: dynamic client registration (RFC 7591), authorization code + PKCE (S256 only), rotating refresh tokens, server metadata (RFC 8414), a consent page, and `TokenGuard<User>` for `Authenticate::via`. Tokens, codes and client secrets are stored as SHA-256 hashes. |
| `packages/mcp` | `artisan-mcp` (`use mcp::…`) | Laravel-MCP-style servers on `rmcp`: `Server::new(..).tool(..)`, a `Tool` trait (input schema from the input struct, annotations, `should_register`), `route.mcp("/mcp", server)`, protected resource metadata (RFC 9728) and the `401` + `WWW-Authenticate` challenge MCP clients use to find the authorization server. |

The app registers both providers in `src/app.rs`, serves MCP from `src/routes/ai.rs` (the `routes/ai.php` equivalent), and defines three tools in `src/mcp/tools/`.

## Run

```shell
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate
cargo run -- db:seed          # test@example.com / password (an admin)
cargo run -- serve --port 8000
```

Point an MCP client that supports OAuth at `http://localhost:8000/mcp`.

## Test

```shell
cargo test --workspace
```

`tests/oauth_mcp.rs` covers discovery, registration, consent, PKCE, single-use codes, refresh rotation, redirect URI checks, and per-user tool lists.

## Known limits

- Each package is meant to be its own repo but has no tests of its own yet; the app's tests cover both.
- Path dependencies carry `version = "0.1.0"` so the crates can be published once split.
- No token revocation endpoint, client management UI, or personal access tokens (Sanctum-style).
- MCP runs stateless JSON (no SSE streams or server-initiated messages).
