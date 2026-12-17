//! Editors can unpublish a tag (issue #66): visitors stop seeing it, articles keep their links, and
//! publishing it again brings it back.

use app::content::fields::stored_tags;
use app::models::{Article, Status, Tag, User};
use app::testing::opened_now;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

fn input(slug: &str, tags: &Value) -> Value {
    let body =
        json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Body" }] }] });
    json!({ "title": slug, "slug": slug, "body": body, "tags": tags })
}

/// A published article tagged through its tag box, as an editor tags it.
async fn tagged_article(app: &Application, user: &User, slug: &str, tags: &Value) -> laravel::Result<Article> {
    app.post("/admin/articles")
        .acting_as(user)
        .json(input(slug, tags))
        .await
        .assert_redirect();
    let article = Article::query().filter(Article::slug.eq(slug)).first_or_fail().await?;
    app.post(format!("/admin/articles/{}/publication", article.id))
        .acting_as(user)
        .await
        .assert_redirect();
    Ok(article)
}

async fn tags_of(article: &Article) -> laravel::Result<Vec<String>> {
    let tags = stored_tags(&[article.id]).await?.remove(&article.id);
    Ok(tags.unwrap_or_default().into_iter().map(|tag| tag.name).collect())
}

async fn tag_named(name: &str) -> laravel::Result<Tag> {
    Tag::query().filter(Tag::name.eq(name)).first_or_fail().await
}

#[laravel::test]
async fn an_unpublished_tag_leaves_the_site_and_returns_when_published(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let article = tagged_article(&app, &user, "beds", &json!(["garden", "frost"])).await?;
    let garden = tag_named("garden").await?;
    let publication = format!("/admin/tags/{}/publication", garden.id);
    let edit = format!("/admin/tags/{}/edit", garden.id);

    app.delete(&publication)
        .acting_as(&user)
        .await
        .assert_redirect_to(&edit)
        .assert_session_has("status", "Tag unpublished.");

    app.get("/articles/beds")
        .await
        .assert_inertia()
        .equals("tags", json!(["frost"]));
    app.get("/articles?tag=Garden")
        .await
        .assert_inertia()
        .has_count("articles", 0);
    app.get("/articles").await.assert_inertia().has_count("articles", 1);
    app.get(&edit)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entry.publication.status", "draft");

    // Saving what the form holds must not drop the hidden tag.
    let held = json!([
        { "id": garden.id, "name": "garden" },
        { "id": tag_named("frost").await?.id, "name": "frost" },
    ]);
    app.get(format!("/admin/articles/{}/edit", article.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entry.values.tags", held.clone());
    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, input("beds", &held)).await?)
        .await
        .assert_redirect();
    assert_eq!(tags_of(&article).await?, ["garden", "frost"]);

    app.post(&publication).acting_as(&user).await.assert_redirect_to(&edit);

    app.get("/articles/beds")
        .await
        .assert_inertia()
        .equals("tags", json!(["garden", "frost"]));
    app.get("/articles?tag=garden")
        .await
        .assert_inertia()
        .has_count("articles", 1);
    Ok(())
}

#[laravel::test]
async fn new_tags_are_published_from_the_tags_screen_and_the_tag_box(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    // The database's clock stamps a new tag, and may run ahead of the app's.
    app.travel((-1).minutes());

    app.post("/admin/tags")
        .acting_as(&user)
        .json(json!({ "name": "summer" }))
        .await
        .assert_redirect();
    tagged_article(&app, &user, "beds", &json!(["garden"])).await?;

    for name in ["summer", "garden"] {
        let tag = tag_named(name).await?;
        assert_eq!(tag.status, Status::Published, "{name}");
        assert!(tag.published_at.is_some(), "{name}");
    }
    app.get("/admin/tags")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entries.0.publication.status", "published")
        .equals("entries.1.publication.status", "published");
    Ok(())
}

#[laravel::test]
async fn typing_an_unpublished_tag_links_it_without_suggesting_or_publishing_it(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let garden = create!(Tag {
        name: "Garden",
        status: Status::Draft
    })
    .await?;
    let gardening = create!(Tag { name: "gardening" }).await?;

    app.get("/admin/articles/tags?q=gard")
        .header("Accept", "application/json")
        .acting_as(&user)
        .await
        .assert_exact_json(json!([{ "id": gardening.id, "name": "gardening" }]));

    let article = tagged_article(&app, &user, "beds", &json!(["garden"])).await?;

    assert_eq!(tags_of(&article).await?, ["Garden"]);
    assert_eq!(Tag::find_or_fail(garden.id).await?.status, Status::Draft);
    app.get("/articles/beds")
        .await
        .assert_inertia()
        .equals("tags", json!([]));
    Ok(())
}

#[laravel::test]
async fn guests_cannot_publish_or_unpublish_a_tag(app: Application) -> laravel::Result<()> {
    let shown = create!(Tag { name: "shown" }).await?;
    let hidden = create!(Tag {
        name: "hidden",
        status: Status::Draft
    })
    .await?;

    app.delete(format!("/admin/tags/{}/publication", shown.id))
        .json(json!({}))
        .await
        .assert_unauthorized();
    app.post(format!("/admin/tags/{}/publication", hidden.id))
        .json(json!({}))
        .await
        .assert_unauthorized();

    assert_eq!(Tag::find_or_fail(shown.id).await?.status, Status::Published);
    assert_eq!(Tag::find_or_fail(hidden.id).await?.status, Status::Draft);
    Ok(())
}
