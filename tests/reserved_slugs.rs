//! Issue #18 and design Section 4.8: a page is served at `/{slug}`, so no route or public file
//! may share a name that a page's slug could take.

use std::fs;
use std::path::Path;

use app::content::fields::is_slug;
use app::routes::web::RESERVED;
use laravel::testing::prelude::*;

#[laravel::test]
#[expect(clippy::unused_async, reason = "`#[laravel::test]` builds the app for an async test")]
async fn reserved_slugs_cover_every_top_level_route(app: Application) -> laravel::Result<()> {
    // The route table leaves out the health check, and a clean checkout has neither of Vite's
    // gitignored entries in `public/`, so all three are named here.
    let mut taken = vec!["up".to_owned(), "build".to_owned(), "hot".to_owned()];

    for route in app.routes().iter() {
        let first = route.uri.trim_start_matches('/').split('/').next().unwrap_or_default();
        // A parameter or a name such as `_workflow` can't be a slug, so no page can collide with it.
        if is_slug(first) {
            taken.push(first.to_owned());
        }
    }
    for entry in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("public"))? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if is_slug(&name) {
            taken.push(name);
        }
    }

    let unreserved: Vec<_> = taken.iter().filter(|name| !RESERVED.contains(&name.as_str())).collect();
    assert!(
        unreserved.is_empty(),
        "add to RESERVED in src/routes/web.rs: {unreserved:?}"
    );
    Ok(())
}

#[test]
fn every_reserved_name_could_be_a_slug() {
    for name in RESERVED {
        assert!(is_slug(name), "`{name}` can never be a slug, so it needn't be reserved");
    }
}
