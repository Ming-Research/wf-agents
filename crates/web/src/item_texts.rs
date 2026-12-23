//! `GET /api/v1/item-texts?project=P&from=N`: the background of each item of a project that has not ended, with its
//! title and what it depends on, a page at a time in the order of the items' numbers, for a session that reads what is
//! still to be done.

use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::response::{IntoResponse, Json, Response};
use decide::{BlockId, Seq};
use driver::{Driver, Kept};
use serde::{Deserialize, Serialize};
use service::Handle;

use crate::interface::{refused, unreadable_query};

/// The most characters of titles and backgrounds one page holds, past which its items go on the next.
const PAGE_CHARS: usize = 24_000;

/// The most characters of one background a page holds; a longer one is cut.
const BACKGROUND_CHARS: usize = 4_000;

#[derive(Deserialize)]
pub(crate) struct Asked {
    project: String,
    from: Option<u64>,
}

/// One page of the items of a project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemTexts {
    pub items: Vec<ItemText>,
    /// The number of the item the next page begins with; none where this is the last.
    pub next: Option<u64>,
}

/// One item of a page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemText {
    pub item: u64,
    pub title: String,
    /// The items it depends on, in the order they are to be done.
    pub on: Vec<u64>,
    /// The latest version of its background, cut where it is long; empty where it has none.
    pub background: String,
    /// The characters of the whole background, where it was cut.
    pub cut: Option<usize>,
    /// Why its background cannot be read, where it cannot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unreadable: Option<String>,
}

pub(crate) async fn item_texts(State(handle): State<Handle>, query: Result<Query<Asked>, QueryRejection>) -> Response {
    let Query(asked) = match query {
        Ok(asked) => asked,
        Err(rejection) => return unreadable_query(&rejection),
    };
    let read = move |driver: &Driver| of(driver, &asked.project, asked.from);
    match handle.read(read).await {
        Ok(page) => Json(page).into_response(),
        Err(refusal) => refused(&refusal),
    }
}

/// The page of the project's items that have not ended, from the item of this number, or from the first.
fn of(driver: &Driver, project: &str, from: Option<u64>) -> ItemTexts {
    // default: with no item named to begin at, the page begins at the first.
    let from = from.unwrap_or(0);
    let mut going: Vec<Kept<'_>> = (driver.works())
        .filter(|listed| listed.item.project.as_deref() == Some(project))
        .filter(|listed| listed.item.number.0 >= from && listed.end.is_none())
        .filter_map(|listed| listed.kept)
        .collect();
    going.sort_by_key(|kept| kept.item.number);
    page(going.into_iter().map(|kept| item_text(&kept)))
}

fn item_text(kept: &Kept<'_>) -> ItemText {
    let block: BlockId = "background".into();
    let latest = (kept.work.contents)
        .range((block.clone(), Seq(0))..=(block.clone(), Seq(u64::MAX)))
        .next_back();
    let (background, unreadable) = match latest.map(|(_, content)| content.read()) {
        None => (String::new(), None),
        Some(Ok(text)) => (text.to_string(), None),
        Some(Err(why)) => (String::new(), Some(why.to_string())),
    };
    ItemText {
        item: kept.item.number.0,
        title: kept.item.title.clone(),
        on: kept.item.order.iter().map(|on| on.0).collect(),
        background,
        cut: None,
        unreadable,
    }
}

/// The first page of these items: each background cut at [`BACKGROUND_CHARS`], items added while the page holds no more
/// than [`PAGE_CHARS`], the first whatever it holds.
fn page(items: impl Iterator<Item = ItemText>) -> ItemTexts {
    let mut page = ItemTexts {
        items: Vec::new(),
        next: None,
    };
    let mut held = 0;
    for mut item in items {
        let chars = item.background.chars().count();
        if chars > BACKGROUND_CHARS {
            item.background = item.background.chars().take(BACKGROUND_CHARS).collect();
            item.cut = Some(chars);
        }
        held += item.title.chars().count() + item.background.chars().count();
        if held > PAGE_CHARS && !page.items.is_empty() {
            page.next = Some(item.item);
            break;
        }
        page.items.push(item);
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every item is on some page whole or cut with its length said, and no page holds more than the bound but for one
    // item.
    #[test]
    fn a_page_cuts_a_long_background_and_goes_on_at_the_item_that_does_not_fit() {
        let item = |number: u64, chars: usize| ItemText {
            item: number,
            title: "T".to_string(),
            on: Vec::new(),
            background: "é".repeat(chars),
            cut: None,
            unreadable: None,
        };
        let long = BACKGROUND_CHARS + 7;
        let held = PAGE_CHARS / (BACKGROUND_CHARS + 1);
        let numbers = 1..=(held as u64 + 3);
        let first = page(numbers.clone().map(|n| item(n, long)));
        assert_eq!(first.items.len(), held);
        assert_eq!(first.next, Some(held as u64 + 1));
        assert_eq!(first.items[0].cut, Some(long));
        assert_eq!(first.items[0].background.chars().count(), BACKGROUND_CHARS);
        let rest = page(numbers.skip(held).map(|n| item(n, 3)));
        assert_eq!(rest.items.len(), 3);
        assert_eq!(rest.next, None);
        assert_eq!(rest.items[0].cut, None);
    }
}
