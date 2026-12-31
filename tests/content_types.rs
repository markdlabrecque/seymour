use app::content::fields::{Slug, Text};
use app::content::{ContentType, Fields, State};
use app::models::{Article, Page, Tag, User};
use app::support::RichText;
use laravel::db::{self, Builder};
use laravel::model::{Column, model};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

#[laravel::test]
async fn every_content_type_matches_its_table(_app: Application) -> laravel::Result<()> {
    let mut problems = Vec::new();

    problems.extend(mismatches::<Article>().await?);
    problems.extend(mismatches::<Page>().await?);
    problems.extend(mismatches::<Tag>().await?);

    assert!(
        problems.is_empty(),
        "content types and tables disagree:\n{}",
        problems.join("\n")
    );
    Ok(())
}

// SEYM-49 ticket 7: `?status=` filters every type that publishes.
#[laravel::test]
async fn content_types_that_publish_can_be_filtered(_app: Application) -> laravel::Result<()> {
    fn check<M: ContentType>(entry: &M) {
        assert_eq!(
            M::status_is(State::Draft).is_some(),
            entry.publication().is_some(),
            "{}: `status_is` and `publication` disagree on whether it publishes",
            M::LABEL
        );
    }

    check(&Article::factory().create().await?);
    check(&Page::factory().create().await?);
    check(&Tag::factory().create().await?);
    Ok(())
}

/// A content type on the articles table that drifted from it in every way the check looks for.
#[model(table = "articles")]
pub struct Drifted {
    pub id: u64,
    pub title: Option<String>,
    pub slug: String,
    pub body: RichText,
    pub status: String,
    pub published_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ContentType for Drifted {
    const LABEL: &'static str = "Drifted";
    const PLURAL: &'static str = "Drifted";
    const ADMIN_PATH: &'static str = "drifted";
    const SYSTEM_COLUMNS: &'static [&'static str] = &["id", "slug", "published_at", "created_at", "updated_at", "gone"];

    fn fields() -> Fields<Self> {
        Fields::new()
            .add(Text::optional(Self::title, "Title"))
            .add(Slug::new(Self::slug, "Slug").unique())
            .add(Slug::new(Self::status, "Status").unique())
    }

    fn query() -> Builder<Self> {
        Self::query()
    }

    fn title_column() -> Column<Self, String> {
        Self::slug
    }

    fn title(&self) -> &str {
        self.title.as_deref().unwrap_or_default()
    }

    fn updated_at_column() -> Column<Self, Timestamp> {
        Self::updated_at
    }
}

#[laravel::test]
async fn the_table_check_reports_each_kind_of_drift(_app: Application) -> laravel::Result<()> {
    let problems = mismatches::<Drifted>().await?;

    for expected in [
        "articles.title: the column is not nullable, but the field is optional",
        "articles.status: the field is unique, but no unique index covers the column alone",
        "articles.body: the column is neither a field nor in SYSTEM_COLUMNS",
        "articles.slug: the column is both a field and in SYSTEM_COLUMNS",
        "articles.published_at: a create must set this column",
        "articles.gone: SYSTEM_COLUMNS lists a column the model doesn't have",
    ] {
        assert!(
            problems.iter().any(|problem| problem.starts_with(expected)),
            "missing {expected:?} in {problems:#?}"
        );
    }
    assert_eq!(problems.len(), 6, "{problems:#?}");
    Ok(())
}

// Issue #68: a new tag is saved at once, so its button must not say it saves a draft.
#[laravel::test]
async fn each_new_form_names_what_its_save_does(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for (url, label) in [
        ("/admin/articles/create", "Save draft"),
        ("/admin/pages/create", "Save draft"),
        ("/admin/tags/create", "Save"),
    ] {
        app.get(url)
            .acting_as(&user)
            .await
            .assert_inertia()
            .equals("contentType.createLabel", label);
    }
    Ok(())
}

/// What is wrong between `M`'s fields, its model and its table, one line per problem.
async fn mismatches<M: ContentType>() -> laravel::Result<Vec<String>> {
    let table = M::META.table;
    let connection = db::default_connection()?;
    let columns = connection.schema().columns(table).await?;
    let indexes = connection.schema().indexes(table).await?;
    let fields = M::fields();
    let mut problems = Vec::new();

    // A linked field has no column; its own tests cover its tables.
    for field in fields.iter().filter(|field| !field.is_linked()) {
        let name = field.name();
        match columns.iter().find(|column| column.name == name) {
            None => problems.push(format!("{table}.{name}: the field's column is missing from the table")),
            Some(column) if column.nullable != field.is_nullable() => problems.push(format!(
                "{table}.{name}: the column is {}, but the field is {}",
                if column.nullable { "nullable" } else { "not nullable" },
                if field.is_nullable() {
                    "optional"
                } else {
                    "not optional"
                },
            )),
            Some(_) => {}
        }

        let has_own_unique_index = indexes
            .iter()
            .any(|index| index.unique && index.columns.len() == 1 && index.columns[0] == name);
        if field.is_unique() && !has_own_unique_index {
            problems.push(format!(
                "{table}.{name}: the field is unique, but no unique index covers the column alone"
            ));
        }
    }

    for column in M::META.columns {
        let name = column.name;
        let field = fields.iter().find(|field| field.name() == name);
        let is_system = M::SYSTEM_COLUMNS.contains(&name);

        match (field, is_system) {
            (None, false) => problems.push(format!(
                "{table}.{name}: the column is neither a field nor in SYSTEM_COLUMNS, so editors can't reach it"
            )),
            (Some(_), true) => problems.push(format!(
                "{table}.{name}: the column is both a field and in SYSTEM_COLUMNS"
            )),
            (None, true) if column.required => problems.push(format!(
                "{table}.{name}: a create must set this column, but the generic create only writes fields; \
                 give it a database default or make it a field"
            )),
            (Some(field), false) if column.required && !field.is_required() && field.initial().is_null() => {
                problems.push(format!(
                    "{table}.{name}: a create must set this column, but the field isn't required and its initial \
                     value is null, so leaving it out can never save"
                ));
            }
            _ => {}
        }
    }

    for name in M::SYSTEM_COLUMNS {
        if !M::META.columns.iter().any(|column| column.name == *name) {
            problems.push(format!(
                "{table}.{name}: SYSTEM_COLUMNS lists a column the model doesn't have"
            ));
        }
    }

    Ok(problems)
}
