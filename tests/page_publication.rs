//! Issue #18: pages publish, unpublish and lock their slug as articles do in
//! `article_publication.rs`. These read the stored entry; `pages.rs` covers the public page.

use app::content::Publishable;
use app::models::{Page, Status, User};
use app::testing::opened_now;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

fn paragraph(text: &str) -> Value {
    json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": text }] }] })
}

#[laravel::test]
async fn guests_cannot_publish_or_unpublish(app: Application) -> laravel::Result<()> {
    let draft = Page::factory().create().await?;
    let published = Page::factory().published().create().await?;

    app.post(format!("/admin/pages/{}/publication", draft.id))
        .json(json!({}))
        .await
        .assert_unauthorized();
    app.delete(format!("/admin/pages/{}/publication", published.id))
        .json(json!({}))
        .await
        .assert_unauthorized();

    assert_eq!(Page::find_or_fail(draft.id).await?.status, Status::Draft);
    assert_eq!(Page::find_or_fail(published.id).await?.status, Status::Published);
    Ok(())
}

#[laravel::test]
async fn publishing_and_unpublishing_keeps_the_first_published_time(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page = Page::factory().create().await?;
    let edit = format!("/admin/pages/{}/edit", page.id);
    let publication = format!("/admin/pages/{}/publication", page.id);

    app.post(&publication).acting_as(&user).await.assert_redirect_to(&edit);

    let published = Page::find_or_fail(page.id).await?;
    assert_eq!(published.status, Status::Published);
    let first_published_at = published
        .published_at
        .ok_or_else(|| laravel::Error::msg("not published"))?;
    assert_eq!(<Page as Publishable>::published().get().await?.len(), 1);

    app.delete(&publication)
        .acting_as(&user)
        .await
        .assert_redirect_to(&edit);

    let unpublished = Page::find_or_fail(page.id).await?;
    assert_eq!(unpublished.status, Status::Draft);
    assert_eq!(unpublished.published_at, Some(first_published_at));
    assert!(<Page as Publishable>::published().get().await?.is_empty());

    app.travel(1.days());
    app.post(&publication).acting_as(&user).await.assert_redirect_to(&edit);

    assert_eq!(
        Page::find_or_fail(page.id).await?.published_at,
        Some(first_published_at)
    );
    Ok(())
}

#[laravel::test]
async fn the_slug_locks_once_published(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page = create!(Page::factory().published() { slug: "fixed" }).await?;
    let url = format!("/admin/pages/{}", page.id);

    app.put(&url)
        .acting_as(&user)
        .json(
            opened_now::<Page>(
                page.id,
                json!({ "title": "Retitled", "slug": "moved", "body": paragraph("Body") }),
            )
            .await?,
        )
        .await
        .assert_invalid_messages(&[("slug", "This page has been published, so its slug can't change.")]);

    app.delete(format!("{url}/publication"))
        .acting_as(&user)
        .await
        .assert_redirect();

    app.put(&url)
        .acting_as(&user)
        .json(
            opened_now::<Page>(
                page.id,
                json!({ "title": "Retitled", "slug": "moved", "body": paragraph("Body") }),
            )
            .await?,
        )
        .await
        .assert_invalid_messages(&[("slug", "can't change")]);

    app.put(&url)
        .acting_as(&user)
        .json(
            opened_now::<Page>(
                page.id,
                json!({ "title": "Retitled", "slug": "fixed", "body": paragraph("Body") }),
            )
            .await?,
        )
        .await
        .assert_redirect();

    let page = Page::find_or_fail(page.id).await?;
    assert_eq!(page.slug, "fixed");
    assert_eq!(page.title, "Retitled");
    Ok(())
}

#[laravel::test]
async fn a_never_published_draft_can_change_its_slug(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page = create!(Page::factory() { slug: "before" }).await?;

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&user)
        .json(
            opened_now::<Page>(
                page.id,
                json!({ "title": "Title", "slug": "after", "body": paragraph("Body") }),
            )
            .await?,
        )
        .await
        .assert_redirect();

    assert_eq!(Page::find_or_fail(page.id).await?.slug, "after");
    Ok(())
}
