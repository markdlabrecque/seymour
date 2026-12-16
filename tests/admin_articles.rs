use app::models::{Article, Status, User};
use app::support::RichText;
use laravel::model::create;
use laravel::testing::prelude::*;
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
        .json(json!({ "title": "Renamed", "slug": "mine", "body": paragraph("New body") }))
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
        .json(json!({ "title": "Title", "slug": "theirs", "body": paragraph("Body") }))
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
        app.put(format!("/admin/articles/{}", article.id))
            .acting_as(&user)
            .json(json!({ "title": "Dated", "slug": "dated", "body": paragraph("Text."), "updated_on": submitted }))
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
