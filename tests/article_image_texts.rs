//! Issue #57: an article has rows, each an image from the library, plain text, or both.
//!
//! The field is the one pages use, so `page_image_texts.rs` owns what a row may hold.

use app::testing::opened_now;
use std::sync::{Arc, Mutex};

use app::content::{Fields, Publishable};
use app::models::{Article, ArticleImageText, Media, User};
use laravel::db;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Map, Value};

/// A save of `article` that changes nothing but its rows.
fn input(article: &Article, rows: &Value) -> Value {
    json!({
        "title": article.title, "slug": article.slug, "body": article.body,
        "image_id": article.image_id, "image_texts": rows,
    })
}

async fn save(app: &Application, user: &User, article: &Article, rows: Value) -> laravel::Result<()> {
    let path = format!("/admin/articles/{}", article.id);
    // Only Publish changes puts a live entry's edit on the site.
    let request = if article.is_published() {
        app.post(format!("{path}/held-edit"))
    } else {
        app.put(path)
    };
    request
        .acting_as(user)
        .json(opened_now::<Article>(article.id, input(article, &rows)).await?)
        .await
        .assert_redirect();
    Ok(())
}

async fn stored(article: &Article) -> laravel::Result<Vec<(u64, Option<u64>, Option<String>)>> {
    Ok(ArticleImageText::query()
        .filter(ArticleImageText::article_id.eq(article.id))
        .order_by(ArticleImageText::position.asc())
        .get()
        .await?
        .into_iter()
        .map(|row| (row.position, row.image_id, row.text))
        .collect())
}

fn row(position: u64, image_id: Option<u64>, text: Option<&str>) -> (u64, Option<u64>, Option<String>) {
    (position, image_id, text.map(str::to_owned))
}

#[laravel::test]
async fn rows_save_reorder_and_clear_and_show_on_the_public_article(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = create!(Media::factory() { alt: "A red boat" }).await?;
    let article = Article::factory().published().create().await?;
    let id = article.id;
    db::query!("UPDATE articles SET updated_at = now() - interval '1 day' WHERE id = {id}")
        .statement()
        .await?;
    let article = Article::find_or_fail(id).await?;
    let public = format!("/articles/{}", article.slug);
    let url = storage::disk("public")?.url(&media.path).await?;

    save(
        &app,
        &user,
        &article,
        json!([
            { "image_id": media.id, "text": "first line\nsecond line" },
            { "image_id": null, "text": "words alone" },
        ]),
    )
    .await?;
    assert!(Article::find_or_fail(id).await?.updated_at > article.updated_at);
    app.get(format!("/admin/articles/{id}/edit"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals(
            "entry.values.image_texts",
            json!([
                { "image_id": media.id, "text": "first line\nsecond line" },
                { "image_id": null, "text": "words alone" },
            ]),
        );

    save(
        &app,
        &user,
        &article,
        json!([
            { "image_id": null, "text": "words alone" },
            { "image_id": media.id, "text": "first line\nsecond line" },
        ]),
    )
    .await?;
    let image = json!({ "url": url, "alt": "A red boat", "width": 1600, "height": 1200, "srcset": null });
    app.get(&public).await.assert_inertia().equals(
        "image_texts",
        json!([
            { "image": null, "text": "words alone" },
            { "image": image, "text": "first line\nsecond line" },
        ]),
    );

    save(&app, &user, &article, json!([])).await?;
    assert_eq!(stored(&article).await?, []);
    app.get(&public).await.assert_inertia().equals("image_texts", json!([]));
    Ok(())
}

#[laravel::test]
async fn deleting_media_empties_each_rows_image_and_names_the_article_once(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    // The lead image and two rows all use the file.
    let article = create!(Article::factory().published() { title: "Harbour", image_id: media.id }).await?;
    let only_a_row = create!(Article::factory() { title: "Lighthouse" }).await?;
    let rows = json!([
        { "image_id": media.id, "text": "kept words" },
        { "image_id": media.id, "text": null },
    ]);
    save(&app, &user, &article, rows).await?;
    save(
        &app,
        &user,
        &only_a_row,
        json!([{ "image_id": media.id, "text": null }]),
    )
    .await?;

    app.get(format!("/admin/media/{}/entries", media.id))
        .acting_as(&user)
        .header("Accept", "application/json")
        .await
        .assert_exact_json(json!([
            { "label": "Article", "title": "Lighthouse", "editUrl": format!("/admin/articles/{}/edit", only_a_row.id), "held": false },
            { "label": "Article", "title": "Harbour", "editUrl": format!("/admin/articles/{}/edit", article.id), "held": false },
        ]));

    app.delete(format!("/admin/media/{}", media.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/admin/media");

    assert_eq!(
        stored(&article).await?,
        [row(0, None, Some("kept words")), row(1, None, None)]
    );
    // The emptied row is not shown.
    app.get(format!("/articles/{}", article.slug))
        .await
        .assert_inertia()
        .has_count("image_texts", 1)
        .equals("image_texts.0.text", "kept words");
    Ok(())
}

#[laravel::test]
async fn media_deleted_between_a_saves_check_and_its_write_refuses_the_save(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let mut article = create!(Article::factory() { title: "Before" }).await?;
    save(
        &app,
        &user,
        &article,
        json!([{ "image_id": null, "text": "old words" }]),
    )
    .await?;

    let mut changed = input(&article, &json!([{ "image_id": media.id, "text": "new words" }]));
    changed["title"] = json!("After");
    let changed: Map<String, Value> = serde_json::from_value(changed)?;
    let checked = Fields::<Article>::validate(changed, Some(&article)).await?;
    app.delete(format!("/admin/media/{}", media.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    let opened = article.updated_at;
    assert!(checked.update(&mut article, opened, None).await.is_err());

    assert_eq!(Article::find_or_fail(article.id).await?.title, "Before");
    assert_eq!(stored(&article).await?, [row(0, None, Some("old words"))]);
    Ok(())
}

#[laravel::test]
async fn thirty_rows_with_images_take_two_queries(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let article = Article::factory().published().create().await?;
    for position in 0..30_u64 {
        let media = Media::factory().create().await?;
        create!(ArticleImageText {
            article_id: article.id,
            image_id: Some(media.id),
            text: None,
            position: position,
        })
        .await?;
    }
    let queries = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&queries);
    db::listen(move |query| {
        if let Ok(mut seen) = seen.lock() {
            seen.push(query.sql.clone());
        }
    });

    app.get(format!("/articles/{}", article.slug))
        .await
        .assert_inertia()
        .has_count("image_texts", 30);

    let queries = queries.lock().map_err(|_| laravel::Error::msg("poisoned"))?;
    let for_rows: Vec<_> = queries
        .iter()
        .filter(|sql| sql.contains("article_image_texts") || sql.contains("\"media\""))
        .collect();
    assert_eq!(for_rows.len(), 2, "{for_rows:#?}");
    Ok(())
}
