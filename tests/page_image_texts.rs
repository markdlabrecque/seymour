//! Issue #54: a page has rows, each an image from the library, plain text, or both.

use app::testing::opened_now;
use std::sync::{Arc, Mutex};

use app::content::{Fields, Publishable};
use app::models::{Media, Page, PageImageText, User};
use laravel::db;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Map, Value};

/// A save of `page` that changes nothing but its rows.
fn input(page: &Page, rows: &Value) -> Value {
    json!({
        "title": page.title, "slug": page.slug, "body": page.body, "show_in_nav": page.show_in_nav,
        "image_texts": rows,
    })
}

async fn save(app: &Application, user: &User, page: &Page, rows: Value) -> laravel::Result<()> {
    let path = format!("/admin/pages/{}", page.id);
    // Only Publish changes puts a live entry's edit on the site.
    let request = if page.is_published() {
        app.post(format!("{path}/held-edit"))
    } else {
        app.put(path)
    };
    request
        .acting_as(user)
        .json(opened_now::<Page>(page.id, input(page, &rows)).await?)
        .await
        .assert_redirect();
    Ok(())
}

async fn stored(page: &Page) -> laravel::Result<Vec<(u64, Option<u64>, Option<String>)>> {
    Ok(PageImageText::query()
        .filter(PageImageText::page_id.eq(page.id))
        .order_by(PageImageText::position.asc())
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
async fn rows_save_reorder_and_clear_in_the_editors_order(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = create!(Media::factory() { alt: "A red boat" }).await?;
    let page = Page::factory().published().create().await?;
    let edit = format!("/admin/pages/{}/edit", page.id);
    let public = format!("/{}", page.slug);
    let url = storage::disk("public")?.url(&media.path).await?;

    save(
        &app,
        &user,
        &page,
        json!([
            { "image_id": media.id, "text": "  first line\nsecond line  " },
            { "image_id": null, "text": "   " },
            { "image_id": null, "text": "words alone" },
            { "image_id": media.id, "text": null },
        ]),
    )
    .await?;
    assert_eq!(
        stored(&page).await?,
        [
            row(0, Some(media.id), Some("first line\nsecond line")),
            row(1, None, Some("words alone")),
            row(2, Some(media.id), None),
        ]
    );
    app.get(&edit).acting_as(&user).await.assert_inertia().equals(
        "entry.values.image_texts",
        json!([
            { "image_id": media.id, "text": "first line\nsecond line" },
            { "image_id": null, "text": "words alone" },
            { "image_id": media.id, "text": null },
        ]),
    );

    save(
        &app,
        &user,
        &page,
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

    save(&app, &user, &page, json!([])).await?;
    assert_eq!(stored(&page).await?, []);
    app.get(&public).await.assert_inertia().equals("image_texts", json!([]));
    Ok(())
}

#[laravel::test]
async fn deleting_media_empties_the_image_of_each_row_and_keeps_the_rest(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let other = Media::factory().create().await?;
    let page = create!(Page::factory().published() { title: "Harbour" }).await?;
    save(
        &app,
        &user,
        &page,
        json!([
            { "image_id": media.id, "text": "kept words" },
            { "image_id": media.id, "text": null },
            { "image_id": other.id, "text": null },
        ]),
    )
    .await?;

    // Only rows use the file, and the page is named once however many of them do.
    app.get(format!("/admin/media/{}/entries", media.id))
        .acting_as(&user)
        .header("Accept", "application/json")
        .await
        .assert_exact_json(json!([
            { "label": "Page", "title": "Harbour", "editUrl": format!("/admin/pages/{}/edit", page.id), "held": false },
        ]));

    app.delete(format!("/admin/media/{}", media.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/admin/media");

    assert_eq!(
        stored(&page).await?,
        [
            row(0, None, Some("kept words")),
            row(1, None, None),
            row(2, Some(other.id), None),
        ]
    );
    // The emptied row is not shown, and the next save drops it.
    app.get(format!("/{}", page.slug))
        .await
        .assert_inertia()
        .has_count("image_texts", 2)
        .equals("image_texts.0.text", "kept words")
        .equals("image_texts.1.text", Value::Null);
    save(
        &app,
        &user,
        &page,
        json!([
            { "image_id": null, "text": "kept words" },
            { "image_id": null, "text": null },
            { "image_id": other.id, "text": null },
        ]),
    )
    .await?;
    assert_eq!(
        stored(&page).await?,
        [row(0, None, Some("kept words")), row(1, Some(other.id), None)]
    );
    Ok(())
}

#[laravel::test]
async fn media_deleted_between_a_saves_check_and_its_write_refuses_the_save(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = Media::factory().create().await?;
    let mut page = create!(Page::factory() { title: "Before" }).await?;
    save(&app, &user, &page, json!([{ "image_id": null, "text": "old words" }])).await?;

    let mut changed = input(&page, &json!([{ "image_id": media.id, "text": "new words" }]));
    changed["title"] = json!("After");
    let changed: Map<String, Value> = serde_json::from_value(changed)?;
    let checked = Fields::<Page>::validate(changed, Some(&page)).await?;
    app.delete(format!("/admin/media/{}", media.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    let opened = page.updated_at;
    assert!(checked.update(&mut page, opened, None).await.is_err());

    assert_eq!(Page::find_or_fail(page.id).await?.title, "Before");
    assert_eq!(stored(&page).await?, [row(0, None, Some("old words"))]);
    Ok(())
}

#[laravel::test]
async fn bad_rows_are_refused_at_their_own_cells(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page = Page::factory().create().await?;
    save(&app, &user, &page, json!([{ "image_id": null, "text": "kept" }])).await?;
    let refused = async |rows: Value| -> laravel::Result<_> {
        let body = opened_now::<Page>(page.id, input(&page, &rows)).await?;
        Ok(app
            .put(format!("/admin/pages/{}", page.id))
            .acting_as(&user)
            .header("Accept", "application/json")
            .json(body)
            .await)
    };

    // The paths count the rows as they were sent, the blank one among them.
    refused(json!([
        { "image_id": null, "text": null },
        { "image_id": 999_999, "text": "x" },
        { "image_id": null, "text": "x".repeat(2001) },
    ]))
    .await?
    .assert_invalid_messages(&[
        ("image_texts.1.image_id", "The selected image is invalid."),
        (
            "image_texts.2.text",
            "The text field must not be greater than 2000 characters.",
        ),
    ]);
    refused(json!([{ "image_id": null, "text": "x", "caption": "no" }]))
        .await?
        .assert_invalid_messages(&[("image_texts.0", "The images and text field is invalid.")]);
    refused((0..31).map(|_| json!({ "image_id": null, "text": "x" })).collect())
        .await?
        .assert_invalid_messages(&[(
            "image_texts",
            "The images and text field must not have more than 30 items.",
        )]);
    assert_eq!(stored(&page).await?, [row(0, None, Some("kept"))]);

    save(
        &app,
        &user,
        &page,
        json!([{ "image_id": null, "text": "x".repeat(2000) }]),
    )
    .await?;
    assert_eq!(stored(&page).await?, [row(0, None, Some(&"x".repeat(2000)))]);
    Ok(())
}

#[laravel::test]
async fn a_save_that_changes_only_rows_moves_the_edited_time(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page = Page::factory().create().await?;
    let id = page.id;
    db::query!("UPDATE pages SET updated_at = now() - interval '1 day' WHERE id = {id}")
        .statement()
        .await?;
    let page = Page::find_or_fail(id).await?;

    save(&app, &user, &page, json!([{ "image_id": null, "text": "new" }])).await?;

    assert!(Page::find_or_fail(id).await?.updated_at > page.updated_at);
    Ok(())
}

#[laravel::test]
async fn thirty_rows_with_images_take_two_queries(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let page = Page::factory().published().create().await?;
    for position in 0..30_u64 {
        let media = Media::factory().create().await?;
        create!(PageImageText {
            page_id: page.id,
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

    app.get(format!("/{}", page.slug))
        .await
        .assert_inertia()
        .has_count("image_texts", 30);

    let queries = queries.lock().map_err(|_| laravel::Error::msg("poisoned"))?;
    let for_rows: Vec<_> = queries
        .iter()
        .filter(|sql| sql.contains("page_image_texts") || sql.contains("\"media\""))
        .collect();
    assert_eq!(for_rows.len(), 2, "{for_rows:#?}");
    Ok(())
}

/// Issue #85: the uploaded file's name helps editors find it, and stays in the admin.
#[laravel::test]
async fn the_uploaded_file_name_never_reaches_the_page(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = create!(Media::factory() { original_name: Some("IMG_private-harbour-4417.png".to_owned()) }).await?;
    let page = create!(Page::factory().published() { title: "Harbour" }).await?;
    save(&app, &user, &page, json!([{ "image_id": media.id, "text": "Boats" }])).await?;

    let response = app.get(format!("/{}", page.slug)).await;
    response.assert_ok();
    response.assert_see("Boats");
    response.assert_dont_see("private-harbour-4417");
    response.assert_dont_see("originalName");
    Ok(())
}
