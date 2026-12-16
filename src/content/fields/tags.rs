use std::collections::{HashMap, HashSet};
use std::future::{Future, ready};

use laravel::db;
use laravel::validation::{self, Rule, RuleError, ValidationRule};
use serde::Serialize;
use serde_json::{Value, json};

use crate::content::{BoxFuture, FieldConfig, FieldError, LinkedField, LinkedWrite, Status};
use crate::models::{Article, MAX_TAG_NAME_LENGTH};
use crate::support::escape_like;

/// The most tags one article may have.
pub const MAX_TAGS: usize = 10;
const MAX_SUGGESTIONS: u64 = 20;

/// The tags linked to an article, in the order the editor put them in.
///
/// The form submits tag names. Saving links each name to the tag of that name, ignoring capitals,
/// and creates the tags that don't exist yet, in the same transaction as the article's row. The
/// `article_tag` table holds the links, so renaming a tag renames it on every article.
pub struct Tags {
    label: &'static str,
}

impl Tags {
    #[must_use]
    pub fn new(label: &'static str) -> Self {
        Self { label }
    }
}

/// The `tags` widget's settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TagsConfig {
    pub suggestions_url: String,
    pub max_tags: usize,
    pub max_length: usize,
}

impl FieldConfig for TagsConfig {
    const KIND: &'static str = "tags";
}

impl LinkedField<Article> for Tags {
    type Config = TagsConfig;

    fn name(&self) -> &'static str {
        "tags"
    }

    fn label(&self) -> &'static str {
        self.label
    }

    fn initial(&self) -> Value {
        json!([])
    }

    fn config(&self, _entry: Option<&Article>) -> TagsConfig {
        TagsConfig {
            suggestions_url: "/admin/articles/tags".to_owned(),
            max_tags: MAX_TAGS,
            max_length: MAX_TAG_NAME_LENGTH,
        }
    }

    fn normalize(&self, value: &mut Value) {
        if let Value::Array(tags) = value {
            clean(tags);
        }
    }

    fn rules(&self, _entry: Option<&Article>) -> Vec<Rule> {
        vec![Rule::custom(TagList)]
    }

    fn decode(&self, value: Value) -> Result<Box<dyn LinkedWrite<Article>>, FieldError> {
        let names: Vec<String> = serde_json::from_value(value).map_err(|_| FieldError::invalid(self.label))?;

        Ok(Box::new(TagLinks { names }))
    }

    fn load(&self, entries: &[&Article]) -> impl Future<Output = laravel::Result<Vec<Value>>> + Send {
        let ids: Vec<u64> = entries.iter().map(|article| article.id).collect();

        async move {
            let mut names = tag_names(&ids).await?;

            Ok(ids
                .iter()
                .map(|id| json!(names.remove(id).unwrap_or_default()))
                .collect())
        }
    }
}

/// Trims each tag and collapses the spaces inside it, then drops blanks and tags that differ from
/// an earlier one only in capitals. The first spelling stays. Null counts as blank. Any other value
/// that isn't text stays for the rules to refuse.
fn clean(tags: &mut Vec<Value>) {
    let mut seen = HashSet::new();
    tags.retain_mut(|tag| {
        let Value::String(name) = tag else {
            // The framework turns a blank string into null before the field sees it.
            return !tag.is_null();
        };
        *name = name.split_whitespace().collect::<Vec<_>>().join(" ");

        !name.is_empty() && seen.insert(name.to_lowercase())
    });
}

/// At most [`MAX_TAGS`] tags of at most [`MAX_TAG_NAME_LENGTH`] characters each, all text.
struct TagList;

impl ValidationRule for TagList {
    fn validate(&self, field: &validation::Field<'_>) -> impl Future<Output = Result<(), RuleError>> + Send {
        let Some(tags) = field.value.and_then(|value| value.as_array()) else {
            return ready(Err(field.reject("The :attribute field must be a list of tags.")));
        };

        ready(if tags.len() > MAX_TAGS {
            Err(RuleError::invalid(format!("Use at most {MAX_TAGS} tags.")))
        } else if tags.iter().any(|tag| !tag.is_string()) {
            Err(field.reject("The :attribute field must be a list of tags."))
        } else if tags
            .iter()
            .filter_map(|tag| tag.as_str())
            .any(|tag| tag.chars().count() > MAX_TAG_NAME_LENGTH)
        {
            Err(RuleError::invalid(format!(
                "A tag may have at most {MAX_TAG_NAME_LENGTH} characters."
            )))
        } else {
            Ok(())
        })
    }
}

struct TagLinks {
    names: Vec<String>,
}

impl LinkedWrite<Article> for TagLinks {
    fn save<'a>(&'a self, entry: &'a Article) -> BoxFuture<'a, laravel::Result<()>> {
        Box::pin(link_tags(entry.id, &self.names))
    }
}

/// Replaces the article's links with `names`, in order. A name with no tag, ignoring capitals,
/// gets a new tag. Run it inside the article's transaction.
async fn link_tags(article_id: u64, names: &[String]) -> laravel::Result<()> {
    db::query!("DELETE FROM article_tag WHERE article_id = {article_id}")
        .delete()
        .await?;
    if names.is_empty() {
        return Ok(());
    }

    let now: laravel::time::Timestamp = laravel::now().into();
    let new_tags: Vec<_> = names
        .iter()
        .map(|name| NewTag {
            name: name.clone(),
            created_at: now,
            updated_at: now,
        })
        .collect();
    // A tag a concurrent save just created conflicts on `lower(name)` and is left as it is.
    db::query!("INSERT INTO tags (name, created_at, updated_at) VALUES {...new_tags(name, created_at, updated_at)} ON CONFLICT DO NOTHING")
        .insert()
        .await?;

    let lowered: Vec<String> = names.iter().map(|name| name.to_lowercase()).collect();
    let found = db::query!("SELECT id, lower(name) AS key FROM tags WHERE lower(name) IN ({...lowered})")
        .select()
        .await?;
    let mut ids = HashMap::new();
    for row in found {
        ids.insert(row.try_get::<String>("key")?, row.try_get::<u64>("id")?);
    }

    let mut links = Vec::new();
    for (position, key) in (0_u64..).zip(&lowered) {
        let Some(&tag_id) = ids.get(key) else {
            return Err(laravel::Error::msg(format!(
                "the tag {key:?} could not be found after it was saved"
            )));
        };
        links.push(NewLink {
            article_id,
            tag_id,
            position,
        });
    }
    db::query!(
        "INSERT INTO article_tag (article_id, tag_id, position) VALUES {...links(article_id, tag_id, position)}"
    )
    .insert()
    .await?;

    Ok(())
}

struct NewTag {
    name: String,
    created_at: laravel::time::Timestamp,
    updated_at: laravel::time::Timestamp,
}

struct NewLink {
    article_id: u64,
    tag_id: u64,
    position: u64,
}

/// The names of each article's tags, unpublished ones included, in the editor's order, from one
/// query. An article with no tags has no entry. This fills the edit form, which saves what it shows,
/// so public pages use [`published_tag_names`] instead.
///
/// # Errors
///
/// Fails when the query fails.
pub async fn tag_names(article_ids: &[u64]) -> laravel::Result<HashMap<u64, Vec<String>>> {
    names_by_article(article_ids, &[Status::Draft, Status::Published]).await
}

/// [`tag_names`] without the unpublished tags, for visitors.
///
/// # Errors
///
/// Fails when the query fails.
pub async fn published_tag_names(article_ids: &[u64]) -> laravel::Result<HashMap<u64, Vec<String>>> {
    names_by_article(article_ids, &[Status::Published]).await
}

async fn names_by_article(article_ids: &[u64], statuses: &[Status]) -> laravel::Result<HashMap<u64, Vec<String>>> {
    let mut names: HashMap<u64, Vec<String>> = HashMap::new();
    if article_ids.is_empty() {
        return Ok(names);
    }

    let rows = db::query!(
        "SELECT article_tag.article_id AS article_id, tags.name AS name FROM article_tag \
         JOIN tags ON tags.id = article_tag.tag_id \
         WHERE article_tag.article_id IN ({...article_ids}) AND tags.status IN ({...statuses}) \
         ORDER BY article_tag.article_id, article_tag.position"
    )
    .select()
    .await?;
    for row in rows {
        names
            .entry(row.try_get::<u64>("article_id")?)
            .or_default()
            .push(row.try_get::<String>("name")?);
    }

    Ok(names)
}

/// Up to twenty published tag names that contain `q`, ignoring capitals, the ones on the most
/// articles first. A blank `q` suggests the most used tags. Drafts count as uses.
///
/// # Errors
///
/// Fails when the query fails.
pub async fn suggestions(q: &str) -> laravel::Result<Vec<String>> {
    let pattern = format!("%{}%", escape_like(q.trim()));
    let limit = MAX_SUGGESTIONS;
    let published = Status::Published;

    let rows = db::query!(
        "SELECT tags.name AS name FROM tags \
         LEFT JOIN article_tag ON article_tag.tag_id = tags.id \
         WHERE tags.name ILIKE {pattern} AND tags.status = {published} \
         GROUP BY tags.id \
         ORDER BY count(article_tag.tag_id) DESC, lower(tags.name), tags.id \
         LIMIT {limit}"
    )
    .select()
    .await?;

    rows.iter().map(|row| row.try_get::<String>("name")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cleaned(tags: Value) -> Value {
        let mut value = tags;
        LinkedField::<Article>::normalize(&Tags::new("Tags"), &mut value);
        value
    }

    #[test]
    fn cleaning_trims_collapses_and_drops_blanks_and_repeats() {
        assert_eq!(
            cleaned(json!([
                "  Garden ",
                "winter  frost",
                "",
                "   ",
                "GARDEN",
                "garden",
                "Winter Frost"
            ])),
            json!(["Garden", "winter frost"])
        );
    }

    #[test]
    fn cleaning_drops_null_and_leaves_other_non_text_for_the_rules() {
        assert_eq!(cleaned(json!(["a", 7, null])), json!(["a", 7]));
        assert_eq!(cleaned(json!("garden")), json!("garden"));
    }
}
