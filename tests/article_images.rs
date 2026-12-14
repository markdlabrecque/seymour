//! Issue #35: an article can have one image from the media library.

use app::models::{Article, Media, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

fn input(article: &Article, image: Option<u64>) -> Value {
    json!({
        "title": article.title,
        "slug": article.slug,
        "body": article.body,
        "image_id": image,
    })
}

#[laravel::test]
async fn an_editor_can_set_and_clear_the_image(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = Article::factory().create().await?;
    let image = Media::factory().create().await?;
    let edit = format!("/admin/articles/{}/edit", article.id);

    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(input(&article, Some(image.id)))
        .await
        .assert_redirect_to(edit.clone());
    app.get(edit.clone())
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entry.values.image_id", image.id);

    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(input(&article, None))
        .await
        .assert_redirect_to(edit);
    assert_eq!(Article::find_or_fail(article.id).await?.image_id, None);
    Ok(())
}

#[laravel::test]
async fn an_unknown_media_id_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = Article::factory().create().await?;
    let image = Media::factory().create().await?;

    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(input(&article, Some(image.id + 1000)))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("image_id", "selected image is invalid")]);

    assert_eq!(Article::find_or_fail(article.id).await?.image_id, None);
    Ok(())
}

#[laravel::test]
async fn deleting_the_media_clears_the_image(_app: Application) -> laravel::Result<()> {
    let image = Media::factory().create().await?;
    let article = create!(Article::factory() { image_id: Some(image.id) }).await?;

    image.delete().await?;

    assert_eq!(Article::find_or_fail(article.id).await?.image_id, None);
    Ok(())
}
