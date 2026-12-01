use laravel::db::Json as JsonColumn;
use laravel::model::create;
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::oauth_error;
use crate::models::Client;
use crate::tokens;

#[derive(Deserialize)]
pub struct Registration {
    client_name: Option<String>,
    #[serde(default)]
    redirect_uris: Vec<String>,
    token_endpoint_auth_method: Option<String>,
}

/// `POST /oauth/register`: dynamic client registration (RFC 7591), which MCP clients use to
/// register themselves before asking a user for access.
pub async fn store(laravel::axum::Json(registration): laravel::axum::Json<Registration>) -> laravel::Result<Response> {
    if registration.redirect_uris.is_empty() {
        return Ok(oauth_error(
            400,
            "invalid_redirect_uri",
            "At least one redirect URI is required.",
        ));
    }

    if let Some(uri) = registration.redirect_uris.iter().find(|uri| !is_allowed_redirect(uri)) {
        return Ok(oauth_error(
            400,
            "invalid_redirect_uri",
            &format!("`{uri}` must use HTTPS, or HTTP on a loopback address."),
        ));
    }

    let confidential = registration.token_endpoint_auth_method.as_deref() == Some("client_secret_post");
    let secret = confidential.then(tokens::generate);
    let name = registration.client_name.unwrap_or_else(|| "MCP client".to_owned());

    let client = create!(Client {
        name: &name,
        secret: secret.as_deref().map(tokens::hash),
        redirect_uris: JsonColumn(registration.redirect_uris),
    })
    .await?;

    let mut body = json!({
        "client_id": client.id.to_string(),
        "client_name": client.name,
        "redirect_uris": client.redirect_uris.0,
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": if confidential { "client_secret_post" } else { "none" },
    });

    if let Some(secret) = secret {
        body["client_secret"] = secret.into();
    }

    Ok(Response::new(Json(body)).with_status(201))
}

/// OAuth 2.1 allows HTTPS redirects and, for native apps, HTTP on a loopback address.
fn is_allowed_redirect(uri: &str) -> bool {
    let Ok(url) = url::Url::parse(uri) else {
        return false;
    };

    match url.scheme() {
        "https" => true,
        "http" => matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")),
        _ => false,
    }
}
