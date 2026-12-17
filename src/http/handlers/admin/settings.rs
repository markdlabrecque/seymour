use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::save_site_name;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateSettings {
    #[validate(required, max_length(60))]
    pub name: String,
}

pub async fn edit() -> Page {
    inertia::render("Admin/Settings/Edit", props! {})
}

pub async fn update(Valid(form): Valid<UpdateSettings>) -> laravel::Result<Redirect> {
    save_site_name(form.name).await?;

    Ok(redirect!(edit).with("status", "Settings saved."))
}
