use laravel::axum::extract::Form;
use laravel::config::Section;
use laravel::db::Json as JsonColumn;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use serde::Deserialize;
use serde_json::json;

use super::oauth_error;
use crate::models::{AccessToken, AuthCode, Client, RefreshToken};
use crate::{PassportConfig, tokens};

#[derive(Deserialize)]
pub struct TokenRequest {
    grant_type: Option<String>,
    code: Option<String>,
    redirect_uri: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
    client_id: Option<String>,
    client_secret: Option<String>,
}

/// `POST /oauth/token`: exchanges an authorization code or a refresh token for an access token.
pub async fn store(config: Section<PassportConfig>, Form(request): Form<TokenRequest>) -> laravel::Result<Response> {
    let Some(client) = authenticate_client(&request).await? else {
        return Ok(oauth_error(401, "invalid_client", "Client authentication failed."));
    };

    match request.grant_type.as_deref() {
        Some("authorization_code") => exchange_code(&config, &client, &request).await,
        Some("refresh_token") => refresh(&config, &client, &request).await,
        _ => Ok(oauth_error(
            400,
            "unsupported_grant_type",
            "Use authorization_code or refresh_token.",
        )),
    }
}

async fn authenticate_client(request: &TokenRequest) -> laravel::Result<Option<Client>> {
    let Some(Ok(id)) = request.client_id.as_deref().map(str::parse::<Uuid>) else {
        return Ok(None);
    };

    let Some(client) = Client::find(id).await?.filter(|client| !client.revoked) else {
        return Ok(None);
    };

    let authenticated = match (&client.secret, &request.client_secret) {
        (None, _) => true,
        (Some(hash), Some(secret)) => *hash == tokens::hash(secret),
        (Some(_), None) => false,
    };

    Ok(authenticated.then_some(client))
}

async fn exchange_code(config: &PassportConfig, client: &Client, request: &TokenRequest) -> laravel::Result<Response> {
    let invalid = || {
        Ok(oauth_error(
            400,
            "invalid_grant",
            "The authorization code is invalid or expired.",
        ))
    };

    let Some(code) = &request.code else { return invalid() };
    let Some(mut code) = AuthCode::find(tokens::hash(code)).await? else {
        return invalid();
    };

    if code.revoked || code.expires_at.is_past() || code.client_id != client.id {
        return invalid();
    }

    if request.redirect_uri.as_deref() != Some(code.redirect_uri.as_str()) {
        return invalid();
    }

    let verified = request
        .code_verifier
        .as_deref()
        .is_some_and(|verifier| tokens::verifies_challenge(verifier, &code.code_challenge));

    if !verified {
        return Ok(oauth_error(
            400,
            "invalid_grant",
            "The PKCE code verifier doesn't match.",
        ));
    }

    update!(code { revoked: true }).await?;

    issue(config, client.id, code.user_id, code.scopes.0.clone()).await
}

async fn refresh(config: &PassportConfig, client: &Client, request: &TokenRequest) -> laravel::Result<Response> {
    let invalid = || {
        Ok(oauth_error(
            400,
            "invalid_grant",
            "The refresh token is invalid or expired.",
        ))
    };

    let Some(refresh_token) = &request.refresh_token else {
        return invalid();
    };
    let Some(mut refresh_token) = RefreshToken::find(tokens::hash(refresh_token)).await? else {
        return invalid();
    };

    if refresh_token.revoked || refresh_token.expires_at.is_past() {
        return invalid();
    }

    let Some(mut access_token) = AccessToken::find(refresh_token.access_token_id.clone()).await? else {
        return invalid();
    };

    if access_token.client_id != client.id {
        return invalid();
    }

    // Refresh tokens rotate: each one works once, and takes its access token with it.
    update!(refresh_token { revoked: true }).await?;
    update!(access_token { revoked: true }).await?;

    issue(config, client.id, access_token.user_id, access_token.scopes.0.clone()).await
}

async fn issue(
    config: &PassportConfig,
    client_id: Uuid,
    user_id: i64,
    scopes: Vec<String>,
) -> laravel::Result<Response> {
    let access = tokens::generate();
    let refresh = tokens::generate();
    let scope = scopes.join(" ");

    let token = create!(AccessToken {
        id: tokens::hash(&access),
        client_id,
        user_id,
        scopes: JsonColumn(scopes),
        expires_at: laravel::now().plus(config.access_token_minutes.minutes()),
    })
    .await?;

    create!(RefreshToken {
        id: tokens::hash(&refresh),
        access_token_id: &token.id,
        expires_at: laravel::now().plus(config.refresh_token_days.days()),
    })
    .await?;

    let body = json!({
        "token_type": "Bearer",
        "access_token": access,
        "expires_in": config.access_token_minutes * 60,
        "refresh_token": refresh,
        "scope": scope,
    });

    Ok(Response::new(Json(body)).with("cache-control", "no-store"))
}
