//! What the engine reads of a workflow of the project's own, as the file of it on main holds it: the jobs that sum up
//! the others, each of which needs every other job of the workflow, so that it is red where any of them is.
//!
//! Only what that takes is read, the jobs of `jobs` by their keys, and of each its `needs` and its `name`, written as
//! GitHub's workflow files write them: a job a key indented under `jobs`, its keys indented under it, `needs` a name, a
//! list in brackets or a list of lines each beginning with `- `. A file the engine cannot read so sums up nothing. Of
//! the schedule it reads only the cron lines under `on:` and `schedule:` ([`schedules`]), which the nightly reading
//! needs.

/// A job of a workflow: its key, its `name` as written, and the keys of the jobs it needs.
#[derive(Debug, Default, PartialEq, Eq)]
struct Job {
    key: String,
    name: Option<String>,
    needs: Vec<String>,
}

/// The names GitHub gives the jobs of the workflow that need every other job of it: a job's `name` where it gives one
/// with no expression in it, its key where it gives none; a job whose name holds an expression is none, its name being
/// known only as the run makes it.
pub(super) fn summing(text: &str) -> Vec<String> {
    let jobs = jobs(text);
    (jobs.iter())
        .filter(|job| {
            let others: Vec<&String> = (jobs.iter()).filter(|o| o.key != job.key).map(|o| &o.key).collect();
            !others.is_empty() && others.iter().all(|other| job.needs.contains(other))
        })
        .filter_map(|job| match &job.name {
            Some(name) if name.contains("${{") => None,
            Some(name) => Some(name.clone()),
            None => Some(job.key.clone()),
        })
        .collect()
}

/// The text without the byte order mark that an editor may write at the start of a file: YAML allows it there, and it
/// is no part of the first key.
fn without_bom(text: &str) -> &str {
    // default: a file that starts with no byte order mark is read as it is.
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// The jobs of the workflow, in the order it writes them.
fn jobs(text: &str) -> Vec<Job> {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let lines: Vec<&str> = (without_bom(text).lines())
        .map(uncommented)
        .filter(|line| !line.trim().is_empty())
        .collect();
    let Some(start) = lines.iter().position(|line| *line == "jobs:") else {
        return Vec::new();
    };
    let mut jobs: Vec<Job> = Vec::new();
    let (mut at_job, mut at_key) = (None, None);
    let mut in_needs = false;
    for line in &lines[start + 1..] {
        let (depth, text) = (indent(line), line.trim());
        if depth == 0 {
            break;
        }
        let job_depth = *at_job.get_or_insert(depth);
        if depth == job_depth {
            let Some(key) = text.strip_suffix(':') else {
                return Vec::new();
            };
            jobs.push(Job {
                key: key.to_string(),
                ..Job::default()
            });
            (at_key, in_needs) = (None, false);
            continue;
        }
        let Some(job) = jobs.last_mut() else {
            return Vec::new();
        };
        if depth < job_depth {
            return Vec::new();
        }
        let key_depth = *at_key.get_or_insert(depth);
        if in_needs
            && depth >= key_depth
            && let Some(item) = text.strip_prefix("- ")
        {
            job.needs.push(unquoted(item));
            continue;
        }
        in_needs = false;
        if depth != key_depth {
            continue;
        }
        if let Some(value) = text.strip_prefix("needs:") {
            let value = value.trim();
            if let Some(list) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
                job.needs = (list.split(',')).map(unquoted).filter(|n| !n.is_empty()).collect();
            } else if value.is_empty() {
                in_needs = true;
            } else {
                job.needs = vec![unquoted(value)];
            }
        } else if let Some(value) = text.strip_prefix("name:") {
            job.name = Some(unquoted(value));
        }
    }
    jobs
}

/// The cron lines of the workflow's schedule, the values of its `- cron:` list items under `schedule:` under `on:`, in
/// the order the file writes them; none where the file has no schedule. A schedule the reader does not take is an
/// error, not none: a trigger `schedule` not written as `schedule:` on a line of its own (a flow list, an inline `on`,
/// a quoted key, a space before the colon), a `schedule:` with no cron line the reader takes, or a `cron` key in the
/// schedule that is no list item. A `schedule` key anywhere else is no trigger, so it is not read.
pub(super) fn schedules(text: &str) -> Result<Vec<String>, String> {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let mut found = Vec::new();
    // The depth of the `on:` key while the reading is inside it, and the depth of its triggers, the keys under it.
    let (mut on_depth, mut trigger_depth) = (None, None);
    // The depth of the `schedule:` trigger while the reading is inside its list.
    let mut schedule_depth = None;
    // Whether a trigger has a `schedule:` key on a line of its own.
    let mut schedule_key = false;
    for (number, raw) in without_bom(text).lines().enumerate() {
        let line = uncommented(raw);
        if line.trim().is_empty() {
            continue;
        }
        let (depth, text) = (indent(line), line.trim());
        // A list under `schedule:` may sit at the depth of its key, as YAML writes it: a `- ` line there is still the
        // schedule's, and any other key at that depth ends it.
        if schedule_depth.is_some_and(|at| depth < at || (depth == at && !text.starts_with("- "))) {
            schedule_depth = None;
        }
        if on_depth.is_some_and(|at| depth <= at) {
            on_depth = None;
            trigger_depth = None;
        }
        if on_depth.is_none() {
            if depth == 0 && is_key_line(text, "on") {
                on_depth = Some(depth);
                // An inline `on` that holds a schedule is a form the reader does not take.
                if names_a_key(line, "schedule") {
                    return Err(format!(
                        "line {}: the schedule is written in a form the engine does not read: {text}",
                        number + 1
                    ));
                }
            }
            continue;
        }
        // The first key under `on:` sets the depth of the triggers; a key at any other depth is no trigger.
        let triggers_at = *trigger_depth.get_or_insert(depth);
        let trigger = depth == triggers_at;
        if trigger && names_a_key(line, "schedule") {
            if text != "schedule:" {
                return Err(format!(
                    "line {}: the schedule is written in a form the engine does not read: {text}",
                    number + 1
                ));
            }
            schedule_key = true;
        }
        if schedule_depth.is_none() {
            if trigger && text == "schedule:" {
                schedule_depth = Some(depth);
            }
            continue;
        }
        // A list item is a dash, then one or more spaces as YAML allows, then its key. A line with no dash is no item.
        let item = text
            .strip_prefix('-')
            .filter(|rest| rest.starts_with(' '))
            .map(str::trim_start);
        if let Some(value) = item.and_then(|entry| entry.strip_prefix("cron:")) {
            found.push(unquoted(value));
        } else if names_a_key(line, "cron") {
            return Err(format!(
                "line {}: a cron key the engine does not read: {text}",
                number + 1
            ));
        }
    }
    if schedule_key && found.is_empty() {
        return Err("its schedule holds no cron line the engine reads".to_string());
    }
    Ok(found)
}

/// Whether the line names `key` as a YAML key: the word, plain or in quotes, then a colon, with spaces allowed between
/// the key and its colon. A word inside another word does not count.
fn names_a_key(line: &str, key: &str) -> bool {
    line.match_indices(key).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + key.len()..].trim_start_matches(['"', '\'']).trim_start();
        !before.is_some_and(|c| c.is_alphanumeric() || c == '_') && after.starts_with(':')
    })
}

/// Whether the line begins with `key` as its key, plain or in quotes, then spaces and a colon: the line of a block key.
fn is_key_line(text: &str, key: &str) -> bool {
    // default: a line that does not begin with a quote has its key plain, so it is read as it is.
    let unquoted = text.strip_prefix(['"', '\'']).unwrap_or(text);
    let Some(rest) = unquoted.strip_prefix(key) else {
        return false;
    };
    rest.trim_start_matches(['"', '\'']).trim_start().starts_with(':')
}

/// The line without a comment at its end: what follows a `#` at its start or after a space.
fn uncommented(line: &str) -> &str {
    if line.trim_start().starts_with('#') {
        return "";
    }
    // default: a line with no comment is kept as it is.
    line.find(" #").map_or(line, |at| &line[..at]).trim_end()
}

/// A value without the quotes around it.
fn unquoted(value: &str) -> String {
    let value = value.trim();
    let quoted = |q: char| value.len() >= 2 && value.starts_with(q) && value.ends_with(q);
    if quoted('"') || quoted('\'') {
        value[1..value.len() - 1].to_string()
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::github::tests::seeded::Seeded;

    /// The cron lines of a file the reader takes: a test that names such a file calls this.
    fn read(text: &str) -> Vec<String> {
        schedules(text).expect("the reader takes this schedule")
    }

    // The project's own full workflow has one job that sums up the others, `check`, which needs every other job.
    #[test]
    fn the_projects_full_workflow_sums_up_its_jobs_in_check() {
        let ci = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.github/workflows/ci.yml"));
        assert_eq!(summing(ci), ["check"]);
    }

    // A job that needs every other job sums them up, by the name it gives or by its key, its needs written as a list in
    // brackets, a list of lines or one name; one that needs only some sums up nothing, nor one whose name holds an
    // expression, nor anything of a file with no jobs or none the engine reads.
    #[test]
    fn a_job_that_needs_every_other_job_sums_them_up() {
        let file = |summing_job: &str| {
            format!(
                "name: ci\non:\n  push:\njobs:\n  # The tests.\n  build:\n    runs-on: x\n    steps:\n      - run: make # it\n  \
                 test:\n    name: \"the tests\"\n    needs: build\n{summing_job}\n"
            )
        };
        let all = file("  sum:\n    needs: [build, 'test']\n    if: always()");
        assert_eq!(summing(&all), ["sum"]);
        let lines = file("  sum:\n    name: everything\n    needs:\n      - build\n      - test\n    runs-on: x");
        assert_eq!(summing(&lines), ["everything"]);
        let some = file("  sum:\n    needs: [build]");
        assert_eq!(summing(&some), Vec::<String>::new());
        let named = file("  sum:\n    name: sum ${{ matrix.k }}\n    needs: [build, test]");
        assert_eq!(summing(&named), Vec::<String>::new());
        assert_eq!(summing("name: ci\non: push\n"), Vec::<String>::new());
        assert_eq!(summing("jobs:\n  - a\n"), Vec::<String>::new());
        let one = "jobs:\n  only:\n    needs: []\n";
        assert_eq!(summing(one), Vec::<String>::new());
    }

    // A byte order mark at the start of a file is no part of its first key: a file that opens with `jobs:` sums up its
    // jobs.
    #[test]
    fn a_byte_order_mark_is_no_part_of_the_first_key_when_summing() {
        let file = "\u{feff}jobs:\n  a:\n    runs-on: x\n  b:\n    needs: a\n";
        assert_eq!(summing(file), ["b"]);
    }

    // The schedule of the whole rebuild is its one cron line, read as the file writes it, whatever the file's comments.
    #[test]
    fn the_whole_rebuild_schedule_is_its_cron_line() {
        let file = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../.github/workflows/whole-rebuild.yml"
        ));
        assert_eq!(read(file), ["41 16 * * *"]);
    }

    // A list under `schedule:` at the depth of its key, as YAML writes it, is read; the next key at that depth ends
    // it, and the `cron:` under that key is not read.
    #[test]
    fn a_cron_list_at_the_depth_of_its_schedule_key_is_read_and_the_next_key_ends_it() {
        let file = "on:\n  schedule:\n  - cron: '41 16 * * *'\n  - cron: '0 3 * * 1'\n  workflow_dispatch:\n    inputs:\n      cron:\n        default: x\njobs:\n  a:\n    runs-on: x\n";
        assert_eq!(read(file), ["41 16 * * *", "0 3 * * 1"]);
    }

    // The cron lines under `schedule:` under `on:` are read, in order, quoted or not; a commented one is not, and a
    // workflow with no schedule has none, nor one whose `cron:` is under another key.
    #[test]
    fn the_cron_lines_under_the_schedule_are_read_in_order() {
        let file = "name: n\non:\n  push:\n    branches: [main]\n  schedule:\n    # - cron: '1 1 * * *'\n    - cron: '41 16 * * *'  # daily\n    - cron: \"0 3 * * 1\"\n  workflow_dispatch:\n    inputs:\n      cron:\n        default: x\njobs:\n  a:\n    runs-on: x\n";
        assert_eq!(read(file), ["41 16 * * *", "0 3 * * 1"]);
        assert_eq!(
            read("name: n\non: push\njobs:\n  a:\n    runs-on: x\n"),
            Vec::<String>::new()
        );
        assert_eq!(
            read("on:\n  push:\n    cron: '1 1 * * *'\njobs:\n  a:\n    runs-on: x\n"),
            Vec::<String>::new()
        );
        // A `cron:` key under `schedule:` with no dash is no list item the reader takes, so the file is an error.
        assert!(schedules("on:\n  schedule:\n    cron: '6 6 * * *'\njobs:\n  a:\n    runs-on: x\n").is_err());
    }

    // A schedule the reader does not take is an error, not no schedule: a flow list, an inline `on`, a `schedule:` with
    // no cron line the reader takes, a `cron` key that is no list item, and a schedule key with a space before its
    // colon, quoted or not.
    #[test]
    fn a_schedule_the_reader_does_not_take_is_an_error_and_not_no_schedule() {
        let jobs = "jobs:\n  a:\n    runs-on: x\n";
        let files = [
            format!("on:\n  schedule: [{{cron: '41 16 * * *'}}]\n{jobs}"),
            format!("on: {{schedule: [{{cron: '41 16 * * *'}}]}}\n{jobs}"),
            format!("on:\n  schedule:\n{jobs}"),
            format!("on:\n  schedule:\n    - cron: '41 16 * * *'\n    cron: '6 6 * * *'\n{jobs}"),
            format!("on:\n  schedule :\n    - cron: '41 16 * * *'\n{jobs}"),
            format!("on:\n  \"schedule\" :\n    - cron: '41 16 * * *'\n{jobs}"),
        ];
        for file in files {
            let read = schedules(&file);
            assert!(read.is_err(), "{file}\nread: {read:?}");
        }
    }

    // An `on` key written with a space before its colon, or quoted, is the `on` key, as YAML has it: the schedule under
    // it is read as the plain form's is, and a file with no schedule under it has none.
    #[test]
    fn an_on_key_written_with_a_space_or_quotes_is_the_on_key() {
        let jobs = "jobs:\n  a:\n    runs-on: x\n";
        for on in ["on :", "\"on\":", "\"on\" :", "'on' :"] {
            let file = format!("{on}\n  schedule:\n    - cron: '41 16 * * *'\n{jobs}");
            assert_eq!(read(&file), ["41 16 * * *"], "{file}");
        }
        assert_eq!(read(&format!("on : push\n{jobs}")), Vec::<String>::new());
        // A top-level key that starts or ends with `on` is no `on` key, and a schedule under it is not the workflow's:
        // it is not read, with a cron line under the real `on:` or without one.
        for neighbour in ON_NEIGHBOURS {
            let decoy = format!("{neighbour}:\n  schedule:\n    - cron: '1 1 * * *'\n");
            let real = format!("on:\n  schedule:\n    - cron: '41 16 * * *'\n{jobs}");
            assert_eq!(read(&format!("{decoy}{real}")), ["41 16 * * *"], "{decoy}");
            assert_eq!(
                read(&format!("{decoy}on: push\n{jobs}")),
                Vec::<String>::new(),
                "{decoy}"
            );
        }
    }

    /// The cases the seeded property checks: a few hundred files, each with many lines and forms.
    const CASES: u64 = 1_000;

    /// A cron line's value for the generated files: its five fields as numbers, `*` or a step. The reader checks the
    /// form of a line, not its values, so these need only the form.
    fn cron_value(rng: &mut Seeded) -> String {
        let mut field = |high: u64| match rng.between(0, 2) {
            0 => "*".to_string(),
            1 => format!("*/{}", rng.between(1, high)),
            _ => rng.between(0, high).to_string(),
        };
        format!("{} {} {} {} {}", field(59), field(23), field(31), field(12), field(7))
    }

    /// The value as YAML writes it: in single quotes, in double quotes, or plain, where a plain value may not start
    /// with `*`.
    fn written(rng: &mut Seeded, value: &str) -> String {
        let plain = !value.starts_with('*');
        match rng.between(0, if plain { 2 } else { 1 }) {
            0 => format!("'{value}'"),
            1 => format!("\"{value}\""),
            _ => value.to_string(),
        }
    }

    fn spaces(depth: usize) -> String {
        " ".repeat(depth)
    }

    /// Marks the `on:` block among the top-level blocks of a generated file.
    const ON: u64 = 9;

    /// Marks a top-level block whose key starts or ends with `on` and is not `on`, among a generated file's blocks.
    const BOUNDARY: u64 = 10;

    /// The keys that start or end with `on` and are not `on`, as the reader must not take them for `on`.
    const ON_NEIGHBOURS: [&str; 6] = ["onion", "on_push", "\"onx\"", "one", "reason", "\"ton\""];

    /// The lines of a workflow file being written, with the cron lines its schedule holds, in order. A file may have
    /// decoy blocks whose cron lines are not the schedule's, and comments, blank lines and line endings wherever YAML
    /// allows them.
    struct Written<'r> {
        rng: &'r mut Seeded,
        indent: usize,
        lines: Vec<String>,
        expected: Vec<String>,
        /// The file's schedule key has no cron line under it.
        empty_schedule: bool,
        /// The file has a schedule in a form the reader does not take.
        unreadable: bool,
    }

    impl Written<'_> {
        fn chance(&mut self, one_in: u64) -> bool {
            self.rng.between(0, one_in - 1) == 0
        }

        /// Blank and comment lines at random depths, which the reader skips. A commented-out cron line is not read.
        fn noise(&mut self) {
            if self.chance(3) {
                self.lines.push(String::new());
            }
            if self.chance(4) {
                self.lines.push("   ".to_string());
            }
            let depth = self.indent * self.rng.between(0, 3) as usize;
            if self.chance(3) {
                self.lines.push(format!("{}# a note", spaces(depth)));
            }
            if self.chance(6) {
                let value = cron_value(&mut *self.rng);
                self.lines.push(format!("{}# - cron: '{value}'", spaces(depth)));
            }
        }

        /// The `schedule:` key with its list. The list sits at the key's column or under it; each item has one or three
        /// spaces after its dash, its value written one of the ways YAML allows, and sometimes a trailing comment or a
        /// second key lined up under its first. Sometimes the schedule is written in a form the reader does not take: a
        /// flow list, a key with a space before its colon or quoted, a cron key in no list item, or a flow mapping as
        /// the item. Such a schedule makes the file an error.
        fn schedule(&mut self) {
            let odd = if self.chance(8) {
                Some(self.rng.between(0, 5))
            } else {
                None
            };
            self.unreadable |= odd.is_some();
            let trailing = if self.chance(3) { "  # every night" } else { "" };
            if odd == Some(3) {
                let mut items = Vec::new();
                for _ in 0..self.rng.between(1, 2) {
                    let value = cron_value(&mut *self.rng);
                    items.push(format!("{{cron: {}}}", written(&mut *self.rng, &value)));
                }
                self.lines.push(format!(
                    "{}schedule: [{}]{trailing}",
                    spaces(self.indent),
                    items.join(", ")
                ));
                return;
            }
            let key = match odd {
                Some(0) => "schedule :",
                Some(1) => "\"schedule\":",
                Some(2) => "\"schedule\" :",
                _ => "schedule:",
            };
            self.lines.push(format!("{}{key}{trailing}", spaces(self.indent)));
            let item_depth = if self.chance(2) { self.indent } else { 2 * self.indent };
            let count = self.rng.between(0, 3);
            self.empty_schedule |= count == 0;
            for _ in 0..count {
                self.noise();
                let value = cron_value(&mut *self.rng);
                let gap = if self.chance(2) { 1 } else { 3 };
                let quoted = written(&mut *self.rng, &value);
                let comment = if self.chance(4) { "  # daily" } else { "" };
                let line = match odd {
                    Some(4) => format!("{}cron: {quoted}{comment}", spaces(item_depth + gap)),
                    Some(5) => format!("{}- {{cron: {quoted}}}", spaces(item_depth)),
                    _ => format!("{}-{}cron: {quoted}{comment}", spaces(item_depth), spaces(gap)),
                };
                self.lines.push(line);
                if self.chance(3) {
                    // A sibling key of the item's cron key: a decoy, whose name holds `schedule` or `cron` but is no
                    // such key.
                    let decoy = ["timezone", "schedule_note", "my_cron", "cron_name", "reschedule"];
                    let key = decoy[self.rng.between(0, decoy.len() as u64 - 1) as usize];
                    self.lines.push(format!("{}{key}: UTC", spaces(item_depth + 1 + gap)));
                }
                self.expected.push(value);
            }
        }

        /// A key of the `on:` block other than `schedule`, with cron lines under it that the schedule does not hold,
        /// and a key named `cron` under `inputs` that is no list item.
        fn other(&mut self, key: &str) {
            self.lines.push(format!("{}{key}:", spaces(self.indent)));
            if self.chance(2) {
                let depth = if self.chance(2) { self.indent } else { 2 * self.indent };
                let value = cron_value(&mut *self.rng);
                let quoted = written(&mut *self.rng, &value);
                self.lines.push(format!("{}- cron: {quoted}", spaces(depth)));
            }
            if key == "workflow_dispatch" {
                self.lines.push(format!("{}inputs:", spaces(2 * self.indent)));
                self.lines.push(format!("{}cron:", spaces(3 * self.indent)));
                self.lines
                    .push(format!("{}default: '1 1 * * *'", spaces(4 * self.indent)));
                // An input named `schedule` is no trigger, so it is no schedule.
                self.lines.push(format!("{}schedule:", spaces(3 * self.indent)));
                self.lines.push(format!("{}default: daily", spaces(4 * self.indent)));
            }
        }

        /// The `on:` block: its triggers in a random order, with the schedule among them or not, and a few triggers
        /// whose names hold `schedule` or `cron` but are no such key. The `on` key is written four ways, and sometimes
        /// the block is one inline line holding the schedule, a form the reader does not take.
        fn on_block(&mut self) {
            let mut keys = vec!["push", "workflow_dispatch", "pull_request"];
            for i in (1..keys.len()).rev() {
                let j = self.rng.between(0, i as u64) as usize;
                keys.swap(i, j);
            }
            keys.truncate(self.rng.between(0, 3) as usize);
            let with_schedule = !self.chance(6);
            if with_schedule {
                let at = self.rng.between(0, keys.len() as u64) as usize;
                keys.insert(at, "schedule");
                if self.chance(12) {
                    let value = cron_value(&mut *self.rng);
                    let quoted = written(&mut *self.rng, &value);
                    self.lines.push(format!("on: {{schedule: [{{cron: {quoted}}}]}}"));
                    self.unreadable = true;
                    return;
                }
            }
            for decoy in ["reschedule", "schedule_note", "my_cron", "cron_name"] {
                if self.chance(4) {
                    let at = self.rng.between(0, keys.len() as u64) as usize;
                    keys.insert(at, decoy);
                }
            }
            // The `on` key written four ways, all of them the same key.
            let heading = ["on:", "on :", "\"on\":", "\"on\" :"][self.rng.between(0, 3) as usize];
            let trailing = if self.chance(3) { "  # triggers" } else { "" };
            self.lines.push(format!("{heading}{trailing}"));
            for key in keys {
                self.noise();
                if key == "schedule" {
                    self.schedule();
                } else {
                    self.other(key);
                }
            }
        }

        /// A top-level block that is not `on:`: `env`, `jobs` or a `schedule` of its own, each holding cron lines that
        /// are not the `on:` block's schedule; or a block under a key that starts or ends with `on` (`BOUNDARY`).
        fn top_decoy(&mut self, kind: u64) {
            match kind {
                0 => {
                    self.lines.push("env:".to_string());
                    self.lines.push(format!("{}CRON: '9 9 * * *'", spaces(self.indent)));
                }
                1 => {
                    self.lines.push("jobs:".to_string());
                    self.lines.push(format!("{}a:", spaces(self.indent)));
                    self.lines.push(format!("{}steps:", spaces(2 * self.indent)));
                    self.lines
                        .push(format!("{}- cron: '2 2 * * *'", spaces(3 * self.indent)));
                    // A run script that names a schedule is text, not a key.
                    self.lines.push(format!(
                        "{}- run: echo \"schedule: none today\"",
                        spaces(3 * self.indent)
                    ));
                }
                BOUNDARY => {
                    let key = ON_NEIGHBOURS[self.rng.between(0, ON_NEIGHBOURS.len() as u64 - 1) as usize];
                    self.lines.push(format!("{key}:"));
                    self.lines.push(format!("{}schedule:", spaces(self.indent)));
                    self.lines
                        .push(format!("{}- cron: '3 3 * * *'", spaces(2 * self.indent)));
                }
                _ => {
                    self.lines.push("schedule:".to_string());
                    self.lines.push(format!("{}- cron: '7 7 * * *'", spaces(self.indent)));
                }
            }
        }
    }

    /// A workflow file as a person writes one, with the cron lines its schedule holds, in order. The file's indentation
    /// and line endings are chosen per file.
    fn written_file(rng: &mut Seeded) -> (String, Option<Vec<String>>) {
        let indent = rng.between(1, 4) as usize;
        let eol = if rng.between(0, 2) == 0 { "\r\n" } else { "\n" };
        let mut file = Written {
            rng,
            indent,
            lines: Vec::new(),
            expected: Vec::new(),
            empty_schedule: false,
            unreadable: false,
        };
        if file.chance(2) {
            file.lines.push("---".to_string());
        }
        if file.chance(2) {
            file.lines.push("# A workflow of the project.".to_string());
        }
        let mut blocks: Vec<u64> = (0..3).filter(|_| file.chance(2)).collect();
        if file.chance(4) {
            blocks.push(BOUNDARY);
        }
        let at = file.rng.between(0, blocks.len() as u64) as usize;
        blocks.insert(at, ON);
        for block in blocks {
            file.noise();
            if block == ON {
                file.on_block();
            } else {
                file.top_decoy(block);
            }
        }
        file.noise();
        // Some files begin with a byte order mark, which YAML allows and which is no part of their first line.
        let bom = file.chance(8);
        let Written {
            mut lines,
            expected,
            empty_schedule,
            unreadable,
            ..
        } = file;
        if bom && !lines.is_empty() {
            lines[0] = format!("\u{feff}{}", lines[0]);
        }
        // The file names a schedule the reader does not take when a schedule is in a form it does not read, or when its
        // schedule key has no cron line. A schedule outside `on:` is no trigger, so it is not one the reader must take.
        let unreadable = unreadable || empty_schedule;
        (lines.join(eol) + eol, (!unreadable).then_some(expected))
    }

    // schedules() reads the cron lines of the schedule as the file writes them, and no others, whatever the
    // indentation, the quotes, the comments, the blank lines and the line endings, and whether the list sits at its
    // key's column or under it. The expected lines are the generator's, fixed when each file is written. The fixed
    // examples above never put three spaces after a dash; the generator does, as YAML allows. Decoy keys whose names
    // hold `schedule` or `cron` are written among the triggers and the items, and change nothing. A file whose schedule
    // is in a form the reader does not take, or has no cron line, is an error.
    #[test]
    fn schedules_reads_the_cron_lines_of_generated_files_as_they_are_written() {
        let mut rng = Seeded::new(981);
        let (mut with_lines, mut unreadable) = (0u64, 0u64);
        for case in 0..CASES {
            let (text, expected) = written_file(&mut rng);
            with_lines += u64::from(expected.as_ref().is_some_and(|lines| !lines.is_empty()));
            match expected {
                Some(lines) => assert_eq!(schedules(&text), Ok(lines), "case {case}:\n{text}"),
                None => {
                    unreadable += 1;
                    assert!(
                        schedules(&text).is_err(),
                        "case {case} names a schedule the reader does not take:\n{text}"
                    );
                }
            }
        }
        // The generator writes both kinds in quantity: a third of the files hold a schedule the reader takes, and a
        // tenth hold one it does not. The share of readable files is lower than before the unreadable forms were added.
        assert!(
            with_lines > CASES / 3,
            "many files hold a schedule the reader takes: {with_lines} of {CASES}"
        );
        assert!(
            unreadable > CASES / 10,
            "many files hold a schedule the reader does not take: {unreadable} of {CASES}"
        );
    }
}
