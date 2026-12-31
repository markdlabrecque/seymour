// Issue #101: the admin list searches the text of articles and pages, not only their titles.

use app::models::{Article, ArticleImageText, Page, PageImageText, User};
use app::support::RichText;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

fn body(blocks: &Value) -> laravel::Result<RichText> {
    Ok(serde_json::from_value(json!({ "type": "doc", "content": blocks }))?)
}

async fn article(title: &str, slug: &str, text: &str) -> laravel::Result<Article> {
    create!(Article {
        title: title,
        slug: slug,
        body: RichText::paragraph(text),
    })
    .await
}

/// Asserts the titles the `list` admin shows for `q`, in its order. `q` is percent-encoded.
async fn assert_found(app: &Application, user: &User, list: &str, q: &str, titles: &[&str]) {
    let response = app.get(format!("/admin/{list}?q={q}")).acting_as(user).await;
    let page = response.assert_ok().assert_inertia();
    page.has_count("entries", titles.len());
    for (index, title) in titles.iter().enumerate() {
        page.equals(&format!("entries.{index}.title"), *title);
    }
}

#[laravel::test]
async fn words_in_the_body_summary_captions_and_rows_find_a_draft(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let text = body(&json!([
        { "type": "paragraph", "content": [
            { "type": "text", "text": "Fill the wheel" },
            { "type": "text", "text": "barrow", "marks": [{ "type": "bold" }] },
            { "type": "text", "text": " with leaf mould." },
        ] },
        { "type": "image", "attrs": { "mediaId": 1, "caption": "The greenhouse in March" } },
    ]))?;
    let jobs = create!(Article {
        title: "Spring jobs",
        slug: "spring-jobs",
        summary: Some("Before the soil warms".to_owned()),
        body: text,
    })
    .await?;
    create!(ArticleImageText {
        article_id: jobs.id,
        text: Some("Seed potatoes chitting on the sill".to_owned()),
        position: 0_u64,
    })
    .await?;
    article("Autumn jobs", "autumn-jobs", "Rake the lawn.").await?;

    // The last two split their words between the body, the row and the title.
    for q in [
        "wheelbarrow",
        "soil",
        "greenhouse",
        "potatoes",
        "mould%20potatoes",
        "spring%20sill",
    ] {
        assert_found(&app, &user, "articles", q, &["Spring jobs"]).await;
    }
    Ok(())
}

#[laravel::test]
async fn pages_are_searched_by_their_body_and_rows(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let about = create!(Page {
        title: "About us",
        slug: "about-us",
        body: RichText::paragraph("We keep bees behind the shed."),
    })
    .await?;
    create!(PageImageText {
        page_id: about.id,
        text: Some("Jars of honey".to_owned()),
        position: 0_u64,
    })
    .await?;

    for q in ["bees", "honey"] {
        assert_found(&app, &user, "pages", q, &["About us"]).await;
    }
    Ok(())
}

#[laravel::test]
async fn words_match_their_other_forms_but_node_names_match_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    article("Spring jobs", "spring-jobs", "One wheelbarrow is enough.").await?;

    assert_found(&app, &user, "articles", "wheelbarrows", &["Spring jobs"]).await;
    for q in ["paragraph", "doc", "text", "type"] {
        assert_found(&app, &user, "articles", q, &[]).await;
    }
    Ok(())
}

#[laravel::test]
async fn punctuation_in_a_search_is_not_an_error(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    article("Spring jobs", "spring-jobs", "One wheelbarrow is enough.").await?;

    // %, _, ", ', (, [, a tsquery's own operators, and a search of stop words alone.
    for q in [
        "%25",
        "_",
        "%22",
        "'",
        "%28wheelbarrow",
        "%5B",
        "%21%26%7C%3A%2A%3C",
        "the",
    ] {
        app.get(format!("/admin/articles?q={q}"))
            .acting_as(&user)
            .await
            .assert_ok();
    }
    Ok(())
}

#[laravel::test]
async fn the_best_match_comes_first(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    // Created from best to worst, so the list's usual newest-first order would show them reversed.
    article("Compost", "compost", "Turn it monthly.").await?;
    create!(Article {
        title: "Paths",
        slug: "paths",
        summary: Some("Edging beside the compost".to_owned()),
        body: RichText::paragraph("Sweep them."),
    })
    .await?;
    article("Winter", "winter", "Cover the compost.").await?;

    assert_found(&app, &user, "articles", "compost", &["Compost", "Paths", "Winter"]).await;
    Ok(())
}

#[laravel::test]
async fn a_match_outside_the_title_is_quoted_with_the_word_marked(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    article("Wheelbarrow care", "care", "Keep it dry.").await?;
    article("Spring jobs", "spring-jobs", "Wash <b>both</b> wheelbarrows & spades.").await?;

    app.get("/admin/articles?q=wheelbarrow")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("searchesText", true)
        .equals("entries.0.title", "Wheelbarrow care")
        .equals("entries.0.extract", serde_json::Value::Null)
        .equals(
            "entries.1.extract",
            json!([
                { "text": "Wash <b>both</b> ", "marked": false },
                { "text": "wheelbarrows", "marked": true },
                { "text": " & spades", "marked": false },
            ]),
        );
    Ok(())
}
