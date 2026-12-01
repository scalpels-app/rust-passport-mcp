use laravel::auth::Authenticated;
use laravel::axum::extract::{Form, Query};
use laravel::config::Section;
use laravel::db::Json as JsonColumn;
use laravel::model::create;
use laravel::prelude::*;
use laravel::str::Uuid;
use serde::{Deserialize, Serialize};

use super::issuer;
use crate::models::{AuthCode, Client};
use crate::{HasApiTokens, PassportConfig, tokens};

/// The parameters of an authorization request, which the consent form posts back unchanged.
#[derive(Clone, Default, Deserialize, Serialize)]
pub struct AuthorizationRequest {
    response_type: Option<String>,
    client_id: Option<String>,
    redirect_uri: Option<String>,
    code_challenge: Option<String>,
    code_challenge_method: Option<String>,
    scope: Option<String>,
    state: Option<String>,
}

#[derive(Deserialize)]
pub struct Decision {
    #[serde(flatten)]
    request: AuthorizationRequest,
    decision: String,
}

/// An authorization request that names a real client and one of its redirect URIs.
struct Checked {
    client: Client,
    redirect_uri: String,
    scopes: Vec<String>,
}

/// `GET /oauth/authorize`: asks the logged-in user whether to give the client access.
pub async fn show<U: HasApiTokens>(
    _user: Authenticated<U>,
    config: Section<PassportConfig>,
    Query(request): Query<AuthorizationRequest>,
) -> laravel::Result<Response> {
    let checked = match check(&request, &config).await? {
        Ok(checked) => checked,
        Err(response) => return Ok(response),
    };

    Ok(Response::new(view(
        "passport::authorize",
        data! {
            client => checked.client.name,
            scopes => checked.scopes,
            request => request,
        },
    )))
}

/// `POST /oauth/authorize`: approves or denies the request, then sends the user back to the client.
pub async fn store<U: HasApiTokens>(
    user: Authenticated<U>,
    config: Section<PassportConfig>,
    Form(decision): Form<Decision>,
) -> laravel::Result<Response> {
    let request = decision.request;
    let checked = match check(&request, &config).await? {
        Ok(checked) => checked,
        Err(response) => return Ok(response),
    };

    if decision.decision != "approve" {
        return Ok(back_to_client(
            &checked.redirect_uri,
            &request,
            [("error", "access_denied")],
        ));
    }

    let code = tokens::generate();

    create!(AuthCode {
        id: tokens::hash(&code),
        client_id: checked.client.id,
        user_id: user.auth_id(),
        scopes: JsonColumn(checked.scopes),
        redirect_uri: &checked.redirect_uri,
        code_challenge: request.code_challenge.clone().unwrap_or_default(),
        expires_at: laravel::now().plus(config.auth_code_minutes.minutes()),
    })
    .await?;

    Ok(back_to_client(
        &checked.redirect_uri,
        &request,
        [("code", code.as_str())],
    ))
}

/// Checks the request. Problems with the client or redirect URI render an error page, since
/// redirecting would hand the user to an unknown site; other problems go back to the client.
async fn check(request: &AuthorizationRequest, config: &PassportConfig) -> laravel::Result<Result<Checked, Response>> {
    let client = match request.client_id.as_deref().map(str::parse::<Uuid>) {
        Some(Ok(id)) => Client::find(id).await?.filter(|client| !client.revoked),
        _ => None,
    };

    let Some(client) = client else {
        return Ok(Err(error_page("This application isn't registered.")));
    };

    let Some(redirect_uri) = request.redirect_uri.clone().filter(|uri| client.allows_redirect(uri)) else {
        return Ok(Err(error_page(
            "The redirect URI doesn't match any the application registered.",
        )));
    };

    if request.response_type.as_deref() != Some("code") {
        return Ok(Err(back_to_client(
            &redirect_uri,
            request,
            [("error", "unsupported_response_type")],
        )));
    }

    if request.code_challenge.is_none() || request.code_challenge_method.as_deref() != Some("S256") {
        return Ok(Err(back_to_client(
            &redirect_uri,
            request,
            [
                ("error", "invalid_request"),
                ("error_description", "PKCE with S256 is required."),
            ],
        )));
    }

    let requested: Vec<String> = request
        .scope
        .as_deref()
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect();

    if let Some(unknown) = requested.iter().find(|scope| !config.scopes.contains(scope)) {
        let description = format!("The scope `{unknown}` isn't supported.");
        return Ok(Err(back_to_client(
            &redirect_uri,
            request,
            [("error", "invalid_scope"), ("error_description", description.as_str())],
        )));
    }

    let scopes = if requested.is_empty() {
        config.scopes.iter().take(1).cloned().collect()
    } else {
        requested
    };

    Ok(Ok(Checked {
        client,
        redirect_uri,
        scopes,
    }))
}

fn back_to_client<'a>(
    redirect_uri: &str,
    request: &AuthorizationRequest,
    params: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Response {
    let mut url = url::Url::parse(redirect_uri).expect("registered redirect URIs are valid URLs");
    {
        let mut query = url.query_pairs_mut();
        query.extend_pairs(params);
        if let Some(state) = &request.state {
            query.append_pair("state", state);
        }
        query.append_pair("iss", &issuer());
    }

    Response::new(Redirect::to(url.as_str()))
}

fn error_page(message: &str) -> Response {
    Response::new(view("passport::error", data! { message => message })).with_status(400)
}
