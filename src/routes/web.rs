use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::head::{Head, Robots};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{admin, articles, sessions, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.get("/articles", articles::index);
    route.get("/articles/{slug}", articles::show);

    route
        .middleware(RedirectIfAuthenticated)
        .with_head(Head::new().title("Sign in").robots(Robots::None))
        .group(|route| {
            route.get("/login", sessions::create);
            route.post("/login", sessions::store);
        });
    route.post("/logout", sessions::destroy).middleware(Authenticate);

    route
        .prefix("/admin")
        .middleware(Authenticate)
        .with_head(Head::new().robots(Robots::None))
        .group(|route| {
            route.redirect("/", "/admin/articles");

            route
                .get("/articles", admin::articles::index)
                .with_head(Head::new().title("Articles"));
            route
                .get("/articles/create", admin::articles::create)
                .with_head(Head::new().title("New article"));
            route.post("/articles", admin::articles::store);
            route
                .get("/articles/{article}/edit", admin::articles::edit)
                .with_head(Head::new().title("Edit article"));
            route.put("/articles/{article}", admin::articles::update);
            route.post("/articles/{article}/publication", admin::article_publication::store);
            route.delete("/articles/{article}/publication", admin::article_publication::destroy);
        });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
