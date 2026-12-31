use laravel::head::{self, Feed, Head};
use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::config::site::Site;
use crate::http::handlers::{admin, pages};
use crate::models::{User, site_name};
use crate::support::{backups, site_url};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user = request.user::<User>().await?;
        let name = site_name().await?;
        // `title_template` takes exactly one `%s`; a word joiner keeps one in the name from counting.
        let template = format!("%s · {}", name.replace("%s", "%\u{2060}s"));
        head::merge(Head::new().title_template(template).og_site_name(&name));

        let admin_nav = user.as_ref().map(|_| admin::nav());
        let user =
            user.map(|user| json!({ "id": user.id, "name": user.name, "email": user.email, "accent": user.accent }));

        // The admin has its own navigation.
        let is_admin = request.resembles("admin") || request.resembles("admin/*");
        let backup = if user.is_some() && is_admin {
            Some(backups::status().await)
        } else {
            None
        };
        if !is_admin {
            head::merge(Head::new().feed(Feed::atom(site_url("/feed.xml")).title(&name)));
        }

        Ok(props! {
            name => name,
            timeZone => laravel::config().section::<Site>().time_zone.name().to_owned(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            auth => json!({ "user": user }),
            adminNav => admin_nav,
            if !is_admin {
                siteNav => inertia::lazy(pages::site_nav),
            }
            if let Some(backup) = backup {
                backup => backup,
            }
        })
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
