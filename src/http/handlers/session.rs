use laravel::auth::{Auth, page};
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::view::View;

use crate::http::handlers::home;
use crate::models::User;

#[page(login)]
pub async fn create() -> View {
    view("login", data! { mcp_url => laravel::url::to("/mcp") })
}

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
}

pub async fn store(auth: Auth<User>, form: Valid<Login>) -> laravel::Result<Redirect> {
    auth.attempt(&form.email, &form.password).await?;

    Ok(Redirect::intended(home::show, ()))
}

pub async fn destroy(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(Redirect::to("/login"))
}
