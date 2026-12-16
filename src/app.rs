use laravel::foundation::ApplicationBuilder;
use laravel::head::Head;
use laravel::http::middleware::TrimStrings;
use laravel::{Application, inertia, model};

use crate::http::middleware::{HandleInertiaRequests, example_middleware, trim_strings};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_head(|head, config| {
            head.defaults(
                Head::new()
                    // A tag's list is a page of its own; other query strings don't make one.
                    .canonical_with_query(["tag"])
                    .og_site_name(&config.app.name),
            );
        })
        .with_middleware(|middleware, _| {
            middleware.remove::<TrimStrings>().prepend(trim_strings);
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

#[must_use]
pub fn create() -> Application {
    configure().create()
}
