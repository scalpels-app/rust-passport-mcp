//! A Passport-style OAuth 2.1 authorization server for Laravel Rust.
//!
//! It issues opaque, hashed access tokens through the authorization code grant with PKCE, lets
//! clients such as MCP clients register themselves (RFC 7591), and publishes its metadata (RFC 8414).

mod config;
mod guard;
mod http;
mod models;
mod tokens;

use std::marker::PhantomData;

use laravel::auth::Authenticate;
use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::middleware::Throttle;

pub use config::PassportConfig;
pub use guard::{HasApiTokens, TokenGuard, access_token};
pub use http::{authorization, clients, metadata, tokens as token_endpoint};
pub use models::{AccessToken, AuthCode, Client, RefreshToken};

/// Registers Passport's tables, consent page, OAuth routes, and token guard for the user model `U`.
pub struct PassportServiceProvider<U>(PhantomData<fn() -> U>);

impl<U> PassportServiceProvider<U> {
    pub fn new() -> Self {
        Self(PhantomData)
    }
}

impl<U> Default for PassportServiceProvider<U> {
    fn default() -> Self {
        Self::new()
    }
}

impl<U: HasApiTokens> ServiceProvider for PassportServiceProvider<U> {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.migrations().add(laravel::db::migrations!("database/migrations"));
        app.views().namespace("passport", laravel::embed!("resources/views"));
        app.singleton(async |_| Ok(TokenGuard::<U>::new()));

        let limits = app.config().section::<PassportConfig>().clone();
        let authorizations = Throttle::per_minute(limits.authorizations_per_minute).bucket("passport-authorize");
        let registrations = Throttle::per_hour(limits.registrations_per_hour).bucket("passport-register");
        let token_requests = Throttle::per_minute(limits.token_requests_per_minute).bucket("passport-token");

        app.routing().web(move |route| {
            route
                .middleware(Authenticate)
                .middleware(authorizations)
                .group(|route| {
                    route.get("/oauth/authorize", authorization::show::<U>);
                    route.post("/oauth/authorize", authorization::store::<U>);
                });
        });

        app.routing().routes(move |route| {
            route.get("/.well-known/oauth-authorization-server", metadata::show);
            route.post("/oauth/register", clients::store).middleware(registrations);
            route
                .post("/oauth/token", token_endpoint::store)
                .middleware(token_requests);
        });
    }
}
