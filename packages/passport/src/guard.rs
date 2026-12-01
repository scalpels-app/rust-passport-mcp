use std::marker::PhantomData;

use laravel::auth::{Authenticatable, RequestGuard};
use laravel::prelude::*;

use crate::models::AccessToken;
use crate::tokens;

/// The user model that Passport issues tokens for, like `HasApiTokens` on a Laravel PHP user.
pub trait HasApiTokens: Authenticatable<Id = i64> {
    fn find_for_passport(id: i64) -> impl Future<Output = laravel::Result<Option<Self>>> + Send;
}

/// Authenticates requests by an OAuth access token in the `Authorization: Bearer` header.
///
/// Protect routes with `Authenticate::via::<TokenGuard<User>>()`.
pub struct TokenGuard<U>(PhantomData<fn() -> U>);

impl<U> TokenGuard<U> {
    pub(crate) fn new() -> Self {
        Self(PhantomData)
    }
}

impl<U: HasApiTokens> RequestGuard for TokenGuard<U> {
    type User = U;

    async fn user(&self, request: &Request) -> laravel::Result<Option<U>> {
        let Some(token) = access_token(request).await? else {
            return Ok(None);
        };

        U::find_for_passport(token.user_id).await
    }
}

/// The valid access token the request carries, if any, for checking its scopes with `can`.
pub async fn access_token(request: &Request) -> laravel::Result<Option<AccessToken>> {
    let Some(bearer) = request.bearer_token() else {
        return Ok(None);
    };

    let token = AccessToken::find(tokens::hash(bearer)).await?;

    Ok(token.filter(|token| !token.revoked && token.expires_at.is_future()))
}
