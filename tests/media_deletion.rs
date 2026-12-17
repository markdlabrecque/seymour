//! Issue #38: editors delete media, after seeing which entries lose it, and its files go with it.

use std::fs;

use app::jobs::make_variants::MakeVariants;
use app::models::{Article, Media, User};
use laravel::db::{self, Json};
use laravel::model::create;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

const PHOTOGRAPH: &str = "tests/fixtures/sky-800x450.png";
const ORIGINAL: &str = "media/sky.png";
const COPY: &str = "media/sky-320.png";

/// The row and files an upload and its resize job leave.
async fn uploaded() -> laravel::Result<Media> {
    let disk = storage::disk("public")?;
    disk.put(ORIGINAL, fs::read(PHOTOGRAPH)?).await?;
    disk.put(COPY, fs::read(PHOTOGRAPH)?).await?;

    create!(Media::factory() {
        path: ORIGINAL,
        mime: "image/png",
        width: 800_u32,
        height: 450_u32,
        size_bytes: fs::metadata(PHOTOGRAPH)?.len(),
        variants: Json([(320, COPY.to_owned())].into()),
    })
    .await
}

async fn stored_files() -> laravel::Result<Vec<String>> {
    let mut files: Vec<String> = storage::disk("public")?.files("media").try_collect().await?;
    files.sort();
    Ok(files)
}

async fn delete(app: &Application, media: &Media) -> laravel::Result<TestResponse> {
    let user = User::factory().create().await?;

    Ok(app.delete(format!("/admin/media/{}", media.id)).acting_as(&user).await)
}

#[laravel::test]
async fn guests_cannot_delete_media_or_list_its_entries(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = uploaded().await?;

    app.delete(format!("/admin/media/{}", media.id))
        .header("Accept", "application/json")
        .await
        .assert_unauthorized();
    app.get(format!("/admin/media/{}/entries", media.id))
        .header("Accept", "application/json")
        .await
        .assert_unauthorized();

    app.assert_database_count("media", 1).await;
    assert_eq!(stored_files().await?, [COPY, ORIGINAL]);
    Ok(())
}

#[laravel::test]
async fn the_entries_that_will_lose_the_image_are_listed_before_anything_is_deleted(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let media = uploaded().await?;
    let other = Media::factory().create().await?;
    let draft = create!(Article::factory() { title: "Spring garden", image_id: Some(media.id) }).await?;
    let published = create!(Article::factory().published() { title: "Harbour walk", image_id: Some(media.id) }).await?;
    create!(Article::factory() { image_id: Some(other.id) }).await?;
    Article::factory().create().await?;
    // The index lists the entry edited last first.
    let id = draft.id;
    db::query!("UPDATE articles SET updated_at = now() - interval '1 day' WHERE id = {id}")
        .statement()
        .await?;

    app.get(format!("/admin/media/{}/entries", media.id))
        .acting_as(&user)
        .header("Accept", "application/json")
        .await
        .assert_ok()
        .assert_exact_json(json!([
            {
                "label": "Article",
                "title": "Harbour walk",
                "editUrl": format!("/admin/articles/{}/edit", published.id),
                "held": false,
            },
            {
                "label": "Article",
                "title": "Spring garden",
                "editUrl": format!("/admin/articles/{}/edit", draft.id),
                "held": false,
            },
        ]));

    app.assert_database_count("media", 2).await;
    assert_eq!(Article::find_or_fail(draft.id).await?.image_id, Some(media.id));
    assert_eq!(stored_files().await?, [COPY, ORIGINAL]);
    Ok(())
}

#[laravel::test]
async fn deleting_media_takes_the_image_from_its_entries_and_nothing_else(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = uploaded().await?;
    let other = Media::factory().create().await?;
    let article = create!(Article::factory().published() { title: "Harbour walk", image_id: Some(media.id) }).await?;
    let kept = create!(Article::factory() { image_id: Some(other.id) }).await?;

    delete(&app, &media).await?.assert_redirect_to("/admin/media");

    let found = Article::find_or_fail(article.id).await?;
    assert_eq!(found.image_id, None);
    assert_eq!(
        (found.title, found.slug, found.body, found.status),
        (article.title, article.slug, article.body, article.status)
    );
    assert_eq!(Article::find_or_fail(kept.id).await?.image_id, Some(other.id));
    app.assert_database_missing("media", json!({ "id": media.id })).await;
    Ok(())
}

#[laravel::test]
async fn deleting_unused_media_removes_its_row_original_and_copies(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = uploaded().await?;

    delete(&app, &media).await?.assert_redirect_to("/admin/media");

    app.assert_database_count("media", 0).await;
    assert_eq!(stored_files().await?, Vec::<String>::new());
    Ok(())
}

#[laravel::test]
async fn a_file_already_missing_counts_as_deleted(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = uploaded().await?;
    storage::disk("public")?.delete(ORIGINAL).await?;

    delete(&app, &media).await?.assert_redirect_to("/admin/media");

    app.assert_database_count("media", 0).await;
    assert_eq!(stored_files().await?, Vec::<String>::new());
    Ok(())
}

#[laravel::test]
async fn a_file_that_cannot_be_deleted_does_not_stop_the_others(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = uploaded().await?;
    let disk = storage::disk("public")?;
    // A directory where the original was: deleting it as a file fails.
    disk.delete(ORIGINAL).await?;
    disk.put(&format!("{ORIGINAL}/inside"), "in the way").await?;

    delete(&app, &media).await?.assert_redirect_to("/admin/media");

    app.assert_database_count("media", 0).await;
    assert!(!disk.exists(COPY).await?);
    Ok(())
}

#[laravel::test]
async fn a_delete_that_rolls_back_keeps_the_files(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = uploaded().await?;
    create!(Article::factory() { image_id: Some(media.id) }).await?;
    db::query!("ALTER TABLE articles ADD CONSTRAINT refuse_clearing CHECK (image_id IS NOT NULL)")
        .statement()
        .await?;

    delete(&app, &media).await?.assert_internal_server_error();

    app.assert_database_count("media", 1).await;
    assert_eq!(stored_files().await?, [COPY, ORIGINAL]);
    Ok(())
}

#[laravel::test]
async fn a_resize_job_that_finishes_after_its_media_was_deleted_leaves_no_copies(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let media = uploaded().await?;
    delete(&app, &media).await?.assert_redirect_to("/admin/media");
    // The job had already loaded the row and read the original when the delete happened. A queued
    // run through `app.job` would find the row gone and never start, so call it as it stands.
    storage::disk("public")?.put(ORIGINAL, fs::read(PHOTOGRAPH)?).await?;

    MakeVariants { media }.handle().await?;

    assert_eq!(stored_files().await?, [ORIGINAL]);
    Ok(())
}
