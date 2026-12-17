//! Issue #65: `/feed.xml`, `/sitemap.xml` and `/robots.txt`, built from what is published, with
//! absolute addresses from `APP_URL`.

use app::content::Status;
use app::models::{Article, Page, User};
use app::support::RichText;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

/// A title with every character XML treats as markup, and the same title as XML writes it.
const TITLE: &str = r#"Q&A: Tom's <"reading"> list"#;
const TITLE_XML: &str = "Q&amp;A: Tom&apos;s &lt;&quot;reading&quot;&gt; list";

fn app_url() -> String {
    laravel::config().app.url.clone()
}

fn time(day: u8) -> laravel::Result<Timestamp> {
    Ok(format!("2026-03-{day:02}T12:00:00Z").parse()?)
}

#[laravel::test]
async fn the_feed_is_atom_with_each_published_article_escaped_and_linked_from_app_url(
    app: Application,
) -> laravel::Result<()> {
    let body: RichText = serde_json::from_value(
        json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [
        { "type": "text", "text": "Read <this> & " },
        { "type": "text", "text": "that", "marks": [{ "type": "link", "attrs": { "href": "/about" } }] },
        { "type": "text", "text": "elsewhere", "marks": [{ "type": "link", "attrs": { "href": "https://example.com/a" } }] },
    ] }] }),
    )?;
    create!(Article::factory().published() {
        title: TITLE,
        slug: "reading-list",
        body,
        published_at: time(1)?,
        updated_at: time(2)?,
    })
    .await?;
    create!(Article::factory() { slug: "draft" }).await?;
    create!(Article::factory().published() { slug: "unpublished", status: Status::Draft }).await?;

    let response = app.get("/feed.xml").header("host", "elsewhere.example").await;

    response
        .assert_ok()
        .assert_header("content-type", "application/atom+xml; charset=utf-8");
    let url = app_url();
    let name = &laravel::config().app.name;
    let content = format!(
        "&lt;p&gt;Read &amp;lt;this&amp;gt; &amp;amp; \
         &lt;a href=&quot;{url}/about&quot;&gt;that&lt;/a&gt;\
         &lt;a href=&quot;https://example.com/a&quot;&gt;elsewhere&lt;/a&gt;&lt;/p&gt;"
    );
    assert_eq!(
        response.text(),
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
             <feed xmlns=\"http://www.w3.org/2005/Atom\">\
             <id>{url}/</id><title>{name}</title><updated>2026-03-02T12:00:00Z</updated>\
             <author><name>{name}</name></author>\
             <link href=\"{url}/\"/><link rel=\"self\" href=\"{url}/feed.xml\"/>\n\
             <entry><id>{url}/articles/reading-list</id><title>{TITLE_XML}</title>\
             <link href=\"{url}/articles/reading-list\"/>\
             <published>2026-03-01T12:00:00Z</published><updated>2026-03-02T12:00:00Z</updated>\
             <content type=\"html\">{content}</content></entry>\n\
             </feed>\n"
        )
    );
    Ok(())
}

#[laravel::test]
async fn the_feed_holds_the_twenty_newest_articles_newest_first(app: Application) -> laravel::Result<()> {
    // Newest created first, so ids run against the dates and can't stand in for them.
    for day in (1..=21).rev() {
        create!(Article::factory().published() { slug: format!("day-{day}"), published_at: time(day)? }).await?;
    }

    let feed = app.get("/feed.xml").await.text();

    let prefix = format!("<entry><id>{}/articles/", app_url());
    let listed: Vec<&str> = feed
        .split(&prefix)
        .skip(1)
        .filter_map(|entry| entry.split("</id>").next())
        .collect();
    let newest: Vec<String> = (2..=21).rev().map(|day| format!("day-{day}")).collect();
    assert_eq!(listed, newest);
    Ok(())
}

#[laravel::test]
async fn the_sitemap_lists_the_front_page_the_article_list_and_published_entries(
    app: Application,
) -> laravel::Result<()> {
    create!(Article::factory().published() { title: TITLE, slug: "reading-list", published_at: time(1)?, updated_at: time(2)? }).await?;
    create!(Page::factory().published() { title: TITLE, slug: "about", published_at: time(1)?, updated_at: time(3)? })
        .await?;
    create!(Article::factory() { slug: "draft-article" }).await?;
    create!(Page::factory() { slug: "draft-page" }).await?;

    let response = app.get("/sitemap.xml").header("host", "elsewhere.example").await;

    response
        .assert_ok()
        .assert_header("content-type", "application/xml; charset=utf-8");
    let url = app_url();
    assert_eq!(
        response.text(),
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
             <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n\
             <url><loc>{url}/</loc></url>\n\
             <url><loc>{url}/articles</loc></url>\n\
             <url><loc>{url}/articles/reading-list</loc><lastmod>2026-03-02T12:00:00Z</lastmod></url>\n\
             <url><loc>{url}/about</loc><lastmod>2026-03-03T12:00:00Z</lastmod></url>\n\
             </urlset>\n"
        )
    );
    Ok(())
}

/// Issue #59: the chosen page is shown at `/`, so its own address is not listed beside it.
#[laravel::test]
async fn the_sitemap_lists_the_front_page_once(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() { slug: "welcome", is_front_page: true }).await?;

    let sitemap = app.get("/sitemap.xml").await.text();

    let url = app_url();
    assert!(sitemap.contains(&format!("<loc>{url}/</loc>")), "{sitemap}");
    assert!(!sitemap.contains("/welcome"), "{sitemap}");
    Ok(())
}

#[laravel::test]
async fn a_scheduled_entry_joins_the_feed_and_sitemap_when_it_goes_live(app: Application) -> laravel::Result<()> {
    create!(Article::factory().published() { slug: "later", published_at: time(10)?, updated_at: time(1)? }).await?;
    create!(Page::factory().published() { slug: "soon", published_at: time(10)?, updated_at: time(1)? }).await?;

    app.travel_to(time(9)?);
    let feed = app.get("/feed.xml").await.text();
    let sitemap = app.get("/sitemap.xml").await.text();
    assert!(!feed.contains("/articles/later"), "{feed}");
    assert!(!sitemap.contains("/articles/later"), "{sitemap}");
    assert!(!sitemap.contains("/soon"), "{sitemap}");

    app.travel_to(time(11)?);
    let feed = app.get("/feed.xml").await.text();
    let sitemap = app.get("/sitemap.xml").await.text();
    let url = app_url();
    assert!(
        feed.contains("<published>2026-03-10T12:00:00Z</published><updated>2026-03-10T12:00:00Z</updated>"),
        "{feed}"
    );
    for path in ["articles/later", "soon"] {
        let listed = format!("<url><loc>{url}/{path}</loc><lastmod>2026-03-10T12:00:00Z</lastmod></url>");
        assert!(sitemap.contains(&listed), "{sitemap}");
    }
    Ok(())
}

#[laravel::test]
async fn robots_txt_keeps_crawlers_out_of_the_admin_and_names_the_sitemap(app: Application) -> laravel::Result<()> {
    let response = app.get("/robots.txt").header("host", "elsewhere.example").await;

    response
        .assert_ok()
        .assert_header("content-type", "text/plain; charset=utf-8");
    assert_eq!(
        response.text(),
        format!(
            "User-agent: *\nDisallow: /admin$\nDisallow: /admin/\n\nSitemap: {}/sitemap.xml\n",
            app_url()
        )
    );
    Ok(())
}

#[laravel::test]
async fn public_pages_link_the_feed_from_their_head_and_admin_pages_do_not(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Article::factory().published() { slug: "reading-list" }).await?;
    create!(Page::factory().published() { slug: "about" }).await?;
    let feed = format!("{}/feed.xml", app_url());

    for path in ["/", "/articles", "/articles/reading-list", "/about"] {
        app.get(path).await.assert_head().link("alternate", &feed);
    }
    app.get("/admin/articles")
        .acting_as(&user)
        .await
        .assert_head()
        .missing("alternate");
    Ok(())
}

// GH-103: the feed draws code, strikethrough and dividers, with a script in code left as text.
#[laravel::test]
async fn the_feed_draws_code_strikethrough_and_dividers(app: Application) -> laravel::Result<()> {
    let body: RichText = serde_json::from_value(json!({ "type": "doc", "content": [
        { "type": "paragraph", "content": [
            { "type": "text", "text": "ls", "marks": [{ "type": "code" }] },
            { "type": "text", "text": "old", "marks": [{ "type": "strike" }] },
        ] },
        { "type": "horizontalRule" },
        { "type": "codeBlock", "content": [{ "type": "text", "text": "<script>alert(1)</script>" }] },
    ] }))?;
    create!(Article::factory().published() { slug: "code", body }).await?;

    let feed = app.get("/feed.xml").await.assert_ok().text();

    assert!(
        feed.contains(
            "<content type=\"html\">&lt;p&gt;&lt;code&gt;ls&lt;/code&gt;&lt;s&gt;old&lt;/s&gt;&lt;/p&gt;&lt;hr&gt;\
             &lt;pre&gt;&lt;code&gt;&amp;lt;script&amp;gt;alert(1)&amp;lt;/script&amp;gt;&lt;/code&gt;&lt;/pre&gt;\
             </content>"
        ),
        "{feed}"
    );
    Ok(())
}
