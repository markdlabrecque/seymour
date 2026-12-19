use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateAccent {
    /// The names match the `data-accent` blocks in `app.css`.
    #[validate(required, one_of(["default", "dusk", "ember"]))]
    pub accent: String,
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateAccent>,
) -> laravel::Result<Redirect> {
    // The default is stored as no choice, so a combination dropped later falls back to it.
    let accent = (form.accent != "default").then_some(form.accent);
    update!(user { accent }).await?;

    Ok(redirect!(super::account::edit))
}
