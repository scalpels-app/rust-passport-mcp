use laravel::auth::{Authenticated, page};
use laravel::prelude::*;
use laravel::view::View;

use crate::models::User;

#[page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> View {
    view(
        "home",
        data! {
            name => user.name,
            mcp_url => laravel::url::to("/mcp"),
            version => crate::docs::LARAVEL_RUST_VERSION,
        },
    )
}
