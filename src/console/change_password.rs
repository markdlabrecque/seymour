use laravel::console::{Console, command};
use laravel::hash::Password;
use laravel::model::update;
use laravel::validation::{Validate, ValidationError};

use super::print_errors;
use crate::models::User;

#[derive(Validate)]
struct NewPassword {
    #[validate(required, password)]
    password: Password,
}

/// Set a new password for an editor who has forgotten theirs. Signs them out everywhere.
#[command("user:password")]
async fn change_password(
    /// The editor's email address.
    email: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let email = email.trim().to_lowercase();
    let Some(mut user) = User::query().filter(User::email.eq(&email)).first().await? else {
        console.error(format!("No editor has the email address {email}."));
        return Ok(1);
    };

    let new = NewPassword {
        password: Password::from(console.password("New password").required(true).await?),
    };

    match new.validate().await {
        Ok(()) => {}
        Err(ValidationError::Invalid(invalid)) => {
            print_errors(console, &invalid);
            return Ok(1);
        }
        Err(ValidationError::Failed(error)) => return Err(error),
    }

    update!(user {
        password: &new.password
    })
    .await?;

    console.success(format!("Password changed for {email}."));

    Ok(0)
}
