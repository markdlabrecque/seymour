use std::future::ready;

use laravel::db::{self, IntoExpr};
use laravel::model::{Column, Model};
use laravel::validation::{self, DatabaseRules, Rule, RuleError, ValidationRule};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::text::trim;
use crate::content::{ContentType, Field, FieldConfig, FieldError};

const MAX_LENGTH: usize = 255;
const SHAPE_MESSAGE: &str = "Use lowercase letters, numbers and single hyphens.";
const RESERVED_MESSAGE: &str = "This address is used by the site. Choose another.";

/// The part of an entry's address that names it, such as `my-first-article`.
///
/// Input is trimmed and lowercased, then must be lowercase letters and digits joined by single
/// hyphens.
pub struct Slug<M, V> {
    column: Column<M, V>,
    label: &'static str,
    example: Option<&'static str>,
    source: Option<&'static str>,
    unique: bool,
    reserved: &'static [&'static str],
    locked_when: Option<fn(&M) -> bool>,
    locked_message: &'static str,
    prefix: &'static str,
    hint: &'static str,
    locked_hint: &'static str,
}

impl<M, V: SlugColumn> Slug<M, V> {
    #[must_use]
    pub fn new(column: Column<M, V>, label: &'static str) -> Self {
        Self {
            column,
            label,
            example: None,
            source: None,
            unique: false,
            reserved: &[],
            locked_when: None,
            locked_message: "This can't change any more.",
            prefix: "/",
            hint: "Lowercase letters, numbers and hyphens.",
            locked_hint: "Locked: this can't change any more.",
        }
    }

    /// A well-formed slug for the message a badly formed one gets, such as `about-us`.
    #[must_use]
    pub fn example(mut self, example: &'static str) -> Self {
        self.example = Some(example);
        self
    }

    /// The column whose text a new entry's form turns into the slug until the editor types one.
    #[must_use]
    pub fn from<T>(mut self, source: Column<M, T>) -> Self {
        self.source = Some(source.name());
        self
    }

    /// Rejects a slug that another row of the table already has.
    #[must_use]
    pub fn unique(mut self) -> Self {
        self.unique = true;
        self
    }

    /// Rejects the names in `reserved`, for entries whose address the site's own routes and files
    /// would otherwise take.
    #[must_use]
    pub fn reserved(mut self, reserved: &'static [&'static str]) -> Self {
        self.reserved = reserved;
        self
    }

    /// Rejects a change to the slug of a stored entry for which `is_locked` returns true.
    #[must_use]
    pub fn locked_when(mut self, is_locked: fn(&M) -> bool) -> Self {
        self.locked_when = Some(is_locked);
        self
    }

    #[must_use]
    pub fn locked_message(mut self, message: &'static str) -> Self {
        self.locked_message = message;
        self
    }

    /// The start of the entry's address, which the widget shows before the slug, such as `/articles/`.
    #[must_use]
    pub fn prefix(mut self, prefix: &'static str) -> Self {
        self.prefix = prefix;
        self
    }

    /// The help the widget shows under an unlocked slug.
    #[must_use]
    pub fn hint(mut self, hint: &'static str) -> Self {
        self.hint = hint;
        self
    }

    /// The help the widget shows in place of [`hint`](Self::hint) once the slug is locked.
    #[must_use]
    pub fn locked_hint(mut self, hint: &'static str) -> Self {
        self.locked_hint = hint;
        self
    }

    fn shape_message(&self) -> String {
        match self.example {
            Some(example) => format!("{}, like {example}.", SHAPE_MESSAGE.trim_end_matches('.')),
            None => SHAPE_MESSAGE.to_owned(),
        }
    }

    fn is_locked(&self, entry: Option<&M>) -> bool {
        entry
            .zip(self.locked_when)
            .is_some_and(|(entry, is_locked)| is_locked(entry))
    }
}

/// The `slug` widget's settings. `locked` disables the input.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SlugConfig {
    pub max_length: usize,
    pub prefix: &'static str,
    pub locked: bool,
    pub hint: &'static str,
    pub locked_hint: &'static str,
    /// The name of the field a new entry's slug is filled from.
    pub source: Option<&'static str>,
}

impl FieldConfig for SlugConfig {
    const KIND: &'static str = "slug";
}

impl<M: ContentType, V: SlugColumn> Field<M> for Slug<M, V> {
    type Value = V;
    type Config = SlugConfig;

    fn column(&self) -> Column<M, V> {
        self.column
    }

    fn label(&self) -> &'static str {
        self.label
    }

    fn is_required(&self) -> bool {
        true
    }

    fn is_unique(&self) -> bool {
        self.unique
    }

    fn initial(&self) -> Value {
        Value::from("")
    }

    fn config(&self, entry: Option<&M>) -> SlugConfig {
        SlugConfig {
            max_length: MAX_LENGTH,
            prefix: self.prefix,
            locked: self.is_locked(entry),
            hint: self.hint,
            locked_hint: self.locked_hint,
            source: self.source,
        }
    }

    fn normalize(&self, value: &mut Value) {
        trim(value);
        if let Value::String(slug) = value {
            *slug = slug.to_lowercase();
        }
    }

    fn rules(&self, entry: Option<&M>) -> Vec<Rule> {
        let mut rules = vec![
            Rule::string(),
            Rule::max_length(MAX_LENGTH),
            Rule::custom(SlugShape).message(self.shape_message()),
        ];
        if !self.reserved.is_empty() {
            rules.push(Rule::not_one_of(self.reserved.iter().copied()).message(RESERVED_MESSAGE));
        }
        if self.unique {
            let unique = Rule::unique(self.column).ignore_column(M::META.key.name());
            rules.push(match entry.and_then(key_of) {
                Some(key) => unique.ignore(key).into(),
                None => unique.into(),
            });
        }
        rules
    }

    fn decode(&self, value: Value) -> Result<V, FieldError> {
        V::from_input(value).ok_or_else(|| FieldError::invalid(self.label))
    }

    fn check(&self, value: &V, entry: Option<&M>) -> Result<(), FieldError> {
        match entry {
            Some(entry) if self.is_locked(Some(entry)) && self.column.get(entry).as_str() != value.as_str() => {
                Err(FieldError::new(self.locked_message))
            }
            _ => Ok(()),
        }
    }
}

/// A column type that [`Slug`] can write.
#[diagnostic::on_unimplemented(
    message = "a Slug field can't take a column of type `{Self}`",
    label = "`Slug::new` needs a `String` column",
    note = "every entry has a slug, so its column is a `String`, not an `Option<String>`"
)]
pub trait SlugColumn:
    Serialize + DeserializeOwned + IntoExpr + Into<db::Value<'static>> + Clone + Send + Sync + 'static
{
    fn from_input(value: Value) -> Option<Self>;
    fn as_str(&self) -> &str;
}

impl SlugColumn for String {
    fn from_input(value: Value) -> Option<Self> {
        match value {
            Value::String(slug) => Some(slug),
            _ => None,
        }
    }

    fn as_str(&self) -> &str {
        self
    }
}

/// Whether `slug` is lowercase ASCII letters and digits joined by single hyphens.
#[must_use]
pub fn is_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug
            .split('-')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

struct SlugShape;

impl ValidationRule for SlugShape {
    fn validate(&self, field: &validation::Field<'_>) -> impl Future<Output = Result<(), RuleError>> + Send {
        ready(match field.value.and_then(|value| value.as_str()) {
            Some(slug) if !is_slug(slug) => Err(field.reject(SHAPE_MESSAGE)),
            _ => Ok(()),
        })
    }
}

fn key_of<M: Model>(entry: &M) -> Option<db::Value<'_>> {
    let key = M::META.key.name();

    M::META
        .columns
        .iter()
        .find(|column| column.name == key)
        .map(|column| (column.value)(entry))
}

#[cfg(test)]
mod tests {
    use laravel::model::__Connection;
    use laravel::time::Timestamp;
    use serde_json::json;

    use super::*;
    use crate::content::Status;
    use crate::models::{Article, Page};
    use crate::support::RichText;

    // `#[model]` has no in-memory constructor, so the literal fills its hidden connection too...
    fn article(published_at: Option<Timestamp>) -> Article {
        Article {
            id: 1,
            title: "Hello".to_owned(),
            slug: "hello".to_owned(),
            summary: None,
            body: RichText::paragraph("Hi"),
            related_article_id: None,
            image_id: None,
            status: Status::Draft,
            published_at,
            updated_on: None,
            created_at: Timestamp::UNIX_EPOCH,
            updated_at: Timestamp::UNIX_EPOCH,
            image_texts: laravel::model::HasMany::default(),
            __connection: __Connection::default(),
        }
    }

    fn slug() -> Slug<Article, String> {
        Slug::new(Article::slug, "Slug")
            .locked_when(|article| article.published_at.is_some())
            .locked_message("Locked.")
    }

    #[test]
    fn normalize_trims_and_lowercases() {
        let mut value = json!("  Hello-World \n");

        Field::<Article>::normalize(&slug(), &mut value);

        assert_eq!(value, json!("hello-world"));
    }

    #[test]
    fn decode_accepts_only_text() {
        assert_eq!(Field::<Article>::decode(&slug(), json!("hi")), Ok("hi".to_owned()));
        assert_eq!(
            Field::<Article>::decode(&slug(), json!(["hi"])),
            Err(FieldError::new("The slug field is invalid."))
        );
    }

    #[test]
    fn slugs_are_lowercase_words_joined_by_single_hyphens() {
        for good in ["a", "hello", "hello-world", "2026-plans", "a1-b2-c3"] {
            assert!(is_slug(good), "{good}");
        }
        for bad in ["", "-a", "a-", "a--b", "Hello", "has space", "ünïcode", "a_b", "a.b"] {
            assert!(!is_slug(bad), "{bad}");
        }
    }

    #[test]
    fn the_shape_message_has_an_example_only_when_given_one() {
        assert_eq!(
            slug().shape_message(),
            "Use lowercase letters, numbers and single hyphens."
        );
        assert_eq!(
            slug().example("about-us").shape_message(),
            "Use lowercase letters, numbers and single hyphens, like about-us."
        );
    }

    #[test]
    fn a_locked_slug_rejects_a_change() {
        let published = article(Some(Timestamp::UNIX_EPOCH));

        assert_eq!(
            Field::<Article>::check(&slug(), &"changed".to_owned(), Some(&published)),
            Err(FieldError::new("Locked."))
        );
        assert_eq!(
            Field::<Article>::check(&slug(), &"hello".to_owned(), Some(&published)),
            Ok(())
        );
    }

    #[test]
    fn an_unlocked_or_new_slug_may_change() {
        let draft = article(None);

        assert_eq!(
            Field::<Article>::check(&slug(), &"changed".to_owned(), Some(&draft)),
            Ok(())
        );
        assert_eq!(Field::<Article>::check(&slug(), &"changed".to_owned(), None), Ok(()));
    }

    #[test]
    fn the_widget_is_locked_only_for_a_locked_entry() {
        let locked = |entry: Option<&Article>| Field::<Article>::config(&slug(), entry).locked;

        assert!(locked(Some(&article(Some(Timestamp::UNIX_EPOCH)))));
        assert!(!locked(Some(&article(None))));
        assert!(!locked(None));
    }

    #[test]
    fn the_widget_gets_the_public_path_and_hints() {
        let config = Field::<Article>::config(
            &slug().prefix("/articles/").hint("Pick one.").locked_hint("Fixed."),
            None,
        );

        assert_eq!(
            config,
            SlugConfig {
                max_length: 255,
                prefix: "/articles/",
                locked: false,
                hint: "Pick one.",
                locked_hint: "Fixed.",
                source: None,
            }
        );
    }

    // Ticket 6 of SEYM-49's plan (issue #67): a new article or page fills its slug from its title.
    #[test]
    fn articles_and_pages_fill_their_slug_from_the_title() -> laravel::Result<()> {
        for schema in [Article::fields().schema(None)?, Page::fields().schema(None)?] {
            let slug = schema
                .iter()
                .find(|field| field.name == "slug")
                .map(|field| &field.config);

            assert_eq!(slug.map(|config| &config["source"]), Some(&json!("title")));
        }
        Ok(())
    }

    #[test]
    fn only_a_unique_slug_asks_for_a_unique_index() {
        assert!(!Field::<Article>::is_unique(&slug()));
        assert!(Field::<Article>::is_unique(&slug().unique()));
    }
}
