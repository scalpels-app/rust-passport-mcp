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
    /// Client registrations each IP address may make per hour. Registration is open to anyone, so
    /// this keeps the clients table from being flooded.
    #[env("PASSPORT_REGISTRATIONS_PER_HOUR", default = 10)]
    pub registrations_per_hour: u32,
    /// Token requests (code exchanges and refreshes) each IP address may make per minute.
    #[env("PASSPORT_TOKEN_REQUESTS_PER_MINUTE", default = 30)]
    pub token_requests_per_minute: u32,
    /// Authorization requests each signed-in user may make per minute.
    #[env("PASSPORT_AUTHORIZATIONS_PER_MINUTE", default = 30)]
    pub authorizations_per_minute: u32,
}
