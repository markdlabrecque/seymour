use laravel::db::{self, Builder};
use laravel::model::{Model, create, model};
use laravel::time::Timestamp;
use laravel::validation::invalid;

use super::HeldEdit;
use crate::content::{ContentType, Publishable};
use crate::support::site_url;

/// A secret address at which anyone may read one draft, or one set of held edits, without signing
/// in. It always shows what is saved now, not a copy.
#[model]
pub struct PreviewLink {
    pub id: u64,
    pub entry_type: String,
    pub entry_id: u64,
    /// The held copy it previews; `None` for the entry's draft.
    pub held_edit_id: Option<u64>,
    pub token: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl PreviewLink {
    /// The links of the `M` with this key.
    pub fn of<M: Model>(entry_id: u64) -> Builder<Self> {
        Self::query()
            .filter(Self::entry_type.eq(M::META.table.to_owned()))
            .filter(Self::entry_id.eq(entry_id))
    }

    /// The link to what `entry` has unpublished: its draft, or the held edits of a live entry. The
    /// same draft or held copy always gets the same link.
    ///
    /// # Errors
    ///
    /// A validation failure on `preview` for a live entry without held edits, or the error of a
    /// failed query.
    pub async fn for_entry<M: Publishable>(entry: &M) -> laravel::Result<Self> {
        let key = *M::META.key.get(entry);
        db::transaction(async |_| {
            // Locked so that two copies at once make one link.
            let entry = <M as ContentType>::query().lock_for_update().find_or_fail(key).await?;
            let mut found = Self::of::<M>(key);
            let held_edit_id = if entry.is_published() {
                let Some(held) = HeldEdit::of::<M>(key).first().await? else {
                    let message = format!("A live {} has nothing unpublished to preview.", M::LABEL.to_lowercase());
                    invalid!(preview => message);
                };
                found = found.filter(Self::held_edit_id.eq(Some(held.id)));
                Some(held.id)
            } else {
                found = found.filter(Self::held_edit_id.is_null());
                None
            };
            if let Some(link) = found.first().await? {
                return Ok(link);
            }
            let now: Timestamp = laravel::now().into();
            create!(Self {
                entry_type: M::META.table.to_owned(),
                entry_id: key,
                held_edit_id: held_edit_id,
                token: laravel::str::random(40),
                created_at: now,
                updated_at: now,
            })
            .await
        })
        .await
    }

    /// The link's full address, built from `APP_URL`.
    #[must_use]
    pub fn url(&self) -> String {
        site_url(&format!("/preview/{}", self.token))
    }
}
