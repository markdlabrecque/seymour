use laravel::console::{Console, command};
use laravel::hash::Password;
use laravel::model::create;
use laravel::validation::{Validate, ValidationError};

use crate::models::User;

#[derive(Validate)]
struct NewUser {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password)]
    password: Password,
}

/// Create an editor account. Accounts are only created here; there is no sign-up page.
#[command("user:create")]
async fn create_user(
    /// The editor's name. Asked for when left out.
    #[arg(long)]
    name: Option<String>,
    /// The editor's email address. Asked for when left out.
    #[arg(long)]
    email: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let name = match name {
        Some(name) => name,
        None => console.ask("Name").required(true).await?,
    };
    let email = match email {
        Some(email) => email,
        None => console.ask("Email address").required(true).await?,
    };
    let password = console.password("Password").required(true).await?;

    let user = NewUser {
        name: name.trim().to_owned(),
        email: email.trim().to_lowercase(),
        password: Password::from(password),
    };

    match user.validate().await {
        Ok(()) => {}
        Err(ValidationError::Invalid(errors)) => {
            for (_, messages) in errors.errors() {
                for message in messages {
                    console.error(message);
                }
            }
            return Ok(1);
        }
        Err(ValidationError::Failed(error)) => return Err(error),
    }

    create!(User {
        name: &user.name,
        email: &user.email,
        email_verified_at: laravel::now(),
        password: &user.password,
    })
    .await?;

    console.success(format!("Editor {} created.", user.email));

    Ok(0)
}
