use app::models::{Article, Status, Tag, User};
use app::support::RichText;
use app::testing::opened_now;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

fn paragraph(text: &str) -> Value {
    json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": text }] }] })
}

#[laravel::test]
async fn guests_cannot_reach_the_article_admin(app: Application) -> laravel::Result<()> {
    let article = Article::factory().create().await?;

    app.get("/admin/articles/create").await.assert_redirect_to("/login");
    app.get(format!("/admin/articles/{}/edit", article.id))
        .await
        .assert_redirect_to("/login");
    app.post("/admin/articles")
        .json(json!({ "title": "x", "slug": "x", "body": paragraph("x") }))
        .await
        .assert_unauthorized();
    app.assert_database_missing("articles", json!({ "slug": "x" })).await;
    Ok(())
}

#[laravel::test]
async fn the_index_lists_drafts_and_published_articles(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    Article::factory().create().await?;
    Article::factory().published().create().await?;

    app.get("/admin/articles")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Admin/Entries/Index")
        .has_count("entries", 2);
    Ok(())
}

#[laravel::test]
async fn editors_can_save_a_draft(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/admin/articles/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Admin/Entries/Create");

    let response = app
        .post("/admin/articles")
        .acting_as(&user)
        .json(json!({ "title": "Hello", "slug": "Hello-World", "body": paragraph("First words.") }))
        .await;

    let article = Article::query()
        .filter(Article::slug.eq("hello-world"))
        .first_or_fail()
        .await?;
    response.assert_redirect_to(format!("/admin/articles/{}/edit", article.id));
    assert_eq!(article.status, Status::Draft);
    assert_eq!(article.body, RichText::paragraph("First words."));

    app.get("/articles/hello-world").await.assert_not_found();
    Ok(())
}

#[laravel::test]
async fn spaces_between_formatted_runs_survive_saving(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let body = json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [
        { "type": "text", "text": "Plain, " },
        { "type": "text", "text": "bold", "marks": [{ "type": "bold" }] },
        { "type": "text", "text": " end" },
    ] }] });

    app.post("/admin/articles")
        .acting_as(&user)
        .json(json!({ "title": "  Spaces  ", "slug": " spaces ", "body": body }))
        .await
        .assert_redirect();

    let article = Article::query()
        .filter(Article::slug.eq("spaces"))
        .first_or_fail()
        .await?;
    assert_eq!(article.title, "Spaces");
    assert_eq!(serde_json::to_value(&article.body)?, body);
    Ok(())
}

#[laravel::test]
async fn a_body_the_types_do_not_allow_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let rejected = [
        json!({ "type": "doc", "content": [{ "type": "image", "attrs": { "src": "/x.png" } }] }),
        json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [
            { "type": "text", "text": "x", "marks": [{ "type": "link", "attrs": { "href": "javascript:alert(1)" } }] },
        ] }] }),
        json!("<p>Hello</p>"),
        json!({ "type": "doc", "content": [
            { "type": "codeBlock", "attrs": { "language": "rust", "theme": "dark" }, "content": [{ "type": "text", "text": "x" }] },
        ] }),
    ];

    for body in rejected {
        app.post("/admin/articles")
            .acting_as(&user)
            .json(json!({ "title": "Bad", "slug": "bad", "body": body }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["body"]);
    }

    app.assert_database_missing("articles", json!({ "slug": "bad" })).await;
    Ok(())
}

#[laravel::test]
async fn a_blank_body_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/admin/articles")
        .acting_as(&user)
        .json(json!({ "title": "Empty", "slug": "empty", "body": { "type": "doc", "content": [{ "type": "paragraph" }] } }))
        .await
        .assert_invalid_messages(&[("body", "Write something")]);
    Ok(())
}

#[laravel::test]
async fn slugs_must_be_well_formed_and_unique(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Article::factory() { slug: "taken" }).await?;

    for slug in ["has spaces", "double--hyphen", "-leading", "ünïcode", "taken"] {
        app.post("/admin/articles")
            .acting_as(&user)
            .json(json!({ "title": "Title", "slug": slug, "body": paragraph("Body") }))
            .await
            .assert_invalid(&["slug"]);
    }
    Ok(())
}

#[laravel::test]
async fn editors_can_update_a_draft_keeping_its_own_slug(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = create!(Article::factory() { slug: "mine" }).await?;

    app.get(format!("/admin/articles/{}/edit", article.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Admin/Entries/Edit")
        .equals("entry.values.slug", "mine");

    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(
            opened_now::<Article>(
                article.id,
                json!({ "title": "Renamed", "slug": "mine", "body": paragraph("New body") }),
            )
            .await?,
        )
        .await
        .assert_redirect_to(format!("/admin/articles/{}/edit", article.id));

    let article = Article::find_or_fail(article.id).await?;
    assert_eq!(article.title, "Renamed");
    assert_eq!(article.body, RichText::paragraph("New body"));
    Ok(())
}

#[laravel::test]
async fn an_update_cannot_take_another_articles_slug(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Article::factory() { slug: "theirs" }).await?;
    let article = create!(Article::factory() { slug: "mine" }).await?;

    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(
            opened_now::<Article>(
                article.id,
                json!({ "title": "Title", "slug": "theirs", "body": paragraph("Body") }),
            )
            .await?,
        )
        .await
        .assert_invalid(&["slug"]);

    assert_eq!(Article::find_or_fail(article.id).await?.slug, "mine");
    Ok(())
}

#[laravel::test]
async fn the_forms_get_each_fields_schema_and_the_entrys_values(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let published = create!(Article::factory().published() { slug: "live" }).await?;
    let draft = Article::factory().create().await?;

    app.get("/admin/articles/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Admin/Entries/Create")
        .equals("schemaVersion", 1)
        .has_count("fields", 9)
        .equals("fields.0.name", "title")
        .equals("fields.0.kind", "text")
        .equals("fields.0.config.maxLength", 255)
        .equals("fields.1.name", "slug")
        .equals("fields.1.kind", "slug")
        .equals("fields.1.config.prefix", "/articles/")
        .equals("fields.1.config.locked", false)
        .equals("fields.2.name", "summary")
        .equals("fields.2.kind", "text")
        .equals("fields.2.config.multiline", true)
        .equals("fields.3.name", "body")
        .equals("fields.3.kind", "richText")
        .equals(
            "fields.3.initial",
            json!({ "type": "doc", "content": [{ "type": "paragraph" }] }),
        )
        .equals("fields.4.name", "updated_on")
        .equals("fields.4.kind", "date")
        .equals("fields.5.name", "related_article_id")
        .equals("fields.5.kind", "reference")
        .equals("fields.6.name", "image_id")
        .equals("fields.6.kind", "media")
        .equals("fields.6.config.libraryUrl", "/admin/media")
        .equals("fields.7.name", "tags")
        .equals("fields.7.kind", "tags")
        .equals("fields.7.initial", json!([]))
        .equals("fields.7.config.suggestionsUrl", "/admin/articles/tags")
        .equals("fields.7.config.maxTags", 10)
        .equals("fields.7.config.maxLength", 50)
        .missing("entry");

    app.get(format!("/admin/articles/{}/edit", published.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Admin/Entries/Edit")
        .equals("fields.1.name", "slug")
        .equals("fields.1.config.locked", true)
        .equals("entry.id", published.id)
        .equals("entry.values.title", published.title.as_str())
        .equals("entry.values.slug", "live")
        .equals("entry.values.body", serde_json::to_value(&published.body)?)
        .equals("entry.values.tags", json!([]));

    app.get(format!("/admin/articles/{}/edit", draft.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("fields.1.config.locked", false);
    Ok(())
}

// Phase 7 ticket: save, change and clear the date in the admin, and the article page shows it.
#[laravel::test]
async fn editors_can_set_change_and_clear_the_updated_date(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = create!(Article::factory().published() { slug: "dated" }).await?;

    // The widget clears with null; other clients may send "".
    for (submitted, shown) in [
        (json!("2026-12-13"), json!("2026-12-13")),
        (json!("2026-12-20"), json!("2026-12-20")),
        (Value::Null, Value::Null),
        (json!("2026-12-21"), json!("2026-12-21")),
        (json!(""), Value::Null),
    ] {
        app.post(format!("/admin/articles/{}/held-edit", article.id))
            .acting_as(&user)
            .json(
                opened_now::<Article>(
                    article.id,
                    json!({ "title": "Dated", "slug": "dated", "body": paragraph("Text."), "updated_on": submitted }),
                )
                .await?,
            )
            .await
            .assert_redirect();

        app.get("/articles/dated")
            .await
            .assert_inertia()
            .equals("updatedOn", shown);
    }
    Ok(())
}

// Phase 7 ticket: 2026-13-01 is rejected at the field.
#[laravel::test]
async fn an_impossible_updated_date_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/admin/articles")
        .acting_as(&user)
        .json(json!({ "title": "Bad", "slug": "bad", "body": paragraph("x"), "updated_on": "2026-13-01" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["updated_on"]);
    app.assert_database_missing("articles", json!({ "slug": "bad" })).await;
    Ok(())
}

// SEYM-49 ticket 7: 50 per page, none repeated or missing.
#[laravel::test]
async fn the_index_splits_after_fifty_articles(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    for number in 1..=51_u32 {
        create!(Article::factory() {
            title: format!("Entry {number}"),
            updated_at: Timestamp::UNIX_EPOCH + i64::from(number).hours(),
        })
        .await?;
    }

    app.get("/admin/articles")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("entries", 50)
        .equals("entries.0.title", "Entry 51")
        .equals("entries.49.title", "Entry 2")
        .equals("links.2.url", "/admin/articles?page=2");

    app.get("/admin/articles?page=2")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("entries", 1)
        .equals("entries.0.title", "Entry 1");

    // The admin home is the same list.
    app.get("/admin/articles?q=Entry%201")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("entries", 11)
        .equals("links", json!([]));
    Ok(())
}

// SEYM-49 ticket 7: the title search ignores capitals, and % and _ match themselves.
#[laravel::test]
async fn the_index_searches_titles_as_typed(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    for title in ["Winter Bread", "50% rye", "500 loaves", "snake_case", "snakeXcase"] {
        create!(Article::factory() { title: title }).await?;
    }

    for (query, found) in [
        ("winter%20bread", "Winter Bread"),
        ("50%25", "50% rye"),
        ("e_c", "snake_case"),
    ] {
        app.get(format!("/admin/articles?q={query}"))
            .acting_as(&user)
            .await
            .assert_inertia()
            .has_count("entries", 1)
            .equals("entries.0.title", found);
    }

    app.get("/admin/articles?q=nothing")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("entries", 0)
        .equals("q", "nothing");
    Ok(())
}

// SEYM-49 ticket 7: ?status= filters, and page links keep the search and the filter.
#[laravel::test]
async fn the_index_filters_by_status_and_keeps_it_across_pages(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    for number in 1..=51_u32 {
        create!(Article::factory().published() { title: format!("Live {number}") }).await?;
    }
    create!(Article::factory() { title: "Live draft" }).await?;
    create!(Article::factory() { title: "Other draft" }).await?;
    // Stored as published, with a time that hasn't come: the list calls it scheduled.
    create!(Article::factory().published() {
        title: "Live next week",
        published_at: laravel::now().timestamp() + (7 * 24_i64).hours(),
    })
    .await?;

    app.get("/admin/articles?q=live&status=published")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("entries", 50)
        .equals("statuses", json!(["draft", "scheduled", "published"]))
        .equals("statusFilter", "published")
        // The layout shows `status` as a flash message.
        .equals("status", json!(null))
        .equals("links.2.url", "/admin/articles?q=live&status=published&page=2");

    app.get("/admin/articles?q=live&status=draft")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("entries", 1)
        .equals("entries.0.title", "Live draft");

    app.get("/admin/articles?status=scheduled")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("entries", 1)
        .equals("entries.0.title", "Live next week");

    app.get("/admin/articles?q=next%20week&status=published")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("entries", 0);

    // Tags are published or draft, and are never scheduled.
    create!(Tag { name: "live music" }).await?;
    create!(Tag {
        name: "live art",
        status: Status::Draft
    })
    .await?;
    app.get("/admin/tags?q=LIVE&status=draft")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("entries", 1)
        .equals("entries.0.title", "live art")
        .equals("statuses", json!(["draft", "published"]));

    app.get("/admin/tags?status=scheduled")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("entries", 2)
        .equals("statusFilter", json!(null));
    Ok(())
}

// GH-103: code, strikethrough and dividers are saved and open again as they were written.
#[laravel::test]
async fn code_strikethrough_and_dividers_open_again_as_saved(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let body = json!({ "type": "doc", "content": [
        { "type": "paragraph", "content": [
            { "type": "text", "text": "Run " },
            { "type": "text", "text": "make", "marks": [{ "type": "code" }] },
            { "type": "text", "text": " not this", "marks": [{ "type": "strike" }] },
        ] },
        { "type": "horizontalRule" },
        { "type": "codeBlock", "attrs": { "language": "sh" }, "content": [{ "type": "text", "text": "  a\n\nb" }] },
        { "type": "codeBlock", "attrs": { "language": null } },
    ] });

    app.post("/admin/articles")
        .acting_as(&user)
        .json(json!({ "title": "Code", "slug": "code", "body": body }))
        .await
        .assert_redirect();
    let article = Article::query()
        .filter(Article::slug.eq("code"))
        .first_or_fail()
        .await?;

    app.get(format!("/admin/articles/{}/edit", article.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entry.values.body", body);
    Ok(())
}
