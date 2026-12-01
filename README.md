# rust-passport-mcp

An MCP server for the Laravel Rust docs, built with Laravel Rust 0.1.3, with a Passport-style OAuth server so any MCP client can sign in as a user. It's a proof of concept of two inline packages under `packages/`, laid out so `kibble:split` could later mirror each one to its own repository:

| Package | Crate | What it does |
|---|---|---|
| `packages/passport` | `artisan-passport` (`use passport::…`) | OAuth 2.1 authorization server: dynamic client registration (RFC 7591), authorization code + PKCE (S256 only), rotating refresh tokens, server metadata (RFC 8414), a consent page, and `TokenGuard<User>` for `Authenticate::via`. Tokens, codes and client secrets are stored as SHA-256 hashes. |
| `packages/mcp` | `artisan-mcp` (`use mcp::…`) | Laravel-MCP-style servers on `rmcp`: `Server::new(..).tool(..)`, a `Tool` trait (input schema from the input struct, annotations, `should_register`), `route.mcp("/mcp", server)`, streamed progress (`request.progress(..)` turns the response into `text/event-stream`), protected resource metadata (RFC 9728) and the `401` + `WWW-Authenticate` challenge MCP clients use to find the authorization server. |

The app registers both providers in `src/app.rs`, serves MCP from `src/routes/ai.rs` (the `routes/ai.php` equivalent), and defines its tools in `src/mcp/tools/`:

- `search-docs` searches the Laravel Rust guides, streaming a progress notification per guide when the client sends a `progressToken`.
- `read-doc` reads one section, or a guide's table of contents.
- `who-am-i` shows the signed-in user and token scopes.
- `team-stats` is only listed for admins (`should_register`) and queries the database.

`build.rs` embeds the guides from the exact `laravel-rust` version in `Cargo.lock`, so the server always answers for the framework it runs on.

## Connect

```shell
claude mcp add --transport http laravel-rust-docs https://<your-domain>/mcp
```

The client registers itself, opens the consent page in a browser (sign up at `/register` first), then calls tools as you.

## Run

```shell
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate
cargo run -- db:seed          # test@example.com / password (an admin), or sign up at /register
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
- MCP is stateless: each POST is answered with JSON, or an SSE stream when a tool reports progress. There is no standing `GET` stream for server-initiated messages.

## Rate limits

| Route | Limit | Keyed by |
|---|---|---|
| `POST /login` | 5 per minute | IP |
| `POST /register` | 5 per hour | IP |
| `POST /oauth/register` | 10 per hour (`PASSPORT_REGISTRATIONS_PER_HOUR`) | IP |
| `POST /oauth/token` | 30 per minute (`PASSPORT_TOKEN_REQUESTS_PER_MINUTE`) | IP |
| `/oauth/authorize` | 30 per minute (`PASSPORT_AUTHORIZATIONS_PER_MINUTE`) | user |
| `/mcp` | 300 per minute before authentication, then 120 per minute | IP, then user |

Counters live in the cache, so production needs a shared store: `CACHE_STORE=database` (the cache tables are migrated).

## Admin

`rust-passport-mcp users:make-admin someone@example.com` makes that user the only administrator.

## Laravel Cloud

- Build command: `cargo build --release`
- Deploy command: `rust-passport-mcp migrate --force`
- Start command: `rust-passport-mcp serve`
- Attach a Postgres database (Cloud injects `DATABASE_URL`) and set `DB_CONNECTION=postgres`, `SESSION_DRIVER=database`, `CACHE_STORE=database`, and `APP_URL` to the environment's domain. `APP_URL` matters: it's the OAuth issuer, and the MCP route only accepts requests for its host.
