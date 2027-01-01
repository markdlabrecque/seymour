use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::head::{Head, Robots};
use laravel::prelude::*;

use crate::http::handlers::{admin, articles, feed, home, pages, previews, robots, search, sessions, sitemap};
use crate::http::middleware::reject_signed_out_writes;
use crate::models::{Article, Page, Tag};

/// Top-level addresses the site uses itself, which a page served at `/{slug}` could never have.
/// `reserved_slugs_cover_every_top_level_route` checks it against the routes and `public/`.
pub const RESERVED: &[&str] = &[
    "admin",
    "api",
    "articles",
    "broadcasting",
    // Vite's build directory and dev marker under `public/`, both gitignored.
    "build",
    "hot",
    "login",
    "logout",
    "preview",
    "search",
    // Kept free for a public-disk link.
    "storage",
    // `.health("/up")` in `src/app.rs`, which the route table doesn't list.
    "up",
];

pub fn routes(route: &mut Router) {
    route.get("/", home::show);

    route.get("/articles", articles::index);
    route.get("/articles/{slug}", articles::show);
    route
        .get("/search", search::show)
        .with_head(Head::new().title("Search").robots([Robots::NoIndex, Robots::Follow]));
    // Shared links to unpublished writing, readable without signing in.
    route
        .get("/preview/{token}", previews::show)
        .with_head(Head::new().robots(Robots::None));

    // A page's slug can't hold a dot, so these names need no place in `RESERVED`.
    route.get("/feed.xml", feed::show);
    route.get("/sitemap.xml", sitemap::show);
    route.get("/robots.txt", robots::show);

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
        // Before `Authenticate`, which would answer first with a redirect...
        .middleware(reject_signed_out_writes)
        .middleware(Authenticate)
        .with_head(Head::new().robots(Robots::None))
        .group(|route| {
            route.redirect("/", "/admin/articles");

            route
                .get("/account", admin::account::edit)
                .with_head(Head::new().title("Account"));
            route.put("/account", admin::account::update);
            route.put("/account/accent", admin::account_accent::update);

            route
                .get("/settings", admin::settings::edit)
                .with_head(Head::new().title("Settings"));
            route.put("/settings", admin::settings::update);

            admin::entries::routes::<Article, _, _>(route, admin::home);
            admin::entry_publication::routes::<Article>(route);
            admin::entry_held_edit::routes::<Article>(route);
            admin::entry_options::routes::<Article>(route);
            admin::entry_preview_link::routes::<Article>(route);
            route.get("/articles/{article}/preview", admin::article_preview::show);
            admin::entry_versions::routes::<Article>(route);
            route.get("/articles/{article}/versions/{version}", admin::article_version::show);
            admin::entry_version_restore::routes::<Article>(route);
            route.get("/articles/tags", admin::article_tags::index);

            route
                .get("/pages/menu", admin::page_menu::index)
                .with_head(Head::new().title("Menu"));
            route.put("/pages/menu/{page}", admin::page_menu::update);
            admin::entries::routes::<Page, _, _>(route, admin::entries::index::<Page>);
            admin::entry_publication::routes::<Page>(route);
            admin::entry_held_edit::routes::<Page>(route);
            admin::entry_options::routes::<Page>(route);
            admin::entry_preview_link::routes::<Page>(route);
            route.get("/pages/{page}/preview", admin::page_preview::show);
            admin::entry_versions::routes::<Page>(route);
            route.get("/pages/{page}/versions/{version}", admin::page_version::show);
            admin::entry_version_restore::routes::<Page>(route);

            admin::entries::routes::<Tag, _, _>(route, admin::entries::index::<Tag>);
            admin::entry_publication::routes::<Tag>(route);
            admin::entry_held_edit::routes::<Tag>(route);

            route
                .get("/media", admin::media::index)
                .with_head(Head::new().title("Media"));
            route.post("/media", admin::media::store);
            route.get("/media/{media}", admin::media::show);
            route.patch("/media/{media}", admin::media::update);
            route.delete("/media/{media}", admin::media::destroy);
            route.get("/media/{media}/entries", admin::media_entries::index);
        });

    route.fallback(pages::show);
}
