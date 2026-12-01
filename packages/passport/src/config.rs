use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct PassportConfig {
    #[env("PASSPORT_ACCESS_TOKEN_MINUTES", default = 60)]
    pub access_token_minutes: i64,
    #[env("PASSPORT_REFRESH_TOKEN_DAYS", default = 30)]
    pub refresh_token_days: i64,
    #[env("PASSPORT_AUTH_CODE_MINUTES", default = 10)]
    pub auth_code_minutes: i64,
    /// The scopes clients may ask for. A client that asks for none gets the first one.
    #[env("PASSPORT_SCOPES", separator = ",", default = vec!["mcp:use".to_owned()])]
    pub scopes: Vec<String>,
}
