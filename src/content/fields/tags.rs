use std::collections::{HashMap, HashSet};
use std::future::{Future, ready};

use laravel::db;
use laravel::validation::{self, InputValue, Rule, RuleError, ValidationRule};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::content::{BoxFuture, FieldConfig, FieldError, LinkedField, LinkedWrite, Status};
use crate::models::{Article, MAX_TAG_NAME_LENGTH};
use crate::support::escape_like;

/// The most tags one article may have.
pub const MAX_TAGS: usize = 10;
const MAX_SUGGESTIONS: u64 = 20;

/// The tags linked to an article, in the order the editor put them in.
///
/// The form submits a [`StoredTag`] for each tag that exists and a plain name for each one the
/// editor typed. Saving links a stored tag by its id, so a form opened before the tag was renamed
/// keeps the tag and its new name. It links a typed name to the tag of that name, ignoring
/// capitals, and creates the tags that don't exist yet, in the same transaction as the article's
/// row. The `article_tag` table holds the links, so renaming a tag renames it on every article.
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

/// A tag as the admin form holds it. The name is the one the tag had when the form loaded it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct StoredTag {
    #[cfg_attr(test, ts(type = "number"))]
    pub id: u64,
    pub name: String,
}

/// One submitted tag.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Submitted {
    Stored(StoredTag),
    Typed(String),
}

impl Submitted {
    fn name(&self) -> &str {
        match self {
            Self::Stored(tag) => &tag.name,
            Self::Typed(name) => name,
        }
    }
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
        let tags: Vec<Submitted> = serde_json::from_value(value).map_err(|_| FieldError::invalid(self.label))?;

        Ok(Box::new(TagLinks { tags }))
    }

    /// Each tag publishing would link, once, with whether visitors see it. A typed name with no tag
    /// is shown as the new, published tag publishing would create; nothing is created here.
    async fn shown(&self, value: Value) -> laravel::Result<Value> {
        let Ok(tags) = serde_json::from_value::<Vec<Submitted>>(value.clone()) else {
            return Ok(value);
        };
        if tags.is_empty() {
            return Ok(Value::Null);
        }
        let ids: Vec<u64> = tags
            .iter()
            .filter_map(|tag| match tag {
                Submitted::Stored(tag) => Some(tag.id),
                Submitted::Typed(_) => None,
            })
            .collect();
        let lowered: Vec<String> = tags.iter().map(|tag| tag.name().to_lowercase()).collect();
        let published = Status::Published;
        let mut by_id = HashMap::new();
        if !ids.is_empty() {
            let rows =
                db::query!("SELECT id, name, status = {published} AS published FROM tags WHERE id IN ({...ids})")
                    .select()
                    .await?;
            for row in rows {
                by_id.insert(row.try_get::<u64>("id")?, shown_tag(&row)?);
            }
        }
        let mut by_name = HashMap::new();
        let rows = db::query!(
            "SELECT id, lower(name) AS key, name, status = {published} AS published FROM tags \
             WHERE lower(name) IN ({...lowered})"
        )
        .select()
        .await?;
        for row in rows {
            by_name.insert(row.try_get::<String>("key")?, shown_tag(&row)?);
        }

        let mut seen = HashSet::new();
        let mut shown = Vec::new();
        for tag in &tags {
            let stored = match tag {
                Submitted::Stored(stored) => by_id.get(&stored.id),
                Submitted::Typed(_) => None,
            };
            let found = stored.or_else(|| by_name.get(&tag.name().to_lowercase()));
            let (key, entry) = match found {
                Some((id, entry)) => (Some(*id), entry.clone()),
                None => (None, json!({ "name": tag.name(), "published": true })),
            };
            if key.is_none_or(|id| seen.insert(id)) {
                shown.push(entry);
            }
        }
        Ok(Value::Array(shown))
    }

    /// A typed name isn't gone: publishing creates it.
    async fn prune(&self, value: &mut Value) -> laravel::Result<Vec<String>> {
        let tags: Vec<Submitted> = serde_json::from_value(value.clone())?;
        let stored = still_stored(&tags).await?;
        let (kept, deleted): (Vec<_>, Vec<_>) = tags.into_iter().partition(|tag| match tag {
            Submitted::Stored(tag) => stored.contains(&tag.id),
            Submitted::Typed(_) => true,
        });
        *value = serde_json::to_value(kept)?;
        Ok(deleted.iter().map(|tag| format!("tag “{}”", tag.name())).collect())
    }

    fn load(&self, entries: &[&Article]) -> impl Future<Output = laravel::Result<Vec<Value>>> + Send {
        let ids: Vec<u64> = entries.iter().map(|article| article.id).collect();

        async move {
            let mut tags = stored_tags(&ids).await?;

            Ok(ids
                .iter()
                .map(|id| json!(tags.remove(id).unwrap_or_default()))
                .collect())
        }
    }
}

/// Trims each tag and collapses the spaces inside it, then drops blanks and tags that differ from
/// an earlier one only in capitals. The first one stays. Null counts as blank. Any other value that
/// isn't a tag stays for the rules to refuse.
fn clean(tags: &mut Vec<Value>) {
    let mut seen = HashSet::new();
    tags.retain_mut(|tag| {
        // The framework turns a blank string into null before the field sees it.
        if tag.is_null() {
            return false;
        }
        let name = match tag {
            Value::Object(stored) => stored.get_mut("name"),
            typed => Some(typed),
        };
        let Some(Value::String(name)) = name else {
            return true;
        };
        *name = name.split_whitespace().collect::<Vec<_>>().join(" ");

        !name.is_empty() && seen.insert(name.to_lowercase())
    });
}

/// At most [`MAX_TAGS`] tags of at most [`MAX_TAG_NAME_LENGTH`] characters each.
struct TagList;

impl ValidationRule for TagList {
    fn validate(&self, field: &validation::Field<'_>) -> impl Future<Output = Result<(), RuleError>> + Send {
        let Some(tags) = field.value.and_then(|value| value.as_array()) else {
            return ready(Err(field.reject("The :attribute field must be a list of tags.")));
        };

        if tags.len() > MAX_TAGS {
            return ready(Err(RuleError::invalid(format!("Use at most {MAX_TAGS} tags."))));
        }
        let Some(names) = tags.iter().map(submitted_name).collect::<Option<Vec<_>>>() else {
            return ready(Err(field.reject("The :attribute field must be a list of tags.")));
        };

        ready(if names.iter().any(|name| name.chars().count() > MAX_TAG_NAME_LENGTH) {
            Err(RuleError::invalid(format!(
                "A tag may have at most {MAX_TAG_NAME_LENGTH} characters."
            )))
        } else {
            Ok(())
        })
    }
}

/// The name in a typed or a stored tag. Decoding refuses a stored one whose id doesn't fit.
fn submitted_name(tag: &InputValue) -> Option<&str> {
    match tag.as_object() {
        Some(stored) => stored.get("name")?.as_str(),
        None => tag.as_str(),
    }
}

struct TagLinks {
    tags: Vec<Submitted>,
}

impl LinkedWrite<Article> for TagLinks {
    fn save<'a>(&'a self, entry: &'a Article) -> BoxFuture<'a, laravel::Result<()>> {
        Box::pin(link_tags(entry.id, &self.tags))
    }
}

/// Replaces the article's links with `tags`, in order. A typed name with no tag, ignoring capitals,
/// gets a new tag, and so does the name of a stored tag that has been deleted. Run it inside the
/// article's transaction.
async fn link_tags(article_id: u64, tags: &[Submitted]) -> laravel::Result<()> {
    db::query!("DELETE FROM article_tag WHERE article_id = {article_id}")
        .delete()
        .await?;
    if tags.is_empty() {
        return Ok(());
    }

    let stored = still_stored(tags).await?;
    let stored_id = |tag: &Submitted| match tag {
        Submitted::Stored(tag) => stored.get(&tag.id).copied(),
        Submitted::Typed(_) => None,
    };
    let names: Vec<&str> = tags
        .iter()
        .filter(|tag| stored_id(tag).is_none())
        .map(Submitted::name)
        .collect();
    let by_name = ids_by_name(&names).await?;

    let mut linked = HashSet::new();
    let mut links = Vec::new();
    for tag in tags {
        let key = tag.name().to_lowercase();
        let Some(tag_id) = stored_id(tag).or_else(|| by_name.get(&key).copied()) else {
            return Err(laravel::Error::msg(format!(
                "the tag {key:?} could not be found after it was saved"
            )));
        };
        // A stored tag's new name may also have been typed, and an article links a tag once.
        if linked.insert(tag_id) {
            links.push(NewLink {
                article_id,
                tag_id,
                position: links.len() as u64,
            });
        }
    }
    db::query!(
        "INSERT INTO article_tag (article_id, tag_id, position) VALUES {...links(article_id, tag_id, position)}"
    )
    .insert()
    .await?;

    Ok(())
}

/// The ids of the stored tags among `tags` that haven't been deleted.
async fn still_stored(tags: &[Submitted]) -> laravel::Result<HashSet<u64>> {
    let ids: Vec<u64> = tags
        .iter()
        .filter_map(|tag| match tag {
            Submitted::Stored(tag) => Some(tag.id),
            Submitted::Typed(_) => None,
        })
        .collect();
    if ids.is_empty() {
        return Ok(HashSet::new());
    }

    db::query!("SELECT id FROM tags WHERE id IN ({...ids})")
        .select()
        .await?
        .iter()
        .map(|row| row.try_get::<u64>("id"))
        .collect()
}

/// The id of each named tag, keyed by the name in lowercase, after creating the ones that don't
/// exist yet.
async fn ids_by_name(names: &[&str]) -> laravel::Result<HashMap<String, u64>> {
    if names.is_empty() {
        return Ok(HashMap::new());
    }

    let now: laravel::time::Timestamp = laravel::now().into();
    let new_tags: Vec<_> = names
        .iter()
        .map(|name| NewTag {
            name: (*name).to_owned(),
            created_at: now,
            updated_at: now,
        })
        .collect();
    // A tag a concurrent save just created conflicts on `lower(name)` and is left as it is.
    db::query!("INSERT INTO tags (name, created_at, updated_at) VALUES {...new_tags(name, created_at, updated_at)} ON CONFLICT DO NOTHING")
        .insert()
        .await?;

    let lowered: Vec<String> = names.iter().map(|name| name.to_lowercase()).collect();
    db::query!("SELECT id, lower(name) AS key FROM tags WHERE lower(name) IN ({...lowered})")
        .select()
        .await?
        .iter()
        .map(|row| Ok((row.try_get::<String>("key")?, row.try_get::<u64>("id")?)))
        .collect()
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

/// Each article's tags, unpublished ones included, in the editor's order, from one query. An
/// article with no tags has no entry. This fills the edit form, which saves what it shows, so public
/// pages use [`published_tag_names`] instead.
///
/// # Errors
///
/// Fails when the query fails.
pub async fn stored_tags(article_ids: &[u64]) -> laravel::Result<HashMap<u64, Vec<StoredTag>>> {
    tags_by_article(article_ids, &[Status::Draft, Status::Published]).await
}

/// The names of [`stored_tags`] without the unpublished ones, for visitors.
///
/// # Errors
///
/// Fails when the query fails.
pub async fn published_tag_names(article_ids: &[u64]) -> laravel::Result<HashMap<u64, Vec<String>>> {
    let tags = tags_by_article(article_ids, &[Status::Published]).await?;

    Ok(tags
        .into_iter()
        .map(|(article, tags)| (article, tags.into_iter().map(|tag| tag.name).collect()))
        .collect())
}

/// The names visitors see among tags as [`LinkedField::shown`] lists them.
#[must_use]
pub fn published_names(shown: &Value) -> Vec<String> {
    shown
        .as_array()
        .into_iter()
        .flatten()
        .filter(|tag| tag["published"] == true)
        .filter_map(|tag| tag["name"].as_str().map(str::to_owned))
        .collect()
}

async fn tags_by_article(article_ids: &[u64], statuses: &[Status]) -> laravel::Result<HashMap<u64, Vec<StoredTag>>> {
    let mut tags: HashMap<u64, Vec<StoredTag>> = HashMap::new();
    if article_ids.is_empty() {
        return Ok(tags);
    }

    let rows = db::query!(
        "SELECT article_tag.article_id AS article_id, tags.id AS id, tags.name AS name FROM article_tag \
         JOIN tags ON tags.id = article_tag.tag_id \
         WHERE article_tag.article_id IN ({...article_ids}) AND tags.status IN ({...statuses}) \
         ORDER BY article_tag.article_id, article_tag.position"
    )
    .select()
    .await?;
    for row in rows {
        tags.entry(row.try_get::<u64>("article_id")?)
            .or_default()
            .push(stored_tag(&row)?);
    }

    Ok(tags)
}

/// A tag's id, and its name and whether visitors see it, as [`LinkedField::shown`] lists it.
fn shown_tag(row: &db::Row) -> laravel::Result<(u64, Value)> {
    let (name, published): (String, bool) = (row.try_get("name")?, row.try_get("published")?);
    Ok((row.try_get("id")?, json!({ "name": name, "published": published })))
}

fn stored_tag(row: &db::Row) -> laravel::Result<StoredTag> {
    Ok(StoredTag {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
    })
}

/// Up to twenty published tags whose name contains `q`, ignoring capitals, the ones on the most
/// articles first. A blank `q` suggests the most used tags. Drafts count as uses.
///
/// # Errors
///
/// Fails when the query fails.
pub async fn suggestions(q: &str) -> laravel::Result<Vec<StoredTag>> {
    let pattern = format!("%{}%", escape_like(q.trim()));
    let limit = MAX_SUGGESTIONS;
    let published = Status::Published;

    let rows = db::query!(
        "SELECT tags.id AS id, tags.name AS name FROM tags \
         LEFT JOIN article_tag ON article_tag.tag_id = tags.id \
         WHERE tags.name ILIKE {pattern} AND tags.status = {published} \
         GROUP BY tags.id \
         ORDER BY count(article_tag.tag_id) DESC, lower(tags.name), tags.id \
         LIMIT {limit}"
    )
    .select()
    .await?;

    rows.iter().map(stored_tag).collect()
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
