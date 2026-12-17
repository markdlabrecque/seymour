// Issue #117: visitors search the published articles and pages at `/search`.

#[path = "../database/migrations/2026_12_17_230000_reserve_search_address.rs"]
mod reserve_search_address;

use app::content::version;
use app::models::{Article, ArticleImageText, Page, PageImageText, Status, Tag, User};
use app::support::RichText;
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

async fn article(title: &str, slug: &str, text: &str) -> laravel::Result<Article> {
    create!(Article::factory().published() {
        title: title,
        slug: slug,
        body: RichText::paragraph(text),
    })
    .await
}

/// Asserts the titles `/search` lists for `q`, in its order. `q` is percent-encoded.
async fn assert_found(app: &Application, q: &str, titles: &[&str]) {
    let response = app.get(format!("/search?q={q}")).await;
    let page = response.assert_ok().assert_inertia();
    page.component("Search").has_count("results", titles.len());
    for (index, title) in titles.iter().enumerate() {
        page.equals(&format!("results.{index}.title"), *title);
    }
}

#[laravel::test]
async fn words_in_published_entries_and_their_rows_are_found(app: Application) -> laravel::Result<()> {
    let jobs = create!(Article::factory().published() {
        title: "Spring jobs",
        slug: "spring-jobs",
        summary: Some("Before the soil warms".to_owned()),
        body: RichText::paragraph("Oil the wheelbarrow."),
    })
    .await?;
    create!(ArticleImageText {
        article_id: jobs.id,
        text: Some("Seed potatoes chitting".to_owned()),
        position: 0_u64,
    })
    .await?;
    let bees = create!(Page::factory().published() {
        title: "About us",
        slug: "about-us",
        body: RichText::paragraph("We keep bees."),
    })
    .await?;
    create!(PageImageText {
        page_id: bees.id,
        text: Some("Jars of honey".to_owned()),
        position: 0_u64,
    })
    .await?;

    for q in ["wheelbarrows", "soil", "potatoes"] {
        assert_found(&app, q, &["Spring jobs"]).await;
    }
    for q in ["bees", "honey"] {
        assert_found(&app, q, &["About us"]).await;
    }
    app.get("/search?q=bees")
        .await
        .assert_inertia()
        .equals("results.0.type", "Page")
        .equals("results.0.url", "/about-us")
        .equals("results.0.extract.1", json!({ "text": "bees", "marked": true }));
    Ok(())
}

#[laravel::test]
async fn drafts_scheduled_entries_and_tag_names_are_not_found(app: Application) -> laravel::Result<()> {
    create!(Article {
        title: "Quince draft",
        slug: "quince-draft",
        body: RichText::paragraph("Quince."),
    })
    .await?;
    create!(Article {
        title: "Quince later",
        slug: "quince-later",
        body: RichText::paragraph("Quince."),
        status: Status::Published,
        published_at: Some(Timestamp::from_second(4_000_000_000)?),
    })
    .await?;
    create!(Page {
        title: "Quince page draft",
        slug: "quince-page",
        body: RichText::paragraph("Quince."),
    })
    .await?;
    let tagged = article("Orchard", "orchard", "Apples.").await?;
    let tag = create!(Tag::factory() { name: "quince" }).await?;
    db::table("article_tag")
        .insert(db::values! { article_id: tagged.id, tag_id: tag.id, position: 0 })
        .await?;

    assert_found(&app, "quince", &[]).await;
    Ok(())
}

#[laravel::test]
async fn a_word_only_in_a_held_edit_is_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let live = article("Autumn list", "autumn-list", "Apples.").await?;

    app.put(format!("/admin/articles/{}/held-edit", live.id))
        .acting_as(&user)
        .json(json!({
            "title": "Medlar list",
            "slug": "autumn-list",
            "body": { "type": "doc", "content": [
                { "type": "paragraph", "content": [{ "type": "text", "text": "Quinces." }] },
            ] },
            "image_texts": [{ "image_id": null, "text": "Damsons on a sill" }],
            "tags": [],
            "updated_at": version(&live).await?,
        }))
        .await
        .assert_redirect();
    app.assert_database_count("held_edits", 1).await;

    for q in ["quinces", "medlar", "damsons"] {
        assert_found(&app, q, &[]).await;
    }
    assert_found(&app, "apples", &["Autumn list"]).await;
    Ok(())
}

#[laravel::test]
async fn markup_in_a_search_or_a_body_stays_text(app: Application) -> laravel::Result<()> {
    article("Scripts", "scripts", "Type <script>alert(1)</script> with care.").await?;

    app.get("/search?q=%3Cscript%3Ealert")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("q", "<script>alert");
    let response = app.get("/search?q=care").await;

    // One run of plain text either side of the marked word, the tags still in it.
    response.assert_inertia().equals(
        "results.0.extract",
        json!([
            { "text": "Type <script>alert(1)</script> with ", "marked": false },
            { "text": "care", "marked": true },
        ]),
    );
    assert!(!response.text().contains("<script>alert"));
    Ok(())
}

// PostgreSQL's text search parser skips tags. A word written as a tag is found like any other,
// however it is typed.
#[laravel::test]
async fn words_written_as_tags_are_found(app: Application) -> laravel::Result<()> {
    let folding = create!(Article::factory().published() {
        title: "The <dialog> element",
        slug: "folding",
        summary: Some("Goodbye <marquee>".to_owned()),
        body: RichText::paragraph("Use <details> and <summary> tags, then close with </section>."),
    })
    .await?;
    create!(ArticleImageText {
        article_id: folding.id,
        text: Some("A <figure> on a page".to_owned()),
        position: 0_u64,
    })
    .await?;
    create!(Page::factory().published() {
        title: "The <template> element",
        slug: "scripts",
        body: RichText::paragraph("Type <script>prompt(1)</script> with care."),
    })
    .await?;

    // The last two are `<details>` and `</section>` typed as tags.
    for q in [
        "dialog",
        "marquee",
        "details",
        "section",
        "figure",
        "%3Cdetails%3E",
        "%3C%2Fsection%3E",
    ] {
        assert_found(&app, q, &["The <dialog> element"]).await;
    }
    for q in ["template", "script", "prompt", "%3Cscript%3Eprompt"] {
        assert_found(&app, q, &["The <template> element"]).await;
    }
    app.get("/search?q=section").await.assert_inertia().equals(
        "results.0.extract",
        json!([
            { "text": "Goodbye <marquee> Use <details> and <summary> tags, then close with </", "marked": false },
            { "text": "section", "marked": true },
            { "text": ">. A <figure> on a page", "marked": false },
        ]),
    );
    Ok(())
}

#[laravel::test]
async fn no_match_keeps_the_search_and_a_long_one_is_cut(app: Application) -> laravel::Result<()> {
    article("Spring jobs", "spring-jobs", "Rake.").await?;

    app.get("/search?q=turnip")
        .await
        .assert_inertia()
        .equals("q", "turnip")
        .has_count("results", 0);
    let cut = "é".repeat(200);
    app.get(format!("/search?q={}zebra", "%C3%A9".repeat(200)))
        .await
        .assert_inertia()
        .equals("q", cut.as_str());
    for empty in ["/search", "/search?q=", "/search?q=%20%20", "/search?q=%00"] {
        app.get(empty)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("q", Value::Null)
            .has_count("results", 0);
    }
    Ok(())
}

#[laravel::test]
async fn titles_come_first_and_twenty_results_fill_a_page(app: Application) -> laravel::Result<()> {
    // Title-only matches have no quotable words, so they show how their text opens.
    article("Compost", "compost", "Turn it monthly.").await?;
    create!(Page::factory().published() {
        title: "Paths",
        slug: "paths",
        body: RichText::paragraph("Edged with compost."),
    })
    .await?;

    // A draft takes no place among the twenty.
    create!(Article {
        title: "Compost draft",
        slug: "compost-draft",
        body: RichText::paragraph("Compost."),
    })
    .await?;

    assert_found(&app, "compost", &["Compost", "Paths"]).await;
    app.get("/search?q=compost")
        .await
        .assert_inertia()
        .equals("results.0.url", "/articles/compost")
        .equals(
            "results.0.extract",
            json!([{ "text": "Turn it monthly.", "marked": false }]),
        );

    for n in 0..19 {
        article(&format!("Heap {n}"), &format!("heap-{n}"), "More compost.").await?;
    }
    app.get("/search?q=compost")
        .await
        .assert_inertia()
        .has_count("results", 20)
        .equals("results.0.title", "Compost")
        .equals("links.2.url", "/search?q=compost&page=2");
    app.get("/search?q=compost&page=2")
        .await
        .assert_inertia()
        .has_count("results", 1);
    Ok(())
}

#[laravel::test]
async fn search_engines_are_told_to_leave_the_page_out(app: Application) -> laravel::Result<()> {
    app.get("/search?q=a")
        .await
        .assert_head()
        .meta("robots", "noindex, follow");
    assert!(!app.get("/sitemap.xml").await.text().contains("/search"));
    Ok(())
}

#[laravel::test]
async fn a_new_page_cannot_take_the_search_address(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/admin/pages")
        .acting_as(&user)
        .json(json!({
            "title": "Search",
            "slug": "search",
            "body": { "type": "doc", "content": [
                { "type": "paragraph", "content": [{ "type": "text", "text": "Words." }] },
            ] },
        }))
        .await
        .assert_invalid(&["slug"]);
    app.assert_database_count("pages", 0).await;
    Ok(())
}

#[laravel::test]
async fn the_migration_stops_at_a_page_that_has_the_address(_app: Application) -> laravel::Result<()> {
    let page = create!(Page::factory() { title: "Find things", slug: "search" }).await?;

    let stopped = db::transaction(async |tx| reserve_search_address::migrate(tx).await).await;

    let Err(why) = stopped else {
        return Err(laravel::Error::msg("the migration went through"));
    };
    let why = why.to_string();
    assert!(why.contains(&format!("\"Find things\" (id {})", page.id)), "{why}");
    Ok(())
}
