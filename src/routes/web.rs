use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::head::{Head, Robots};
use laravel::prelude::*;

use crate::http::handlers::{admin, articles, sessions, welcome};
use crate::models::Article;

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

            admin::entries::routes::<Article, _, _>(route, admin::home);
            route.post("/articles/{article}/publication", admin::article_publication::store);
            route.delete("/articles/{article}/publication", admin::article_publication::destroy);
        });

    route.fallback(async || laravel::abort(404));
}
