//! Issue #62: signed-in editors preview the saved copy of an article or page, published or not.

use app::models::{Article, ArticleImageText, Media, Page, PageImageText, Tag, User};
use app::support::RichText;
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn an_editor_sees_a_draft_article_whole_from_the_edit_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Page::factory().published() { title: "About", slug: "about", show_in_nav: true }).await?;
    let image = create!(Media::factory() { alt: "A red boat" }).await?;
    let related = create!(Article::factory().published() { title: "Loaves", slug: "loaves" }).await?;
    let draft = create!(Article::factory() {
        title: "Reading list",
        slug: "reading-list",
        body: RichText::paragraph("Not ready yet."),
        image_id: image.id,
        related_article_id: related.id,
    })
    .await?;
    create!(ArticleImageText {
        article_id: draft.id,
        position: 0,
        image_id: None,
        text: Some("A row of its own.".to_owned()),
    })
    .await?;
    let tag = create!(Tag { name: "winter" }).await?;
    db::table("article_tag")
        .insert([values! { article_id: draft.id, tag_id: tag.id, position: 0 }])
        .await?;
    let edit = format!("/admin/articles/{}/edit", draft.id);
    let preview = format!("/admin/articles/{}/preview", draft.id);

    app.get(&edit)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entry.previewUrl", &preview);

    let response = app.get(&preview).acting_as(&user).await;
    response.assert_head().meta("robots", "none");
    response
        .assert_inertia()
        .component("Articles/Show")
        .equals("article.title", "Reading list")
        .equals("bodyHtml", "<p>Not ready yet.</p>")
        .equals("image.alt", "A red boat")
        .equals("tags", json!(["winter"]))
        .equals("image_texts.0.text", "A row of its own.")
        .equals(
            "relatedArticle",
            json!({ "title": "Loaves", "url": "/articles/loaves" }),
        )
        .equals("preview", json!({ "editUrl": edit }))
        .missing("editUrl")
        .equals("siteNav", json!([{ "label": "About", "href": "/about" }]));
    app.get("/articles/reading-list").await.assert_not_found();
    Ok(())
}

#[laravel::test]
async fn an_editor_sees_a_draft_page_from_the_edit_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Page::factory().published() { title: "About", slug: "about", show_in_nav: true }).await?;
    let draft = create!(Page::factory() {
        title: "Visiting",
        slug: "visiting",
        body: RichText::paragraph("Opening soon."),
    })
    .await?;
    create!(PageImageText {
        page_id: draft.id,
        position: 0,
        image_id: None,
        text: Some("Come by the side door.".to_owned()),
    })
    .await?;
    let edit = format!("/admin/pages/{}/edit", draft.id);
    let preview = format!("/admin/pages/{}/preview", draft.id);

    app.get(&edit)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entry.previewUrl", &preview);

    let response = app.get(&preview).acting_as(&user).await;
    response.assert_head().meta("robots", "none");
    response
        .assert_inertia()
        .component("Pages/Show")
        .equals("title", "Visiting")
        .equals("body", "<p>Opening soon.</p>")
        .equals("image_texts.0.text", "Come by the side door.")
        .equals("preview", json!({ "editUrl": edit }))
        .missing("editUrl")
        .equals("siteNav", json!([{ "label": "About", "href": "/about" }]));
    app.get("/visiting").await.assert_not_found();
    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_sign_in(app: Application) -> laravel::Result<()> {
    let article = Article::factory().create().await?;
    let page = Page::factory().create().await?;

    for path in [
        format!("/admin/articles/{}/preview", article.id),
        format!("/admin/pages/{}/preview", page.id),
    ] {
        app.get(path).await.assert_redirect_to("/login");
    }
    Ok(())
}

#[laravel::test]
async fn public_pages_carry_no_preview(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Article::factory().published() { slug: "live" }).await?;
    create!(Page::factory().published() { slug: "about" }).await?;

    for path in ["/articles/live", "/about"] {
        app.get(path).acting_as(&user).await.assert_inertia().missing("preview");
    }
    Ok(())
}

// GH-103
#[laravel::test]
async fn a_draft_preview_draws_code_blocks_and_dividers(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let body: RichText = serde_json::from_value(serde_json::json!({ "type": "doc", "content": [
        { "type": "horizontalRule" },
        { "type": "codeBlock", "attrs": { "language": "c#" }, "content": [{ "type": "text", "text": "a < b" }] },
    ] }))?;
    let draft = create!(Article::factory() { body }).await?;

    app.get(format!("/admin/articles/{}/preview", draft.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("bodyHtml", "<hr><pre><code class=\"language-c#\">a &lt; b</code></pre>");
    Ok(())
}
