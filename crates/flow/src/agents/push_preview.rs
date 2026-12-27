//! The bounded view of a test request that names pushed workflows. The saved result is still a plain report with
//! every section in order. Only headings outside the report's fenced logs decide what the view gives first.

use super::{Tool, fenced_after};
use crate::system::{Cut, fence_width, within_cut};

#[derive(Default)]
struct Preview {
    text: String,
    added: Vec<(usize, usize)>,
}

impl Preview {
    fn original(&mut self, text: &str) {
        self.text.push_str(text);
    }

    fn inserted(&mut self, text: &str) {
        let start = self.text.len();
        self.text.push_str(text);
        self.added.push((start, self.text.len()));
    }

    fn append(&mut self, part: Self) {
        let start = self.text.len();
        self.added
            .extend(part.added.into_iter().map(|(a, b)| (start + a, start + b)));
        self.text.push_str(&part.text);
    }

    fn remaining(&self, bound: usize) -> usize {
        bound.saturating_sub(self.text.len())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LogKind {
    Routine,
    FailedCheckout,
    Step,
    Unassigned,
}

struct Log<'a> {
    before: &'a str,
    fence: &'a str,
    body: &'a str,
    after: &'a str,
    kind: LogKind,
}

impl Log<'_> {
    fn framing(&self, width: usize) -> usize {
        self.before.len() + 2 * (width + 1) + self.after.len()
    }

    fn last_line_starting_with(&self, prefix: &str) -> Option<(usize, &str)> {
        let (at, _) = self
            .body
            .rmatch_indices(prefix)
            .find(|(at, _)| *at == 0 || self.body.as_bytes()[*at - 1] == b'\n')?;
        Some((at, line(&self.body[at..]).0.trim_end_matches('\n')))
    }

    /// Git may give the cause well before the runner reports the exit status.
    fn checkout_diagnostic(&self) -> Option<(usize, &str)> {
        if self.kind != LogKind::FailedCheckout {
            return None;
        }
        ["fatal:", "error:", "##[error]"]
            .into_iter()
            .find_map(|prefix| self.last_line_starting_with(prefix))
    }

    fn lead(&self) -> Option<Lead<'_>> {
        let (at, text) = self.checkout_diagnostic().or_else(|| {
            let mut at = 0;
            for line in self.body.split_inclusive('\n') {
                if !line.trim().is_empty() {
                    return Some((at, line.trim_end_matches('\n')));
                }
                at += line.len();
            }
            None
        })?;
        Some(Lead {
            text,
            end: at + text.len(),
        })
    }

    fn cut(&self, bound: usize, marker: &str) -> Cut {
        let cut = within_cut(self.body, bound, marker);
        if cut.out > 0
            && let Some((at, diagnostic)) = self.checkout_diagnostic()
            && at < self.body.len() - cut.tail
            && at + diagnostic.len() > cut.head
        {
            within_cut(&self.body[at..], bound, marker)
        } else {
            cut
        }
    }

    fn wrapped(&self, cut: Cut) -> Preview {
        let mut out = Preview::default();
        let width = fence_width(&cut.text);
        // An omitted run of backticks may let the excerpt use a smaller fence. The new delimiters count toward
        // the message bound, but they are not bytes from the saved result.
        let replacement = (width != self.fence.len()).then(|| "`".repeat(width));
        let fence = |out: &mut Preview| match &replacement {
            Some(text) => out.inserted(text),
            None => out.original(self.fence),
        };
        out.original(self.before);
        fence(&mut out);
        out.original("\n");
        let base = out.text.len();
        if let Some((start, end)) = cut.added() {
            out.added.push((base + start, base + end));
        }
        out.original(&cut.text);
        out.original("\n");
        fence(&mut out);
        out.original(self.after);
        out
    }

    /// Try the shortest fence's allowance first. If the fence grows, prefer the cut that keeps more of the start.
    fn fit(
        &self,
        bound: usize,
        output_bytes: usize,
        cut: impl Fn(usize) -> Cut,
        without_tail: impl FnOnce() -> Option<Cut>,
    ) -> Preview {
        let room = bound.saturating_sub(self.framing(3)).min(output_bytes);
        if room == 0 {
            return Preview::default();
        }
        let size = |cut: &Cut| self.framing(fence_width(&cut.text)) + cut.text.len();
        let first = cut(room);
        let first_size = size(&first);
        if first.text.len() <= room && first_size <= bound {
            return self.wrapped(first);
        }
        let room = room.saturating_sub(first_size.saturating_sub(bound));
        let shorter = (room > 0)
            .then(|| cut(room))
            .filter(|cut| cut.text.len() <= room && size(cut) <= bound);
        if let Some(prefix) = without_tail()
            && shorter.as_ref().is_none_or(|cut| prefix.head > cut.head)
        {
            return self.wrapped(prefix);
        }
        match shorter {
            Some(cut) => self.wrapped(cut),
            None => Preview::default(),
        }
    }

    /// Retain whole lines from the start when the end would need a fence that does not fit.
    fn without_tail(&self, source: &str, bound: usize, output_bytes: usize, marker: &str) -> Option<Cut> {
        let lines = source.lines().count();
        let mut width = 3;
        let mut end = 0;
        let mut kept = None;
        for (index, line) in source.split_inclusive('\n').enumerate() {
            end += line.len();
            if end == source.len() {
                break;
            }
            let head = end - 1;
            let out = source.len() - head;
            let notice = marker
                .replace("{lines}", &(lines - index - 1).to_string())
                .replace("{bytes}", &out.to_string());
            width = width.max(fence_width(line));
            let fence = width.max(fence_width(&notice));
            let body = head + 1 + notice.len();
            if body > output_bytes || self.framing(fence) + body > bound {
                break;
            }
            kept = Some((head, notice, out));
        }
        let (head, notice, out) = kept?;
        Some(Cut {
            text: format!("{}\n{notice}", &source[..head]),
            out,
            head,
            tail: 0,
        })
    }
}

struct Lead<'a> {
    text: &'a str,
    end: usize,
}

impl Lead<'_> {
    fn bytes(&self, log: &Log<'_>, output_bytes: usize) -> usize {
        log.framing(fence_width(self.text).min(output_bytes + 1)) + self.text.len().min(output_bytes)
    }

    fn extra_bytes(&self, log: &Log<'_>, output_bytes: usize) -> usize {
        (log.body.len() - (self.end - self.text.len()))
            .min(output_bytes)
            .saturating_sub(self.text.len())
    }

    /// Give following context in the same fence and the same allowance as the first line.
    fn show(&self, log: &Log<'_>, bound: usize, output_bytes: usize, marker: &str) -> Preview {
        let source = &log.body[self.end - self.text.len()..];
        let preview = log.fit(
            bound,
            output_bytes,
            |room| self.with_context(source, room, marker),
            || log.without_tail(source, bound, output_bytes, marker),
        );
        if !preview.text.is_empty() {
            return preview;
        }
        log.fit(bound, output_bytes, |room| within_cut(self.text, room, marker), || None)
    }

    fn with_context(&self, source: &str, room: usize, marker: &str) -> Cut {
        let mut cut = within_cut(source, room, marker);
        if cut.head < self.text.len() && self.text.len() <= room {
            let next = self.text.len() + 1;
            if next <= room && next <= source.len() {
                let mut rest = within_cut(&source[next..], room - next, marker);
                if rest.text.len() <= room - next {
                    rest.text.insert_str(0, &source[..next]);
                    rest.head += next;
                    cut = rest;
                } else {
                    cut = within_cut(self.text, room, marker);
                }
            } else {
                cut = within_cut(self.text, room, marker);
            }
        }
        cut
    }
}

enum Part<'a> {
    Status(&'a str),
    Text(&'a str),
    Log(Log<'a>),
}

#[derive(Default)]
struct Item<'a> {
    list: &'a str,
    head: &'a str,
    parts: Vec<Part<'a>>,
}

impl<'a> Item<'a> {
    /// The enclosing list heading, if it has not just been printed.
    fn list_after(&self, previous: &str) -> &'a str {
        if std::ptr::eq(self.list, previous) {
            ""
        } else {
            self.list
        }
    }
}

struct Group<'a> {
    head: &'a str,
    workflow: bool,
    items: Vec<Item<'a>>,
}

impl Group<'_> {
    fn first(&self) -> Option<(usize, usize, &Log<'_>, Lead<'_>)> {
        if !self.workflow {
            return None;
        }
        [LogKind::FailedCheckout, LogKind::Step, LogKind::Unassigned]
            .into_iter()
            .find_map(|want| {
                self.items.iter().enumerate().find_map(|(i, item)| {
                    item.parts.iter().enumerate().find_map(|(p, part)| match part {
                        Part::Log(log) if log.kind == want => log.lead().map(|lead| (i, p, log, lead)),
                        _ => None,
                    })
                })
            })
    }
}

/// The literal opening of a flow-defined heading. A heading beginning with a slot alone cannot identify a section.
fn begins(line: &str, heading: &str) -> bool {
    // default: the whole heading is literal when it has no slot.
    let prefix = heading.split_once('{').map_or(heading, |(prefix, _)| prefix);
    !prefix.is_empty() && line.starts_with(prefix)
}

fn line(text: &str) -> (&str, &str) {
    match text.find('\n') {
        Some(end) => text.split_at(end + 1),
        None => (text, ""),
    }
}

/// Split a generated log section without reading headings inside the fence.
fn log<'a>(text: &'a str, heading: &'a str, output: &str, kind: LogKind) -> Option<(Log<'a>, &'a str)> {
    let body_start = text.strip_prefix(heading)?.strip_prefix(output)?;
    let (fence, body, closing) = fenced_after(body_start)?;
    let (end, rest) = line(closing.strip_prefix('\n')?);
    if end.trim_end_matches('\n') != fence {
        return None;
    }
    let before = &text[..text.len() - body_start.len()];
    let after = &end[fence.len()..];
    Some((
        Log {
            before,
            fence,
            body,
            after,
            kind,
        },
        rest,
    ))
}

/// Keep the budget of short reports available to the others. Values over the common share take only that share.
fn share(wants: &[usize], budget: usize) -> usize {
    let mut wants = wants.to_vec();
    wants.sort_unstable();
    let mut room = budget;
    for (at, want) in wants.iter().enumerate() {
        let each = room / (wants.len() - at);
        if *want > each {
            return each;
        }
        room -= want;
    }
    budget
}

impl Tool {
    /// A view of a result that includes named push workflows, possibly preceded by the saved request of a datum.
    /// The spans in the second return value count inserted text separately from original bytes.
    pub fn push_preview(&self, text: &str, bound: usize) -> Option<(String, Vec<(usize, usize)>)> {
        let (words, pushed) = (self.result.as_ref()?, self.pushed.as_ref()?);
        let (output, _) = words.output.split_once("{said}")?;
        let workflow = |line: &str| {
            [&pushed.head, &pushed.no_run, &pushed.list_cut]
                .into_iter()
                .any(|head| begins(line, head))
        };
        if !text.lines().any(workflow) {
            return None;
        }
        let fast_head = words.head.replace("{which}", &words.which_fast);
        let list_titles = [
            &words.jobs_title,
            &words.tests_title,
            &words.short_title,
            &words.passed_title,
        ];
        let mut groups: Vec<Group<'_>> = Vec::new();
        let mut list = "";
        let mut rest = text;
        while !rest.is_empty() {
            let (one, next) = line(rest);
            let is_workflow = workflow(one);
            if groups.is_empty()
                || is_workflow
                || begins(one, &fast_head)
                || self.measurement.as_ref().is_some_and(|m| begins(one, &m.head))
            {
                groups.push(Group {
                    head: one,
                    workflow: is_workflow,
                    items: vec![Item::default()],
                });
                list = "";
                rest = next;
                continue;
            }
            let group = groups.last_mut().expect("the first line began a group");
            let named = |heading: &Option<String>| heading.as_ref().is_some_and(|heading| begins(one, heading));
            let kind = if group.workflow && (named(&pushed.step_header) || named(&pushed.checkout_passed)) {
                Some(LogKind::Routine)
            } else if group.workflow && named(&pushed.checkout_failed) {
                Some(LogKind::FailedCheckout)
            } else if group.workflow && begins(one, &pushed.printed) {
                Some(LogKind::Step)
            } else if group.workflow && begins(one, &pushed.unassigned) {
                Some(LogKind::Unassigned)
            } else {
                None
            };
            let parsed = match kind {
                Some(kind) => log(rest, one, output, kind),
                None => log(rest, "", output, LogKind::Unassigned),
            };
            if let Some((log, next)) = parsed {
                if log.kind != LogKind::Routine {
                    group
                        .items
                        .last_mut()
                        .expect("each group begins with an item")
                        .parts
                        .push(Part::Log(log));
                }
                rest = next;
                continue;
            }
            let plain = one.trim_end_matches('\n');
            if !group.workflow && list_titles.iter().any(|title| plain == title.as_str()) {
                list = one;
                group.items.push(Item {
                    list,
                    ..Item::default()
                });
            } else if begins(one, &words.job) {
                group.items.push(Item {
                    list,
                    head: one,
                    parts: Vec::new(),
                });
            } else {
                let item = group.items.last_mut().expect("each group begins with an item");
                let step = one.trim_end_matches('\n') == words.job_steps_title || begins(one, &words.job_step);
                let part = if step && !item.head.is_empty() {
                    Part::Status(one)
                } else {
                    Part::Text(one)
                };
                item.parts.push(part);
                if plain.is_empty() {
                    list = "";
                }
            }
            rest = next;
        }
        if !groups.iter().any(|group| group.workflow) {
            return None;
        }
        let mut in_order = Preview::default();
        for group in &groups {
            in_order.original(group.head);
            let mut previous = "";
            for item in &group.items {
                in_order.original(item.list_after(previous));
                previous = item.list;
                in_order.original(item.head);
                for part in &item.parts {
                    match part {
                        Part::Status(text) | Part::Text(text) => in_order.original(text),
                        Part::Log(log) => in_order.append(log.wrapped(log.cut(words.output_bytes, &words.output_cut))),
                    }
                }
            }
        }
        if in_order.text.len() <= bound {
            return Some((in_order.text, in_order.added));
        }

        let first: Vec<_> = groups.iter().map(Group::first).collect();
        let heads: usize = groups.iter().map(|group| group.head.len()).sum();
        if heads > bound {
            let heads: String = groups.iter().map(|group| group.head).collect();
            let cut = within_cut(&heads, bound, &words.output_cut);
            let added = cut.added().into_iter().collect();
            return Some((cut.text, added));
        }
        let wants: Vec<_> = groups
            .iter()
            .zip(&first)
            .map(|(group, first)| match first {
                Some((i, _, log, lead)) => {
                    let item = &group.items[*i];
                    item.list.len() + item.head.len() + lead.bytes(log, words.output_bytes)
                }
                None => 0,
            })
            .collect();
        let each = share(&wants, bound - heads);
        let reports = wants.iter().map(|want| (*want).min(each)).sum::<usize>();
        let mut status_room = bound - heads - reports;
        // Reserve the status lists before giving the first reports more context. Compute that extra room from the
        // actual sections, after each first line has had a share of its own.
        let statuses: usize = groups
            .iter()
            .zip(&first)
            .zip(&wants)
            .map(|((group, first), want)| {
                // A fully funded first report has already reserved its job heading, but not its step statuses.
                let funded_job = first.as_ref().filter(|_| *want <= each).map(|(i, ..)| *i);
                let mut previous = "";
                group
                    .items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| {
                        let list_bytes = item.list_after(previous).len();
                        previous = item.list;
                        let job_bytes = if funded_job == Some(i) { 0 } else { item.head.len() };
                        list_bytes
                            + job_bytes
                            + item
                                .parts
                                .iter()
                                .map(|part| match part {
                                    Part::Status(text) => text.len(),
                                    _ => 0,
                                })
                                .sum::<usize>()
                    })
                    .sum::<usize>()
            })
            .sum();
        let extras: Vec<_> = first
            .iter()
            .zip(&wants)
            .map(|(first, want)| match first {
                Some((_, _, log, lead)) if *want <= each => lead.extra_bytes(log, words.output_bytes),
                _ => 0,
            })
            .collect();
        let extra_each = share(&extras, status_room.saturating_sub(statuses));
        status_room -= extras.iter().map(|extra| (*extra).min(extra_each)).sum::<usize>();
        let mut shown = Preview::default();
        let mut summary = Vec::with_capacity(groups.len());
        for (((group, first), want), extra) in groups.iter().zip(&first).zip(wants).zip(extras) {
            shown.original(group.head);
            let mut seen = Vec::with_capacity(group.items.len());
            let mut seen_lists = Vec::new();
            let mut previous = "";
            let mut delivered = None;
            for (i, item) in group.items.iter().enumerate() {
                let list = item.list_after(previous);
                let heading = item.head.len() + list.len();
                let mut report = Preview::default();
                if let Some((first_i, p, log, lead)) = first
                    && *first_i == i
                {
                    let room =
                        (want.min(each) + extra.min(extra_each)).saturating_sub(item.head.len() + item.list.len());
                    let excerpt = lead.show(log, room, words.output_bytes, &words.output_cut);
                    if !excerpt.text.is_empty() {
                        delivered = Some((i, *p));
                        report = excerpt;
                    }
                }
                if report.text.is_empty() {
                    if item.head.is_empty() || heading > status_room {
                        seen.push(false);
                        continue;
                    }
                    status_room -= heading;
                }
                seen.push(true);
                if !list.is_empty() {
                    shown.original(list);
                    seen_lists.push(list);
                }
                previous = item.list;
                shown.original(item.head);
                for part in &item.parts {
                    if let Part::Status(status) = part
                        && status.len() <= status_room
                    {
                        shown.original(status);
                        status_room -= status.len();
                    }
                }
                shown.append(report);
            }
            summary.push((seen, seen_lists, delivered));
        }

        // Each batch of details carries its own headings. If there is no room for a heading, there is no room for
        // detail under it either. Repeated headings and fences do not count as more bytes from the saved result.
        for (group, (seen, seen_lists, delivered)) in groups.iter().zip(summary) {
            let mut detail = Preview::default();
            let mut previous = "";
            let room = shown.remaining(bound).saturating_sub(group.head.len() + 1);
            for (i, item) in group.items.iter().enumerate() {
                let mut body = Preview::default();
                let list = item.list_after(previous);
                let item_room = detail.remaining(room).saturating_sub(list.len() + item.head.len());
                for (p, part) in item.parts.iter().enumerate() {
                    match part {
                        Part::Text(text) if text.len() <= body.remaining(item_room) => body.original(text),
                        Part::Log(log) if delivered != Some((i, p)) => {
                            let bound = body.remaining(item_room);
                            body.append(log.fit(
                                bound,
                                words.output_bytes,
                                |room| log.cut(room, &words.output_cut),
                                || None,
                            ));
                        }
                        _ => (),
                    }
                }
                if !body.text.trim().is_empty() {
                    if seen_lists.iter().any(|seen| std::ptr::eq(*seen, list)) {
                        detail.inserted(list);
                    } else {
                        detail.original(list);
                    }
                    previous = item.list;
                    if seen[i] {
                        detail.inserted(item.head);
                    } else {
                        detail.original(item.head);
                    }
                    detail.append(body);
                }
            }
            if !detail.text.trim().is_empty() {
                shown.inserted("\n");
                shown.inserted(group.head);
                shown.append(detail);
            }
        }
        Some((shown.text, shown.added))
    }
}
