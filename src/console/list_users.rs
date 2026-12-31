use laravel::console::{Console, command};

use crate::models::User;

/// List editor accounts, oldest first.
#[command("user:list")]
async fn list_users(console: &mut Console) -> laravel::Result<u8> {
    let users = User::query()
        .order_by(User::created_at.asc())
        .order_by(User::id.asc())
        .get()
        .await?;

    for user in users {
        console.line(format!("{} <{}>", user.name, user.email));
    }

    Ok(0)
}
