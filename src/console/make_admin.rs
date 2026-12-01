use laravel::console::{Console, command};
use laravel::model::update;

use crate::models::User;

/// Make a user the application's only administrator.
#[command("users:make-admin")]
pub async fn make_admin(
    /// The email address of the user who becomes the administrator.
    email: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let email = email.to_lowercase();
    let Some(mut user) = User::first_where(User::email.eq(&email)).await? else {
        laravel::abort!(404, format!("No user has the email address `{email}`."));
    };

    let demoted = User::query()
        .filter(User::is_admin.eq(true) & User::id.ne(user.id))
        .update()
        .is_admin(false)
        .await?;

    update!(user { is_admin: true }).await?;

    console.success(format!(
        "{} is now the only administrator ({demoted} demoted).",
        user.email
    ));

    Ok(())
}
