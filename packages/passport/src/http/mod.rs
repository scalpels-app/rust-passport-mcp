pub mod authorization;
pub mod clients;
pub mod metadata;
pub mod tokens;

use laravel::prelude::*;
use serde_json::json;

/// An OAuth error response body (RFC 6749 §5.2), with `Cache-Control: no-store`.
pub(crate) fn oauth_error(status: u16, error: &str, description: &str) -> Response {
    Response::new(Json(json!({ "error": error, "error_description": description })))
        .with_status(status)
        .with("cache-control", "no-store")
}

/// The issuer URL: the application's URL without a trailing slash.
pub(crate) fn issuer() -> String {
    laravel::url::to("/").trim_end_matches('/').to_owned()
}
