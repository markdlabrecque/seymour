use laravel::auth::{Auth, Authenticated};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidationError, invalid};

use crate::models::User;

const CURRENT_PASSWORD_LIMIT: Limit = Limit::per_minute(5);

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePassword {
    #[validate(required, current_password)]
    pub current_password: Password,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

pub async fn edit() -> Page {
    inertia::render("Admin/Account/Edit", props! {})
}

pub async fn update(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    let key = format!("current-password:{}", user.id);

    // The attempt is counted before validation checks the password. A limit applied afterwards
    // would answer a right guess differently from a wrong one, and requests sent together could
    // all pass a separate check before any of them was counted.
    if rate_limit::attempt(&key, CURRENT_PASSWORD_LIMIT).await?.is_err() {
        invalid!(current_password => "Too many attempts. Wait a minute and try again.");
    }

    let form: UpdatePassword = match request.validate().await {
        Ok(form) => form,
        Err(ValidationError::Invalid(invalid)) => {
            if !invalid.errors().contains_key("current_password") {
                rate_limit::clear(&key).await?;
            }
            return Err(ValidationError::Invalid(invalid).into());
        }
        Err(error) => return Err(error.into()),
    };

    rate_limit::clear(&key).await?;
    auth.update_password(&form.password).await?;

    Ok(redirect!(edit).with("status", "Password changed. Your other devices are signed out."))
}
