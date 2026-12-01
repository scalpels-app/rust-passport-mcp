use laravel::config::Section;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::issuer;
use crate::PassportConfig;

/// `GET /.well-known/oauth-authorization-server`: the authorization server metadata (RFC 8414).
pub async fn show(config: Section<PassportConfig>) -> Json<Value> {
    let issuer = issuer();

    Json(json!({
        "issuer": issuer,
        "authorization_endpoint": format!("{issuer}/oauth/authorize"),
        "token_endpoint": format!("{issuer}/oauth/token"),
        "registration_endpoint": format!("{issuer}/oauth/register"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none", "client_secret_post"],
        "scopes_supported": config.scopes,
    }))
}
