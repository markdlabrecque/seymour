use laravel::Enum;
use laravel::db;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::routing::Bound;
use serde::{Deserialize, Serialize};

use crate::content::{Publication, Publishable};
use crate::models::Page;

#[derive(Serialize)]
struct MenuItem {
    id: u64,
    title: String,
    publication: Publication,
}

#[derive(Clone, Copy, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Up,
    Down,
}

#[laravel::input]
#[validate(authenticated)]
pub struct MoveInput {
    direction: Direction,
}

/// The Menu screen: the pages shown in navigation, in order. Drafts are listed too, because they
/// take their place when published.
pub async fn index() -> laravel::Result<inertia::Page> {
    let pages: Vec<MenuItem> = Page::in_menu()
        .get()
        .await?
        .into_iter()
        .map(|page| MenuItem {
            id: page.id,
            publication: page.publication_state(),
            title: page.title,
        })
        .collect();

    Ok(inertia::render("Admin/Pages/Menu", props! { pages }))
}

/// Swaps the page with its neighbour in `direction`. A move past either end changes nothing.
pub async fn update(Bound(page): Bound<Page>, Valid(input): Valid<MoveInput>) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        // Locked by id, which no move changes, so moves can't deadlock. A move that waited here
        // then reads the order in a new statement, which sees the other move's result.
        Page::query()
            .filter(Page::show_in_nav.eq(true))
            .order_by(Page::id.asc())
            .lock_for_update()
            .get()
            .await?;
        let menu = Page::in_menu().get().await?;

        let at = menu
            .iter()
            .position(|entry| entry.id == page.id)
            .ok_or_else(|| laravel::abort(404))?;
        let neighbour = match input.direction {
            Direction::Up => at.checked_sub(1),
            Direction::Down => Some(at + 1),
        };
        let (Some(mine), Some(other)) = (menu.get(at), neighbour.and_then(|at| menu.get(at))) else {
            return Ok(());
        };

        // A bulk write, so `updated_at` stays and open edit forms see no conflict.
        let (a, pa, b, pb) = (mine.id, mine.nav_position, other.id, other.nav_position);
        db::query!("UPDATE pages SET nav_position = CASE id WHEN {a} THEN {pb} ELSE {pa} END WHERE id IN ({a}, {b})")
            .update()
            .await?;
        Ok(())
    })
    .await?;

    Ok(redirect!(index))
}
