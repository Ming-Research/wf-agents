//! A directory of the recorded talk roles in the architect's project.

use driver::Driver;
use serde_json::{Value, json};
use store::{MessageCursor, MessageFilter};
use work::talk::Who;

use super::Said;

pub(super) fn view(
    driver: &Driver,
    said: &Said<'_>,
    start: MessageCursor,
    filter: &MessageFilter,
    room: usize,
) -> String {
    let Some(project) = said.project else {
        return said.text("recipients_unavailable", &[]);
    };
    let again = |cursor: MessageCursor| {
        let mut ask = json!({"messages": 0, "after_item": cursor.item.0, "after_message": cursor.after});
        for (key, role) in [("sender", &filter.sender), ("recipient", &filter.recipient)] {
            if let Some(role) = role {
                ask[key] = Value::from(Who::name(role));
            }
        }
        for (key, time) in [("since", filter.since), ("before", filter.before)] {
            if let Some(time) = time {
                ask[key] = Value::from(time);
            }
        }
        ask.to_string().replace('`', "\\u0060")
    };
    let note = |key, cursor| said.text(key, &[("ask", &again(cursor))]);
    // Every continuation uses these same filters. Even a page without matches needs room for its next position.
    let largest = MessageCursor {
        item: store::ItemNumber(i64::MAX as u64),
        after: i64::MAX as u64,
    };
    if ["messages_next", "messages_unreadable", "messages_no_room"]
        .into_iter()
        .any(|key| note(key, largest).len() > room)
    {
        return said.text("messages_filters_too_long", &[]);
    }
    let page = match driver.message_page(project, start, filter) {
        Ok(page) => page,
        // default: the page failed as a whole; report it with its retry position without exposing store details.
        Err(_) => return note("messages_unreadable", start),
    };
    let next = |cursor| note("messages_next", cursor);
    let complete = said.text("messages_complete", &[]);
    let mut out = String::new();
    let mut last = None;
    let mut rows = page.messages.into_iter().peekable();
    while let Some(message) = rows.next() {
        let line = said.text(
            "messages_line",
            &[
                ("item", &message.cursor.item.to_string()),
                ("n", &message.cursor.after.to_string()),
                ("at", &message.at.0.to_string()),
                ("sender", message.from.name()),
                ("recipient", message.to.name()),
            ],
        );
        let tail = if rows.peek().is_some() {
            next(message.cursor)
        } else {
            // default: without another cursor the store has reached the end.
            page.next.map_or_else(|| complete.clone(), next)
        };
        if out.len() + line.len() + 1 + tail.len() > room {
            return match last {
                Some(cursor) => out + &next(cursor),
                None => note("messages_no_room", start),
            };
        }
        out.push_str(&line);
        out.push('\n');
        last = Some(message.cursor);
    }
    if let Some(cursor) = page.next {
        out.push_str(&next(cursor));
    } else if out.is_empty() {
        out = said.text("messages_empty", &[]);
    } else {
        out.push_str(&complete);
    }
    out
}
