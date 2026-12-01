use laravel::db::Json;
use laravel::model::model;
use laravel::str::Uuid;
use laravel::time::Timestamp;

/// An application that may ask users for access, such as an MCP client that registered itself.
#[model(table = "oauth_clients")]
pub struct Client {
    pub id: Uuid,
    pub name: String,
    /// A SHA-256 hash of the secret. Public clients, which prove themselves with PKCE alone, have none.
    #[serde(skip)]
    pub secret: Option<String>,
    pub redirect_uris: Json<Vec<String>>,
    #[default]
    pub revoked: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Client {
    pub fn is_public(&self) -> bool {
        self.secret.is_none()
    }

    pub fn allows_redirect(&self, uri: &str) -> bool {
        self.redirect_uris.0.iter().any(|allowed| allowed == uri)
    }
}

/// A single-use authorization code, keyed by the SHA-256 hash of the code the client received.
#[model(table = "oauth_auth_codes")]
pub struct AuthCode {
    pub id: String,
    pub client_id: Uuid,
    pub user_id: i64,
    pub scopes: Json<Vec<String>>,
    pub redirect_uri: String,
    pub code_challenge: String,
    #[default]
    pub revoked: bool,
    pub expires_at: Timestamp,
}

/// An access token, keyed by the SHA-256 hash of the bearer token, so a database leak exposes no live tokens.
#[model(table = "oauth_access_tokens")]
pub struct AccessToken {
    pub id: String,
    pub client_id: Uuid,
    pub user_id: i64,
    pub scopes: Json<Vec<String>>,
    #[default]
    pub revoked: bool,
    pub expires_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl AccessToken {
    pub fn can(&self, scope: &str) -> bool {
        self.scopes.0.iter().any(|granted| granted == scope || granted == "*")
    }
}

#[model(table = "oauth_refresh_tokens")]
pub struct RefreshToken {
    pub id: String,
    pub access_token_id: String,
    #[default]
    pub revoked: bool,
    pub expires_at: Timestamp,
}
