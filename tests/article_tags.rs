//! Field adapter phase 10: articles carry tags from a shared list. Editors submit names, saving
//! links them to the tags of those names, and renaming a tag renames it on every article.

use app::testing::opened_now;
use std::future::{Future, ready};
use std::sync::{Arc, Mutex};

use app::content::fields::Text;
use app::content::fields::stored_tags;
use app::content::{BoxFuture, FieldConfig};
use app::content::{ContentType, Fields, LinkedField, LinkedWrite};
use app::models::{Article, Tag, User};
use laravel::db::{self, Builder};
use laravel::model::{Column, create, model};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::{Map, Value};

fn paragraph(text: &str) -> Value {
    json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": text }] }] })
}

fn input(title: &str, slug: &str, tags: &Value) -> Value {
    json!({ "title": title, "slug": slug, "body": paragraph("Body"), "tags": tags })
}

async fn tags_of(article: &Article) -> laravel::Result<Vec<String>> {
    let tags = stored_tags(&[article.id]).await?.remove(&article.id);
    Ok(tags.unwrap_or_default().into_iter().map(|tag| tag.name).collect())
}

/// The tags with these names as the form and its suggestions hold them.
async fn held(names: &[&str]) -> laravel::Result<Value> {
    let mut tags = Vec::new();
    for name in names {
        let tag = Tag::query().filter(Tag::name.eq(*name)).first_or_fail().await?;
        tags.push(json!({ "id": tag.id, "name": name }));
    }
    Ok(json!(tags))
}

async fn rename(app: &Application, user: &User, from: &str, to: &str) -> laravel::Result<()> {
    let tag = Tag::query().filter(Tag::name.eq(from)).first_or_fail().await?;
    app.post(format!("/admin/tags/{}/held-edit", tag.id))
        .acting_as(user)
        .json(opened_now::<Tag>(tag.id, json!({ "name": to })).await?)
        .await
        .assert_redirect_to(format!("/admin/tags/{}/edit", tag.id));
    Ok(())
}

async fn tag_rows() -> laravel::Result<Vec<String>> {
    Ok(Tag::query()
        .order_by(Tag::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|tag| tag.name)
        .collect())
}

#[laravel::test]
async fn tags_save_change_and_clear(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/admin/articles")
        .acting_as(&user)
        .json(input("Tagged", "tagged", &json!(["garden", "winter"])))
        .await
        .assert_redirect();
    let article = Article::query()
        .filter(Article::slug.eq("tagged"))
        .first_or_fail()
        .await?;
    assert_eq!(tags_of(&article).await?, ["garden", "winter"]);

    app.get(format!("/admin/articles/{}/edit", article.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entry.values.tags", held(&["garden", "winter"]).await?);

    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(
            opened_now::<Article>(
                article.id,
                input("Tagged", "tagged", &json!(["winter", "frost", "garden"])),
            )
            .await?,
        )
        .await
        .assert_redirect();
    assert_eq!(tags_of(&article).await?, ["winter", "frost", "garden"]);

    app.put(format!("/admin/articles/{}", article.id))
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, input("Tagged", "tagged", &json!([]))).await?)
        .await
        .assert_redirect();
    assert_eq!(tags_of(&article).await?, Vec::<String>::new());
    assert_eq!(
        tag_rows().await?,
        ["garden", "winter", "frost"],
        "clearing keeps the tags themselves"
    );
    Ok(())
}

/// The admin list sorts by `updated_at`, so a tag change has to move it like any other edit.
#[laravel::test]
async fn a_save_that_changes_only_tags_brings_the_article_to_the_top_of_the_admin_list(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    for slug in ["older", "newer"] {
        app.post("/admin/articles")
            .acting_as(&user)
            .json(input(slug, slug, &json!(["garden", "winter"])))
            .await
            .assert_redirect();
    }
    db::query!("UPDATE articles SET updated_at = '2026-01-02T00:00:00Z' WHERE slug = 'newer'")
        .statement()
        .await?;
    db::query!("UPDATE articles SET updated_at = '2026-01-01T00:00:00Z' WHERE slug = 'older'")
        .statement()
        .await?;
    let older = Article::query()
        .filter(Article::slug.eq("older"))
        .first_or_fail()
        .await?;

    app.put(format!("/admin/articles/{}", older.id))
        .acting_as(&user)
        .json(opened_now::<Article>(older.id, input("older", "older", &json!(["garden", "winter"]))).await?)
        .await
        .assert_redirect();
    assert_eq!(
        Article::find_or_fail(older.id).await?.updated_at,
        older.updated_at,
        "a save that changes nothing is not an edit"
    );

    app.put(format!("/admin/articles/{}", older.id))
        .acting_as(&user)
        .json(opened_now::<Article>(older.id, input("older", "older", &json!(["winter", "garden"]))).await?)
        .await
        .assert_redirect();
    app.get("/admin/articles")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("entries.0.title", "older")
        .equals("entries.1.title", "newer");
    Ok(())
}

#[laravel::test]
async fn a_save_that_leaves_out_tags_stores_none(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/admin/articles")
        .acting_as(&user)
        .json(json!({ "title": "Plain", "slug": "plain", "body": paragraph("Body") }))
        .await
        .assert_redirect();

    let article = Article::query()
        .filter(Article::slug.eq("plain"))
        .first_or_fail()
        .await?;
    assert_eq!(tags_of(&article).await?, Vec::<String>::new());
    Ok(())
}

#[laravel::test]
async fn names_are_cleaned_and_matched_to_existing_tags_ignoring_capitals(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Tag { name: "Garden" }).await?;

    app.post("/admin/articles")
        .acting_as(&user)
        .json(input(
            "Cleaned",
            "cleaned",
            &json!(["  garden ", "Winter   frost", "", "GARDEN", "winter FROST"]),
        ))
        .await
        .assert_redirect();

    let article = Article::query()
        .filter(Article::slug.eq("cleaned"))
        .first_or_fail()
        .await?;
    assert_eq!(tags_of(&article).await?, ["Garden", "Winter frost"]);
    assert_eq!(tag_rows().await?, ["Garden", "Winter frost"]);
    Ok(())
}

#[laravel::test]
async fn limits_are_refused_at_the_field(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let eleven: Vec<String> = (1..=11).map(|number| format!("tag {number}")).collect();
    let ten = &eleven[..10];

    for tags in [
        json!(eleven),
        json!(["x".repeat(51)]),
        json!("garden"),
        json!([7]),
        json!([{ "id": 1 }]),
    ] {
        app.post("/admin/articles")
            .acting_as(&user)
            .json(input("Limits", "limits", &tags))
            .await
            .assert_unprocessable()
            .assert_invalid(&["tags"]);
    }
    app.assert_database_missing("articles", json!({ "slug": "limits" }))
        .await;
    assert_eq!(tag_rows().await?, Vec::<String>::new());

    app.post("/admin/articles")
        .acting_as(&user)
        .json(input("Limits", "limits", &json!(ten)))
        .await
        .assert_redirect();
    app.post("/admin/articles")
        .acting_as(&user)
        .json(input("Fifty", "fifty", &json!(["x".repeat(50)])))
        .await
        .assert_redirect();
    Ok(())
}

#[laravel::test]
async fn guests_cannot_read_the_suggestions(app: Application) -> laravel::Result<()> {
    create!(Tag { name: "garden" }).await?;

    app.get("/admin/articles/tags").await.assert_redirect_to("/login");
    app.get("/admin/articles/tags")
        .header("Accept", "application/json")
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn suggestions_list_the_most_used_tags_first_drafts_included(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    for (slug, tags) in [
        ("one", json!(["gardening", "frost"])),
        ("two", json!(["garden", "frost"])),
        ("three", json!(["frost"])),
    ] {
        app.post("/admin/articles")
            .acting_as(&user)
            .json(input(slug, slug, &tags))
            .await
            .assert_redirect();
    }
    create!(Tag { name: "unused" }).await?;

    app.get("/admin/articles/tags")
        .header("Accept", "application/json")
        .acting_as(&user)
        .await
        .assert_exact_json(held(&["frost", "garden", "gardening", "unused"]).await?);
    app.get("/admin/articles/tags?q=GARD")
        .header("Accept", "application/json")
        .acting_as(&user)
        .await
        .assert_exact_json(held(&["garden", "gardening"]).await?);
    app.get("/admin/articles/tags?q=%25")
        .header("Accept", "application/json")
        .acting_as(&user)
        .await
        .assert_exact_json(json!([]));
    Ok(())
}

#[laravel::test]
async fn suggestions_stop_at_twenty(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    for number in 0..25 {
        create!(Tag {
            name: format!("tag {number:02}")
        })
        .await?;
    }

    app.get("/admin/articles/tags")
        .header("Accept", "application/json")
        .acting_as(&user)
        .await
        .assert_json_count(20);
    Ok(())
}

#[laravel::test]
async fn the_tag_list_shows_published_articles_with_exactly_that_tag(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    for (slug, tags) in [
        ("tagged", json!(["garden"])),
        ("other", json!(["frost"])),
        ("hidden", json!(["garden"])),
    ] {
        app.post("/admin/articles")
            .acting_as(&user)
            .json(input(slug, slug, &tags))
            .await
            .assert_redirect();
    }
    for slug in ["tagged", "other"] {
        let article = Article::query().filter(Article::slug.eq(slug)).first_or_fail().await?;
        app.post(format!("/admin/articles/{}/publication", article.id))
            .acting_as(&user)
            .json(json!({ "status": "published" }))
            .await;
    }

    app.get("/articles?tag=garden")
        .await
        .assert_inertia()
        .component("Articles/Index")
        .has_count("articles", 1)
        .equals("articles.0.slug", "tagged")
        .equals("tag", "garden");
    app.get("/articles?tag=Garden")
        .await
        .assert_inertia()
        .has_count("articles", 1);
    app.get("/articles?tag=gard")
        .await
        .assert_inertia()
        .has_count("articles", 0);
    app.get("/articles?tag=%25")
        .await
        .assert_inertia()
        .has_count("articles", 0);
    app.get("/articles?tag=nothing")
        .await
        .assert_inertia()
        .has_count("articles", 0);
    app.get("/articles").await.assert_inertia().has_count("articles", 2);
    Ok(())
}

#[laravel::test]
async fn the_article_page_lists_its_tags_in_order(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.post("/admin/articles")
        .acting_as(&user)
        .json(input("Shown", "shown", &json!(["winter", "garden"])))
        .await
        .assert_redirect();
    let article = Article::query()
        .filter(Article::slug.eq("shown"))
        .first_or_fail()
        .await?;
    app.post(format!("/admin/articles/{}/publication", article.id))
        .acting_as(&user)
        .json(json!({ "status": "published" }))
        .await;

    app.get("/articles/shown")
        .await
        .assert_inertia()
        .equals("tags", json!(["winter", "garden"]));
    Ok(())
}

#[laravel::test]
async fn renaming_a_tag_reaches_every_article_and_its_list(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mut articles = Vec::new();
    for slug in ["first", "second"] {
        app.post("/admin/articles")
            .acting_as(&user)
            .json(input(slug, slug, &json!(["gardning"])))
            .await
            .assert_redirect();
        let article = Article::query().filter(Article::slug.eq(slug)).first_or_fail().await?;
        app.post(format!("/admin/articles/{}/publication", article.id))
            .acting_as(&user)
            .json(json!({ "status": "published" }))
            .await;
        articles.push(article);
    }

    rename(&app, &user, "gardning", "gardening").await?;

    for article in &articles {
        assert_eq!(tags_of(article).await?, ["gardening"]);
    }
    app.get("/articles?tag=gardening")
        .await
        .assert_inertia()
        .has_count("articles", 2);
    app.get("/articles?tag=gardning")
        .await
        .assert_inertia()
        .has_count("articles", 0);
    app.get("/articles/first")
        .await
        .assert_inertia()
        .equals("tags", json!(["gardening"]));
    Ok(())
}

/// A rename doesn't change the article, so the older form isn't refused. It must not undo the rename.
#[laravel::test]
async fn a_form_opened_before_a_rename_saves_the_renamed_tag(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.post("/admin/articles")
        .acting_as(&user)
        .json(input("Winter list", "winter-list", &json!(["winter", "reading"])))
        .await
        .assert_redirect();
    let article = Article::query().first_or_fail().await?;
    let path = format!("/admin/articles/{}", article.id);
    let page = app.get(format!("{path}/edit")).acting_as(&user).await.assert_inertia();
    let opened = page.prop("entry.values.tags").cloned().unwrap_or_default();

    rename(&app, &user, "reading", "books").await?;
    let mut form = input("Winter list", "winter-list", &opened);
    form["updated_at"] = serde_json::to_value(article.updated_at)?;
    app.put(&path).acting_as(&user).json(form).await.assert_redirect();

    assert_eq!(tags_of(&article).await?, ["winter", "books"]);
    assert_eq!(tag_rows().await?, ["winter", "books"]);
    assert_eq!(
        Article::find_or_fail(article.id).await?.updated_at,
        article.updated_at,
        "neither the rename nor the save edited the article"
    );

    let mut tags = opened;
    if let Value::Array(tags) = &mut tags {
        tags.push(json!("Books"));
    }
    app.put(&path)
        .acting_as(&user)
        .json(opened_now::<Article>(article.id, input("Winter list", "winter-list", &tags)).await?)
        .await
        .assert_redirect();
    assert_eq!(
        tags_of(&article).await?,
        ["winter", "books"],
        "typing the new name beside the old one links the tag once"
    );
    Ok(())
}

#[laravel::test]
async fn a_tag_picked_before_a_rename_is_saved_under_its_new_name(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Tag { name: "reading" }).await?;
    let picked: Value = app
        .get("/admin/articles/tags?q=read")
        .header("Accept", "application/json")
        .acting_as(&user)
        .await
        .json();

    rename(&app, &user, "reading", "books").await?;
    app.post("/admin/articles")
        .acting_as(&user)
        .json(input("Winter list", "winter-list", &picked))
        .await
        .assert_redirect();

    let article = Article::query().first_or_fail().await?;
    assert_eq!(tags_of(&article).await?, ["books"]);
    assert_eq!(tag_rows().await?, ["books"]);
    Ok(())
}

#[laravel::test]
async fn tags_are_managed_on_the_tags_screen(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let garden = create!(Tag { name: "Garden" }).await?;
    create!(Tag { name: "frost" }).await?;

    app.get("/admin/tags").await.assert_redirect_to("/login");
    app.get("/admin/tags")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Admin/Entries/Index")
        .has_count("entries", 2)
        .equals("entries.0.title", "frost");

    app.post("/admin/tags")
        .acting_as(&user)
        .json(json!({ "name": "  Summer " }))
        .await
        .assert_redirect();
    assert_eq!(tag_rows().await?, ["Garden", "frost", "Summer"]);

    for name in ["garden", "GARDEN", "frost", "", &"x".repeat(51)] {
        app.post("/admin/tags")
            .acting_as(&user)
            .json(json!({ "name": name }))
            .await
            .assert_invalid(&["name"]);
    }
    app.post(format!("/admin/tags/{}/held-edit", garden.id))
        .acting_as(&user)
        .json(opened_now::<Tag>(garden.id, json!({ "name": "frost" })).await?)
        .await
        .assert_invalid(&["name"]);
    app.post(format!("/admin/tags/{}/held-edit", garden.id))
        .acting_as(&user)
        .json(opened_now::<Tag>(garden.id, json!({ "name": "garden" })).await?)
        .await
        .assert_redirect();
    assert_eq!(
        Tag::find_or_fail(garden.id).await?.name,
        "garden",
        "a tag may change its own capitals"
    );
    Ok(())
}

#[laravel::test]
async fn links_go_with_either_side(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.post("/admin/articles")
        .acting_as(&user)
        .json(input("Linked", "linked", &json!(["garden", "frost"])))
        .await
        .assert_redirect();
    let article = Article::query()
        .filter(Article::slug.eq("linked"))
        .first_or_fail()
        .await?;
    let garden = Tag::query().filter(Tag::name.eq("garden")).first_or_fail().await?;

    garden.delete().await?;
    assert_eq!(tags_of(&article).await?, ["frost"]);

    article.delete().await?;
    let links = db::table("article_tag").count().await?;
    assert_eq!(links, 0);
    Ok(())
}

#[laravel::test]
async fn three_articles_tags_load_in_one_query(_app: Application) -> laravel::Result<()> {
    let mut ids = Vec::new();
    for (position, name) in ["garden", "frost", "winter"].into_iter().enumerate() {
        let article = Article::factory().create().await?;
        let tag = create!(Tag { name }).await?;
        db::table("article_tag")
            .insert(db::values! { article_id: article.id, tag_id: tag.id, position: 0 })
            .await?;
        ids.push((article.id, position));
    }
    let ids: Vec<u64> = ids.into_iter().map(|(id, _)| id).collect();
    let queries = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&queries);
    db::listen(move |query| {
        if let Ok(mut log) = log.lock() {
            log.push(query.sql.clone());
        }
    });

    let tags = stored_tags(&ids).await?;

    assert_eq!(tags[&ids[0]][0].name, "garden");
    assert_eq!(tags[&ids[1]][0].name, "frost");
    assert_eq!(tags[&ids[2]][0].name, "winter");
    let queries = queries.lock().map_or_default(|log| log.clone());
    assert_eq!(queries.len(), 1, "{queries:#?}");
    Ok(())
}

/// A content type on the articles table whose linked field always fails to save.
#[model(table = "articles")]
pub struct Failing {
    pub id: u64,
    pub title: String,
    pub slug: String,
    pub body: app::support::RichText,
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ContentType for Failing {
    const LABEL: &'static str = "Failing";
    const PLURAL: &'static str = "Failing";
    const ADMIN_PATH: &'static str = "failing";
    const SYSTEM_COLUMNS: &'static [&'static str] = &["id", "slug", "body", "status", "created_at", "updated_at"];

    fn fields() -> Fields<Self> {
        Fields::new()
            .add(Text::new(Self::title, "Title"))
            .add_linked(Unsaveable)
    }

    fn query() -> Builder<Self> {
        Self::query()
    }

    fn title_column() -> Column<Self, String> {
        Self::title
    }

    fn title(&self) -> &str {
        &self.title
    }

    fn updated_at_column() -> Column<Self, Timestamp> {
        Self::updated_at
    }
}

#[derive(Serialize)]
struct NoConfig {}

impl FieldConfig for NoConfig {
    const KIND: &'static str = "unsaveable";
}

struct Unsaveable;

impl LinkedField<Failing> for Unsaveable {
    type Config = NoConfig;

    fn name(&self) -> &'static str {
        "links"
    }

    fn label(&self) -> &'static str {
        "Links"
    }

    fn initial(&self) -> Value {
        json!([])
    }

    fn config(&self, _entry: Option<&Failing>) -> NoConfig {
        NoConfig {}
    }

    fn rules(&self, _entry: Option<&Failing>) -> Vec<laravel::validation::Rule> {
        Vec::new()
    }

    fn decode(&self, _value: Value) -> Result<Box<dyn LinkedWrite<Failing>>, app::content::FieldError> {
        Ok(Box::new(Refuses))
    }

    fn load(&self, entries: &[&Failing]) -> impl Future<Output = laravel::Result<Vec<Value>>> + Send {
        ready(Ok(entries.iter().map(|_| json!([])).collect()))
    }
}

struct Refuses;

impl LinkedWrite<Failing> for Refuses {
    fn save<'a>(&'a self, _entry: &'a Failing) -> BoxFuture<'a, laravel::Result<()>> {
        Box::pin(async { Err(laravel::Error::msg("the links could not be saved")) })
    }
}

#[laravel::test]
async fn a_failed_link_save_leaves_the_article_unchanged(_app: Application) -> laravel::Result<()> {
    let article = create!(Article::factory() { title: "Before" }).await?;
    let mut entry = Failing::find_or_fail(article.id).await?;
    let submitted: Map<String, Value> = serde_json::from_value(json!({ "title": "After" }))?;

    let saved = Fields::<Failing>::validate(submitted.clone(), Some(&entry)).await?;
    let opened = article.updated_at;
    assert!(saved.update(&mut entry, opened, None).await.is_err());
    assert_eq!(Article::find_or_fail(article.id).await?.title, "Before");

    let created = Fields::<Failing>::validate(submitted, None).await?;
    assert!(created.create(None).await.is_err());
    assert_eq!(Article::query().count().await?, 1, "the failed create left no row");
    Ok(())
}
