use serde::Serialize;
use serde_json::{Map, Value};

use laravel::model::Model;
use laravel::time::Timestamp;

use super::ContentType;
use super::fields_list::Fields;
use super::publication::Publication;

/// The version of the props that admin forms read: `schemaVersion`, `fields` and `entry`.
///
/// Bump it when a change to their shape would mislead a form built for the old one, so a page
/// served by a newer server than its script can tell. A new field kind doesn't need a bump: the
/// form shows its "unknown field kind" notice for it.
pub const SCHEMA_VERSION: u32 = 1;

/// The settings a field's admin widget needs, such as a maximum length.
///
/// `KIND` names the widget that renders it. `resources/js/components/fields/schema.ts` is generated
/// from these types, so each kind's settings have one definition.
pub trait FieldConfig: Serialize {
    /// The widget the admin form renders, such as `"text"` or `"richText"`.
    const KIND: &'static str;
}

/// What the admin form needs to render one field: its widget, label and settings.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "FieldSchemaOf"))]
#[serde(rename_all = "camelCase")]
pub struct FieldSchema<C> {
    pub name: &'static str,
    /// Set from [`FieldConfig::KIND`]; the generated TypeScript narrows it per kind.
    #[cfg_attr(test, ts(skip))]
    pub kind: &'static str,
    pub label: &'static str,
    pub required: bool,
    // The value a new entry's form starts with.
    #[cfg_attr(test, ts(type = "unknown"))]
    pub initial: Value,
    pub config: C,
}

/// What the admin pages call a content type, and where its admin lives.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ContentType"))]
#[serde(rename_all = "camelCase")]
pub struct ContentTypeProps {
    pub label: &'static str,
    pub plural: &'static str,
    // Such as `/admin/articles`.
    pub admin_path: String,
    pub create_label: &'static str,
}

impl ContentTypeProps {
    #[must_use]
    pub fn of<M: ContentType>() -> Self {
        Self {
            label: M::LABEL,
            plural: M::PLURAL,
            admin_path: format!("/admin/{}", M::ADMIN_PATH),
            create_label: M::CREATE_LABEL,
        }
    }
}

/// A stored entry as the admin form edits it: its key and each field's value, by name.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "Entry", concrete(K = u64)))]
#[serde(rename_all = "camelCase")]
pub struct EntryProps<K> {
    #[cfg_attr(test, ts(type = "number"))]
    pub id: K,
    #[cfg_attr(test, ts(type = "Record<string, unknown>"))]
    pub values: Map<String, Value>,
    pub public_url: Option<String>,
    pub preview_url: Option<String>,
    pub publication: Option<Publication>,
    // The version of the entry these values are from. A save sends it back.
    #[cfg_attr(test, ts(type = "string"))]
    pub updated_at: Timestamp,
}

impl<M: ContentType> Fields<M> {
    /// Each field's schema, in form order. `entry` is the stored entry on the edit form.
    ///
    /// # Errors
    ///
    /// Fails when a field's settings or initial value can't be serialized.
    pub fn schema(&self, entry: Option<&M>) -> laravel::Result<Vec<FieldSchema<Value>>> {
        Ok(self.iter().map(|field| field.schema(entry)).collect::<Result<_, _>>()?)
    }

    /// The values the edit form starts from, keyed by field name.
    ///
    /// # Errors
    ///
    /// Fails when a field's value can't be serialized or a linked field can't load.
    pub async fn entry<'a>(&self, entry: &'a M) -> laravel::Result<EntryProps<&'a <M as Model>::Key>> {
        let mut values = Map::new();
        for field in self.iter() {
            let value = match field.load(&[entry]) {
                Some(loading) => loading.await?.into_iter().next().unwrap_or(Value::Null),
                None => field.admin_value(entry)?,
            };
            values.insert(field.name().to_owned(), value);
        }

        Ok(EntryProps {
            id: M::META.key.get(entry),
            values,
            public_url: entry.public_url(),
            preview_url: entry.preview_url(),
            publication: entry.publication(),
            updated_at: entry.updated_at(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::{env, fs};

    use serde_json::json;
    use ts_rs::{Config, TS};

    use super::*;
    use crate::content::AnyField;
    use crate::content::fields::{
        BooleanConfig, DateConfig, ImageTextConfig, MediaConfig, ReferenceConfig, RichTextConfig, SlugConfig,
        StoredTag, TagsConfig, TextConfig,
    };
    use crate::models::{Article, Page, Tag};

    const GENERATED: &str = "resources/js/components/fields/schema.ts";
    const UPDATE: &str = "UPDATE_FIELD_SCHEMA";

    /// Every field kind the admin form can render, with the settings its widget reads.
    ///
    /// A new field type adds its config here, then a widget for the kind in `registry.ts`.
    fn kinds(config: &Config) -> Vec<(&'static str, String, String)> {
        fn kind<C: FieldConfig + TS>(config: &Config) -> (&'static str, String, String) {
            (C::KIND, C::name(config), C::decl(config))
        }

        vec![
            kind::<TextConfig>(config),
            kind::<SlugConfig>(config),
            kind::<RichTextConfig>(config),
            kind::<BooleanConfig>(config),
            kind::<DateConfig>(config),
            kind::<ReferenceConfig>(config),
            kind::<MediaConfig>(config),
            kind::<ImageTextConfig>(config),
            kind::<TagsConfig>(config),
        ]
    }

    fn typescript() -> String {
        let config = Config::new();
        let kinds = kinds(&config);

        let header = format!(
            "// Generated from the Rust field types by `src/content/schema.rs`. Don't edit it by hand:\n\
             // run `{UPDATE}=1 cargo test --lib content::schema` after changing them."
        );
        let members: Vec<_> = kinds
            .iter()
            .map(|(kind, name, _)| format!("    | (FieldSchemaOf<{name}> & {{ kind: '{kind}' }})"))
            .collect();

        let mut blocks = vec![header, format!("export const FIELD_SCHEMA_VERSION = {SCHEMA_VERSION};")];
        blocks.extend(kinds.iter().map(|(_, _, decl)| format!("export {decl}")));
        blocks.push(format!("export {}", StoredTag::decl(&config)));
        blocks.push(format!("export {}", FieldSchema::<()>::decl(&config)));
        blocks.push(format!("export type FieldSchema =\n{};", members.join("\n")));
        blocks.push("export type PublicationStatus = 'draft' | 'scheduled' | 'published';".to_owned());
        blocks.push(format!("export {}", Publication::decl(&config)));
        blocks.push(format!("export {}", EntryProps::<u64>::decl(&config)));
        blocks.push(format!("export {}", ContentTypeProps::decl(&config)));
        blocks.join("\n\n") + "\n"
    }

    #[test]
    fn the_generated_typescript_is_current() -> std::io::Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(GENERATED);
        let expected = typescript();

        if env::var_os(UPDATE).is_some() {
            return fs::write(&path, expected);
        }

        let actual = fs::read_to_string(&path).unwrap_or_default();
        assert!(
            actual == expected,
            "{GENERATED} is stale; run `{UPDATE}=1 cargo test --lib content::schema`"
        );
        Ok(())
    }

    #[test]
    fn every_kind_a_content_type_uses_is_generated() {
        let generated: Vec<_> = kinds(&Config::new()).into_iter().map(|(kind, ..)| kind).collect();

        let article = Article::fields();
        let page = Page::fields();
        let tag = Tag::fields();
        let used = article
            .iter()
            .map(AnyField::kind)
            .chain(page.iter().map(AnyField::kind))
            .chain(tag.iter().map(AnyField::kind));

        for kind in used {
            assert!(
                generated.contains(&kind),
                "`{kind}` is missing from `kinds()` in src/content/schema.rs"
            );
        }
    }

    #[test]
    fn a_schema_lists_each_field_in_order() -> laravel::Result<()> {
        let schema = Article::fields().schema(None)?;

        let summary: Vec<_> = schema
            .iter()
            .map(|field| (field.name, field.kind, field.required))
            .collect();
        assert_eq!(
            summary,
            [
                ("title", "text", true),
                ("slug", "slug", true),
                ("summary", "text", false),
                ("body", "richText", true),
                ("updated_on", "date", false),
                ("related_article_id", "reference", false),
                ("image_id", "media", false),
                ("tags", "tags", false),
                ("image_texts", "imageText", false)
            ]
        );
        assert_eq!(schema[0].initial, json!(""));
        assert_eq!(schema[0].config, json!({ "maxLength": 255, "multiline": false }));
        assert_eq!(schema[2].config, json!({ "maxLength": 300, "multiline": true }));
        assert_eq!(
            schema[3].config,
            json!({
                "libraryUrl": "/admin/media",
                "linkOptionsUrls": ["/admin/articles/options", "/admin/pages/options"]
            })
        );
        Ok(())
    }
}
