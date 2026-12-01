use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

/// A new random secret: a bearer token, refresh token, authorization code, or client secret.
pub fn generate() -> String {
    laravel::str::random(64)
}

/// The hash Passport stores in place of a secret.
pub fn hash(secret: &str) -> String {
    hex::encode(Sha256::digest(secret))
}

/// Whether `verifier` is the PKCE verifier for an S256 `challenge` (RFC 7636).
pub fn verifies_challenge(verifier: &str, challenge: &str) -> bool {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier)) == challenge
}
