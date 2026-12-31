use std::collections::HashMap;
use std::fmt::Write as _;

use laravel::db;
use serde::{Deserialize, Serialize};

use crate::content::fields::PublicImage;

/// A rich-text document in the editor's JSON shape, limited to the nodes and marks Seymour allows.
///
/// Decoding rejects any node, mark or attribute not listed here, so a stored body always renders.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, db::Json)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum RichText {
    Doc { content: Vec<Block> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Block {
    Paragraph {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        content: Vec<Inline>,
    },
    Heading {
        attrs: HeadingAttrs,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        content: Vec<Inline>,
    },
    BulletList {
        content: Vec<ListItem>,
    },
    OrderedList {
        attrs: OrderedListAttrs,
        content: Vec<ListItem>,
    },
    Blockquote {
        content: Vec<Block>,
    },
    /// An image from the media library. Its address and alt text come from the library when the
    /// body is drawn, so a body doesn't go stale when the library changes.
    Image {
        attrs: ImageAttrs,
    },
    /// Plain text drawn as it was typed, keeping its spaces and line breaks.
    CodeBlock {
        #[serde(default)]
        attrs: CodeBlockAttrs,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        content: Vec<CodeText>,
    },
    HorizontalRule {},
}

/// The text of a code block, which carries no marks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum CodeText {
    Text { text: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ListItem {
    ListItem { content: Vec<Block> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Inline {
    Text {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        marks: Vec<Mark>,
    },
    // The editor keeps active marks on a line break, so the node may carry them...
    HardBreak {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        marks: Vec<Mark>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Mark {
    Bold,
    Italic,
    Strike,
    Code,
    Link { attrs: LinkAttrs },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeadingAttrs {
    pub level: HeadingLevel,
}

/// Article titles are the page's `h1`, so bodies may only use `h2` and `h3`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub enum HeadingLevel {
    Two,
    Three,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderedListAttrs {
    #[serde(default = "first_item")]
    pub start: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkAttrs {
    pub href: Href,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImageAttrs {
    pub media_id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<Caption>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodeBlockAttrs {
    #[serde(default)]
    pub language: Option<CodeLanguage>,
}

/// A code block's language, such as `rust` or `c++`: up to [`CodeLanguage::MAX_CHARS`] letters,
/// digits, `+`, `#` or `-`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CodeLanguage(String);

/// An image's caption: one line of at most [`Caption::MAX_CHARS`] characters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Caption(String);

/// A link target: `http(s)://`, `mailto:` or a path on this site.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Href(String);

impl RichText {
    /// How much of a body stands in for a page's description, which search results cut near here.
    pub const DESCRIPTION_CHARS: usize = 160;

    /// A document holding one plain paragraph.
    #[must_use]
    pub fn paragraph(text: impl Into<String>) -> Self {
        Self::Doc {
            content: vec![Block::Paragraph {
                content: vec![Inline::Text {
                    text: text.into(),
                    marks: Vec::new(),
                }],
            }],
        }
    }

    /// The `sizes` of an image in a body, which is as wide as the text column. It matches
    /// `imageSizes` in `Articles/Show.tsx`.
    pub const IMAGE_SIZES: &'static str =
        "(min-width: 42rem) 39rem, (min-width: 40rem) calc(100vw - 3rem), calc(100vw - 2rem)";

    /// The media library keys of the document's images, sorted and without repeats.
    #[must_use]
    pub fn media_ids(&self) -> Vec<u64> {
        let Self::Doc { content } = self;
        let mut ids = Vec::new();
        for block in content {
            block.collect_media_ids(&mut ids);
        }
        ids.sort_unstable();
        ids.dedup();

        ids
    }

    /// Whether the document has no visible text or image, such as an editor's lone empty
    /// paragraph.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        let Self::Doc { content } = self;

        content.iter().all(Block::is_blank)
    }

    /// The document without the empty blocks at its end, such as the paragraph an editor adds.
    #[must_use]
    pub fn without_trailing_blanks(mut self) -> Self {
        let Self::Doc { content } = &mut self;
        while content.last().is_some_and(Block::is_blank) {
            content.pop();
        }

        self
    }

    /// The first words of the text on one line, at most `max_chars` characters long. It ends at a
    /// word, unless the first word alone is longer than that.
    #[must_use]
    pub fn excerpt(&self, max_chars: usize) -> String {
        let Self::Doc { content } = self;
        let mut text = String::new();
        for block in content {
            block.write_text(&mut text);
        }

        let mut excerpt = String::new();
        let mut length = 0;
        for word in text.split_whitespace() {
            let added = word.chars().count() + usize::from(length > 0);
            if length + added > max_chars {
                if length == 0 {
                    excerpt.extend(word.chars().take(max_chars));
                }
                break;
            }
            if length > 0 {
                excerpt.push(' ');
            }
            excerpt.push_str(word);
            length += added;
        }

        excerpt
    }

    /// Renders the document as HTML without its images. Every tag comes from this function and
    /// every text or attribute value is escaped, so the output is safe to insert into a page.
    #[must_use]
    pub fn to_html(&self) -> String {
        self.to_html_with(&HashMap::new())
    }

    /// [`to_html`](Self::to_html), drawing each image from `images` by its media key. An image
    /// whose key isn't there, such as deleted media, draws nothing.
    #[must_use]
    pub fn to_html_with(&self, images: &HashMap<u64, PublicImage>) -> String {
        let Self::Doc { content } = self;
        let mut html = String::new();

        for block in content {
            block.write_html(&mut html, images);
        }

        html
    }

    /// [`to_html_with`](Self::to_html_with) for a reader outside this site, such as a feed
    /// reader: links to paths on this site start with `base`. The images' URLs should already be
    /// absolute.
    #[must_use]
    pub fn to_html_from(&self, base: &str, images: &HashMap<u64, PublicImage>) -> String {
        let mut prefixed = String::from("<a href=\"");
        escape_into(&mut prefixed, base);
        prefixed.push('/');

        // Text and attribute values are escaped, so this matches only a link `to_html` wrote.
        self.to_html_with(images).replace("<a href=\"/", &prefixed)
    }
}

impl Block {
    fn is_blank(&self) -> bool {
        match self {
            Self::Paragraph { content } | Self::Heading { content, .. } => content.iter().all(Inline::is_blank),
            Self::BulletList { content } | Self::OrderedList { content, .. } => content.iter().all(ListItem::is_blank),
            Self::Blockquote { content } => content.iter().all(Self::is_blank),
            Self::Image { .. } => false,
            Self::CodeBlock { content, .. } => content.iter().all(|CodeText::Text { text }| text.trim().is_empty()),
            Self::HorizontalRule {} => true,
        }
    }

    fn collect_media_ids(&self, ids: &mut Vec<u64>) {
        match self {
            Self::Paragraph { .. } | Self::Heading { .. } | Self::CodeBlock { .. } | Self::HorizontalRule {} => {}
            Self::BulletList { content } | Self::OrderedList { content, .. } => {
                for ListItem::ListItem { content } in content {
                    for block in content {
                        block.collect_media_ids(ids);
                    }
                }
            }
            Self::Blockquote { content } => {
                for block in content {
                    block.collect_media_ids(ids);
                }
            }
            Self::Image { attrs } => ids.push(attrs.media_id),
        }
    }

    /// Adds the block's text, ending each line with a space so words in neighbors stay apart.
    fn write_text(&self, text: &mut String) {
        match self {
            Self::Paragraph { content } | Self::Heading { content, .. } => {
                for inline in content {
                    match inline {
                        Inline::Text { text: run, .. } => text.push_str(run),
                        Inline::HardBreak { .. } => text.push(' '),
                    }
                }
                text.push(' ');
            }
            Self::BulletList { content } | Self::OrderedList { content, .. } => {
                for ListItem::ListItem { content } in content {
                    for block in content {
                        block.write_text(text);
                    }
                }
            }
            Self::Blockquote { content } => {
                for block in content {
                    block.write_text(text);
                }
            }
            // A caption leans on its image, so without the image it would read oddly.
            Self::Image { .. } | Self::HorizontalRule {} => {}
            Self::CodeBlock { content, .. } => {
                for CodeText::Text { text: run } in content {
                    text.push_str(run);
                }
                text.push(' ');
            }
        }
    }

    fn write_html(&self, html: &mut String, images: &HashMap<u64, PublicImage>) {
        match self {
            Self::Paragraph { content } => write_element(html, "p", |html| write_inlines(html, content)),
            Self::Heading { attrs, content } => {
                let tag = match attrs.level {
                    HeadingLevel::Two => "h2",
                    HeadingLevel::Three => "h3",
                };
                write_element(html, tag, |html| write_inlines(html, content));
            }
            Self::BulletList { content } => write_element(html, "ul", |html| write_items(html, content, images)),
            Self::OrderedList { attrs, content } => {
                if attrs.start == 1 {
                    html.push_str("<ol>");
                } else {
                    let _ = write!(html, "<ol start=\"{}\">", attrs.start);
                }
                write_items(html, content, images);
                html.push_str("</ol>");
            }
            Self::Blockquote { content } => write_element(html, "blockquote", |html| {
                for block in content {
                    block.write_html(html, images);
                }
            }),
            Self::Image { attrs } => {
                if let Some(image) = images.get(&attrs.media_id) {
                    write_figure(html, image, attrs.caption.as_ref());
                }
            }
            Self::CodeBlock { attrs, content } => {
                html.push_str("<pre><code");
                if let Some(language) = &attrs.language {
                    html.push_str(" class=\"language-");
                    escape_into(html, &language.0);
                    html.push('"');
                }
                html.push('>');
                for CodeText::Text { text } in content {
                    escape_into(html, text);
                }
                html.push_str("</code></pre>");
            }
            Self::HorizontalRule {} => html.push_str("<hr>"),
        }
    }
}

impl ListItem {
    fn is_blank(&self) -> bool {
        let Self::ListItem { content } = self;

        content.iter().all(Block::is_blank)
    }
}

impl Inline {
    fn is_blank(&self) -> bool {
        match self {
            Self::Text { text, .. } => text.trim().is_empty(),
            Self::HardBreak { .. } => true,
        }
    }

    fn write_html(&self, html: &mut String) {
        let Self::Text { text, marks } = self else {
            html.push_str("<br>");
            return;
        };

        let link = marks.iter().find_map(|mark| match mark {
            Mark::Link { attrs } => Some(&attrs.href),
            _ => None,
        });
        let bold = marks.contains(&Mark::Bold);
        let italic = marks.contains(&Mark::Italic);
        let strike = marks.contains(&Mark::Strike);
        let code = marks.contains(&Mark::Code);

        if let Some(href) = link {
            html.push_str("<a href=\"");
            escape_into(html, &href.0);
            html.push_str("\">");
        }
        if bold {
            html.push_str("<strong>");
        }
        if italic {
            html.push_str("<em>");
        }
        if strike {
            html.push_str("<s>");
        }
        if code {
            html.push_str("<code>");
        }
        escape_into(html, text);
        if code {
            html.push_str("</code>");
        }
        if strike {
            html.push_str("</s>");
        }
        if italic {
            html.push_str("</em>");
        }
        if bold {
            html.push_str("</strong>");
        }
        if link.is_some() {
            html.push_str("</a>");
        }
    }
}

impl TryFrom<u8> for HeadingLevel {
    type Error = String;

    fn try_from(level: u8) -> Result<Self, Self::Error> {
        match level {
            2 => Ok(Self::Two),
            3 => Ok(Self::Three),
            _ => Err(format!("heading level {level} is not allowed")),
        }
    }
}

impl From<HeadingLevel> for u8 {
    fn from(level: HeadingLevel) -> Self {
        match level {
            HeadingLevel::Two => 2,
            HeadingLevel::Three => 3,
        }
    }
}

impl Href {
    const MAX_BYTES: usize = 2048;
}

impl TryFrom<String> for Href {
    type Error = String;

    fn try_from(href: String) -> Result<Self, Self::Error> {
        if href.len() > Self::MAX_BYTES {
            return Err("link is too long".to_owned());
        }
        // Browsers read a backslash as a slash, so `/\host` would leave the site like `//host`...
        if href.chars().any(|c| c.is_control() || c == '\\') {
            return Err("link contains a disallowed character".to_owned());
        }

        let lower = href.to_ascii_lowercase();
        let allowed = lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("mailto:")
            || (href.starts_with('/') && !href.starts_with("//"));

        if allowed {
            Ok(Self(href))
        } else {
            Err("link must start with http://, https://, mailto: or /".to_owned())
        }
    }
}

impl From<Href> for String {
    fn from(href: Href) -> Self {
        href.0
    }
}

impl CodeLanguage {
    pub const MAX_CHARS: usize = 32;
}

impl TryFrom<String> for CodeLanguage {
    type Error = String;

    fn try_from(language: String) -> Result<Self, Self::Error> {
        let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '#' | '-');
        if language.is_empty() || language.len() > Self::MAX_CHARS || !language.chars().all(allowed) {
            return Err(format!(
                "a code language must be 1 to {} letters, digits, +, # or -",
                Self::MAX_CHARS
            ));
        }

        Ok(Self(language))
    }
}

impl From<CodeLanguage> for String {
    fn from(language: CodeLanguage) -> Self {
        language.0
    }
}

impl Caption {
    pub const MAX_CHARS: usize = 300;
}

impl TryFrom<String> for Caption {
    type Error = String;

    fn try_from(caption: String) -> Result<Self, Self::Error> {
        if caption.chars().count() > Self::MAX_CHARS {
            return Err(format!("caption is longer than {} characters", Self::MAX_CHARS));
        }
        if caption.chars().any(char::is_control) {
            return Err("caption must be one line".to_owned());
        }

        Ok(Self(caption))
    }
}

impl From<Caption> for String {
    fn from(caption: Caption) -> Self {
        caption.0
    }
}

fn first_item() -> u32 {
    1
}

fn write_element(html: &mut String, tag: &str, children: impl FnOnce(&mut String)) {
    let _ = write!(html, "<{tag}>");
    children(html);
    let _ = write!(html, "</{tag}>");
}

fn write_inlines(html: &mut String, content: &[Inline]) {
    for inline in content {
        inline.write_html(html);
    }
}

fn write_items(html: &mut String, items: &[ListItem], images: &HashMap<u64, PublicImage>) {
    for ListItem::ListItem { content } in items {
        write_element(html, "li", |html| {
            for block in content {
                block.write_html(html, images);
            }
        });
    }
}

fn write_figure(html: &mut String, image: &PublicImage, caption: Option<&Caption>) {
    html.push_str("<figure><img src=\"");
    escape_into(html, &image.url);
    html.push_str("\" alt=\"");
    escape_into(html, &image.alt);
    let _ = write!(html, "\" width=\"{}\" height=\"{}\"", image.width, image.height);
    if let Some(srcset) = &image.srcset {
        html.push_str(" srcset=\"");
        escape_into(html, srcset);
        html.push_str("\" sizes=\"");
        escape_into(html, RichText::IMAGE_SIZES);
        html.push('"');
    }
    html.push_str(" loading=\"lazy\" decoding=\"async\">");
    if let Some(caption) = caption {
        write_element(html, "figcaption", |html| escape_into(html, &caption.0));
    }
    html.push_str("</figure>");
}

fn escape_into(html: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => html.push_str("&amp;"),
            '<' => html.push_str("&lt;"),
            '>' => html.push_str("&gt;"),
            '"' => html.push_str("&quot;"),
            '\'' => html.push_str("&#39;"),
            _ => html.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde_json::{Value, json};

    use super::RichText;
    use crate::content::fields::PublicImage;

    fn decode(value: Value) -> Result<RichText, serde_json::Error> {
        serde_json::from_value(value)
    }

    fn doc_with_paragraph(inline: &Value) -> Value {
        json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [inline] }] })
    }

    fn link(href: &str) -> Value {
        doc_with_paragraph(&json!({
            "type": "text",
            "text": "here",
            "marks": [{ "type": "link", "attrs": { "href": href } }],
        }))
    }

    #[test]
    fn it_round_trips_what_the_editor_saves() -> serde_json::Result<()> {
        let saved: Value = serde_json::from_str(include_str!("../../tests/fixtures/rich-text-editor.json"))?;

        let body = decode(saved.clone())?;

        assert_eq!(serde_json::to_value(&body)?, saved);
        assert!(!body.is_blank());
        Ok(())
    }

    #[test]
    fn it_renders_every_allowed_node_and_mark() -> serde_json::Result<()> {
        let body = decode(json!({
            "type": "doc",
            "content": [
                { "type": "heading", "attrs": { "level": 2 }, "content": [{ "type": "text", "text": "Intro" }] },
                { "type": "paragraph", "content": [
                    { "type": "text", "text": "bold", "marks": [{ "type": "bold" }] },
                    { "type": "hardBreak" },
                    { "type": "text", "text": "both", "marks": [{ "type": "bold" }, { "type": "italic" }] },
                    { "type": "text", "text": "link", "marks": [{ "type": "link", "attrs": { "href": "/about" } }] },
                    { "type": "text", "text": "gone", "marks": [{ "type": "strike" }] },
                    { "type": "text", "text": "x", "marks": [{ "type": "code" }] },
                ] },
                { "type": "horizontalRule" },
                { "type": "codeBlock", "attrs": { "language": "c++" }, "content": [{ "type": "text", "text": "a" }] },
                { "type": "codeBlock", "attrs": { "language": null }, "content": [{ "type": "text", "text": "b" }] },
                { "type": "codeBlock" },
                { "type": "bulletList", "content": [
                    { "type": "listItem", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "a" }] }] },
                ] },
                { "type": "orderedList", "attrs": { "start": 3 }, "content": [
                    { "type": "listItem", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "c" }] }] },
                ] },
                { "type": "blockquote", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "q" }] }] },
                { "type": "heading", "attrs": { "level": 3 }, "content": [{ "type": "text", "text": "End" }] },
            ],
        }))?;

        assert_eq!(
            body.to_html(),
            concat!(
                "<h2>Intro</h2>",
                "<p><strong>bold</strong><br><strong><em>both</em></strong><a href=\"/about\">link</a>",
                "<s>gone</s><code>x</code></p>",
                "<hr>",
                "<pre><code class=\"language-c++\">a</code></pre>",
                "<pre><code>b</code></pre>",
                "<pre><code></code></pre>",
                "<ul><li><p>a</p></li></ul>",
                "<ol start=\"3\"><li><p>c</p></li></ol>",
                "<blockquote><p>q</p></blockquote>",
                "<h3>End</h3>",
            )
        );
        Ok(())
    }

    #[test]
    fn it_escapes_text_and_links() -> serde_json::Result<()> {
        let text = decode(doc_with_paragraph(
            &json!({ "type": "text", "text": "<script>\"&'</script>" }),
        ))?;
        let href = decode(link("/search?q=\"><script>&x"))?;

        assert_eq!(text.to_html(), "<p>&lt;script&gt;&quot;&amp;&#39;&lt;/script&gt;</p>");
        assert_eq!(
            href.to_html(),
            "<p><a href=\"/search?q=&quot;&gt;&lt;script&gt;&amp;x\">here</a></p>"
        );
        Ok(())
    }

    // GH-103: code is drawn as text, with its spaces and line breaks kept.
    #[test]
    fn it_escapes_code_and_keeps_its_whitespace() -> serde_json::Result<()> {
        let body = decode(json!({ "type": "doc", "content": [
            { "type": "codeBlock", "attrs": { "language": "html" }, "content": [
                { "type": "text", "text": "<script>\n  a && b\n</script>" },
            ] },
            { "type": "paragraph", "content": [
                { "type": "text", "text": "<b>&</b>", "marks": [{ "type": "code" }, { "type": "strike" }] },
            ] },
        ] }))?;

        assert_eq!(
            body.to_html(),
            concat!(
                "<pre><code class=\"language-html\">&lt;script&gt;\n  a &amp;&amp; b\n&lt;/script&gt;</code></pre>",
                "<p><s><code>&lt;b&gt;&amp;&lt;/b&gt;</code></s></p>",
            )
        );
        Ok(())
    }

    #[test]
    fn it_accepts_allowed_links() {
        for href in [
            "https://example.com",
            "HTTP://example.com/a",
            "mailto:a@example.com",
            "/articles/x",
        ] {
            assert!(decode(link(href)).is_ok(), "{href} should be allowed");
        }
    }

    #[test]
    fn it_rejects_unsafe_links() {
        let too_long = format!("/{}", "a".repeat(2048));

        for href in [
            "javascript:alert(1)",
            "//evil.example",
            "/\\evil.example",
            "data:text/html,x",
            "/a\nb",
            "",
            &too_long,
        ] {
            assert!(decode(link(href)).is_err(), "{href:?} should be rejected");
        }
    }

    #[test]
    fn it_rejects_content_the_editor_does_not_allow() {
        let rejected = [
            json!({ "type": "doc", "content": [{ "type": "image", "attrs": { "src": "/x.png" } }] }),
            doc_with_paragraph(&json!({ "type": "text", "text": "u", "marks": [{ "type": "underline" }] })),
            json!({ "type": "doc", "content": [{ "type": "heading", "attrs": { "level": 1 }, "content": [] }] }),
            doc_with_paragraph(&json!({
                "type": "text",
                "text": "x",
                "marks": [{ "type": "link", "attrs": { "href": "/x", "target": "_blank" } }],
            })),
            json!({ "type": "doc", "content": [{ "type": "paragraph", "onclick": "x", "content": [] }] }),
            json!({ "type": "doc", "content": [{ "type": "orderedList", "attrs": { "start": 1, "type": "a" }, "content": [] }] }),
            json!("<p>Hello</p>"),
            code_block(&json!({ "language": "rust", "theme": "x" }), &json!([])),
            code_block(&json!({ "language": "c.cpp" }), &json!([])),
            code_block(&json!({ "language": "" }), &json!([])),
            code_block(&json!({ "language": "a".repeat(33) }), &json!([])),
            code_block(
                &json!({ "language": null }),
                &json!([{ "type": "text", "text": "x", "marks": [{ "type": "bold" }] }]),
            ),
            code_block(&json!({ "language": null }), &json!([{ "type": "hardBreak" }])),
            json!({ "type": "doc", "content": [{ "type": "horizontalRule", "attrs": {} }] }),
        ];

        for body in rejected {
            assert!(decode(body.clone()).is_err(), "{body} should be rejected");
        }
    }

    fn code_block(attrs: &Value, content: &Value) -> Value {
        json!({ "type": "doc", "content": [{ "type": "codeBlock", "attrs": attrs, "content": content }] })
    }

    #[test]
    fn it_accepts_code_languages_of_letters_digits_and_signs() {
        for language in ["rust", "c++", "c#", "objective-c", "x86", &"a".repeat(32)] {
            let body = code_block(&json!({ "language": language }), &json!([]));
            assert!(decode(body).is_ok(), "{language} should be allowed");
        }
    }

    // Issue #60: a description is the body's first words, cut at a word.
    #[test]
    fn an_excerpt_is_the_first_words_on_one_line() -> serde_json::Result<()> {
        let text = |words: &str| json!({ "type": "text", "text": words });
        let body = decode(json!({
            "type": "doc",
            "content": [
                { "type": "heading", "attrs": { "level": 2 }, "content": [text("Intro")] },
                { "type": "paragraph", "content": [
                    text("Bre"),
                    { "type": "text", "text": "ad", "marks": [{ "type": "bold" }] },
                    { "type": "hardBreak" },
                    text("takes   time."),
                ] },
                { "type": "bulletList", "content": [
                    { "type": "listItem", "content": [{ "type": "paragraph", "content": [text("Flour")] }] },
                    { "type": "listItem", "content": [{ "type": "paragraph", "content": [text("Water")] }] },
                ] },
                { "type": "blockquote", "content": [{ "type": "paragraph", "content": [text("Wait.")] }] },
                { "type": "horizontalRule" },
                { "type": "codeBlock", "content": [text("bake\n  --hot")] },
                { "type": "paragraph", "content": [
                    text("Eat "),
                    { "type": "text", "text": "now", "marks": [{ "type": "code" }] },
                ] },
            ],
        }))?;

        assert_eq!(
            body.excerpt(160),
            "Intro Bread takes time. Flour Water Wait. bake --hot Eat now"
        );
        assert_eq!(body.excerpt(11), "Intro Bread");
        assert_eq!(body.excerpt(10), "Intro");
        assert_eq!(RichText::paragraph("Überlang").excerpt(4), "Über");
        Ok(())
    }

    fn public_image(srcset: Option<&str>) -> PublicImage {
        PublicImage {
            url: "/storage/media/a.jpg".to_owned(),
            alt: "A \"loaf\" & <crumb>".to_owned(),
            width: 1600,
            height: 900,
            srcset: srcset.map(str::to_owned),
        }
    }

    fn image_block(media_id: u64, caption: Option<&str>) -> Value {
        match caption {
            Some(caption) => json!({ "type": "image", "attrs": { "mediaId": media_id, "caption": caption } }),
            None => json!({ "type": "image", "attrs": { "mediaId": media_id } }),
        }
    }

    #[test]
    fn an_image_without_copies_or_caption_leaves_them_out() -> serde_json::Result<()> {
        let body = decode(json!({ "type": "doc", "content": [image_block(4, None)] }))?;
        let images = HashMap::from([(4, public_image(None))]);

        assert_eq!(
            body.to_html_with(&images),
            concat!(
                "<figure><img src=\"/storage/media/a.jpg\" alt=\"A &quot;loaf&quot; &amp; &lt;crumb&gt;\" ",
                "width=\"1600\" height=\"900\" loading=\"lazy\" decoding=\"async\"></figure>",
            )
        );
        Ok(())
    }

    #[test]
    fn media_ids_finds_nested_images_once() -> serde_json::Result<()> {
        let body = decode(json!({ "type": "doc", "content": [
            image_block(7, None),
            { "type": "blockquote", "content": [image_block(3, Some("Quoted"))] },
            { "type": "bulletList", "content": [
                { "type": "listItem", "content": [image_block(7, None), image_block(5, None)] },
            ] },
        ] }))?;

        assert_eq!(body.media_ids(), vec![3, 5, 7]);
        assert_eq!(RichText::paragraph("Hi").media_ids(), Vec::<u64>::new());
        Ok(())
    }

    #[test]
    fn it_rejects_images_it_does_not_allow() {
        let too_long = "a".repeat(301);
        let rejected = [
            json!({ "type": "image", "attrs": { "src": "/x.png" } }),
            json!({ "type": "image", "attrs": { "mediaId": 4, "src": "/x.png" } }),
            json!({ "type": "image", "attrs": { "mediaId": 4, "alt": "x" } }),
            json!({ "type": "image", "attrs": { "mediaId": "4" } }),
            json!({ "type": "image", "attrs": { "mediaId": -1 } }),
            json!({ "type": "image" }),
            json!({ "type": "image", "attrs": { "mediaId": 4, "caption": too_long } }),
            json!({ "type": "image", "attrs": { "mediaId": 4, "caption": "two\nlines" } }),
        ];

        for block in rejected {
            let body = json!({ "type": "doc", "content": [block] });
            assert!(decode(body.clone()).is_err(), "{body} should be rejected");
        }
        assert!(decode(json!({ "type": "doc", "content": [image_block(4, Some(&"a".repeat(300)))] })).is_ok());
    }

    #[test]
    fn it_knows_when_a_document_is_blank() -> serde_json::Result<()> {
        assert!(decode(json!({ "type": "doc", "content": [] }))?.is_blank());
        assert!(!decode(json!({ "type": "doc", "content": [image_block(4, None)] }))?.is_blank());
        assert!(decode(json!({ "type": "doc", "content": [{ "type": "paragraph" }] }))?.is_blank());
        assert!(decode(doc_with_paragraph(&json!({ "type": "text", "text": "  " })))?.is_blank());
        assert!(!RichText::paragraph("Hello").is_blank());
        assert!(decode(json!({ "type": "doc", "content": [{ "type": "horizontalRule" }] }))?.is_blank());
        assert!(
            decode(code_block(
                &json!({ "language": "sh" }),
                &json!([{ "type": "text", "text": " \n " }])
            ))?
            .is_blank()
        );
        assert!(
            !decode(code_block(
                &json!({ "language": null }),
                &json!([{ "type": "text", "text": "x" }])
            ))?
            .is_blank()
        );
        Ok(())
    }
}
