//! What the engine says to every agent, whatever the flow, as it is written beside the flows, in `agents/`: what a
//! session begins with, what every agent is refused whatever its project, the rules for the agents, the engine's own
//! words, the return and its fields, the tools, the message a cell is sent as it is entered (design document
//! `data-and-context`, 14), and what the engine writes as it works: into the blocks its acts write, in the commits it
//! makes, on the pull requests of the works, and as the result of a call it ends itself. Every word an agent is sent,
//! the host is written, or the owner's cards say that is not a flow's is in these files; the code holds none of them,
//! only how they are put together. A field a file does not know is refused, a text that is empty is refused, and what
//! cannot be read is said with the path of its file. What is a project's (its files, settings, tests, workflows, heavy
//! commands and how its host checks and merges) is not beside the flows but in the project's own declaration
//! ([`Declaration`]), at the root of its repository.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::{InputKind, Listed};

mod push_preview;

/// The directory beside the flows that holds what the engine says to every agent.
pub const AGENTS_DIR: &str = "agents";

/// A project's declaration, by its path from the root of the project's repository: each project an installation names
/// declares its files, its settings, its tests, its workflows, its heavy commands and how its host checks and merges
/// there, and the works of its items are run with it. No copy of it is beside the flows.
pub const DECLARATION: &str = "wf-agents.toml";

/// The file, from the directory that holds the flows, that names the sets of rules for the agents, each by its name
/// with its file beside it. A line names those it takes.
pub const RULES_FILE: &str = "agents/rules/rules.toml";

/// The directory, in `agents/`, of what the engine's acts write into the blocks their cells write: a file to an act,
/// named by it.
pub const ACTS_DIR: &str = "acts";

/// The file, in `agents/`, of who the engine's commits are by and the words of each.
pub const COMMITS_FILE: &str = "commits.toml";

/// The file, in `agents/`, of what the texts beside the flows take from the installation: the settings of it they may
/// name, and what a tool's result says where the work's item belongs to no project the installation names.
pub const INSTALLATION_FILE: &str = "installation.toml";

/// The file, in `agents/`, of what every agent is refused whatever its project.
pub const REFUSED_FILE: &str = "refused.toml";

/// The file, in `agents/`, of the design tree's format and of the words of each fault in the forms of its files: the
/// tree's rules, the same for every project.
pub const TREE_FILE: &str = "tree.toml";

/// The slot in an entry of [`REFUSED_FILE`] that stands for the command of each agents' program the installation names
/// (`agents.programs.<name>.command`), the entry refused once for each: the only slot the file may hold, filled where
/// the refusals are made.
pub const PROGRAM_SLOT: &str = "{agents.commands}";

/// The file, in `agents/`, of what every agent may do, in words that name no program.
pub const ALLOWED_FILE: &str = "allowed.toml";

/// The file, in `agents/`, of what the place `{your_line}` in the engine's words says: what the current directory is
/// and what the line may do in it.
pub const YOUR_LINE_FILE: &str = "your_line.toml";

/// The texts the engine fills of a tool, by the tool. A tool must give the texts for the controls it declares.
/// A tool not named here has none.
pub const TOOL_TEXTS: &[(&str, &[&str])] = &[
    (
        "item_text",
        &[
            "invalid",
            "unavailable",
            "blocks",
            "block",
            "versions",
            "version",
            "body",
            "slice",
            "next",
            "none",
            "no_block",
            "no_text",
            "invalid_offset",
            "too_large",
            "owner",
            "session",
            "architect",
            "engine",
            "run",
            "unknown",
        ],
    ),
    (
        "conversation",
        &[
            "refused",
            "invalid",
            "unavailable",
            "sent",
            "page",
            "message",
            "withdrawn",
            "earlier",
            "more",
        ],
    ),
    (
        "act",
        &[
            "unreadable",
            "second",
            "made",
            "label",
            "crowded",
            "refused",
            "at",
            "whole",
            "relative",
            "not_made",
            "new_labelled",
            "new_unlabelled",
            "no_act",
            "two_acts",
            "not_taken",
            "account_is_the_owners",
            "missing",
            "not_a_value",
            "no_item",
            "bad_label",
            "label_twice",
            "level",
            "title",
            "continues",
            "not_a_root",
            "other_project",
            "on_root",
            "root_flow",
            "main_of_other",
            "main_failure_not_current",
            "held_by_engine",
            "not_on_hold",
            "bad_item_choice",
            "no_question_bound",
            "question_too_long",
            "not_at_limit",
            "limit_removed",
            "limit_removed_many",
            "go_on_off",
            "controls_off",
            "safety_hold",
            "merge_check_started",
            "hold_set_by_someone_else",
            "drawn_under",
            "not_merged",
            "answering_off",
            "owners_only",
            "no_such_add",
            "add_refused",
            "too_many",
            "detour",
            "not_main",
            "main_instead",
            "main_none",
            "orphaned",
            "no_observation",
            "take_or_delete",
            "order_place",
            "talk_to",
            "wait_not_for_owner",
            "reservation_answers_off",
            "awaits_answers_off",
            "awaits_reserved",
            "awaits_ended",
            "own_project",
            "no_architect",
            "long_tell",
            "long_notice",
            "notice_not_current",
            "notice_revision",
            "pull_of_work",
            "other_observation",
            "taken_in",
            "cancelled",
            "not_yours",
            "invalid_insert",
            "insert_with_write",
            "insert_missing",
            "insert_unreadable",
            "insert_stale",
            "insert_line",
            "pull_twice",
            "observation_twice",
            "comment",
            "pull_closed",
            "pull_merged",
            "pull_none",
            "no_pulls",
            "pull_failed",
            "pull_unknown",
        ],
    ),
    (
        "query",
        &[
            "unreadable",
            "error",
            "timeout",
            "unavailable",
            "row_too_long",
            "too_big",
            "store",
            "store_table",
            "description",
            "description_column",
            "description_column_commented",
        ],
    ),
    (
        "fork",
        &[
            "unreadable",
            "no_work",
            "answered",
            "unanswered",
            "failed_cost",
            "retried",
            "task_failed",
            "not_started",
            "empty_question",
            "missing_destination",
            "invalid_destination",
            "round_flagged",
            "session_lost",
            "pinned_account_removed",
            "other_program_session",
            "no_message",
            "preview_read_tree",
            "preview",
            "preview_held",
            "preview_held_unknown",
            "preview_cache_alive",
            "preview_cache_expired",
            "preview_cache_removed",
            "preview_cache_limit",
            "preview_cache_pinned",
            "preview_cache_unknown",
            "preview_cost",
            "preview_cost_range",
            "preview_cost_unknown",
            "last_round_under_way",
            "last_round_flagged",
            "round_unavailable",
            "round_under_way",
            "session_unavailable",
            "round_session_unreadable",
            "round_permissions_unavailable",
            "tree_project_unavailable",
            "tree_project_mismatch",
            "tree_version_unavailable",
            "tree_read_unavailable",
            "rehearsal_session",
            "rehearsal_setup",
            "rehearsal_exchange",
            "rehearsal_ended",
            "rehearsal_attached",
            "rehearsal_after_cut",
            "rehearsal_tools",
            "rehearsal_history",
            "tree_read_words",
            "tree_directory",
            "tree_read_form",
            "tree_file",
            "tree_range",
            "tree_empty",
            "tree_complete",
            "tree_cut",
            "tree_path_refused",
            "tree_size_refused",
            "tree_batch_refused",
            "tree_object_refused",
            "tree_encoding_refused",
            "tree_range_refused",
            "tree_stopped",
            "tree_stage_opening",
            "tree_stage_question",
            "tree_stage_read",
            "tree_stage_reply",
            "tree_stage_final",
            "tree_stage_evidence",
            "tree_stop_version",
            "tree_stop_tools",
            "tree_stop_tool_called",
            "tree_stop_connectors",
            "tree_stop_protocol",
            "tree_stop_receipt",
            "tree_stop_invalid_request",
            "tree_stop_invalid_answer",
            "tree_stop_limit",
            "tree_stop_repeated",
            "tree_stop_input",
            "tree_stop_stopped",
            "tree_stop_program",
            "tree_stop_evidence",
            "tree_history",
            "tree_start",
            "session_id_unavailable",
            "earlier_round_unsupported",
            "session_busy",
            "worktree_unavailable",
            "credential_unavailable",
            "engine_stopping",
            "engine_ended",
            "beginning_not_recorded",
            "given_up",
            "spawn_failed",
            "progress",
            "progress_with_cause",
            "progress_with_opening_cause",
            "plain_text",
            "missing_return",
            "unreadable_return",
            "program_error",
            "incomplete",
            "stopped",
            "stopped_as_it_began",
            "process_io",
            "output_io",
            "action_keep",
            "action_read",
            "own_files_unwritable",
            "file_directory",
            "file_question",
            "file_start_files",
            "file_stream",
            "file_calls",
            "file_answer",
            "tools_return",
            "unanswered_return",
            "no_earlier_round",
            "resend_project",
            "resend_flagged",
            "message_missing",
            "words_not_kept",
            "no_version",
            "version_unread",
            "flow_unread",
            "not_as_kept",
            "resent",
            "section_missing",
            "section_several",
            "section_twice",
            "mixed_return",
            "no_outcome",
            "omitted_block",
            "blank_block",
            "wrong_block_type",
            "unknown_cause",
            "usage_limit",
            "service_unavailable",
            "prompt_too_long",
            "offline",
            "no_model",
            "authentication_rejected",
            "flagged",
            "question_call",
            "no_question_call",
            "unknown_question_call",
            "unpriced",
            "compacted",
            "shorter",
            "read",
            "expired",
            "unknown_cache",
        ],
    ),
    (
        "look",
        &[
            "unreadable",
            "worked_out",
            "view",
            "past_count",
            "past_total",
            "refused",
            "no_view",
            "two_views",
            "not_taken",
            "from_without_part",
            "before_not_course",
            "after_without_oldest",
            "to_with_oldest",
            "no_part",
            "not_a_value",
            "no_block",
            "no_item",
            "cut",
            "past_end",
            "moment",
            "moment_ahead",
            "unknown",
            "makers_none",
            "none",
            "named",
            "other",
            "no_project",
            "owner",
            "session",
            "architect",
            "actor_unknown",
            "engine",
            "head",
            "not_own",
            "withdrawn",
            "now",
            "now_fault",
            "now_broken",
            "now_merged",
            "now_completed",
            "now_merged_outside",
            "now_cancelled",
            "why",
            "now_round",
            "now_paused",
            "now_not_begun",
            "now_on_hold",
            "now_out_of_scope",
            "now_waits",
            "also",
            "now_next",
            "now_stalled",
            "waited_call",
            "call_held",
            "call_machine",
            "call_at",
            "obstacle_limit",
            "obstacle_fault",
            "obstacle_no_runner",
            "obstacle_network",
            "waited_question",
            "waited_at_limit",
            "waited_wait",
            "waited_precondition",
            "waited_exchange",
            "waited_limit",
            "waited_calls",
            "waited_left",
            "waited_slot",
            "waited_agents",
            "waited_stopping",
            "waited_outside",
            "waited_turn",
            "waited_items",
            "waited_new",
            "waited_first",
            "waited_gathering",
            "maker_source",
            "maker_cell",
            "or",
            "waits_on_owner",
            "wait_line",
            "card",
            "datum",
            "card_empty",
            "run_by",
            "blocks",
            "block_line",
            "depends_on",
            "depended_on_by",
            "dependency",
            "main_on",
            "main_by",
            "questions",
            "question",
            "question_waits",
            "option",
            "recommends",
            "remark",
            "talk",
            "message",
            "earlier",
            "course",
            "entry",
            "course_added",
            "course_paused",
            "course_resumed",
            "course_owner_wait_withdrawn",
            "course_owner_wait_replaced",
            "course_wrote",
            "course_cancelled",
            "course_merged",
            "course_merged_outside",
            "course_reopened",
            "course_release_exchange",
            "course_let_go",
            "course_new_session",
            "course_title",
            "course_level",
            "course_depends_on",
            "course_no_longer",
            "course_main",
            "course_tagged",
            "course_untagged",
            "course_continues",
            "course_account",
            "course_no_account",
            "course_holds",
            "course_holds_not",
            "course_queue_first",
            "course_queue_first_not",
            "course_repairs_main",
            "course_repairs_main_not",
            "course_hold",
            "course_unhold",
            "course_order_first",
            "course_order_last",
            "course_order_before",
            "branch",
            "pull",
            "pull_request",
            "pull_current",
            "pull_previous",
            "pull_current_unknown",
            "no_pull",
            "files",
            "runs",
            "run",
            "run_open",
            "run_finished",
            "run_abandoned",
            "run_abandoned_why",
            "run_failed",
            "run_past",
            "cost",
            "unpriced",
            "tree_all",
            "tree_under",
            "tree_empty",
            "tree_line",
            "tree_still",
            "tree_ended",
            "tree_completed",
            "tree_progress",
            "tree_past",
            "tree_pointer",
            "tree_top",
            "folded",
            "tree_left",
            "text_head",
            "numbered_line",
            "numbered_continued",
            "numbered_offset",
            "numbered_needs_version",
            "numbered_no_room",
            "view_too_small",
            "recipients_no_position",
            "project_notice_active",
            "project_notice_none",
            "project_notice_no_project",
            "project_notice_read_alone",
            "recipients_unavailable",
            "recipients_empty",
            "recipients_latest",
            "recipients",
            "recipients_incomplete",
            "recipients_bound",
            "messages_cursor",
            "messages_time",
            "messages_unreadable",
            "messages_next",
            "messages_complete",
            "messages_empty",
            "messages_line",
            "messages_no_room",
            "messages_filters_too_long",
            "no_text",
            "no_versions",
            "not_with",
            "no_words",
            "no_project_named",
            "left",
            "recent_head",
            "recent_none",
            "recent_line",
            "recent_batch",
            "recent_member",
            "after_with_after_branch",
            "pulls_left",
            "recent_added",
            "recent_root",
            "recent_changed",
            "recent_outside",
            "recent_ended",
            "recent_cut",
            "recent_lost",
            "order_head",
            "order_none",
            "order_line",
            "order_slot",
            "order_runs",
            "order_stuck",
            "order_and_stuck",
            "order_waits",
            "order_held",
            "order_held_from",
            "order_out",
            "layer_head",
            "layer_none",
            "layer_unknown",
            "layer_root",
            "layer_line",
            "layer_ended",
            "layer_merged",
            "layer_completed",
            "layer_cancelled",
            "red",
            "slots",
            "slots_unknown",
            "search_head",
            "search_none",
            "search_own",
            "search_own_all",
            "search_other",
            "search_other_all",
            "search_line",
            "field_title",
            "field_block",
            "field_reason",
            "field_talk",
            "field_text",
            "again",
            "search_left",
            "observation",
            "observation_named",
            "observations_head",
            "newest_first",
            "oldest_first",
            "observations_none",
            "tagged",
            "observation_line",
            "reported_run",
            "reported_project",
            "text_line",
            "observations_cut",
            "observation_head",
            "taken_in",
            "not_taken_in",
            "no_observation",
            "observations_unread",
            "owner_head",
            "owner_none",
            "exact_wait_open",
            "exact_wait_gone",
            "exact_wait_unrecognized",
            "exact_wait_unknown",
            "exact_wait_no_state",
            "exact_wait_no_history",
            "exact_wait_earlier_flow",
            "exact_wait_write_origin",
            "exact_wait_write_check_limit",
            "exact_wait_no_evidence",
            "exact_wait_during_round",
            "exact_wait_cut",
            "owner_line",
            "owner_question",
            "reserved_head",
            "reserved_line",
            "reserved_none",
            "reserved_more",
            "reserved_cut",
            "reserved_bound",
            "left_bound",
            "left_alone",
            "no_own_project",
            "host_unread",
            "pulls_head",
            "pulls_unknown",
            "pulls_without",
            "pull_line",
            "pull_draft",
            "pull_by",
            "pull_no_item",
            "pull_item_ended",
            "branches_head",
            "branches_head_unknown_pulls",
            "branches_unknown",
            "branches_without",
            "branch_line",
            "main_head",
            "main_commit",
            "main_heads",
            "main_no_head",
            "main_unread",
            "main_red",
            "main_green",
            "main_not_known",
            "main_not_known_no_head",
            "failing",
            "failing_test",
            "failing_check",
            "failing_workflow",
            "failing_line",
            "failing_line_with_id",
            "failed_on",
            "failed_in_run",
            "over_limit_on",
            "over_a_limit_on",
            "came",
            "came_range",
            "came_same",
            "came_no_pass",
            "came_unknown",
            "line_not_read",
            "line_without",
            "line_unread",
            "line_lacks",
            "merge_line",
            "merge_pulls",
            "waiting",
            "waiting_work",
            "nightly",
            "nightly_none",
            "nightly_run",
            "nightly_passed",
            "nightly_failed",
            "nightly_failed_read",
            "nightly_found_unknown",
            "nightly_jobs",
            "nightly_jobs_unknown",
            "nightly_tests",
            "nightly_tests_unknown",
            "nightly_more",
            "nightly_unbuilt",
            "nightly_unbuilt_unit",
            "nightly_not_known",
            "nightly_once",
            "nightly_unread",
            "nightly_off",
            "nightly_not_due",
            "accounts_none",
            "accounts_head",
            "accounts_moves_on",
            "accounts_moves_off",
            "accounts_line",
            "accounts_in_use",
            "accounts_open",
            "accounts_closed",
            "accounts_not_limited",
            "accounts_limited",
            "accounts_limited_unknown",
            "accounts_no_usage_said",
            "accounts_usage_unknown",
            "accounts_usage",
            "accounts_window",
            "accounts_used",
            "accounts_used_unknown",
            "accounts_resets",
            "accounts_refused",
            "accounts_look_failed",
            "accounts_cannot_run",
        ],
    ),
];

/// The file, in `agents/`, of the questions the engine itself asks the owner.
pub const ASKS_FILE: &str = "asks.toml";

/// The file, in `agents/`, of what the engine writes on a work's pull request where the project's host is GitHub.
pub const PULL_REQUEST_FILE: &str = "pull_request.toml";

/// The file, in `agents/`, of what the engine says as it runs the agents' program, guards what its rounds cost and keeps
/// their sessions' prompt caches.
pub const COST_FILE: &str = "cost.toml";

/// The file, in `agents/`, of the result a halt has where the engine ends it itself.
pub const HALTS_FILE: &str = "halts.toml";

/// The places in the engine's words that the engine fills with a number as it is written: an item's as `#n`, a work's
/// as `Wn`. A text writes no `W` or `#` before one of them.
pub const NUMBER_PLACES: &[&str] = &["work", "item", "items", "last"];

/// The file, in `agents/`, of what the engine says to the owner of why a work waits on them, and why it paused a work
/// as a round of it failed. It is read with each flow, which carries it ([`crate::Compiled::waits`]), so that the
/// engine's deciding and showing read the words of the flow a work runs on.
pub const WAITS_FILE: &str = "waits.toml";

/// `agents/waits.toml`: why a work waits on the owner, and why the engine paused a work as a round of it failed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Waits {
    pub paused: PausedWords,
    /// Where what a work refused came from, said in [`PausedWords::refused`].
    pub refused_from: RefusedFrom,
    /// Why what happened cannot have happened to a work, said in [`PausedWords::refused`].
    pub refused_why: RefusedWhy,
    /// What the page and tools say of a driver hold at the decision bound or of unknown cause.
    pub fault: FaultWords,
    /// What the engine handed out for a work that the work lacks, said in [`PausedWords::stray`].
    pub stray_todo: StrayTodo,
    /// Why the work lacks it, said in [`PausedWords::stray`].
    pub stray_why: StrayWhy,
    /// What the engine adds as an observation of its own project where a work that had ended refused what happened.
    pub observed: ObservedWords,
    pub owner: OwnerWords,
    pub stalled: StalledWords,
    pub abandoned: AbandonedWords,
    pub ended: EndedWords,
}

/// Why a round that the owner or the overseer ended failed: `{who}` who ended it, `owner` or `overseer`, and `{why}`
/// the reason given.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct EndedWords {
    pub round: String,
    pub owner: String,
    pub overseer: String,
}

/// Short clauses for two driver holds whose causes have no words suitable for a current state.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct FaultWords {
    pub decision_bound: String,
    pub unknown: String,
}

/// Why the walk abandoned a run, which the page says beside the run's end.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct AbandonedWords {
    /// The run guard stopped its round twice, with no round coming back between, in a work whose flow never ends: only
    /// records from before the guard was removed hold such a run ([`decide::Abandoned::guarded`]).
    pub guarded: String,
    #[serde(default)]
    pub completion_input_changed: String,
    #[serde(default)]
    pub completion_conditions_changed: String,
    #[serde(default)]
    pub completion_merge_pending: String,
}

/// Where what a work refused came from: `{what}` of [`PausedWords::refused`]. The places each says are named in
/// `waits.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RefusedFrom {
    pub look: String,
    pub dependencies: String,
    pub slot: String,
    pub running: String,
    pub start: String,
    pub outside_write: String,
    pub round: String,
    pub call: String,
    pub fork: String,
    pub ping: String,
    pub host: String,
    pub carrier: String,
}

/// Why what happened cannot have happened to a work, one clause for each thing the work refuses: `{why}` of
/// [`PausedWords::refused`], and what the owner's page and the command line tell a person whose request the work
/// refuses.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RefusedWhy {
    pub no_such_block: String,
    pub not_theirs_person: String,
    pub not_theirs_outside: String,
    pub no_value: String,
    pub not_a_value: String,
    pub not_a_choice: String,
    pub no_such_cell: String,
    pub not_at_its_limit: String,
    pub not_at_exchange: String,
    pub cannot_release_exchange: String,
    pub no_round_under_way: String,
    pub no_such_round: String,
    pub no_such_halt: String,
    pub already_done: String,
    pub no_such_line: String,
    pub not_to_release: String,
    pub not_paused: String,
    pub has_ended_cancelled: String,
    pub has_ended_merged: String,
    #[serde(default)]
    pub has_ended_completed: String,
    pub no_such_question: String,
    pub not_the_latest: String,
    pub not_the_latest_withdrawn: String,
    pub already_answered: String,
    pub no_remark_ended: String,
    pub no_remark_empty: String,
    pub no_remark_not_reserved: String,
    pub no_remark_withdrawn: String,
    pub no_remark_not_the_latest: String,
    pub no_remark_no_latest: String,
    pub no_remark_answered: String,
    pub no_such_version: String,
    pub not_an_option: String,
    pub run_lacks: String,
    pub no_such_place: String,
    pub not_followed: String,
    pub no_such_message: String,
    pub says_nothing: String,
    pub same_role: String,
    pub no_fyi: String,
    pub read_too_far: String,
    pub not_cancelled: String,
    pub already_stopped: String,
    pub no_one_ended: String,
    pub no_one_ending: String,
    pub no_one_merge_in_doubt: String,
    pub no_one_not_ready: String,
    pub no_one_none_of_the_line: String,
    pub no_one_not_spoken_to: String,
    pub no_one_skipped: String,
    pub not_installed: String,
    pub without_end: String,
}

/// What the engine handed out for a work that the work lacks: `{todo}` of [`PausedWords::stray`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct StrayTodo {
    pub a_round: String,
    pub a_halt: String,
    pub a_withdrawing: String,
    pub a_telling: String,
    pub a_stopping: String,
    pub a_letting_go: String,
    pub a_ping: String,
}

/// Why a work lacks what the engine handed out for it: `{why}` of [`PausedWords::stray`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct StrayWhy {
    pub no_flow: String,
    pub no_cell: String,
    pub no_run: String,
    pub no_given: String,
    pub no_halt: String,
}

/// The observation the engine adds where a work that had ended or is being stopped, which takes no pause, refused what
/// happened to it, lacks what the engine handed out for it, or was not taken by the store as the engine held it: its
/// title, and its text, with `{state}` as `ended` or `stopping` says it, and `{work}`, `{what}` and `{why}` as
/// [`PausedWords::refused`] says them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct ObservedWords {
    /// What such a work is where it had ended: the place `{state}` of the words below, which follows "a work that".
    pub ended: String,
    /// What it is where a round of it is being stopped, and so it has not ended yet.
    pub stopping: String,
    pub title: String,
    pub text: String,
    /// The title of the one the engine adds where such a work lacks what the engine handed out for it.
    pub stray_title: String,
    /// Its text, with `{work}`, `{state}`, `{todo}` and `{why}` as [`PausedWords::stray`] says them.
    pub stray_text: String,
    /// The title of the one the engine adds where the store did not take such a work as the engine held it.
    pub unsaved_title: String,
    /// Its text, with `{work}`, `{state}` and `{why}` as [`PausedWords::unsaved`] says them.
    pub unsaved_text: String,
    /// The title of the one the engine adds where a work's records cannot be held as the engine started, so that the
    /// work is held at fault and nothing was paused.
    pub held_title: String,
    /// Its text, with `{work}`, `{what}` and `{why}` as [`PausedWords::refused`] says them.
    pub held_text: String,
    /// The title of the one the engine adds where a step of the runs of a fast check, or of a nightly workflow that
    /// reports its steps, became slower from a commit of main, with `{command}` and `{step}`.
    pub slower_title: String,
    /// Its text where a work this engine holds merged that commit: `{machine}`, `{command}`, `{step}`, `{unit}`, `{base}`
    /// the commit, `{work}` the work, and `{before}`, `{after}` and `{line}` in seconds.
    pub slower_text: String,
    /// Its text where none did, with the same, but `{work}`.
    pub slower_text_unowned: String,
    /// The title of the one the engine adds where a step said slower became slower still, with `{command}` and `{step}`.
    pub slower_again_title: String,
    /// Its text where a work this engine holds merged the commit, with the slots of `slower_text`, `{before}` what the
    /// step took before the earlier rise and `{line}` what it must pass to be a further one, and with `{observation}`
    /// the number of the observation that said it and `{said}` the seconds that rise comes to on this machine.
    pub slower_again_text: String,
    /// Its text where none did, with the same, but `{work}`.
    pub slower_again_text_unowned: String,
    /// The title of the one the engine adds where main holds a declaration of a project that the engine cannot use, so
    /// that it goes on with the last one it could, with `{project}`.
    pub declaration_title: String,
    /// Its text, with `{project}`, `{commit}` the commit of main the declaration was read at and `{why}` why the engine
    /// cannot use it.
    pub declaration_text: String,
    /// The title of the one the engine adds where runs waited for a runner of a machine longer than the machine's jobs
    /// usually do, with `{machine}`.
    pub queue_title: String,
    /// Its text, with `{machine}`, `{runs}` how many runs wait, `{works}` the works they are of, `{oldest_work}` and
    /// `{oldest}` the work that waited longest and for how long, `{line}` the line of the machine's history that wait is
    /// past, and `{runners}` what the engine last heard of the machine's runners, said by `load_runners` or
    /// `load_runners_unlisted`.
    pub queue_text: String,
    /// The title of the one the engine adds where measurements have held a machine, or waited for its turn, longer than
    /// the machine's earlier stretches, with `{machine}`.
    pub hold_title: String,
    /// Its text, with `{machine}`, `{held}` how long it has gone on, `{line}` the line of the earlier stretches, `{holding}`
    /// the measurements that hold the turn with the work and since when, `{waiting}` the works whose measurements wait
    /// for it, `{behind}` the works whose runs wait in the machine's gate behind them, and `{runners}` as `queue_text`
    /// says it.
    pub hold_text: String,
    /// The title of the one the engine adds where a job that is none of a measurement's began on a machine only the
    /// engine dispatches to, while the measurement held it, with `{machine}`.
    pub beside_title: String,
    /// Its text, with `{machine}`, `{holding}` the measurements that hold the turn with the work and since when, `{busy}`
    /// the runners that were busy with a job that is none of the measurement's run, and `{runners}` as `queue_text`
    /// says it.
    pub beside_text: String,
    /// The title of the one the engine adds where a step of a job of a measurement's workflow failed on a machine for
    /// several works, with `{machine}`, `{workflow}`, `{job}`, `{step}` and `{works}` how many works.
    pub fault_title: String,
    /// Its text, with the same, `{measures}` the measurements that are not run on the machine until it is taken in, and
    /// `{failed}` each failed job as `fault_failure` says it, joined by `; `.
    pub fault_text: String,
    /// The title of the one the engine adds where an update of a checkout of a project was left unfinished, with
    /// `{project}` and `{checkout}` the checkout's directory.
    pub left_update_title: String,
    /// Its text, with the same and `{why}`, what the update said it left and what to look at before taking it away.
    pub left_update_text: String,
    /// The title of the one the engine adds where the local main of a checkout of a project stayed behind through failing
    /// updates, with `{project}` and `{checkout}` the checkout's directory.
    pub behind_title: String,
    /// Its text, with the same, `{main}` the main branch's name, `{behind}` how many commits of main it is behind, `?`
    /// where that could not be counted, and `{why}` why the last update failed.
    pub behind_text: String,
    /// One failed job: `{work}` the work as `W<n>`, `{measure}`, `{commit}` the commit measured, and `{run}` GitHub's run.
    pub fault_failure: String,
    /// What the engine last heard of the machine's runners, where it listed them: `{busy}` of the `{online}` online ones
    /// were busy, `{ago}` before.
    pub load_runners: String,
    /// What it says where it has listed none, which is not that none is busy.
    pub load_runners_unlisted: String,
    /// The title of the one the engine adds where a line goes round: a session of a line whose file says
    /// `anew_at_limit`, begun anew because the session before it reached the line's limit, reached the limit too after
    /// at most one turn of work after its load; with `{line}`.
    pub looped_title: String,
    /// Its text, with `{work}`, `{line}`, `{session}` the looped session's number, `{turns}` its turns of work after its
    /// load, `{loaded}` the tokens it held once its load ended, `{limit}` the line's limit in tokens and `{system}` the
    /// bytes of the system prompt it began with.
    pub looped_text: String,
    /// What a number says where it is not known: `{loaded}` or `{system}` of a session that goes round, and the median
    /// run time of an hour of fast requests none of which has a run time.
    // A flow kept before the word had this name gives it under the old one.
    #[serde(alias = "looped_unknown")]
    pub unknown_number: String,
    /// What it says where it listed them and could not read every list: `{busy}` of the `{online}` online ones of those
    /// read were busy, `{ago}` before, each at least that many, and `{why}` the lists not read as `load_layer_repository`
    /// and `load_layer_organisation` say them.
    #[serde(rename = "load_runners_unread")]
    pub load_runners_unreadable: String,
    /// What it says where it tried to list them and could count none: `{ago}` before, and `{why}` as above.
    pub load_runners_uncounted: String,
    /// A list of the repository's runners that could not be read: `{name}` the repository and `{why}` GitHub's words.
    pub load_layer_repository: String,
    /// A list of the organisation's runners that could not be read: `{name}` the organisation and `{why}` GitHub's words.
    pub load_layer_organisation: String,
    /// The title of the one the engine adds where a machine's runners could not all be read, with `{machine}`.
    pub runners_title: String,
    /// Its text, with `{machine}` and `{why}`, the lists not read as `load_layer_repository` and `load_layer_organisation`
    /// say them, joined by `; `.
    pub runners_text: String,
    /// The title of the one the engine adds where a request of a project ran long, with `{project}` and `{machine}`.
    pub requests_request_title: String,
    /// The title of the one it adds where a project's fast requests took of a machine in an hour more than the project's
    /// own history says, with `{project}` and `{machine}`.
    pub requests_hour_title: String,
    /// The part of its text about a request past the line of the project's earlier requests: `{asking}`, `{work}`,
    /// `{ran}` how long it ran, `{queued}` how long it waited for a runner, `{line}` the line of the earlier requests'
    /// run times, `{median}` their median, `{named}` what it named, as one of the three below says it, and `{jobs}` each
    /// job as `requests_job` says it, one to a line.
    pub requests_request: String,
    /// What a request whose call named checks named: `{checks}`, and `{tests}` how many tests it named by name.
    pub requests_named: String,
    /// What a request whose call named no check named: `{tests}`.
    pub requests_named_no_check: String,
    /// What a request no call of `run_tests` asked for named: nothing; `{tests}` is how many tests its results list.
    pub requests_unasked: String,
    /// One job of a request: `{name}` and `{took}`.
    pub requests_job: String,
    /// The part about an hour past the line of the project's earlier hours: `{ago}` since when the hour began, `{took}`
    /// the time its fast jobs took of the machine in `{requests}` requests of `{works}` works, `{line}` the line of the
    /// earlier hours, and `{kind}`, which is one of the five that follow.
    pub requests_hour: String,
    /// What the hour was where the number of requests was past its own line: `{requests}`, `{requests_line}`.
    pub requests_kind_more: String,
    /// Where their median run time was past its own line: `{median}`, `{median_line}`.
    pub requests_kind_heavier: String,
    /// Where both were: all four.
    pub requests_kind_both: String,
    /// Where neither was: `{requests}` and `{median}`.
    pub requests_kind_neither: String,
    /// Where the number was not past its line and the median run time is not judged, for no request of the hour has a
    /// run time or the earlier hours are too few: `{requests}` and `{median}`. Empty in a flow kept before this
    /// sentence.
    #[serde(default)]
    pub requests_kind_unjudged: String,
    /// What opens the list of the jobs the hour's time went to.
    pub requests_jobs_title: String,
    /// One job of the hour, the jobs of a matrix counted as one: `{name}`, `{took}` their time together, `{jobs}` how
    /// many jobs they were and `{works}` of how many works.
    pub requests_hour_job: String,
    /// How many jobs are not listed, `{left}`, and what they took together, `{took}`.
    pub requests_jobs_more: String,
    /// Opens a report of a matter whose earlier report has not ended: `{observation}` the number of that one, `{level}`
    /// the value it left standing and `{why}` the reasons this one is made, each as one of the three that follow.
    pub requests_again: String,
    /// The value is past `{bound}`.
    pub requests_again_bound: String,
    /// The number of requests is newly past its line.
    pub requests_again_more: String,
    /// The median run time is newly past its line.
    pub requests_again_heavier: String,
    /// What a queue's observation says of the machine's latest hour: `{figures}`, each as `queue_cause_fast` or
    /// `queue_cause_other` says it, joined by `; `.
    pub queue_cause: String,
    /// Said where the engine's records hold nothing of the machine's latest hour.
    pub queue_cause_empty: String,
    /// The fast jobs of a project in the hour: `{project}`, `{took}`, `{requests}`, `{median}`, and the three states
    /// `{took_state}`, `{requests_state}` and `{median_state}`, each as a `queue_state` says it.
    pub queue_cause_fast: String,
    /// What else held the machine: `{what}`, as `queue_what_full` or `queue_what_held` says it, `{took}` and
    /// `{took_state}`.
    pub queue_cause_other: String,
    pub queue_what_full: String,
    pub queue_what_held: String,
    /// A figure past the line of its own earlier hours: `{line}`.
    pub queue_state_past: String,
    /// A figure within it.
    pub queue_state_within: String,
    /// A figure whose history is too short to judge by.
    pub queue_state_young: String,
}

/// Why a stalled work rests, made of these in one sentence: what it waits for and which cells could make it hold, then
/// why each of them does not run.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct StalledWords {
    /// The cell it stands at waits for `{keys}`, which `{writers}` can make hold.
    pub waits: String,
    /// It stands at its last cell, which nothing new runs, and `{writers}` can write what runs it.
    pub last: String,
    /// The cells that write what it waits for, `{cells}`.
    pub only: String,
    /// No cell writes what it waits for.
    pub none: String,
    /// `{cell}` does not run, as `{why}` says.
    pub unrun: String,
    /// It is skipped, its `when` keys `{keys}` not holding.
    pub skipped: String,
    /// Nothing new runs it.
    pub nothing_new: String,
    /// The cell the work stands at holds it.
    pub held: String,
    /// A key or a cell, `{name}`.
    pub name: String,
    pub and: String,
    pub or: String,
    pub then: String,
}

/// Why the engine paused a work, each but the cache misses' with `{why}`, what carried the round out, or the act that
/// lets go of what the work held, said.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct PausedWords {
    /// The prompt is too long for the model.
    pub too_long: String,
    /// The round failed in passing `{failed}` times in a row.
    pub passing: String,
    /// The round failed `{failed}` times in a row for a cause outside every work.
    pub outside: String,
    /// Letting go of what an ended work held failed.
    pub let_go: String,
    /// The round failed, for a cause no other of these says: `{why}` it.
    pub failed: String,
    /// The service's safety check flagged the round: `{why}` what the service said and `{message}` what the round's
    /// message was made of.
    pub flagged: String,
    /// The service has no model the level a round runs on names: `{model}`, `{level}`, `{work}` the work whose round
    /// found it, `{why}` what the service said.
    pub no_model: String,
    /// The round's first call read `{read}` tokens from the prompt cache of the `{held}` tokens its session held, and
    /// nothing that comes before the session's messages differs from the call before: a fault of wf-agents.
    pub cache_miss_fault: String,
    /// The same, where the work's records do not say why.
    pub cache_miss_unknown: String,
    /// What joins two reasons the engine pauses a work for, or a reason and why its round failed, where one round gave
    /// both.
    pub between: String,
    /// The files a testing round changed outside the tests could not be put back: `{files}` their paths, `{why}` the
    /// cause. Empty in a flow kept before this sentence, where `failed` says it.
    #[serde(default)]
    pub restore_unmade: String,
    /// The same, where the files could not be looked for.
    #[serde(default)]
    pub restore_unlooked: String,
    /// What happened to the work cannot have happened to it: `{what}` what was refused it and from where, `{why}` the
    /// cause.
    pub refused: String,
    /// The store did not take the work as the engine held it, and nothing of it was saved: `{why}`.
    pub unsaved: String,
    /// The engine handed out `{todo}` for the work, which the work lacks: `{why}`.
    pub stray: String,
}

/// Why a work waits on the owner, a sentence for each thing it waits for; a question is said by what it asks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct OwnerWords {
    pub limit: String,
    pub exchange: String,
    pub calls: String,
    /// `calls` where the line of `{samples}` rows of the cell's own gave the limit.
    pub calls_own: String,
    /// `calls` where the line of `{samples}` rows of every cell of the flow gave it.
    pub calls_flow: String,
    /// The cell's last `{runs}` returns in a row asked for no call and each left `{blocks}` undealt with at the same
    /// version, with nothing new coming to it.
    pub left: String,
    pub returns: String,
    pub wait_due_answer: String,
    pub wait_due_explanation: String,
    pub wait_due_unknown: String,
    pub made: String,
    pub ruling: String,
    /// A block the owner may write, `{block}`, of which a new version would run the last cell `{cell}`, which nothing new
    /// runs.
    pub new_version: String,
    pub paused: String,
    pub no_reason: String,
    pub agents: String,
    /// The `{why}` of `agents` where the account `{account}` it was found under is named.
    pub met_under: String,
    /// What the owner does where the agents' command line cannot run, outside the page.
    pub mend: String,
}

/// The field of a return that holds the blocks a cell writes, each under its name, in its own shape. The form of a
/// line lists the blocks of the line's cells there; the cell is told its own with its task, and the engine sends back
/// a block that is not among them.
pub const OUTPUTS: &str = "outputs";

/// All of it, read from the directory that holds the flows.
#[derive(Clone, Debug)]
pub struct Agents {
    /// The directory read, which holds the flows.
    pub root: PathBuf,
    pub session: Session,
    /// The text of each file of the engine's own words that the session names, by its name in `agents/`.
    pub words: BTreeMap<String, String>,
    pub your_line: YourLine,
    /// What the texts take from the installation: `agents/installation.toml`.
    pub installation: Installation,
    /// What every agent is refused whatever its project: [`REFUSED_FILE`].
    pub refused: Refused,
    /// What every agent may do, in words that name no program: [`ALLOWED_FILE`].
    pub allowed: Allowed,
    /// The sets of rules for the agents, by name, as `agents/rules/rules.toml` names them, each with its text.
    pub rules: BTreeMap<String, RuleSet>,
    pub returns: Return,
    /// What a round is told of a return sent back: `agents/return/sent_back.toml`.
    pub sent_back: SentBack,
    /// Each field of a return that is the engine's, by name: `agents/return/fields/<name>.toml`.
    pub fields: BTreeMap<String, Field>,
    /// Each tool of the engine's, by name: `agents/tools/<name>.toml`.
    pub tools: BTreeMap<String, Tool>,
    pub message: Message,
    pub given: Given,
    /// What a round is told of the results of the calls it is given: `agents/message/results.toml`.
    pub results: Results,
    pub acts: Acts,
    pub commits: Commits,
    /// What the engine itself asks the owner: `agents/asks.toml`.
    pub asks: Asks,
    /// What the engine says as it guards what rounds cost and keeps their sessions' caches: `agents/cost.toml`.
    pub cost: Cost,
    /// What the engine writes on a work's pull request: [`PULL_REQUEST_FILE`].
    pub pull_request: PullRequest,
    /// The result a halt has where the engine ends it itself: [`HALTS_FILE`].
    pub halts: Halts,
}

/// [`PULL_REQUEST_FILE`]: what the engine writes on a work's pull request where the project's host is GitHub.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PullRequest {
    /// What opens the body where the work wrote of itself: `{about}` that, in a block of plain text.
    pub about: String,
    /// The rest of the body: `{work}` the work's number.
    pub body: String,
    /// What follows, on a line of its own, what the work wrote of itself where it is cut.
    pub cut: String,
    /// The title of the commit the merge makes: `{name}` the name of the work's merge, `{number}` the pull request's
    /// number on the host.
    pub merged: String,
    /// The comment it is closed with, where its work ended without merging.
    pub closed: String,
    /// The comment it is closed with where it still reads open once its work's merge landed on main, which the engine
    /// pushes itself: `{commit}` the commit that landed.
    pub landed: String,
    /// The comment the pull request an item continued is closed with, once the work's own is open: `{url}` the address
    /// of the work's own.
    pub superseded: String,
    pub withheld: Withheld,
}

/// What stands, in what is published, in place of each path of this machine.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Withheld {
    pub data: String,
    pub repository: String,
    pub home: String,
}

/// [`HALTS_FILE`]: the result a halt has where the engine ends it itself, kept as its result in the work's records.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Halts {
    /// Of a halt withdrawn as its run was abandoned, before it had its result.
    pub withdrawn: String,
    /// Of the engine's wait before a round that failed in passing is tried again, once its time has come.
    pub waited: String,
    /// What a call of a tool the engine does not have is answered: `{name}`, `{tools}`.
    pub no_such_tool: String,
}

/// `agents/cost.toml`: what the engine says as it runs the agents' program and keeps its sessions' prompt caches.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Cost {
    pub program: ProgramWords,
    pub check: CheckWords,
    pub ping: PingWords,
    pub fork: ForkWords,
    pub work: WorkWords,
}

/// Why a run of the agents' program failed where it ended with no result to read: a round's, a ping's or the check of
/// the outside's.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct ProgramWords {
    /// It exited with a code.
    pub exited: String,
    /// A signal ended it.
    pub signal: String,
    /// It ran as the process of the engine that ran it ended, and what it printed until then holds no result.
    pub cut_off: String,
    /// The engine stopped it, its stream having said it would not end by itself: `{said}` the line that said so.
    pub stopped: String,
    /// Its stream holds no result.
    pub no_stream_result: String,
    /// Its result cannot be read: `{why}` what the reading said.
    pub unreadable_result: String,
    /// Its result holds no structured return.
    pub no_return: String,
    /// Its result is an error of a kind it names: `{subtype}` that kind, `{said}` what it said.
    pub error_kind: String,
    /// Its result is an error that names no kind: `{said}` what it said.
    pub error: String,
    /// Why there is no return where its last attempt at one is no JSON: `{reason}` why there is none, as a sentence,
    /// `{error}` what is wrong with the attempt, `{refused}` what `refused` makes of what the program said of it.
    pub last_attempt: String,
    /// Where the program said why it refused the attempt: `{said}` what it said.
    pub refused: String,
    /// The result is longer than is read of one: `{long}` its length in bytes, `{most}` what is read.
    pub too_long: String,
    /// The last lines of the stream are longer than is read: `{most}` what is read.
    pub lines_too_long: String,
    /// What the stream holds is no result: `{why}` what the reading said.
    pub not_a_result: String,
    /// The program said it failed and gave no reason.
    pub no_reason: String,
    /// A try ran with an agents' program this build of the engine does not register, so that none of those it
    /// registers reads what the try printed: `{program}` the program's name.
    pub unregistered: String,
}

/// What the engine's check of the outside of the agents' rounds found down, where it says it itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct CheckWords {
    /// No account is in use, which the check is taken under: nothing is run.
    pub no_account: String,
    /// The network does not reach the agents' service.
    pub offline: String,
    /// What the check asks the agents' service, which it answers: the whole request.
    pub request: String,
}

/// What a keep-warm ping sends, and why one failed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct PingWords {
    /// The whole message it sends.
    pub message: String,
    pub under_way: String,
    pub no_round: String,
    pub no_system: String,
    pub stopped: String,
}

/// The opening and answer location for a fork of a round's session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct ForkWords {
    /// The whole opening message, sent only by a program that sends it separately from the question.
    pub first: String,
    /// What follows its question: `{block}` the block of its return the answer is written in.
    pub into: String,
    /// What follows that where the fork can have no tool run.
    // default: the words of a round's flow version kept before it was given hold none, and no question is sent by them.
    #[serde(default)]
    pub no_tools: String,
}

/// Why the engine paused a work for its spending.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct WorkWords {
    /// What it has spent is over the budget the settings give.
    pub budget: String,
    /// What some of what it has spent cost is not known.
    pub unpriced: String,
    /// That the round failed too, where the work is paused for its budget as well: `{why}` its cause.
    pub failed: String,
}

impl Agents {
    /// The reminders of the tools the cell can ask for. A flow that gave none adds nothing after compaction.
    pub fn after_compaction(&self, tools: &[String]) -> String {
        tools
            .iter()
            .filter_map(|name| self.tools.get(name)?.after_compaction.as_deref())
            .flat_map(str::split_whitespace)
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The path of a file of these, from the directory that holds the flows, with that directory's name before it, as
    /// a part names the file it comes from.
    pub fn source(&self, path: &str) -> String {
        // default: a root with no UTF-8 file name gives an empty prefix, which only labels a file in a message.
        let root = self.root.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        format!("{root}/{path}")
    }

    /// The names of the tools whose files say a request of them that is new to its cell's row of calls is progress
    /// ([`Tool::new_request_is_progress`]).
    pub fn progress_tools(&self) -> BTreeSet<String> {
        (self.tools.iter())
            .filter(|(_, tool)| tool.new_request_is_progress)
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// The names of the tools whose files say their results are not kept ([`Tool::kept`]).
    pub fn results_not_kept(&self) -> BTreeSet<String> {
        (self.tools.iter())
            .filter(|(_, tool)| !tool.kept)
            .map(|(name, _)| name.clone())
            .collect()
    }
}

/// `wf-agents.toml` at the root of a project's repository: what is the project's: where its design tree is, its files
/// the engine gives every agent, its settings the words sent to the agents may name, its tests, its workflows, its heavy commands,
/// which no agent runs, the variables its toolchain reads, which every agent's command line is given, and what its host
/// needs to check and merge: the command that checks it where its repository is the host, and how its pull requests
/// are merged where GitHub is.
#[derive(Clone, Debug, Deserialize)]
pub struct Declaration {
    /// The directory of the project's checkout that holds its design tree, from the root of the checkout.
    pub tree: String,
    /// The project's files, by the name a part of a session gives them.
    pub files: BTreeMap<String, ProjectFile>,
    /// The project's settings, which the words sent to the agents name as `project.<name>`.
    #[serde(default)]
    pub project: BTreeMap<String, String>,
    /// Where the project's tests are, and what its tests expect.
    pub tests: Option<Tests>,
    /// The project's workflows, which the engine runs tests, checks and measurements through.
    pub ci: Option<Ci>,
    /// How the project is checked where its own repository is the host: needed there, and read nowhere else.
    pub local: Option<Local>,
    /// How its pull requests are merged where GitHub is the host, needed there, and how many of its works are checked and
    /// merged together whatever its host is: one where it is left out.
    pub pull_request: Option<Merging>,
    /// The paths the project protects; none where it protects none.
    #[serde(default)]
    pub protected: Protected,
    /// The project's heavy commands, which no agent runs. A declaration names them, none where its project has none,
    /// so that one that leaves them out is refused rather than taken to refuse nothing.
    pub heavy: Heavy,
    /// The variables, by name, that every agent's command line of the project's works is given after the engine's own:
    /// what the project's toolchain reads, so that a command an agent may run reaches no further than its worktree. A
    /// declaration names them, none where its project needs none, as it names its heavy commands, so that one that
    /// leaves them out is refused rather than taken to need none.
    pub environment: BTreeMap<String, String>,
    /// The commands that bring the project's lock files up to date, each with the files it may change, which the
    /// engine runs for an agent that asks for it (`lock` of a request of `run_tests`). None where the project has no
    /// lock file.
    #[serde(default)]
    pub lock: Vec<Lock>,
}

/// An entry of `[[lock]]` of the declaration: a command that brings lock files up to date, and the files it may change.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Lock {
    /// A shell command, run on a checkout of the work's head by the engine, which writes the lock files without
    /// building anything.
    pub command: String,
    /// The files the command may change, from the root of the checkout: the engine commits these and no other.
    pub files: Vec<String>,
}

impl Lock {
    /// What is wrong with the entry numbered `n` from one, each in words with its key: a command that names none, no
    /// file, and a file that is no path inside the checkout.
    fn faults(&self, n: usize) -> Vec<String> {
        let mut faults = Vec::new();
        if self.command.trim().is_empty() {
            faults.push(format!("lock[{n}].command: names a command"));
        }
        if self.files.is_empty() {
            faults.push(format!("lock[{n}].files: names a file"));
        }
        for file in &self.files {
            let inside = !file.trim().is_empty()
                && !file.starts_with('/')
                && !file.contains('\0')
                && !file.split('/').any(|part| part == "..");
            if !inside {
                faults.push(format!(
                    "lock[{n}].files: {file:?} is no path inside the checkout, which is relative and holds no `..`"
                ));
            }
        }
        faults
    }
}

/// `[local]` of the declaration: how the project is checked where its own repository is the host.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Local {
    /// A shell command whose exit with 0 means the work passes: run on a checkout of the commit to merge by the check
    /// before the merge, and on a checkout of the commit it names, or else of the last commit of the work's branch, by the
    /// tool `run_tests`.
    pub check: String,
}

/// The ways a pull request may be merged.
pub const MERGE_METHODS: [&str; 2] = ["squash", "merge"];

/// Why a rebase is no method of the engine's merge: the engine makes the commit that lands on main itself, by the
/// installation's identity (decision the-engine-makes-the-commit-that-lands-on-main), and a rebase would land each
/// commit of the work again, the last of which need not have the tree the check judged; GitHub's own rebase writes
/// GitHub as each commit's committer.
const NO_REBASE: &str = "pull_request.merge_method: rebase is not taken, since a rebase lands each commit of the work \
                         again, whose tree need not be the one the check judged, and GitHub's own writes GitHub as their \
                         committer: one of squash, merge";

/// `[pull_request]` of the declaration: how the project's pull requests are merged where GitHub is the host, and how
/// many of its works are checked and merged together. The words the engine writes on a pull request are
/// [`PullRequest`], beside the flows.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Merging {
    /// How a pull request is merged: one of [`MERGE_METHODS`].
    pub merge_method: String,
    /// Whether a work's branch on GitHub is deleted once it is merged.
    pub delete_branch: bool,
    /// The most works of the project checked and merged together, as one lot: each work's commit made on the one
    /// before it, the full workflows run on the last commit alone, and the lot landed by one push. One where left out,
    /// so that each work checks and merges alone; a number below one is refused ([`Declaration::faults`]).
    #[serde(default = "one_work", deserialize_with = "whole_number")]
    pub lot_most: i64,
    /// Drain the open lot and let the project’s batch root land works.
    #[serde(default)]
    pub batches: bool,
}

impl Merging {
    /// The most works checked and merged together ([`Merging::lot_most`]), as a count: one where the declaration says
    /// less, which [`Declaration::faults`] refuses.
    pub fn lot_most(&self) -> usize {
        // default: a number below one is refused as the declaration is read, and none passes here but in a shape made
        // by hand; one is the lot of a work alone.
        usize::try_from(self.lot_most).unwrap_or(1).max(1)
    }
}

/// The most works checked and merged together where a declaration does not say: one, each work alone.
fn one_work() -> i64 {
    1
}

/// What the key `pull_request.lot_most` takes: a whole number, which the declaration's faults hold to one or more. Any
/// other value is refused with the key named, as the shape's own error would not name it.
fn whole_number<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
    struct Whole;
    impl serde::de::Visitor<'_> for Whole {
        type Value = i64;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("pull_request.lot_most to be a whole number of works, 1 or more")
        }
        fn visit_i64<E: serde::de::Error>(self, n: i64) -> Result<i64, E> {
            Ok(n)
        }
        fn visit_u64<E: serde::de::Error>(self, n: u64) -> Result<i64, E> {
            i64::try_from(n).map_err(|_| E::invalid_value(serde::de::Unexpected::Unsigned(n), &self))
        }
    }
    deserializer.deserialize_i64(Whole)
}

/// `[heavy]` of the declaration: the project's heavy commands.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Heavy {
    /// The heavy commands, each a command with the start of its arguments: no agent runs them.
    pub commands: Vec<String>,
}

impl Declaration {
    /// The most works of the project checked and merged together ([`Merging::lot_most`]): one where it declares no
    /// `[pull_request]`.
    pub fn lot_most(&self) -> usize {
        // default: a declaration that says nothing of how the engine merges lets one work be in a lot, as one that
        // leaves `lot_most` out does.
        self.pull_request.as_ref().map_or(1, Merging::lot_most)
    }

    /// The most works checked and merged together that the text of a declaration the engine could use says
    /// ([`Declaration::lot_most`]); one where the text does not fit the shape, which no declaration the engine uses does.
    pub fn lot_most_of(text: &str) -> usize {
        // default: a text that does not fit is no declaration the engine goes on with, and one is the lot of each work
        // alone, as where none is declared.
        (crate::strict::text::<Declaration>(text).value).map_or(1, |declaration| declaration.lot_most())
    }

    /// Whether the text of a declaration the engine could use names workflows to run ahead ([`CiFull::ahead`]); not where
    /// the text does not fit the shape, which no declaration the engine uses does.
    pub fn runs_ahead(text: &str) -> bool {
        // default: a text that does not fit is no declaration the engine goes on with, and nothing is run ahead.
        let declaration = crate::strict::text::<Declaration>(text).value;
        declaration.is_some_and(|declaration| declaration.ci.is_some_and(|ci| !ci.full.ahead.is_empty()))
    }

    /// The workflows a work is checked by on its own base before a batch takes it, from a declaration of main that has
    /// its works merged in batches. They are kept with the work, so that a restart reads the same request.
    pub fn reach_of(text: &str) -> Option<String> {
        let declaration = crate::strict::text::<Declaration>(text).value?;
        let full = declaration
            .pull_request
            .filter(|pull| pull.batches)
            .and(declaration.ci)?
            .full;
        Some(serde_json::to_string(&full.workflows).expect("names have a JSON form"))
    }

    /// How many waiting works the text of a declaration the engine could use has checked before their turn at once: none
    /// where it names no workflow to run on them.
    pub fn precheck_most(text: &str) -> Option<usize> {
        // default: a text that does not fit is no declaration the engine goes on with, and nothing is checked.
        let ci = crate::strict::text::<Declaration>(text).value?.ci?;
        (ci.full.precheck_most).filter(|_| !ci.full.precheck.is_empty())
    }

    /// The longest one test may take before a merge that the text of a declaration the engine could use writes, in
    /// milliseconds ([`Ci::test_limit_millis`]); none where it writes none, or the text does not fit the shape, which no
    /// declaration the engine uses does.
    pub fn test_limit_millis_of(text: &str) -> Option<u64> {
        // default: a text that does not fit is no declaration the engine goes on with, and judges no test's time.
        let declaration = crate::strict::text::<Declaration>(text).value?;
        declaration.ci.as_ref().and_then(Ci::test_limit_millis)
    }

    /// The paths of the data the project's tests expect, as git pathspecs; none where it declares no `[tests]`.
    pub fn expected(&self) -> &[String] {
        match &self.tests {
            Some(tests) => &tests.expected,
            None => &[],
        }
    }

    /// The declaration, read from the text of its file, read at `at`, against what the session begins with: or why it
    /// cannot be read, or lacks a file the session names, said with where it was read. Every fault is said in one
    /// answer: each key the file has that a declaration does not, with its path, and, where the file fits the shape,
    /// what is wrong with the values besides.
    pub fn read(text: &str, at: &str, beside: &Agents) -> Result<Declaration, String> {
        let read = crate::strict::text::<Declaration>(text);
        let mut said = read.lines(at);
        if let Some(declaration) = &read.value {
            let faults = declaration.faults(beside);
            if !faults.is_empty() {
                said.push(format!("{at}: {}", faults.join("; ")));
            }
        }
        match read.value {
            Some(declaration) if said.is_empty() => Ok(declaration),
            _ => Err(said.join("; ")),
        }
    }

    /// What is wrong with the declaration whatever the project's host is, each in words with its key: a file the
    /// session names that it does not have, a merge method the host does not take, a check or a lock command that
    /// names none, a lock file that is no path inside the checkout, what is wrong with the paths it protects
    /// ([`Protected::faults`]), a workflow's time limit that is not a time, what is wrong with the checks run first
    /// ([`CiFull::first_checks`]), what is wrong with the lot manifest's input and with the key that publishes the runs
    /// ([`CiFull::publish_runs`]), and what is wrong with a measurement ([`Measurement::faults`]).
    pub fn faults(&self, beside: &Agents) -> Vec<String> {
        let mut faults = Vec::new();
        for part in &beside.session.parts {
            if let Some(name) = part.file()
                && !self.files.contains_key(name)
            {
                let session = beside.root.join(AGENTS_DIR).join("session.toml");
                faults.push(format!("has no file {name}, which {} names", session.display()));
            }
        }
        if let Some(pull) = &self.pull_request
            && pull.merge_method == "rebase"
        {
            faults.push(NO_REBASE.to_string());
        } else if let Some(pull) = &self.pull_request
            && !MERGE_METHODS.contains(&pull.merge_method.as_str())
        {
            faults.push(format!(
                "pull_request.merge_method: one of {}, not {:?}",
                MERGE_METHODS.join(", "),
                pull.merge_method
            ));
        }
        if let Some(pull) = &self.pull_request
            && pull.lot_most < 1
        {
            faults.push(format!(
                "pull_request.lot_most: a whole number of works, 1 or more, not {}",
                pull.lot_most
            ));
        }
        if self.local.as_ref().is_some_and(|local| local.check.trim().is_empty()) {
            faults.push("local.check: names a command".to_string());
        }
        for (n, lock) in self.lock.iter().enumerate() {
            faults.extend(lock.faults(n + 1));
        }
        faults.extend(self.protected.faults());
        if let Some(ci) = &self.ci {
            for (key, text) in [
                ("ci.fast.too_long", &ci.fast.too_long),
                ("ci.full.too_long", &ci.full.too_long),
            ] {
                if let Err(why) = span(text) {
                    faults.push(format!("{key}: {why}"));
                }
            }
            if let Some(command) = &ci.fast.direct
                && (command.trim().is_empty() || command.contains(char::is_control))
            {
                faults.push("ci.fast.direct: give the name or path of the executable".to_string());
            }
            faults.extend(runners_faults("ci.fast.runners", &ci.fast.runners));
            faults.extend(runners_faults("ci.full.runners", &ci.full.runners));
            if let Some(whole) = &ci.full.whole {
                if ci.fast.direct.is_none() {
                    faults.push("ci.full.whole needs ci.fast.direct".into());
                }
                if let Some(name) = &whole.receive
                    && (!name.ends_with(".yml") && !name.ends_with(".yaml")
                        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)))
                {
                    faults.push("ci.full.whole.receive: give a workflow file name".into());
                }
                if let Err(why) = budget_of(&whole.too_long) {
                    faults.push(format!("ci.full.whole.too_long: {why}"));
                }
                if whole.workflows.is_empty()
                    || whole
                        .workflows
                        .iter()
                        .enumerate()
                        .any(|(i, name)| !ci.full.workflows.contains(name) || whole.workflows[..i].contains(name))
                {
                    faults.push(
                        "ci.full.whole.workflows: name one or more different workflows from ci.full.workflows".into(),
                    );
                }
            }
            faults.extend(ci.full.first_checks_faults(&ci.fast));
            faults.extend(ci.full.ahead_faults());
            faults.extend(ci.full.earlier_commits_faults());
            faults.extend(ci.full.precheck_faults());
            faults.extend(ci.lot_input_faults());
            faults.extend(ci.kind_input_faults());
            for (name, measurement) in &ci.measure {
                faults.extend(measurement.faults(name));
            }
            if let Some(budget) = &ci.fast.budget
                && let Err(why) = budget_of(budget)
            {
                faults.push(format!("ci.fast.budget: {why}"));
            }
            if let Some(limit) = &ci.test_too_long
                && let Err(why) = test_limit_of(limit)
            {
                faults.push(format!("ci.test_too_long: {why}"));
            }
            if let Some(nightly) = &ci.nightly {
                faults.extend(nightly.faults(&ci.fast, &ci.full));
            }
        }
        faults
    }
}

/// A time such as `200ms`, `90m`, `2h`, `30s` or `1d`; or why it is none: one whose seconds do not fit in a `u64` is
/// none, so that a declaration, which agents write, cannot make the engine overflow or wrap to a short time.
pub fn span(text: &str) -> Result<std::time::Duration, String> {
    let text = text.trim();
    let none = || format!("{text:?} is no time such as 90m or 2h");
    // default: a text with no character that is not a digit is all number, and its missing unit is refused just below.
    let (number, unit) = text.split_at(text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len()));
    let number: u64 = number.parse().map_err(|_| none())?;
    if unit == "ms" {
        return Ok(std::time::Duration::from_millis(number));
    }
    let seconds: u64 = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 86_400,
        _ => return Err(none()),
    };
    let seconds = number.checked_mul(seconds).ok_or_else(none)?;
    Ok(std::time::Duration::from_secs(seconds))
}

/// The time the tests a request of `run_tests` names may take together in a run of the fast workflow, in whole
/// seconds: a time as [`span`] reads it, of whole seconds and a second or more, since the workflow is given the budget
/// in whole seconds; or why it is none.
pub fn budget_of(text: &str) -> Result<u64, String> {
    let time = span(text)?;
    if time.subsec_millis() != 0 {
        return Err(format!(
            "{:?} is not whole seconds: a budget is given to the workflow in whole seconds",
            text.trim()
        ));
    }
    let seconds = time.as_secs();
    if seconds == 0 {
        return Err(format!(
            "{:?} is no time the tests can run in: a budget is a second or more",
            text.trim()
        ));
    }
    Ok(seconds)
}

/// The longest one test run before every merge may take, in whole milliseconds: a time as [`span`] reads it, of a
/// millisecond or more; or why it is none.
pub fn test_limit_of(text: &str) -> Result<u64, String> {
    let millis = u64::try_from(span(text)?.as_millis()).map_err(|_| format!("{:?} is too long a time", text.trim()))?;
    if millis == 0 {
        return Err(format!(
            "{:?} is no time a test can be held to: a limit is a millisecond or more",
            text.trim()
        ));
    }
    Ok(millis)
}

/// `[format]` of `agents/tree.toml`: how an entry of a design tree is found and referred to, as the tree's rules write
/// them, which are the same for every project. An entry begins at a line in the form of
/// `heading` and runs to the line before the next line in that form, of any kind, or to its file's end, less the blank
/// lines at its end; a text refers to it in the form of `reference`. In both, `{kind}` stands for a kind's name and
/// `{name}` for the entry's, which holds no white space.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct TreeFormat {
    /// Each kind of entry, in the order the tree's rules read them.
    pub kinds: Vec<EntryKind>,
    /// The line an entry begins with.
    pub heading: String,
    /// How a text refers to an entry.
    pub reference: String,
}

/// A kind of entry of the design tree, and the directory under the tree that holds its files.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct EntryKind {
    pub kind: String,
    pub dir: String,
}

/// What stands for a kind's name, and for an entry's, in the forms of a [`TreeFormat`].
const KIND: &str = "{kind}";
const NAME: &str = "{name}";

impl TreeFormat {
    /// What is wrong with the format, each in words: no kind, a kind or a directory that is empty, and a form that
    /// lacks `{kind}` or `{name}`.
    pub fn faults(&self) -> Vec<String> {
        let mut faults = Vec::new();
        if self.kinds.is_empty() {
            faults.push("format.kinds names no kind".to_string());
        }
        for (i, kind) in self.kinds.iter().enumerate() {
            if kind.kind.trim().is_empty() || kind.dir.trim().is_empty() {
                faults.push(format!("format.kinds[{i}] must give a kind and a directory"));
            }
        }
        for (field, form) in [("heading", &self.heading), ("reference", &self.reference)] {
            for place in [KIND, NAME] {
                if !form.contains(place) {
                    faults.push(format!("format.{field} must hold {place}"));
                }
            }
        }
        faults
    }

    /// The kind and the name of the entry this line of the tree begins, where it begins one.
    pub fn heading_of<'l>(&self, line: &'l str) -> Option<(&str, &'l str)> {
        self.matched(&self.heading, line.trim_end())
    }

    /// The kind and the name of the entry this line refers to, where it is written as the format refers to one.
    pub fn referred<'l>(&self, line: &'l str) -> Option<(&str, &'l str)> {
        self.matched(&self.reference, line.trim())
    }

    /// The kind and the name a line holds in this form, the first kind that fits it.
    fn matched<'l>(&self, form: &str, line: &'l str) -> Option<(&str, &'l str)> {
        self.kinds.iter().find_map(|kind| {
            let form = form.replace(KIND, &kind.kind);
            let (before, after) = form.split_once(NAME)?;
            let name = line.strip_prefix(before)?.strip_suffix(after)?;
            (!name.is_empty() && !name.contains(char::is_whitespace)).then_some((kind.kind.as_str(), name))
        })
    }
}

/// The kinds of entry the forms of the tree's files are checked for: the check has the form of each by its name.
pub const FORMED_KINDS: [&str; 2] = ["principle", "decision"];

/// `agents/tree.toml`: the tree's rules as the engine carries them, the same for every project: how an entry is found
/// and referred to, and the words of each fault found in the forms of the tree's files.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Tree {
    pub format: TreeFormat,
    pub faults: TreeFaults,
}

impl Tree {
    /// What is wrong with the file, each in words: what is wrong with its format, and a kind the forms are checked for
    /// that it lacks.
    pub fn faults(&self) -> Vec<String> {
        let mut faults = self.format.faults();
        for kind in FORMED_KINDS {
            if !self.format.kinds.iter().any(|k| k.kind == kind) {
                faults.push(format!(
                    "format.kinds lacks the kind {kind}, which the forms of the tree's files are checked for"
                ));
            }
        }
        faults
    }
}

/// The words of each fault the check finds in the forms of the tree's files, and of the line that names it. In a text,
/// `{count}` is the number of characters a part holds and `{most}` the most it may; `{kind}` and `{name}` an entry's
/// kind and name; `{dir}` the directory that holds the files of a kind; `{heading}` the line an entry of that kind
/// begins with, as the format writes it, `<name>` standing for its name; `{what}` the work, item or date a line names;
/// `{data}` a path a line gives as its data; `{file}` and `{line}` where a name is taken; `{is}` the kind a name is of.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct TreeFaults {
    /// One fault as a line of what a round is told: `{path}` the file, `{line}` the number of its line, `{entry}` the
    /// words of `entry` where the fault is in an entry and nothing where it is in the file, `{text}` the fault's words.
    pub line: String,
    /// Where a fault is in an entry: `{kind}` and `{name}`.
    pub entry: String,
    /// The file is not text, so that its forms cannot be read.
    pub not_text: String,
    /// A file does not open with its title, a blank line and one line of what it covers.
    pub opens: String,
    /// The line of what a file covers is more than one line, or no blank line follows it.
    pub covers: String,
    /// Two entries are parted by more or less than one blank line, or a blank line ends the file.
    pub blank_lines: String,
    /// An entry does not begin as its directory's kind does: `{dir}`, `{heading}`.
    pub heading: String,
    /// An entry's name is not lowercase words joined by hyphens.
    pub name_shape: String,
    /// A principle is not its rule on one line and its reason on one line after `Why: `.
    pub principle_form: String,
    pub rule_long: String,
    pub why_empty: String,
    pub why_long: String,
    /// A decision's first line is missing or is a line of an approach.
    pub decision_first: String,
    pub first_long: String,
    /// A decision has no line of an approach under its first line.
    pub no_lines: String,
    /// A line under a decision's first is not in the form of a `rejected` or a `replaced` line.
    pub line_form: String,
    pub line_long: String,
    /// A line of a decision names a work, an item or a date: `{what}`.
    pub names_a_moment: String,
    /// A line gives data that the repository does not hold: `{data}`.
    pub data_missing: String,
    /// An entry's name is the name of another entry, which is at `{file}` and `{line}`.
    pub name_taken: String,
    /// A line names an entry no file holds: `{kind}`, `{name}`.
    pub unknown: String,
    /// A line names an entry as another kind than it is: `{kind}`, `{name}`, `{is}`.
    pub wrong_kind: String,
}

/// The paths of the project's checkout that govern its agents, which the owner changes (principle
/// `protected-files-are-the-owners`): where a work's own change touches one, the check before the merge holds it until
/// the owner lets it merge, asking in the words of [`Asks`].
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Protected {
    /// Each path from the root of the checkout: a file, or a directory, ending in `/`, and everything in it.
    pub paths: Vec<String>,
    /// What a work says of a change under a path of `paths`, besides why the change is needed, by the path, in words
    /// that follow `say also` ([`YourLine::say`]). Of a change under a path it does not hold, a work says only why.
    #[serde(default)]
    pub say: BTreeMap<String, String>,
    /// The names of the project's temporary files, as a work makes them for a trial: each the start of a file's path
    /// and `*`, under a directory of `paths`. A file of one that a work holds is never asked about and never merges.
    #[serde(default)]
    pub temporary: Vec<String>,
    /// The texts the project's agents are sent, by path, each one of `paths` or under one, with the most characters
    /// agents may be sent of it: a change of their words that keeps to it merges on the work's review, and one that goes
    /// over it, or changes a ceiling, only by the owner's own answer ([`AskTexts`]).
    #[serde(default)]
    pub ceilings: BTreeMap<String, u64>,
}

/// Whether the path is `of`, or under it where it is a directory, ending in `/`.
pub fn under(of: &str, path: &str) -> bool {
    path == of || (of.ends_with('/') && path.starts_with(of))
}

/// Whether the path is one of a temporary file by these patterns ([`Protected::temporary`]): it begins with a pattern
/// up to its `*`, and the rest of it names no directory.
pub fn is_temporary(temporary: &[String], path: &str) -> bool {
    (temporary.iter())
        .filter_map(|pattern| pattern.strip_suffix('*'))
        .any(|start| path.strip_prefix(start).is_some_and(|rest| !rest.contains('/')))
}

impl Protected {
    /// What is wrong with what it has a work say of a change, its ceilings and its temporary patterns, each in words with
    /// its key: a path it does not protect, words that say nothing, and a pattern that is no start of a file's name, ending
    /// in one `*`, under a protected directory.
    fn faults(&self) -> Vec<String> {
        let mut faults = Vec::new();
        for pattern in &self.temporary {
            let named = (pattern.strip_suffix('*')).filter(|start| {
                !start.contains('*') && (start.rsplit_once('/')).is_some_and(|(_, name)| !name.is_empty())
            });
            let under = |start: &str| (self.paths.iter()).any(|p| p.ends_with('/') && start.starts_with(p.as_str()));
            if !named.is_some_and(under) {
                faults.push(format!(
                    "protected.temporary: {pattern:?} is not the start of a file's name and one `*`, under a directory \
                     of protected.paths"
                ));
            }
        }
        for path in self.ceilings.keys() {
            if !self.paths.iter().any(|protected| under(protected, path)) {
                faults.push(format!("protected.ceilings: {path:?} is not under protected.paths"));
            }
        }
        for (path, say) in &self.say {
            if !self.paths.contains(path) {
                faults.push(format!("protected.say: {path:?} is none of protected.paths"));
            }
            if say.trim().is_empty() {
                faults.push(format!("protected.say: {path:?} says nothing"));
            }
        }
        faults
    }
}

/// What every agent is refused whatever its project ([`REFUSED_FILE`]).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Refused {
    /// Each a command with the start of its arguments. An entry may hold [`PROGRAM_SLOT`], the command of each agents'
    /// program the installation names.
    pub commands: Vec<String>,
    /// The variables every start of the agents' program has in its environment, whatever its project, each by its
    /// name, for what a command's spelling cannot refuse: they are the engine's own and no declaration or setting may
    /// name one.
    pub environment: BTreeMap<String, String>,
    /// What the hook before a command says as it refuses one.
    pub hook: HookWords,
}

/// What the hook before an agent's use of a tool says as it refuses it: the sentence, and each reason it names.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct HookWords {
    /// `{command}` is what is refused and `{why}` its reason.
    pub refused: String,
    /// Said where the hook could not judge the command, which then does not run.
    pub unchecked: String,
    /// Why an entry of this file with no program's slot is refused.
    pub push: String,
    /// Why the agents' programs are refused.
    pub program: String,
    /// Why a project's heavy command is refused.
    pub heavy: String,
    /// Why a command that changes the repository is refused to a line that only reads.
    pub changes: String,
    /// Why `git branch` and `git tag` are, which list as well as change.
    pub refs: String,
    /// Why a tool that edits files is refused to a line that only reads.
    pub edits: String,
}

/// [`ALLOWED_FILE`]: what every agent may do, whatever its project, in words that name no program, tool or path; the
/// engine's adapter for the agents' program turns each word into that program's own arguments. A word the file does
/// not know is refused when it is read.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Allowed {
    /// The words, each once.
    pub may: Vec<Ability>,
}

/// One thing an agent may do, as a word of [`ALLOWED_FILE`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ability {
    /// Run shell commands in the worktree, beyond what is refused.
    Shell,
    /// Find, read and edit files in the worktree.
    Files,
    /// Read and edit files in the temporary directory the engine hands the program.
    TempFiles,
    /// Search the web and fetch pages.
    Web,
    /// Start subagents.
    Subagents,
}

impl Ability {
    /// The word of [`ALLOWED_FILE`] that names it.
    pub fn word(self) -> &'static str {
        match self {
            Ability::Shell => "shell",
            Ability::Files => "files",
            Ability::TempFiles => "temp_files",
            Ability::Web => "web",
            Ability::Subagents => "subagents",
        }
    }
}

/// `[tests]` of the declaration.
#[derive(Clone, Debug, Deserialize)]
pub struct Tests {
    /// Where the project's tests are, as git pathspecs: the files a line that changes only the tests may change.
    pub paths: Vec<String>,
    /// The data its tests expect, as git pathspecs: the files a work that changes one says why under its path
    /// (`expected_changes` of a return), and the test review is given each such change with its reason.
    pub expected: Vec<String>,
}

/// `[ci]` of the declaration: the project's two workflows, each with a role the engine relies on, and the measurements
/// it declares. The two report each test as JUnit XML, named by the one name an agent asks for it by. A declaration
/// that has `[ci]` has both the fast and the full: the fast one is all that `run_tests` runs for the tests and checks
/// it is asked for, and the full ones are all that the check before a merge runs; the measurements are all that
/// `run_tests` runs for the measurements it is asked for. The nightly workflows, which a clock runs on main, are none of
/// what the engine runs for a merge or a request: it reads their results, and starts those that name a period
/// ([`CiNightly`]).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Ci {
    pub fast: CiFast,
    pub full: CiFull,
    /// The optional string input both roles accept for the check's ordered lot manifest and its digest.
    #[serde(default)]
    pub lot_input: Option<String>,
    /// The measurements an agent may name to `run_tests`, each by its name; none where the project declares none.
    #[serde(default)]
    pub measure: BTreeMap<String, Measurement>,
    /// The workflows a clock runs on main, the project's schedule or the engine's own, whose results the engine reads;
    /// none where the project declares none.
    #[serde(default)]
    pub nightly: Option<CiNightly>,
    /// The longest one test of the tests run before every merge, the fast and the full workflows', may take, such as
    /// `200ms` or `2s`; none where the project declares no limit. It is not the stop a workflow gives a running test
    /// (`test_stop_input`): it is what a test's time is judged against.
    #[serde(default)]
    pub test_too_long: Option<String>,
}

impl Ci {
    /// What is wrong with `lot_input`, each in words with its key, and with the key that publishes the runs of a lot's
    /// check, which names the lot manifest the full workflows were given and so needs `lot_input`.
    fn lot_input_faults(&self) -> Vec<String> {
        let Some(input) = &self.lot_input else {
            return match self.full.publish_runs {
                true => vec![
                    "ci.full.publish_runs: the record names the lot manifest the full workflows were given, so \
                     ci.lot_input must name their input for it"
                        .to_string(),
                ],
                false => Vec::new(),
            };
        };
        if input.trim().is_empty() {
            return vec!["ci.lot_input: names a workflow input".to_string()];
        }
        let fast = &self.fast;
        let full = &self.full;
        [
            ("fast.runner_input", &fast.runner_input),
            ("fast.commit_input", &fast.commit_input),
            ("fast.call_input", &fast.call_input),
            ("fast.tests_input", &fast.tests_input),
            ("fast.checks_input", &fast.checks_input),
            ("fast.test_stop_input", &fast.test_stop_input),
            ("fast.budget_input", &fast.budget_input),
            ("fast.work_input", &fast.work_input),
            ("full.runner_input", &full.runner_input),
            ("full.commit_input", &full.commit_input),
            ("full.call_input", &full.call_input),
            ("full.test_stop_input", &full.test_stop_input),
            ("full.work_input", &full.work_input),
        ]
        .into_iter()
        .filter(|(_, name)| name.eq_ignore_ascii_case(input))
        .map(|(path, _)| format!("ci.lot_input: {input:?} is also named by ci.{path}"))
        .collect()
    }

    /// What is wrong with `kind_input` of `[ci.full]`, in words with its key: a name that is no name, and a name that is
    /// also the name of another input the full workflows take, or of `lot_input`, letter case aside.
    fn kind_input_faults(&self) -> Vec<String> {
        let kind = self.full.kind_input.as_str();
        if kind.is_empty() {
            return Vec::new();
        }
        if !is_a_name(kind) {
            return vec![format!(
                "ci.full.kind_input: {kind:?} is no name, one or more letters, digits, `_` or `-`"
            )];
        }
        let full = &self.full;
        let mut others = vec![
            ("ci.full.runner_input", full.runner_input.as_str()),
            ("ci.full.commit_input", full.commit_input.as_str()),
            ("ci.full.call_input", full.call_input.as_str()),
            ("ci.full.test_stop_input", full.test_stop_input.as_str()),
            ("ci.full.work_input", full.work_input.as_str()),
        ];
        if let Some(lot) = &self.lot_input {
            others.push(("ci.lot_input", lot.as_str()));
        }
        others
            .into_iter()
            .filter(|(_, name)| name.eq_ignore_ascii_case(kind))
            .map(|(path, name)| format!("ci.full.kind_input: {kind:?} is also named by {path} ({name:?})"))
            .collect()
    }

    /// The longest one test run before every merge may take, in whole milliseconds; none where the project declares no
    /// limit. Reading the declaration refused one that is no time, so a limit given is a millisecond or more.
    pub fn test_limit_millis(&self) -> Option<u64> {
        // default: `Declaration::read` faulted a `test_too_long` that is no time, so the `.ok()` never drops one.
        (self.test_too_long.as_deref()).and_then(|limit| test_limit_of(limit).ok())
    }
}

/// `[ci.nightly]` of the declaration: the workflows a clock runs on the main branch, such as a full run of the checks
/// too slow for every merge. The engine reads the latest result of each on main, now and then, and reports a failed one
/// as it reports a red main. It runs none by hand for a merge or a request, and starts only those `start_every` names,
/// each when its latest run on main began that long ago; the others are run by the project's schedule. Each reports its
/// tests as the fast and the full workflows do, as JUnit XML in an artifact, so that a failed test is said by its name.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct CiNightly {
    /// The workflows, by their files' names.
    pub workflows: Vec<String>,
    /// The artifact a run uploads its JUnit files in.
    #[serde(default = "results")]
    pub results: String,
    /// The workflows among `workflows` whose runs also report the seconds of steps measured on the commits of main, as
    /// files of seconds in the artifact `results` (`*.seconds.csv`, with a column of the commit each row is of): the
    /// engine keeps those seconds and judges each step by the history of the same step, as it does for the steps of a
    /// fast run. None where no workflow does.
    #[serde(default)]
    pub step_seconds: Vec<String>,
    /// The workflows among `workflows` whose JUnit files in the artifact `results` list the project's tests, so that
    /// each is every test of main at the commit the run was made on: the engine keeps the list of each run that is
    /// whole, to tell the tests main has now from names its records still hold. A workflow whose cases are not the
    /// project's tests, as the measurements of one that times a build, is not named. None where no workflow does.
    #[serde(default)]
    pub tests: Vec<String>,
    /// The workflows among `workflows` the engine starts itself on main, each with the time its latest run there (of any
    /// kind) must have begun ago for the engine to start it, such as `7d`: a time of an hour or more, as the engine
    /// looks at its workflows once an hour. A workflow named here needs its own file with no required input, which
    /// `workflow_dispatch` runs. None where the project's schedule runs every workflow.
    #[serde(default)]
    pub start_every: BTreeMap<String, String>,
}

/// The least time a workflow of `start_every` may be given: the engine looks at its nightly workflows once an hour, so a
/// shorter one could not be kept.
pub const START_EVERY_LEAST: std::time::Duration = std::time::Duration::from_secs(3600);

impl CiNightly {
    /// The time the engine starts the workflow after its latest run began, where it starts it: none where the
    /// project's schedule runs it. A time that is none is taken as none, as reading the declaration refused it.
    pub fn start_every_of(&self, workflow: &str) -> Option<std::time::Duration> {
        // default: reading the declaration faulted a time that is no time, so the `.ok()` never drops one.
        (self.start_every.get(workflow)).and_then(|time| span(time).ok())
    }

    /// What is wrong with the workflows next to those the fast and the full workflows run, each in words with its key:
    /// none named, a name that is no file's name, one named twice, and one the project runs for a merge or a request of
    /// an agent, which would be read as a nightly run of its own.
    fn faults(&self, fast: &CiFast, full: &CiFull) -> Vec<String> {
        let key = "ci.nightly.workflows";
        let mut faults = Vec::new();
        if self.workflows.is_empty() {
            faults.push(format!("{key}: names at least one workflow"));
        }
        for (n, name) in self.workflows.iter().enumerate() {
            if name.trim().is_empty() || name.contains('/') || name.contains('\\') {
                faults.push(format!(
                    "{key}: {name:?} is no workflow file's name, such as nightly.yml, with no directory"
                ));
            } else if self.workflows[..n].contains(name) {
                faults.push(format!("{key}: names {name} twice"));
            } else if *name == fast.workflow || full.workflows.contains(name) {
                faults.push(format!(
                    "{key}: {name} is the workflow of ci.fast or ci.full, which the engine runs by hand; a nightly \
                     workflow is one the schedule runs"
                ));
            }
        }
        if self.results.trim().is_empty() {
            faults.push("ci.nightly.results: names the artifact the runs upload their JUnit files in".to_string());
        }
        for (n, name) in self.step_seconds.iter().enumerate() {
            if !self.workflows.contains(name) {
                faults.push(format!(
                    "ci.nightly.step_seconds: {name:?} is none of ci.nightly.workflows, whose runs it says report step seconds"
                ));
            } else if self.step_seconds[..n].contains(name) {
                faults.push(format!("ci.nightly.step_seconds: names {name} twice"));
            }
        }
        for (n, name) in self.tests.iter().enumerate() {
            if !self.workflows.contains(name) {
                faults.push(format!(
                    "ci.nightly.tests: {name:?} is none of ci.nightly.workflows, whose runs it says list the project's tests"
                ));
            } else if self.tests[..n].contains(name) {
                faults.push(format!("ci.nightly.tests: names {name} twice"));
            }
        }
        for (name, time) in &self.start_every {
            let key = "ci.nightly.start_every";
            if !self.workflows.contains(name) {
                faults.push(format!(
                    "{key}: {name:?} is none of ci.nightly.workflows, which the engine says it starts"
                ));
            }
            match span(time) {
                Err(why) => faults.push(format!("{key}: {name}: {why}")),
                Ok(least) if least < START_EVERY_LEAST => faults.push(format!(
                    "{key}: {name}: {time:?} is under an hour, which the engine, looking at its workflows once an hour, \
                     cannot keep"
                )),
                Ok(_) => {}
            }
        }
        faults
    }
}

/// What the engine fills in the inputs a measurement's declaration gives its workflow: the commit measured.
pub const MEASURED_COMMIT: &str = "{commit}";
/// What the engine fills in the inputs a measurement's declaration gives its workflow: the commit the work's change
/// began from, the newest commit main and the work's commit have in common.
pub const MEASURED_BASE: &str = "{base}";
/// What the engine fills in the inputs a measurement's declaration gives its workflow: a value only the request that
/// asks for the run knows, which the run's name must hold, so that the engine finds the run it asked for.
pub const MEASURED_CALL: &str = "{call}";
/// What the engine fills in the inputs a measurement's declaration gives its workflow: the machine the engine picked for
/// the run, which the workflow runs on and names its run with.
pub const MEASURED_RUNNER: &str = "{runner}";
/// What the engine fills in the inputs a measurement's declaration gives its workflow: the number of the slice's first
/// round, counted from 1 over the whole measurement.
pub const MEASURED_FIRST: &str = "{first}";
/// What the engine fills in the inputs a measurement's declaration gives its workflow: how many rounds the slice runs.
pub const MEASURED_ROUNDS: &str = "{rounds}";
/// What the engine fills in the inputs a measurement's declaration gives its workflow: the pieces the slice measures,
/// apart by spaces; empty for every piece, as in the first slice.
pub const MEASURED_PIECES: &str = "{pieces}";
/// What the engine fills in the inputs a measurement's declaration gives its workflow: `yes` where the machine the
/// engine picked is a self-hosted one the installation does not name engine-only, so that the workflow's step that
/// times takes the machine's gate, and empty on any other machine. A measurement that may be placed on such a machine
/// holds it in one of its inputs, or the engine refuses the request.
pub const MEASURED_GATE: &str = "{gate}";
/// What the engine fills in the inputs a measurement's declaration gives its workflow: the time by which the run of the
/// slice must be over for the engine not to cancel it, in whole milliseconds since 1970 (UTC), as a decimal number: the
/// time the engine asks for the run, which it reads just before the request, plus what is left of the time the slices may
/// take together. A workflow that holds it can skip the optional work that would not end by then. The engine does not
/// count a run's wait for a runner in the time it may take, so a run that waited may pass this time and not be cancelled
/// yet. A measurement that does not hold it in an input is run as before.
pub const MEASURED_DEADLINE: &str = "{deadline_ms}";

/// What the engine fills, each in some input of a measurement's declaration, with why each must be in one.
const MEASURED_NEEDED: [(&str, &str); 6] = [
    (MEASURED_CALL, "by which the engine finds the run it asked for"),
    (MEASURED_COMMIT, "which is what is measured"),
    (MEASURED_RUNNER, "which is the machine the engine picked for the run"),
    (MEASURED_FIRST, "the number of the slice's first round"),
    (MEASURED_ROUNDS, "how many rounds the slice runs"),
    (MEASURED_PIECES, "the pieces the slice measures"),
];

/// The columns every measurement's file has beside its metrics, which no metric may be named as: the side, the round and
/// the piece a row is of, and the seconds it took by the clock.
pub const MEASURED_COLUMNS: [&str; 4] = ["side", "round", "piece", "took"];

/// The resolution of a metric: the part of the reference's value its comparisons tell, above 0 and under 1, as a
/// declaration or a request writes it, such as `0.02` for 2 in a hundred. It is compared as the number it is: what reads
/// one refuses one that is no number above 0 and under 1, so that none kept is NaN, and equality is an equivalence.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct Resolution(pub f64);

impl Eq for Resolution {}

impl Resolution {
    /// Whether it is a part: above 0 and under 1.
    pub fn is_a_part(self) -> bool {
        self.0 > 0.0 && self.0 < 1.0
    }
}

/// A slice of a measurement's rounds, as the engine asks its workflow for one: its first round, counted from 1 over
/// the whole measurement, how many rounds it runs, and the pieces it measures, none for every piece.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Slice {
    pub first: u32,
    pub rounds: u32,
    pub pieces: Vec<String>,
}

/// Where the engine placed a slice of a measurement: the machine's label, and whether that machine takes the gate,
/// which the installation's settings say and the workflow is told (`{gate}`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed<'a> {
    pub runner: &'a str,
    pub gate: bool,
}

/// A measurement an agent may name to `run_tests` (`[ci.measure.<name>]` of the declaration): a workflow run by hand on
/// its file on the main branch, given the inputs the declaration gives it and those of the inputs it leaves open that
/// the agent sets, which uploads what it measured as a CSV file in an artifact. The engine runs it in slices, each a
/// run of the workflow that runs some rounds of some pieces, and judges each piece once the rounds of a look have
/// run, after 6, 12, 24, ... rounds, by the interval of its ratios over the reference side (`carry::comparing`). The
/// file has the columns `side`, `round`, `piece` and
/// `took` (the seconds the row took by the clock), then each metric: one row for each side, round and piece the slice
/// ran. On a machine of the project's own, one measurement runs at a time, each slice taking its turn: on a machine the
/// installation names engine-only the engine holds the machine for the slice, and on any other the step of its workflow
/// that times takes the machine's gate first (`runner/measure-gate.sh`, `docs/installing.md`), which the engine tells
/// it to by the input that holds [`MEASURED_GATE`].
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Measurement {
    /// What it measures, which an agent is told beside its name.
    pub about: String,
    /// The workflow, by its file's name, always run by its file on the main branch.
    pub workflow: String,
    /// Where it may run, as for the fast workflow: the machines in the order of preference, each `github`, GitHub's own
    /// machines, where each run has a machine of its own; or the label of a self-hosted runner, a machine on which the
    /// engine runs one slice of a measurement at a time, of whatever project. The engine picks one for each slice and
    /// fills [`MEASURED_RUNNER`] with it.
    pub runners: Vec<String>,
    /// How long all the runs of one measurement may take together, its slices', such as `1h`: a slice that would not
    /// end within what is left is not asked for, and a run not complete by then is cancelled and said so. The wait for
    /// the machine, and for a runner, is not counted.
    pub too_long: String,
    /// The most rounds one slice runs, at least 1: the rounds of a look beyond it run in further slices before the look
    /// is judged, so that a measurement whose rounds do not fit in one run of its workflow still ends with a conclusion.
    /// None lets a slice run all the rounds of its look.
    #[serde(default)]
    pub slice_rounds: Option<u32>,
    /// The names its rows give the sides it compares, at least three: the reference, the twin and each side compared
    /// with them.
    pub sides: Vec<String>,
    /// The side of `sides` every other is compared with, as the ratio of its value over this side's.
    pub reference: String,
    /// The side of `sides` that is a second copy of the reference, the control: its ratios over the reference's are the
    /// measurement's own noise. An interval of them that holds no 1 is the margin the verdicts must clear, and one that
    /// also reaches beyond the resolution at two looks running ends a piece with no conclusion.
    pub twin: String,
    /// The part of the reference's value each metric that decides is to be told to, such as `0.02`: a piece is measured
    /// until each of its comparisons of these metrics is told apart or known to lie within it. A metric of `metrics`
    /// that has none is reported, and decides nothing.
    pub resolution: BTreeMap<String, Resolution>,
    /// The inputs the workflow is always given, each by its name with its value: a text in which the engine fills
    /// [`MEASURED_COMMIT`], [`MEASURED_BASE`], [`MEASURED_CALL`], [`MEASURED_RUNNER`], [`MEASURED_FIRST`],
    /// [`MEASURED_ROUNDS`], [`MEASURED_PIECES`], [`MEASURED_GATE`] and [`MEASURED_DEADLINE`], and nothing else. Each but
    /// the base, the gate and the deadline is in one of them.
    pub inputs: BTreeMap<String, String>,
    /// The inputs an agent may set, by their names as the workflow takes them; one it does not set takes the workflow's
    /// own default.
    #[serde(default)]
    pub open: Vec<String>,
    /// The artifact the run uploads what it measured in.
    pub artifact: String,
    /// The CSV file in the artifact that holds what it measured, by its path in the artifact.
    pub file: String,
    /// The columns of the file that hold a metric, each with its unit, such as `requests/s` or `ms`.
    pub metrics: BTreeMap<String, String>,
    /// How many cores the workflow times on, which only the workflow knows: told to the agent beside what the
    /// measurement held of its machine, and kept with each turn on the machine. None where the project does not say.
    #[serde(default)]
    pub cores: Option<u32>,
}

impl Measurement {
    /// Whether some input of the declaration holds [`MEASURED_GATE`], so that the workflow is told whether to take the
    /// machine's gate.
    pub fn maps_the_gate(&self) -> bool {
        self.inputs.values().any(|value| value.contains(MEASURED_GATE))
    }

    /// Whether some input of the declaration holds [`MEASURED_DEADLINE`], so that the workflow is told by when its run
    /// must be over.
    pub fn maps_the_deadline(&self) -> bool {
        self.inputs.values().any(|value| value.contains(MEASURED_DEADLINE))
    }

    /// What the workflow is given for a slice: each input the declaration gives, filled with the commit measured, the
    /// commit it is measured against, the call, the machine and whether it takes the gate, the slice, and the time its
    /// run must be over by, then each the agent set, as it set it; in the order of their names, each once. The text an
    /// agent set is never filled. `deadline_ms` gives that time in milliseconds since 1970, and is asked only where the
    /// declaration holds [`MEASURED_DEADLINE`]; what it fails with is why there are no inputs.
    #[allow(clippy::too_many_arguments)]
    pub fn inputs_of(
        &self,
        commit: &str,
        base: &str,
        call: &str,
        placed: Placed<'_>,
        slice: &Slice,
        set: &BTreeMap<String, String>,
        deadline_ms: impl FnOnce() -> Result<u64, String>,
    ) -> Result<Vec<(String, String)>, String> {
        let (first, rounds, pieces) = (
            slice.first.to_string(),
            slice.rounds.to_string(),
            slice.pieces.join(" "),
        );
        // default: where no input holds the place, no time is asked for and none is filled.
        let deadline = match self.maps_the_deadline() {
            true => deadline_ms()?.to_string(),
            false => String::new(),
        };
        let given = (self.inputs.iter()).map(|(name, value)| {
            let value = (value.replace(MEASURED_COMMIT, commit))
                .replace(MEASURED_BASE, base)
                .replace(MEASURED_CALL, call)
                .replace(MEASURED_RUNNER, placed.runner)
                .replace(MEASURED_GATE, if placed.gate { "yes" } else { "" })
                .replace(MEASURED_DEADLINE, &deadline)
                .replace(MEASURED_FIRST, &first)
                .replace(MEASURED_ROUNDS, &rounds)
                .replace(MEASURED_PIECES, &pieces);
            (name.clone(), value)
        });
        let set = (set.iter()).map(|(name, value)| (name.clone(), value.clone()));
        Ok(given.chain(set).collect())
    }

    /// What is wrong with the measurement of this name, each in words with its key: a name or an input's name that
    /// holds other than letters, digits, `_` and `-`; a time limit that is no time; an input given that names a place
    /// other than those the engine fills; none that holds the call, by which the engine finds the run, the commit, which
    /// is what is measured, or the slice's first round, its rounds or its pieces; an input both given and left open; no
    /// metric; a workflow, artifact or file not named; fewer than three sides, a side that is no name or is named twice,
    /// a reference or twin that is no side, or one side as both; and a resolution of no metric, or that is no part above
    /// 0 and under 1.
    pub fn faults(&self, name: &str) -> Vec<String> {
        let key = format!("ci.measure.{name}");
        let mut faults = Vec::new();
        if !is_a_name(name) {
            faults.push(format!(
                "{key}: a measurement's name holds only letters, digits, `_` and `-`"
            ));
        }
        if let Err(why) = span(&self.too_long) {
            faults.push(format!("{key}.too_long: {why}"));
        }
        if self.slice_rounds == Some(0) {
            faults.push(format!("{key}.slice_rounds: a slice runs at least one round"));
        }
        for column in MEASURED_COLUMNS {
            if self.metrics.contains_key(column) {
                faults.push(format!(
                    "{key}.metrics.{column}: is a column every measurement's file has, so no metric takes its name"
                ));
            }
        }
        faults.extend(runners_faults(&format!("{key}.runners"), &self.runners));
        for (what, value) in [
            ("workflow", &self.workflow),
            ("artifact", &self.artifact),
            ("file", &self.file),
        ] {
            if value.trim().is_empty() {
                faults.push(format!("{key}.{what}: names nothing"));
            }
        }
        if self.sides.len() < 3 {
            faults.push(format!(
                "{key}.sides: names at least three sides, the reference, the twin and one compared with them"
            ));
        }
        for (n, side) in self.sides.iter().enumerate() {
            if !is_a_name(side) {
                faults.push(format!(
                    "{key}.sides: {side:?} is no side's name: letters, digits, `_` and `-`"
                ));
            } else if self.sides[..n].contains(side) {
                faults.push(format!("{key}.sides: names {side} twice"));
            }
        }
        for (what, side) in [("reference", &self.reference), ("twin", &self.twin)] {
            if !self.sides.contains(side) {
                faults.push(format!("{key}.{what}: {side:?} is none of sides"));
            }
        }
        if self.reference == self.twin {
            faults.push(format!(
                "{key}.twin: {} is the reference too; the twin is a second copy of it, a side of its own",
                self.twin
            ));
        }
        for (metric, part) in &self.resolution {
            if !self.metrics.contains_key(metric) {
                faults.push(format!("{key}.resolution.{metric}: is none of metrics"));
            }
            if !part.is_a_part() {
                faults.push(format!(
                    "{key}.resolution.{metric}: {} is no part above 0 and under 1, such as 0.02",
                    part.0
                ));
            }
        }
        let filled = [
            MEASURED_COMMIT,
            MEASURED_BASE,
            MEASURED_CALL,
            MEASURED_RUNNER,
            MEASURED_FIRST,
            MEASURED_ROUNDS,
            MEASURED_PIECES,
            MEASURED_GATE,
            MEASURED_DEADLINE,
        ];
        for (input, value) in &self.inputs {
            if !is_a_name(input) {
                faults.push(format!(
                    "{key}.inputs.{input}: an input's name holds only letters, digits, `_` and `-`"
                ));
            }
            let mut rest = value.clone();
            for place in filled {
                rest = rest.replace(place, "");
            }
            if rest.contains('{') || rest.contains('}') {
                faults.push(format!(
                    "{key}.inputs.{input}: a brace outside {}, which the engine fills",
                    filled.join(", ")
                ));
            }
        }
        for (place, why) in MEASURED_NEEDED {
            if !self.inputs.values().any(|value| value.contains(place)) {
                faults.push(format!("{key}.inputs: no input holds {place}, {why}"));
            }
        }
        for input in &self.open {
            if !is_a_name(input) {
                faults.push(format!(
                    "{key}.open: {input:?} is not an input's name: letters, digits, `_` and `-`"
                ));
            }
            if self.inputs.contains_key(input) {
                faults.push(format!("{key}.open: {input} is given in inputs as well"));
            }
        }
        if self.metrics.is_empty() {
            faults.push(format!("{key}.metrics: names no column that holds a metric"));
        }
        if self.cores == Some(0) {
            faults.push(format!("{key}.cores: a measurement times on at least one core"));
        }
        faults
    }
}

/// What is wrong with the machines a workflow may run on, each in words with its key: none named, a name that is empty, and
/// a name written twice.
fn runners_faults(key: &str, runners: &[String]) -> Vec<String> {
    let mut faults = Vec::new();
    if runners.is_empty() {
        faults.push(format!(
            "{key}: names at least one machine, `github` or a self-hosted runner's label"
        ));
    }
    for (n, name) in runners.iter().enumerate() {
        if name.trim().is_empty() {
            faults.push(format!("{key}: names nothing as a machine"));
        } else if runners[..n].contains(name) {
            faults.push(format!("{key}: names {name} twice"));
        }
    }
    faults
}

/// Whether a text is a name a measurement, or an input of its workflow, may have: one or more letters, digits, `_` and
/// `-`, which a shell treats as nothing special.
pub fn is_a_name(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

/// The fast workflow: dispatched by hand on a commit with the tests and checks to run, builds and runs only those.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, serde::Serialize)]
pub struct CiFast {
    /// The executable on the build machine, read from main. Its arguments and input come from the engine.
    pub direct: Option<String>,
    /// The workflow, by its file's name, always run by its file on the main branch.
    pub workflow: String,
    /// Where it may run, in the order of preference: each `github`, GitHub's own machines, or the label of a
    /// self-hosted runner. The engine picks one for each run and gives it in the input `runner_input` names.
    pub runners: Vec<String>,
    /// The input that takes the machine the engine picked, which the workflow runs its jobs on and names its run with.
    #[serde(default = "runner_input")]
    pub runner_input: String,
    /// The input that takes the commit to check out and test.
    #[serde(default = "commit_input")]
    pub commit_input: String,
    /// The input that takes a value only one request knows, which the run's name must hold.
    #[serde(default = "call_input")]
    pub call_input: String,
    /// The input that takes the names of the tests to run, each followed by a line break.
    #[serde(default = "tests_input")]
    pub tests_input: String,
    /// The input that takes the checks to run beside the tests, a JSON array of their jobs' names.
    #[serde(default = "checks_input")]
    pub checks_input: String,
    /// The input that takes how long one test may run before it is stopped, in whole seconds; empty where the
    /// workflow takes none.
    #[serde(default = "test_stop_input")]
    pub test_stop_input: String,
    /// The input that takes the budget of a run asked for by `run_tests`, the time the tests it names may take
    /// together, in whole seconds; empty, as where it is left out, where the workflow takes none.
    #[serde(default)]
    pub budget_input: String,
    /// The input that takes the number of the work a run is asked for, such as `205`, by which the workflow keeps
    /// what it builds for that work; empty, as where it is left out, where the workflow takes none.
    #[serde(default)]
    pub work_input: String,
    /// The budget of a run asked for by `run_tests`, such as `10m`, where the project's differs from the one
    /// `agents/tools/run_tests.toml` gives every project (`[fast] budget`). A request whose tests are known by their
    /// earlier fast runs to take longer is refused before anything runs.
    #[serde(default)]
    pub budget: Option<String>,
    /// The checks it runs when named, each the name of a job of the workflow, such as the lint.
    #[serde(default)]
    pub checks: Vec<String>,
    /// The artifact a run uploads its JUnit files in.
    #[serde(default = "results")]
    pub results: String,
    /// How long a run may take, such as `2h`, `90m` or `30s`: one not complete by then is cancelled, and said as what
    /// it found.
    pub too_long: String,
}

/// The full workflows: every job required to merge, dispatched on the exact commit, run once before the merge.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct CiFull {
    /// Full workflows the direct command can judge together on a batch.
    pub whole: Option<Whole>,
    /// The workflows, by their files' names, always run by their files on the main branch.
    pub workflows: Vec<String>,
    /// Where they may run, as for the fast workflow.
    pub runners: Vec<String>,
    /// The input that takes the machine the engine picked, as for the fast workflow.
    #[serde(default = "runner_input")]
    pub runner_input: String,
    /// How long a run may take, such as `2h`, `90m` or `30s`: one not complete by then is cancelled, and the check
    /// before the merge fails, its jobs not complete said so.
    pub too_long: String,
    /// The input that takes the commit to check out and test.
    #[serde(default = "commit_input")]
    pub commit_input: String,
    /// The input that takes a value only one request knows, which the run's name must hold.
    #[serde(default = "call_input")]
    pub call_input: String,
    /// The input that takes how long one test may run before it is stopped, in whole seconds; empty where the
    /// workflows take none.
    #[serde(default = "test_stop_input")]
    pub test_stop_input: String,
    /// The input that takes the number of the work a run is asked for, as for the fast workflow; empty, as where it is
    /// left out, where the workflows take none.
    #[serde(default)]
    pub work_input: String,
    /// The input that takes which kind of run of a full workflow this is: `check` for a formal check, a main reading or a
    /// search step, `precheck` for a run on a work waiting for its turn, or `ahead` for a run started before a lot's turn.
    /// Empty, as where it is left out, where the workflows take none. The engine sends it with each dispatch of a full
    /// workflow, and with none of the fast workflow's runs.
    #[serde(default)]
    pub kind_input: String,
    /// The artifact a run uploads its JUnit files in.
    #[serde(default = "results")]
    pub results: String,
    /// The checks of the fast workflow, each one of `ci.fast.checks`, that the check before a merge runs by name on the
    /// commit it checks, beside the full workflows, such as a static check most reds fall in: one that fails cancels the
    /// full runs. None, as where it is left out, runs the full workflows alone.
    #[serde(default)]
    pub first_checks: Vec<String>,
    /// The full workflows, each one of `workflows`, that the engine starts for the lot after the one that has the turn,
    /// before that lot's turn, on the commits it would be checked on, such as one whose saved build saves it most of its
    /// time: the check takes no verdict from such a run, and waits for one of what it checks before it asks for its own.
    /// None, as where it is left out, starts nothing early.
    #[serde(default)]
    pub ahead: Vec<String>,
    /// The full workflows, each one of `workflows`, that the engine asks for on each commit of a lot before its last as
    /// the lot's check begins, such as a proof check that a commit holding only the first works can fail alone: where
    /// one fails the last commit, the search for the work that fails finds these runs going on, and where none does
    /// they are cancelled. None, as where it is left out, asks for none before the search.
    #[serde(default)]
    pub earlier_commits: Vec<String>,
    /// The full workflows, each one of `workflows`, that the engine runs for each work waiting for the turn, on the work
    /// made on what the lot that has the turn would leave on main, such as a proof check: a red one that the work made
    /// sends it back before it enters a lot. None, as where it is left out, checks no waiting work.
    #[serde(default)]
    pub precheck: Vec<String>,
    /// How many waiting works of the project are checked so at once, at least one; given where `precheck` names a
    /// workflow.
    #[serde(default)]
    pub precheck_most: Option<usize>,
    /// Whether, once a lot's last commit passes the check, the engine publishes on that commit the runs of the full
    /// workflows it was judged by (the app's check run of `docs/installing.md`); false, as where it is left out, none.
    /// It names the lot manifest those runs were given, so it needs `ci.lot_input`.
    #[serde(default)]
    pub publish_runs: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Whole {
    /// Workflow on main that receives the promoted build from the direct command.
    pub receive: Option<String>,
    pub workflows: Vec<String>,
    pub too_long: String,
}

impl CiFull {
    /// What is wrong with the first checks, each in words with its key: a name that is none of the fast workflow's
    /// checks, which the fast workflow could not run by name, and a name written twice.
    fn first_checks_faults(&self, fast: &CiFast) -> Vec<String> {
        let mut faults = Vec::new();
        for (n, name) in self.first_checks.iter().enumerate() {
            if !fast.checks.contains(name) {
                faults.push(format!("ci.full.first_checks: {name:?} is none of ci.fast.checks"));
            } else if self.first_checks[..n].contains(name) {
                faults.push(format!("ci.full.first_checks: names {name} twice"));
            }
        }
        faults
    }

    /// What is wrong with the workflows run ahead, each in words with its key: a name that is none of the full
    /// workflows, and a name written twice.
    fn ahead_faults(&self) -> Vec<String> {
        let mut faults = Vec::new();
        for (n, name) in self.ahead.iter().enumerate() {
            if !self.workflows.contains(name) {
                faults.push(format!("ci.full.ahead: {name:?} is none of ci.full.workflows"));
            } else if self.ahead[..n].contains(name) {
                faults.push(format!("ci.full.ahead: names {name} twice"));
            }
        }
        faults
    }

    /// What is wrong with the workflows of a lot's earlier commits, each in words with its key: a name that is none of
    /// the full workflows, and a name written twice.
    fn earlier_commits_faults(&self) -> Vec<String> {
        let mut faults = Vec::new();
        for (n, name) in self.earlier_commits.iter().enumerate() {
            if !self.workflows.contains(name) {
                faults.push(format!(
                    "ci.full.earlier_commits: {name:?} is none of ci.full.workflows"
                ));
            } else if self.earlier_commits[..n].contains(name) {
                faults.push(format!("ci.full.earlier_commits: names {name} twice"));
            }
        }
        faults
    }

    /// What is wrong with the workflows run on waiting works, each in words with its key: a name that is none of the full
    /// workflows, a name written twice, and no number, or none above zero, of works checked at once.
    fn precheck_faults(&self) -> Vec<String> {
        let mut faults = Vec::new();
        for (n, name) in self.precheck.iter().enumerate() {
            if !self.workflows.contains(name) {
                faults.push(format!("ci.full.precheck: {name:?} is none of ci.full.workflows"));
            } else if self.precheck[..n].contains(name) {
                faults.push(format!("ci.full.precheck: names {name} twice"));
            }
        }
        if !self.precheck.is_empty() && self.precheck_most.is_none_or(|most| most == 0) {
            faults.push("ci.full.precheck_most: at least 1 where ci.full.precheck names a workflow".to_string());
        }
        faults
    }
}

fn runner_input() -> String {
    "runner".to_string()
}

fn commit_input() -> String {
    "commit".to_string()
}

fn call_input() -> String {
    "call".to_string()
}

fn tests_input() -> String {
    "tests".to_string()
}

fn checks_input() -> String {
    "checks".to_string()
}

fn test_stop_input() -> String {
    "test_stop".to_string()
}

fn results() -> String {
    "test-results".to_string()
}

fn kept() -> bool {
    true
}

/// `agents/installation.toml`: the installation's settings the words sent to the agents may name, whose values the
/// engine fills in from the installation, read once for every project; and what a tool's result says where a work's item
/// belongs to no project the installation names.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Installation {
    pub names: Vec<String>,
    /// What a tool's result says where the work's item belongs to no project the installation names.
    #[serde(default)]
    pub no_project: NoProject,
}

/// What a tool's result says where nothing is run, the work's item belonging to no project the installation names:
/// `unnamed` where it belongs to one the installation does not name, `{project}` its name; `none` where it belongs to
/// none.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct NoProject {
    pub unnamed: String,
    pub none: String,
}

/// A file of the project.
#[derive(Clone, Debug, Deserialize)]
pub struct ProjectFile {
    /// Its path from the root of the project's checkout.
    pub path: String,
}

/// `agents/session.toml`: what a line's session begins with, its system prompt.
#[derive(Clone, Debug, Deserialize)]
pub struct Session {
    /// Its parts, in the order they stand in it.
    pub parts: Vec<SessionPart>,
    /// How a file of the project stands in it: `{path}` its path, `{text}` its text.
    pub heading: String,
}

/// A part of the system prompt: a table of the one key that names what it is, as the file writes it.
#[derive(Clone, Debug)]
pub enum SessionPart {
    Project(ProjectPart),
    Line(LinePart),
    Words(WordsPart),
    Returns(ReturnsPart),
}

/// What a part of the system prompt is written as: every key a part may have, of which exactly one is written. It is
/// read as a table of its own, not as an untagged choice between the shapes of the parts, which no reader could name
/// an unknown key of ([`crate::strict`]).
#[derive(Deserialize)]
struct SessionPartFile {
    project: Option<String>,
    line: Option<OfTheLine>,
    words: Option<String>,
    returns: Option<OfTheReturn>,
}

impl<'de> Deserialize<'de> for SessionPart {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let file = SessionPartFile::deserialize(deserializer)?;
        match (file.project, file.line, file.words, file.returns) {
            (Some(project), None, None, None) => Ok(SessionPart::Project(ProjectPart { project })),
            (None, Some(line), None, None) => Ok(SessionPart::Line(LinePart { line })),
            (None, None, Some(words), None) => Ok(SessionPart::Words(WordsPart { words })),
            (None, None, None, Some(returns)) => Ok(SessionPart::Returns(ReturnsPart { returns })),
            _ => Err(serde::de::Error::custom(
                "a part of the system prompt names exactly one of `project`, `line`, `words` and `returns`",
            )),
        }
    }
}

impl SessionPart {
    /// The file of the project the part holds, by its name in the declaration.
    pub fn file(&self) -> Option<&str> {
        match self {
            SessionPart::Project(ProjectPart { project }) => Some(project),
            SessionPart::Line(_) | SessionPart::Words(_) | SessionPart::Returns(_) => None,
        }
    }
}

/// A file of the project, by its name in the declaration.
#[derive(Clone, Debug, Deserialize)]
pub struct ProjectPart {
    pub project: String,
}

/// What the line names for its own system prompt.
#[derive(Clone, Debug, Deserialize)]
pub struct LinePart {
    pub line: OfTheLine,
}

/// What of a line stands in its system prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfTheLine {
    /// The sets of rules the line takes, in the order it names them.
    Rules,
    /// The files of the project's design tree that hold the entries of each kind the line takes whole, in the order it
    /// names the kinds (`entry_kinds` of its file).
    EntryKinds,
}

/// A text of the engine's, by its file in `agents/`.
#[derive(Clone, Debug, Deserialize)]
pub struct WordsPart {
    pub words: String,
}

/// How a cell returns, made from `return/`.
#[derive(Clone, Debug, Deserialize)]
pub struct ReturnsPart {
    pub returns: OfTheReturn,
}

/// What of the return stands in the system prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfTheReturn {
    /// How a cell returns, the same for every cell of the flow: `[how_you_return]` of `return.toml`, with each field
    /// and each tool the flow names.
    HowYouReturn,
}

impl OfTheReturn {
    /// Its name, as the files write it.
    pub fn name(self) -> &'static str {
        match self {
            OfTheReturn::HowYouReturn => "how_you_return",
        }
    }
}

/// [`YOUR_LINE_FILE`]: what the place `{your_line}` in the engine's words says the current directory is and what the
/// line may do in it, as its file says whether it follows main, only reads or changes only the project's tests. Each
/// part after the first begins with a space.
#[derive(Clone, Debug, Deserialize)]
pub struct YourLine {
    /// First, of a line whose work has a branch of its own: the directory is the worktree of that branch.
    pub branch: String,
    /// First, of a line that follows main, whose work has no branch: the directory holds main's latest commit.
    pub follows_main: String,
    /// Of a line that only reads.
    pub reads_only: String,
    /// Of a line that writes.
    pub writes: String,
    pub or: String,
    /// Of a line that changes only the project's tests, after `writes`: `{paths}` the paths of the project's tests,
    /// each between backticks, joined by commas, and the last by `or`.
    pub tests_only: String,
    /// Of a line that writes, where the project protects paths, after the rest: `{paths}` those paths, each between
    /// backticks, joined by commas, and the last by `and`.
    pub protected: String,
    /// After `protected`, for each of those paths whose declaration has a work say more of a change there
    /// ([`Protected::say`]), in the order of the paths: `{path}` the path, between backticks, and `{say}` what to say.
    pub say: String,
    /// Of a line that only reads and does not follow main, where the project protects paths, after `reads_only`:
    /// `{paths}` as in `protected`. A line that follows main judges no change, so it is not told the paths.
    pub protected_read: String,
    /// Of a line that writes, where the project declares expected values, last: `{paths}` those paths, as in
    /// `protected`.
    pub expected: String,
    pub and: String,
}

/// A set of rules for the agents as [`RULES_FILE`] names it, by its name.
#[derive(Clone, Debug, Deserialize)]
pub struct RuleSetFile {
    /// Its file, beside [`RULES_FILE`].
    pub file: String,
}

/// A set of rules for the agents, with its text.
#[derive(Clone, Debug)]
pub struct RuleSet {
    /// Its file, beside [`RULES_FILE`].
    pub file: String,
    /// The text of its file.
    pub text: String,
}

/// `agents/return/return.toml`: the form of a return, what the part on returning of a line's system prompt holds
/// together, and what a cell is told it writes, with its task.
#[derive(Clone, Debug, Deserialize)]
pub struct Return {
    pub form: Form,
    pub how_you_return: Told,
    pub outputs: Outputs,
    pub hands_in: HandsIn,
}

/// `agents/asks.toml`: the questions the engine itself asks the owner, by what it found of a work.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Asks {
    pub protected: AskProtected,
    pub hold: AskHold,
    pub completion_hold: Option<AskCompletionHold>,
    // default: files beside the flows kept from before the ceilings have no such question.
    pub texts: Option<AskTexts>,
}

/// The question the engine asks where the check before the merge finds that the work's item holds before its merge
/// (`holds_before_merge` of the item), once for the work: it waits for the owner, and the host is asked, the check going
/// on, only once it is answered. It recommends the option `merges` names, which is the one that lets the check go on.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct AskHold {
    pub name: String,
    pub ask: String,
    pub options: Vec<AskOption>,
    /// The number of the option, counted from 1, by which the owner lets the check go on to the merge.
    pub merges: u64,
    /// The question is the owner's: a project's architect does not answer it, whatever else the owner has it answer,
    /// except of a hold the architect of the item's project set itself.
    #[serde(default)]
    pub owner_only: bool,
}

/// The question that authorizes completion under a merge hold, and what it says when that permission is obsolete.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct AskCompletionHold {
    pub name: String,
    pub ask: String,
    pub options: Vec<AskOption>,
    pub completes: u64,
    pub owner_only: bool,
    pub withdrawn: String,
}

/// The question the engine asks where a work's own change touches a path the project protects ([`Protected`]), of the
/// files whose change the owner has not let merge: asked again under its name where those files or their changes are
/// others, or the work gives another reason for one while it stands unanswered, or it was answered with another option
/// than `merges`; withdrawn once the work touches none, or, while it stands unanswered, none but what the owner let
/// merge. It waits only where the check before the merge asks it, and recommends the option `merges` names. `ask` is
/// what it asks, `{files}` those files, each as `file` says, a blank line between two: `{path}` its path, `{added}` and
/// `{removed}` how many words the lines its change adds and those it removes hold, `{why}` why the work says the change
/// is needed, or `no_reason` where it says nothing, and `{diff}` the file's change itself.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct AskProtected {
    pub name: String,
    pub ask: String,
    pub file: String,
    /// What stands for why, of a file the work changes and says nothing of.
    pub no_reason: String,
    /// Said after the text of the project's declaration among the files, where the engine that is running cannot use it
    /// as the change leaves it: `{why}` why.
    pub declaration_unusable: String,
    /// Said after the text of a file whose change was turned down before and is asked about again: `{why}` why it was
    /// asked then.
    pub refused_before: String,
    pub options: Vec<AskOption>,
    /// The number of the option, counted from 1, by which the owner lets the change of each file asked about merge: the
    /// check before the merge passes a change under the protected paths only where each of its files was let merge so.
    pub merges: u64,
    /// Why it is withdrawn, once the work's change touches no path the project protects but what the owner let merge.
    pub withdrawn: String,
}

/// The question the engine asks in the place of [`AskProtected`] of a file whose change takes a text agents are sent
/// over its ceiling, or changes a ceiling (`[protected.ceilings]`): it says each file, and offers the same options, as
/// that one does.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct AskTexts {
    pub name: String,
    pub owner_only: bool,
    pub ask: String,
    /// Said after a file that goes over: `{source}` the path the ceiling is of, `{total}` the characters agents would
    /// be sent of it, and `{ceiling}`.
    pub over: String,
    /// Said after the declaration, where the change changes a ceiling.
    pub moved: String,
}

/// An option of a question the engine asks: what the work does by it, and what follows from it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct AskOption {
    pub does: String,
    pub follows: String,
}

/// The form: the fields of the kind of return that does the cell's work, in their order, the same for every cell of
/// a line; the blocks of the line's cells go in the field [`OUTPUTS`]. The kind that asks for tools holds each tool
/// the flow names and the fields of `tools`, and nothing else.
#[derive(Clone, Debug, Deserialize)]
pub struct Form {
    /// The engine's fields a return that does the cell's work holds, by name, in order.
    pub outcome: Vec<String>,
    /// The engine's fields a return that asks for tools may hold beside them, by name, in order.
    // default: a flow kept from before the kind held any has no such list, and its form holds none.
    #[serde(default)]
    pub tools: Vec<String>,
}

/// What holds together the part on returning of a line's system prompt, the same for every cell of the flow.
#[derive(Clone, Debug, Deserialize)]
pub struct Told {
    pub heading: String,
    pub first: String,
    /// The two kinds of return, `{beside}` in it what the kind that asks for tools may hold beside its requests.
    pub kinds: String,
    /// What fills `{beside}`, where the returns of the flow hold a field of the form's `tools`.
    // default: a flow kept from before says it in `kinds`, which then has no `{beside}`.
    #[serde(default)]
    pub beside: String,
    /// An item of a list of fields or tools, `{text}` its words.
    pub item: String,
    /// The fields told `listed`, in order.
    pub listed: Vec<String>,
    pub fields: String,
    pub owner_reads: String,
    /// The fields the owner reads, in the order `owner_reads` names them.
    pub reads: Vec<String>,
    pub and: String,
    /// One tool's limit in the line of the limits `tools` holds: `{tool}`, `{requests}` how many requests one return may
    /// ask of it.
    pub limit: String,
    /// What joins the limits.
    pub limits_between: String,
    /// What heads the tools and says how the kind of return that asks for them holds them, where the flow names any;
    /// `{limits}` is each tool's limit as `limit` says it.
    pub tools: String,
}

/// What a cell is told it writes, with its task: its blocks, each on a line after the heading.
#[derive(Clone, Debug, Deserialize)]
pub struct Outputs {
    pub heading: String,
    pub block: String,
    /// What a block's line says after its name: that it is a choice, `{values}` its values; that the owner reads it;
    /// that the cell must hand it in every time.
    pub choice: String,
    pub shown: String,
    pub must_write: String,
    /// What stands in place of the list where the cell writes no block.
    pub none: String,
    /// What follows the list, once, where a block of it is one the owner reads.
    pub owner_reads: String,
}

/// What each round of a cell is told of the rules its return is held to, as `[hands_in]` of `return.toml` words them:
/// after the heading, a line for each, in `item`.
#[derive(Clone, Debug, Deserialize)]
pub struct HandsIn {
    pub heading: String,
    pub item: String,
    /// A block the cell must hand in every time, `{block}` its name.
    pub every_time: String,
    /// What follows the list, once, where a line of it is one of `every_time`.
    pub every_time_after: String,
    /// A block the cell must hand in every time, `{block}` its name, told in place of `every_time` to a round that
    /// messages to its line alone ran, which is held to it only where a message shows it must change.
    pub by_messages: String,
    /// A value of a choice that stands with nothing but some blocks: `{block}` the choice, `{value}` the value, and
    /// `{only}` the blocks, each in `only`, joined by `between`.
    pub nothing_but: String,
    pub only: String,
    pub between: String,
    /// A value of a choice that stands with nothing beside it, `{block}` and `{value}` as in `nothing_but`.
    pub alone: String,
    /// A verdict: `{block}` the choice, `{fails}` its value that does not pass, `{dialogue}` the dialogue its points go
    /// in.
    pub verdict: String,
}

/// A field of a return that is the engine's, which every agent cell has: `agents/return/fields/<name>.toml`. It is a
/// field of the kind of return that does the cell's work.
#[derive(Clone, Debug, Deserialize)]
pub struct Field {
    /// Every return of that kind holds it.
    #[serde(default)]
    pub required: bool,
    pub told: ToldAs,
    pub words: String,
    /// What is told after the list of the fields, of a field told `listed`.
    pub also: Option<String>,
    /// Only the returns of a flow that says `named_waits` hold it.
    #[serde(default)]
    pub named_waits: bool,
    /// The returns of a batch's flow leave it out.
    #[serde(default)]
    pub not_in_batches: bool,
    pub shape: toml::Value,
}

impl Field {
    /// Whether the returns of the flow hold it.
    pub fn in_flow(&self, flow: &crate::Compiled) -> bool {
        (flow.named_waits || !self.named_waits) && !(self.not_in_batches && flow.root == Some(crate::Root::Batch))
    }
}

/// A kind of return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReturnKind {
    /// A return that asks the engine for tools.
    Tools,
    /// A return that does the cell's work.
    Outcome,
}

impl ReturnKind {
    /// Its name, as the files write it, which is its field in a return.
    pub fn name(self) -> &'static str {
        match self {
            ReturnKind::Tools => "tools",
            ReturnKind::Outcome => "outcome",
        }
    }
}

/// `agents/return/sent_back.toml`: what a round is told of the return before it that was sent back.
#[derive(Clone, Debug, Deserialize)]
pub struct SentBack {
    /// What comes before the list.
    pub heading: String,
    /// What comes before the list of an earlier round of the run, told to a session that never saw it: `{round}` its
    /// number.
    pub earlier: String,
    /// An item of the list, `{text}` the words of one thing wrong.
    pub item: String,
    /// A long list of withdrawals of missing questions, with `{count}` and sample `{names}`. Older flows list each.
    pub missing_questions: Option<String>,
    /// What comes between two names where a text names several.
    pub between: String,
    /// What follows the list.
    pub again: String,
    /// What follows the list where the return it is for stands for nothing of what the next gives: it asked for calls,
    /// or it could not be read, so the next gives it whole.
    pub again_whole: String,
    /// The words of each thing that can be wrong with a return.
    pub faults: SentBackFaults,
    /// Why what came back could not be read as a return, which [`SentBackFaults::unreadable`] says in its `{why}`.
    pub unreadable_why: UnreadableWhy,
}

/// Why what came back could not be read as a return: `{error}` what the reading of its JSON says, `{name}` a tool's
/// name.
#[derive(Clone, Debug, Deserialize)]
pub struct UnreadableWhy {
    /// It does not have the form's shape.
    pub not_of_its_form: String,
    /// A tool's requests are not a list.
    pub requests_not_a_list: String,
}

/// The words of each thing that can be wrong with a return, by its kind. In a text, `{block}` is a block's name,
/// `{name}` a name as the return wrote it or, of what it dealt with, the datum's or the group's name, `{value}` a value it wrote,
/// `{values}` the values of a choice, each between backticks, `{version}` a version's number, `{why}` why what came
/// back could not be read and `{changes}` what git says the worktree holds that is not committed.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SentBackFaults {
    pub asks_nothing: String,
    pub not_an_output: String,
    pub written_twice: String,
    pub no_value: String,
    pub not_a_value: String,
    pub not_a_choice: String,
    pub not_handed_in: String,
    /// `{block}` a choice written with `{value}`, which a return holds with nothing but what its file names, and
    /// `{besides}` the other blocks the return holds, each between backticks, joined by `between`.
    pub nothing_but: String,
    pub unreadable: String,
    pub not_run_by: String,
    pub dealt_with_twice: String,
    pub dealt_with_nothing: String,
    pub written_over: String,
    pub choice_changed: String,
    pub unchanged_dialogue: String,
    pub unchanged_first: String,
    pub asks_and_works: String,
    pub not_watched: String,
    pub not_a_tool: String,
    /// `{name}` a tool the return asks `{count}` times, more than the `{most}` its file lets one return ask it.
    pub too_many_requests: String,
    /// `{block}` a text written in `{lines}` lines, `{over}` more than the `{most}` its file lets a version hold.
    pub too_many_lines: String,
    pub unchanged_not_written: String,
    /// `{name}` a name in `waits_for_questions` that is no question unanswered as the round began, nor one it asks. Flow files kept from before have none.
    #[serde(default)]
    pub no_such_wait: String,
    /// Of a return that names questions it waits for and leaves nothing new that runs its cell, when no answer or
    /// input could start it. Flow files kept from before have none.
    #[serde(default)]
    pub nothing_left_to_wait: String,
    pub question_taken: String,
    pub no_such_question: String,
    pub question_answered: String,
    pub question_twice: String,
    pub not_an_option: String,
    /// Of a return read before a cell could ask only where it writes the work's questions.
    pub not_answerable: String,
    /// Of a return read while a cell had words of its own, `{name}` them: no return is sent back for it.
    pub not_answered: String,
    /// `{block}` the owner's messages to the line, or a group that holds them, named in `dealt_with`, and `{reference}`
    /// the message, as item/message, given to the run that the line has not replied to.
    pub not_replied: String,
    /// `{path}` a file the project protects that the work changes, and of which it says not why.
    pub unexplained: String,
    /// `{path}` a file of the project's expected values that the work changes, and of which it says not why.
    pub unexplained_expected: String,
    /// `{path}` a file the project protects whose change was turned down and that the work left as it was, with no new
    /// reason.
    pub refused: String,
    /// `{path}` a file that the run of a line that changes only the project's tests changed, and that is none of them.
    pub not_a_test: String,
    pub not_a_test_from: String,
    /// `{path}` such a file that the engine put back, `{agents}` the commit that holds the version the run made of it.
    pub not_a_test_restored: String,
    /// `{commit}` a commit of the work's branch, not on main, whose author, `{author}`, or committer, `{committer}`,
    /// is not the installation's identity, `{identity}`, each as git writes it.
    pub not_by_identity: String,
    /// `{changes}` what git says the worktree holds that is not committed, files it neither tracks nor ignores among
    /// them, where the round of a line that may change the work ended.
    pub uncommitted: String,
    /// `{changes}` the same, where a merge is under way in the worktree, begun and not committed.
    pub merging: String,
    /// Of a return read while a question said whether the option taken goes into the design tree, `{name}` one so marked
    /// whose answer the work's change had not written there: no return is sent back for it, and one kept is shown so.
    pub tree_unchanged: String,
    /// `{line}` a line of a block whose lines name entries of the design tree (`names_tree_entries`) that is not
    /// written as the tree's format (`agents/tree.toml`) refers to an entry, or names one the tree on the work's branch
    /// lacks.
    pub not_an_entry: String,
    /// `{faults}` each fault found in the forms of the design tree's files on the work's branch, a line to a fault, as
    /// `agents/tree.toml` words it, where the round's line may change the work and not only its tests, and the work's
    /// change against main changes the tree.
    pub tree_form: String,
    /// `{block}` what an act of the engine's wrote, dealt with by a return that leaves nothing new that runs the act,
    /// and `{runs}` the blocks that run the act, each between backticks, joined by `between`.
    pub unanswered: String,
    /// `{name}` a dialogue the cell answers as the maker, named as dealt with and answered in nothing, and `{watched}`
    /// what the other side watches, each between backticks, joined by `between` (design document `data-and-context`,
    /// 42).
    pub word_owed: String,
    /// `{name}` as for `word_owed`, where the other side watches nothing the cell's round can change.
    pub word_owed_alone: String,
    /// `{block}` a verdict written with `{value}`, which does not pass, and no version of its dialogue, `{name}`.
    pub no_point: String,
    /// `{blocks}` the blocks the cell may write that have no version yet, each between backticks, joined by `between`,
    /// where the work could not go on with the return taken.
    pub would_stall: String,
    /// `{blocks}` the blocks a round the owner's messages alone ran while the work is held back wrote, each between
    /// backticks, joined by `between`.
    pub changed_while_held_back: String,
    /// `{block}` a block of waits named as dealt with by a return while the wait of its entry `{reference}`, given to
    /// the run, still stands and no act among the calls made since the cell last dealt with the block cleared it or
    /// said why it is left to the owner.
    pub wait_stands: String,
    /// `{block}` and `{reference}` as for `wait_stands`, where the wait is a question the architect may answer itself, so
    /// that no remark or talk explains it and only an act that clears it counts.
    pub wait_answerable: String,
    /// The message at `{reference}` in the input `{block}` is still owed an answer.
    pub owner_message: String,
}

impl SentBackFaults {
    /// The words of the thing wrong that `agents/return/sent_back.toml` keeps under this key, as they are written, with
    /// no place filled; none where it keeps none.
    pub fn text(&self, key: &str) -> Option<String> {
        // default: `.ok()` is on serialising a struct of strings, which cannot fail, and none is the documented answer
        // for a key the file keeps no words for.
        let fields = serde_json::to_value(self).ok()?;
        fields.get(key)?.as_str().map(str::to_string)
    }
}

/// Where a field's words go in the part on returning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToldAs {
    /// A paragraph of its own.
    Alone,
    /// After the words of [`OUTPUTS`], in their paragraph.
    WithOutputs,
    /// In the list of the fields that are not blocks.
    Listed,
}

/// A tool of the engine's: `agents/tools/<name>.toml`.
#[derive(Clone, Debug, Deserialize)]
pub struct Tool {
    pub words: String,
    /// A short reminder of how to request missing details, given only after compaction in a round with this tool.
    pub after_compaction: Option<String>,
    /// The names its words use that the tool itself defines, such as the keys of what it gives and the SQL function it
    /// points to: the Flow page counts them as defined among the names between backticks in the texts sent to agents.
    /// Nothing is filled in for them, as for the settings that `names` in `agents/installation.toml` lists.
    #[serde(default)]
    pub defines: Vec<String>,
    /// Of `query`, the tables its words list with their columns; every one agents may see where it names none. A query
    /// finds the others in `table_descriptions`.
    #[serde(default)]
    pub lists: Vec<String>,
    /// What the tool says of its own answers, by name, `{name}` places in each filled where it is said.
    #[serde(default)]
    pub texts: BTreeMap<String, String>,
    /// How many bytes of a result of the tool `query` a message gives; a result longer is given cut and kept whole in
    /// a file, and in the records where the tool's results are kept. Only `query` has its results cut. With none, a
    /// result is given whole.
    pub given_bytes: Option<usize>,
    /// Whether the engine keeps the text of each result of the tool in the work's records (`kept`): a tool that brings
    /// in what the store does not hold, as a run of the tests, keeps it; one whose result the engine works out from its
    /// own records, as a query of them, says `kept = false`, and the records keep only that the call was answered and
    /// when, the round given the result holding it in its message; but a call of it whose result brought in what the
    /// store does not hold, as a view of the project's host, is kept all the same, as the engine says of that call. A
    /// file that says nothing keeps it.
    #[serde(default = "kept")]
    pub kept: bool,
    /// Whether a request of it that its cell had not asked since the cell last handed something in is progress toward
    /// the limit of calls: a run that dealt with nothing and asked it such a request is not counted as one that only
    /// asked for calls. A tool that costs each time and whose new request shows no new work, as a fork, says nothing and
    /// is not. What a request does not show, as changed code under the same words, is judged by the work's branch
    /// (`decide::records::CallEvidence::BranchTree`).
    #[serde(default)]
    pub new_request_is_progress: bool,
    /// The shape of a request of it.
    pub request: toml::Value,
    /// The most requests of it one return holds (at least one): the form of a return holds the tool's list to as many,
    /// and the engine sends back a return that asks it more often, so that what a round is given of the results of
    /// one return stays bounded (principle what-grows-is-read-in-bounded-parts). One of `act` and of `look` by design;
    /// each other tool's set above the most any return asked of it (data: `research/requests-per-return-measured.md`).
    pub requests: usize,
    /// Of the tool `act`, the most bytes of the words of one `tell`: a batch with a longer one is refused, since what
    /// one architect says to another is given to the other's rounds, as many entries at once as its bound lets. Every
    /// other tool says none.
    pub tell_bytes: Option<usize>,
    /// Of `act`, the most bytes of the question and its options in one `ask_item`.
    pub question_bytes: Option<usize>,
    /// What fills each place of its words that the engine fills by how the installation runs the tool, by the place's
    /// name: the words for each way, by the way's name, which the engine chooses.
    #[serde(default)]
    pub places: BTreeMap<String, BTreeMap<String, String>>,
    /// What a round is told of a request of it that cannot be read as that shape: `{error}` what the reading said.
    pub unreadable: Option<String>,
    /// What a round is told where the tool could not run its check at all, whatever the host: `{why}` what stopped it.
    pub could_not_check: Option<String>,
    /// How much of a result of it a round is given.
    pub given: Option<ResultGiven>,
    /// What it says where the host is the local repository, in place of `words`.
    pub words_local: Option<String>,
    /// What it says of what a run found, whatever the host. Boxed because service handles carry tools by value.
    pub result: Option<Box<ResultWords>>,
    /// What it says of a measurement it ran.
    pub measurement: Option<MeasurementWords>,
    /// What it says of the runs that the push of a call's branch started, of the workflows a request names.
    pub pushed: Option<PushedWords>,
    /// What it says of the commit it runs, whatever the host.
    pub commit: Option<CommitWords>,
    /// What it says where the host is GitHub.
    pub github: Option<GithubWords>,
    /// What it says where the host is the local repository.
    pub local: Option<LocalWords>,
    /// What it says of a request for the lock files, whatever the host.
    pub lock: Option<LockWords>,
    /// What it says of the run it asks of the host and waits for, whatever kind of run and whoever asks.
    pub run: Option<RunWords>,
    /// How the fast workflow is run for it, the same for every project.
    pub fast: Option<FastRun>,
    /// How much a request of it gives, where it gives views of the engine's state: the tool `look`.
    pub bounds: Option<ViewBounds>,
}

impl Tool {
    /// Whether the request schema of `act` declares a property of an act.
    pub fn act_property(&self, name: &str) -> bool {
        self.request
            .get("properties")
            .and_then(|fields| fields.get("acts"))
            .and_then(|acts| acts.get("items"))
            .and_then(|act| act.get("properties"))
            .and_then(|fields| fields.get(name))
            .is_some()
    }

    fn look_field(&self, name: &str) -> Option<&toml::Value> {
        self.request.get("items")?.get("properties")?.get(name)
    }

    /// Whether this version of `look` declares a request property.
    pub fn look_property(&self, name: &str) -> bool {
        self.look_field(name).is_some()
    }

    /// Whether this version of `look` explicitly declares the named item part.
    pub fn look_part(&self, name: &str) -> bool {
        self.look_field("part")
            .and_then(|part| part.get("enum"))
            .and_then(toml::Value::as_array)
            .is_some_and(|parts| parts.iter().any(|part| part.as_str() == Some(name)))
    }

    /// A result of the tool as a round is given it before it is cut at the bound of its `given`: where the tool's file
    /// says what a test said, with what each test said cut as [`ResultWords::given`] says; any other result as it is.
    /// The result of a call is given this way wherever it is given, a round and a datum alike.
    pub fn shortened<'a>(&self, result: &'a str) -> std::borrow::Cow<'a, str> {
        if let Some((preview, _)) = self
            .given
            .as_ref()
            .and_then(|given| self.push_preview(result, given.bound))
        {
            return std::borrow::Cow::Owned(preview);
        }
        match &self.result {
            Some(words) => std::borrow::Cow::Owned(words.given(result)),
            None => std::borrow::Cow::Borrowed(result),
        }
    }
}

/// `[bounds]` of `agents/tools/look.toml`: how much one request of the views gives. Sizes are in bytes, as every tool's
/// bounds are; the rest count what they name.
#[derive(Clone, Debug, Deserialize)]
pub struct ViewBounds {
    /// The most views one request holds; those past it are not run, and are named.
    pub views: usize,
    /// The most bytes the views of one request come to; a view past it is not run, and is named.
    pub total: usize,
    /// The most bytes the view of one item gives.
    pub item: usize,
    /// The most bytes the tree of items gives, its deepest levels folded past it.
    pub items: usize,
    /// The most bytes a piece of one version of a block gives.
    pub text: usize,
    /// The most bytes a page of the message directory gives; older definitions use the item bound.
    pub messages: Option<usize>,
    /// The most bytes the view of the project's open pull requests and branches on its host gives.
    pub pulls: usize,
    /// The most bytes the view of the project's main gives.
    pub main: usize,
    /// The most bytes of each datum of an item's card its view gives; the rest is asked from the byte it stopped at.
    pub datum: usize,
    /// How many of an item's latest talk messages its view gives.
    pub talk: usize,
    /// The most bytes of each talk message its item's view gives.
    pub message: usize,
    /// How many of the latest entries of an item's course its view gives.
    pub course: usize,
    /// How many of an item's latest runs its view gives.
    pub runs: usize,
    /// The most characters of a reason, or of any other text someone wrote, a line of the tree gives.
    pub reason: usize,
    /// The most bytes the view of what happened in a project gives; the rest is asked from a moment.
    pub recent: usize,
    /// How many days the view of what happened looks back where the request names none.
    pub days: u64,
    /// The most bytes the view of the project's items in the order its free slots go to them gives, with its slots.
    pub order: usize,
    /// The most bytes the view of the items an item depends on, in their order, gives.
    pub layer: usize,
    /// The most bytes a search gives, with how many matches it found in all.
    pub search: usize,
    /// How many characters a match of a search gives on either side of the text it found.
    pub around: usize,
    /// The most bytes the view of the observations gives, a list of them or one whole.
    pub observations: usize,
    /// The most bytes the view of what waits on the owner gives.
    pub owner: usize,
    /// The most bytes the view of the accounts the agents' programs run under gives.
    pub accounts: usize,
    /// The most characters of a reason, or of a line of an observation's text, a line of what happened or of the
    /// observations gives.
    pub line_chars: usize,
}

/// `[fast]` of `agents/tools/run_tests.toml`: what every project's fast workflow is run with for a request of
/// `run_tests`, where its declaration sets nothing else.
#[derive(Clone, Debug, Deserialize)]
pub struct FastRun {
    /// The time the tests a request names may take together, such as `10m`, as [`budget_of`] reads it; a project's
    /// `ci.fast.budget` takes its place.
    pub budget: String,
}

/// What a result of `run_tests` says of the tests and checks a run found. `{...}` are filled in a run.
#[derive(Clone, Debug, Deserialize)]
pub struct ResultWords {
    /// What opens it: `{which}` the workflow's role (`which_fast`, `which_full`), `{commit}`, `{url}` of the run,
    /// `{came}` what it came to.
    pub head: String,
    pub which_fast: String,
    pub which_full: String,
    /// What it came to: `{passed}` of `{total}`, tests and checks, apart by `came_join`.
    pub came_tests: String,
    pub came_checks: String,
    /// Said after `came_checks` of a fast run that names no test, where a check passed and no JUnit file came. Absent in
    /// earlier flows.
    pub came_no_results: Option<String>,
    /// Said after `came_checks` of a fast run that names no test, where a check passed and JUnit files came: `{jobs}` the
    /// jobs that sent one. Absent in earlier flows.
    pub came_results: Option<String>,
    /// Said after `came_results` where a passed check sent no file: `{checks}` those checks. Absent in earlier flows.
    pub came_results_unknown: Option<String>,
    pub came_join: String,
    /// What the fast run came to beside what was asked for: `{failed}` tests nobody named that did not pass, and the
    /// jobs `{jobs}` that are no named check and did not pass.
    pub came_beside: String,
    pub came_jobs: String,
    /// What the run came to where it came to none of them that was read.
    pub came_none: String,
    /// Said of a fast run with a job that failed with no failed test, where `{main}` has changed its workflow since the
    /// commit's branch took `{main}` in.
    pub workflow_changed: String,
    /// Said of a job a request asks the log of that no job of its fast run is named: `{job}` the name.
    pub no_job: String,
    /// A run not ended in the time it may take, which the engine cancelled: `{limit}` that time, `{unended}` nothing, or
    /// `over_limit_unended` where GitHub had not ended the run by then either.
    pub over_limit: String,
    pub over_limit_unended: String,
    /// The title of the tests that did not pass, of those that passed, and of the jobs.
    pub tests_title: String,
    pub passed_title: String,
    pub jobs_title: String,
    /// A test: `{name}`, `{became}` one of the following, `{time}` as `time` says it where the results give one; the
    /// time of a job is said the same way.
    pub test: String,
    pub time: String,
    /// The time of a test that passed and took longer than the limit the project declares for one test (`test_too_long`
    /// of `[ci]`): `{time}` as `time` has it, and `{line}` that limit in seconds. Said instead of `time`, and only then.
    pub time_over: String,
    pub passed: String,
    pub failed: String,
    /// A test that failed where its results call the kind of its failure (`type`), said as `{became}` of `test`:
    /// `{kind}` that word.
    pub failed_as: String,
    pub skipped: String,
    /// A name asked for that no test of the run has: `{why}`.
    pub not_run: String,
    /// A name asked for, no test of the run has it, and a unit was not built: `{why}`.
    pub not_built: String,
    /// What a test that failed said, as the results hold it, whole, what the step that failed a job with no failed
    /// test of its own printed, as the job's log holds it, whole, or what the local host's check command printed,
    /// whole: `{said}`.
    pub output: String,
    /// The most bytes of one such text, of a test or of a step, that a round is given of a result
    /// ([`ResultWords::given`]): its beginning and its end, where it is longer, and between them `output_cut`, in
    /// which `{lines}` is how many whole lines and `{bytes}` how many bytes were left out.
    pub output_bytes: usize,
    pub output_cut: String,
    /// Said beneath the line of a test that failed and is red on the main of the project as well, as the engine knows
    /// it from the checks it ran on main's head: `{main}` the main branch's name, `{head}` the head it failed on.
    pub also_on_main: String,
    /// Said beneath the line of a job that failed and is a check the fast workflow runs by name that is red on the main
    /// of the project as well: `{main}` the main branch's name, `{head}` the head it failed on.
    pub also_on_main_check: String,
    /// A job of the workflow: `{name}`, `{how}` one of the following, `{time}` as `time` says it for a job that ran to a
    /// conclusion, or as `job_untimed` says where GitHub gives no time for it, and `{link}` as `link` says it.
    pub job: String,
    pub link: String,
    pub job_passed: String,
    pub job_failed: String,
    pub job_broken: String,
    /// A job whose status is missing, or one whose `{status}` the engine does not recognise.
    pub job_status_missing: String,
    pub job_status_unrecognised: String,
    pub job_pending: String,
    /// A job GitHub still lists as not ended, with no conclusion, after the time the engine waited for it in a run it
    /// had listed as completed: `{state}` one of the two words that follow, and `{waited}` how long after the run was
    /// listed completed.
    pub job_unsettled: String,
    /// The state GitHub lists a job in that has started and not ended, and one that waits for a runner.
    pub state_pending: String,
    pub state_queued: String,
    /// A job that did not run.
    pub job_skipped: String,
    /// A job that ran to a conclusion and has no time to give.
    pub job_untimed: String,
    /// A check named that the run has no job of.
    pub job_missing: String,
    /// What is said beneath a job that failed with no failed test of its own to say why, where its log could not be
    /// read: `{why}`. Where it was read, what the step that failed it printed is said as `output` says what a test said.
    pub log_unreadable: String,
    /// The run uploaded no JUnit it can read, so no test's result is known: `{why}`.
    pub no_junit: String,
    /// What the check before a merge was judged by: `{urls}` the runs.
    pub verdict_by: String,
    /// What the check before a merge says of the jobs of its runs that are not said as what failed: `{jobs}` each as
    /// a line of `job`, joined by a line break and the indent that sets them under it.
    pub verdict_jobs: String,
    /// A unit not built: `{unit}`, `{why}`.
    pub unit_not_built: String,
    /// A name asked for that no test of the run has; and the same where a unit was not built, so that the test may be
    /// in it: `{units}` them.
    pub no_such_test: String,
    pub no_such_test_unbuilt: String,
    /// Said beneath a name no test of the run has, where the run's runner said the tests of the commit that have the
    /// closest names (`{names}`, joined by a comma), that it holds none close, or nothing of the name.
    pub nearest_in_commit: String,
    pub none_near_in_commit: String,
    pub no_near_said: String,
    /// Each test a name has was skipped.
    pub all_skipped: String,
    /// The title of the tests the budget of a fast run did not let run to their end, apart from those that did not
    /// pass.
    pub short_title: String,
    /// A test the run stopped as its budget ran out, said as `{became}` of `test`.
    pub stopped: String,
    /// A test the run did not start, its budget used up, said as `{became}` of `test`.
    pub not_started: String,
    /// Said of a request of the fast workflow that ran past the line of the project's earlier requests: `{ran}`, `{line}`
    /// and `{median}` of them.
    pub slow_ran: String,
    /// Said of one that waited for a runner past the line of the machine's worst waits of earlier hours: `{queued}` and
    /// `{line}`.
    pub slow_queued: String,
    /// What opens the tests it named that earlier requests asked for.
    pub slow_names_title: String,
    /// One of them: `{name}`, `{with}` the median run time of the earlier requests that asked for it and `{requests}` how
    /// many.
    pub slow_name: String,
    /// Said where more of them are left out than the list holds: `{left}` how many.
    pub slow_more: String,
    /// Said where no test the run's results name has a time.
    pub slow_untimed: String,
    /// A fast run's timed steps have no machine for `{job}`, for the given reason `{why}`. Absent in earlier flows.
    pub step_machine_unknown: Option<String>,
    /// The steps of the run's commands that have a budget (a file ending `.budgets.csv` beside their files of seconds),
    /// of the fast workflow: the title, and a line for each, `step`: `{step}`, `{command}`, `{unit}` as `step_unit` says
    /// it where the step has a unit, `{seconds}` it took and `{budget}` it may take.
    pub steps_title: String,
    pub step: String,
    pub step_unit: String,
    /// The steps of a job that ended with no verdict, or of a job of a workflow the push of a branch started, which GitHub
    /// lists: the title, and a line for each, `job_step`: `{name}`, `{how}` as the words of a job say how it ended,
    /// `{time}` as `time` says it.
    pub job_steps_title: String,
    pub job_step: String,
}

impl ResultWords {
    /// A text made as a result is, as a round is given it: what each test that failed said, what each step that failed
    /// a job printed and what the local host's check command printed, which `output` puts in a fence after its first
    /// words, is given in at most `output_bytes`, its beginning and its end, with `output_cut` between them where it is
    /// longer; the rest of the text, and what said no more than that, as it is. The records keep the text whole, and
    /// one of them cannot take the room of the others.
    pub fn given(&self, text: &str) -> String {
        self.given_marked(text).0
    }

    /// [`Self::given`], and where in the text given each cut put what it added to what a test said, the marker with
    /// the line breaks around it, as the byte it begins at and the byte it ends before, in order.
    pub fn given_marked(&self, text: &str) -> (String, Vec<(usize, usize)>) {
        let before = match self.output.split_once("{said}") {
            Some((before, _)) if !before.is_empty() => before,
            _ => return (text.to_string(), Vec::new()),
        };
        let mut out = String::with_capacity(text.len().min(1 << 20));
        let mut added = Vec::new();
        let mut rest = text;
        while let Some(at) = at_a_line_start(rest, before) {
            let body = &rest[at + before.len()..];
            out.push_str(&rest[..at + before.len()]);
            let Some((fence, said, after)) = fenced_after(body) else {
                // Not what a test said, or never closed: left as it is.
                rest = body;
                continue;
            };
            out.push_str(fence);
            out.push('\n');
            let cut = crate::system::within_cut(said, self.output_bytes, &self.output_cut);
            if let Some((from, to)) = cut.added() {
                added.push((out.len() + from, out.len() + to));
            }
            out.push_str(&cut.text);
            rest = after;
        }
        out.push_str(rest);
        (out, added)
    }
}

/// What a fenced text, as [`crate::system::fenced`] writes it, is at the start of `body`: its fence, what the fence
/// holds, and `body` from the line that closes the fence. None where `body` does not begin with one that is closed. The
/// fence is longer than any run of backquotes in what it holds, so the first line that is the fence closes it.
fn fenced_after(body: &str) -> Option<(&str, &str, &str)> {
    let fence = body.split('\n').next()?;
    if fence.len() < 3 || !fence.bytes().all(|b| b == b'`') {
        return None;
    }
    let held = body[fence.len()..].strip_prefix('\n')?;
    let end = held.find(&format!("\n{fence}"))?;
    Some((fence, &held[..end], &held[end..]))
}

/// Where `words` begin in `text` at the start of a line, the first such place.
fn at_a_line_start(text: &str, words: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(i) = text[from..].find(words) {
        let at = from + i;
        if at == 0 || text.as_bytes()[at - 1] == b'\n' {
            return Some(at);
        }
        from = at + 1;
        while !text.is_char_boundary(from) {
            from += 1;
        }
    }
    None
}

/// What a result of `run_tests` says of a measurement it ran in slices: its slices and rounds, what it held of its
/// machine and why it stopped, the resolution each deciding metric is judged by, each comparison and each twin's line,
/// how many comparisons ended as changed against what chance gives, each slice's jobs, as `[result]` says jobs, and
/// what each slice measured, the count of the rows kept or, for a slice whose rows are not kept, the file it
/// uploaded. `{...}` are
/// filled in a run.
#[derive(Clone, Debug, Deserialize)]
pub struct MeasurementWords {
    /// What opens it: `{name}` the measurement, `{workflow}` its workflow, `{commit}` the commit measured, `{base}` the
    /// commit the work's change began from, `{slices}` how many slices ran, `{ran}` the rounds their runs gave,
    /// `{rounds}` the most rounds a piece was judged on, `{came}` how their jobs ended, one of the two following.
    pub head: String,
    /// Said after the head where rounds ran and no look was complete, so that nothing was judged: `{ran}` the rounds
    /// that ran, `{first}` the rounds the first look takes.
    pub none_judged: String,
    pub came_passed: String,
    pub came_failed: String,
    /// What it held of the machine it ran on, where it took a turn: `{machine}`, `{turns}` how many turns its slices
    /// took, `{waited}` how long they waited for them together, `{held}` how long they held them together, and `{cores}`
    /// as `cores` or `cores_unknown` says.
    pub held: String,
    /// The cores it timed on, where the project declares them: `{cores}` how many.
    pub cores: String,
    /// The cores it timed on, where the project does not say.
    pub cores_unknown: String,
    /// What it held where it ran on machines of the host's own, which each run has to itself.
    pub held_hosted: String,
    /// The slices whose runs were on the machine already when they were asked for, so that they took no turn:
    /// `{machine}` and `{slices}` their numbers.
    pub held_already_running: String,
    /// What it says after what it held where a runner of the machine its slices ran on was busy with a job that is none of
    /// their runs while they were timed, so that what they read may be disturbed: `{machine}`, and `{slices}` their
    /// numbers.
    pub disturbed: String,
    /// What it says of the checks of the machine's runners made while a slice whose run did not finish well timed, on a
    /// machine the installation names engine-only: `{slice}`, `{machine}`, `{checks}` how many were complete, `{gap}` the
    /// least time between two, and `{none}`, `runner_checks_none` where there was at least one and no job beside the run
    /// was seen, and empty otherwise.
    pub runner_checks: String,
    /// What `{none}` of `runner_checks` is where no job beside the run was seen in a complete check.
    pub runner_checks_none: String,
    /// Where a check of the runners could not be made for `{slice}` on `{machine}`, and `{why}`.
    pub runner_check_unreadable: String,
    /// Why it stopped, after what it held: `{end}`, one of the three `end_` words.
    pub stopped: String,
    /// Every piece ended.
    pub end_every: String,
    /// The rounds the next judgment needs would not end in the time left: `{left}` that time, `{limit}` the time its
    /// slices may take together.
    pub end_time: String,
    /// The owner or the overseer cancelled what was left of it: `{who}` who, one of the two words following, and
    /// `{why}` the reason given.
    pub end_cancelled: String,
    /// The same, where it was cancelled before any slice of it ran: `{name}` the measurement, `{who}` and `{why}`.
    pub cancelled_before: String,
    pub cancelled_by_owner: String,
    pub cancelled_by_overseer: String,
    /// A slice's run ended the measurement: `{slice}` its number from 1, `{how}` one of the `how_` words.
    pub end_slice: String,
    /// How a slice's run that ended the measurement ended: it finished and a job did not pass; it was cancelled, not by
    /// the engine as it ran; it was cancelled by the engine for running longer than `{allowed}`, the time it was
    /// allowed; that, and GitHub had not ended it a time the run may take after; or it finished and what it measured
    /// could not be read.
    pub how_job_failed: String,
    pub how_cancelled: String,
    pub how_over_limit: String,
    pub how_unended: String,
    #[serde(rename = "how_unread")]
    pub how_unreadable: String,
    /// The resolution a deciding metric's comparisons are judged by, as the declaration gives it: `{metric}`, `{part}`
    /// in parts in a hundred.
    pub resolution: String,
    /// The same, where the request set it: `{metric}`, `{part}`, and `{declared}` the declaration's.
    pub resolution_set: String,
    /// The same, where the request set it and the declaration gives the metric none: `{metric}`, `{part}`.
    pub resolution_set_none: String,
    /// What opens the comparisons.
    pub comparisons_title: String,
    /// A comparison's line, or a twin's: `{piece}`, `{metric}`, `{side}`, `{reference}` the reference side, `{rounds}`
    /// how many rounds it was judged on, `{medians}` as `medians` says, `{interval}` as `interval` or `no_interval`
    /// says, and `{state}` one of the `state_` or `twin_` words.
    pub comparison: String,
    /// The medians of the side's values and the reference's, the side's first as in its ratio: `{side}`, `{reference}`,
    /// `{unit}` the metric's.
    pub medians: String,
    /// The interval of the ratios, each end as parts in a hundred off 1: `{low}`, `{high}`.
    pub interval: String,
    /// No interval: `{ratios}` how many of its `{rounds}` gave a ratio, and `{unratioed}` as `unratioed` says, or empty.
    pub no_interval: String,
    /// How many rounds gave no ratio for the reference's value not above zero: `{unratioed}`.
    pub unratioed: String,
    /// What a comparison came to: higher, lower, within `{part}` in a hundred, biased by its twin, ended for time with
    /// `{rounds}` its estimate and `{time}` the time the rounds still to run would take, the same where the time ran
    /// out, going on where the measurement stopped first, and reported only. `state_ended_enough` is said in place
    /// of `state_beyond` and `state_unresolved` where the estimate is no more than the rounds it ran.
    pub state_higher: String,
    pub state_lower: String,
    pub state_within: String,
    pub state_biased: String,
    pub state_beyond: String,
    pub state_unresolved: String,
    pub state_ended_enough: String,
    pub state_going: String,
    pub state_reported: String,
    /// A twin's line: its interval holds 1, holds no 1, or it has none.
    pub twin_holds: String,
    pub twin_off: String,
    pub twin_none: String,
    /// How many comparisons ended as changed against chance: `{changed}` of `{deciding}`, `{off}` the twins' intervals
    /// that held no 1, `{chance}` how many chance alone ends as changed at the first look.
    pub counts: String,
    /// A slice's jobs: `{slice}` its number from 1, `{first}` and `{last}` its rounds, `{pieces}` as `pieces` says or
    /// empty for every piece, `{url}` its run, `{jobs}` each job as `[result]` says it.
    pub slice_jobs: String,
    pub pieces: String,
    /// What opens what the slices wrote: `{file}`, `{units}` each metric as `unit` says it, joined by `units_join`.
    pub measured_title: String,
    pub unit: String,
    pub units_join: String,
    /// What a slice wrote: `{slice}`, `{rows}` how many rows its file holds, `{table}` its lines as it holds them.
    pub measured: String,
    /// A slice whose rows the engine keeps, in place of its table: `{slice}`, `{rows}` how many rows its file holds.
    pub kept: String,
    /// Where the kept rows are read, said once after the slices: `{work}`, `{asking}`, `{measure}` and `{again}` what the
    /// runs of the measurement are kept under.
    pub kept_where: String,
    /// What a slice measured is not known: `{slice}`, `{why}`.
    pub unreadable: String,
}

/// What `run_tests` says of the commit it runs, whichever host runs it: the commit is the one named, or else the last of
/// the work's branch, and what the worktree holds besides it is not run.
#[derive(Clone, Debug, Deserialize)]
pub struct CommitWords {
    /// A merge is under way in the worktree, and no commit is named: `{changes}`.
    pub merge_under_way: String,
    /// The worktree has changes to files git tracks that are not committed, and no commit is named: `{changes}`.
    pub uncommitted: String,
    /// The worktree holds files git does not track, which are not in the run, and no commit is named: `{files}` one to
    /// a line, a directory holding only such files as its name with a slash. Said before the result.
    pub untracked: String,
    /// The commit named is none git finds in the worktree: `{why}`.
    pub commit_unknown: String,
}

/// What `run_tests` says where the host is GitHub.
#[derive(Clone, Debug, Deserialize)]
pub struct GithubWords {
    /// Said after a refusal of `[commit]` and of the tool's other checks of a request, since a commit is pushed only once
    /// a request is run.
    pub nothing_pushed: String,
    /// The worktree is not on the work's branch, so that the last commit of the branch is not the one it holds: nothing
    /// is run or pushed. `{dir}` the worktree, `{at}` where it is, `{branch}` the work's branch.
    pub not_on_branch: String,
    /// Neither a test, a check nor a measurement is named, so nothing is run: `{measure}`
    /// what `measure` of the tool's places says of naming measurements, where the project declares any.
    pub none_named: String,
    /// Tests or checks are named and the project declares no workflows to run them by.
    pub no_fast: String,
    /// A batch's agent names tests or checks, which its machine runs, beside what only the host runs.
    pub apart: String,
    /// Said after a refusal that comes of the project's declaration, of which reading of it the refusal was made from:
    /// `{commit}` the commit of main it was read at and `{at}` when.
    pub declaration_read: String,
    /// Said after it where main holds a newer declaration the engine cannot use: `{commit}` the commit it is at and
    /// `{why}` why the engine cannot use it.
    pub declaration_behind: String,
    /// Checks named that the fast workflow does not run by name: `{unknown}`, `{runs}` what it runs.
    pub unknown_checks: String,
    /// The workflow's runner is not one this installation has: `{runner}`, `{have}`.
    pub runner_missing: String,
    /// A measurement is named that failed at a step on every machine it may run on, for several works, which an
    /// observation of the engine says and nobody has taken in: `{name}`, `{machine}`, `{job}` and `{step}` where it failed,
    /// `{observation}` as `O<n>`.
    pub machine_fault: String,
    /// A measurement is named that may run on a machine that takes the gate, and none of its inputs holds the place the
    /// engine fills with whether to take it: `{name}`, `{machine}` the first such machine, `{place}` the place.
    pub gate_unmapped: String,
    /// Measurements are named and the project declares none.
    pub no_measure: String,
    /// A measurement is named that the project does not declare: `{name}`, `{declared}` those it declares.
    pub unknown_measure: String,
    /// A measurement is named with inputs it does not let an agent set: `{name}`, `{inputs}` those, `{open}` those it
    /// lets an agent set, or `none_open` where it lets none.
    pub not_open: String,
    /// A measurement named is set a resolution it cannot take: `{name}`, `{why}` each reason, as one of the two
    /// following says it, joined by `; `.
    pub resolution_refused: String,
    /// The metric is none of the measurement's: `{metric}`, `{metrics}` its metrics.
    pub resolution_no_metric: String,
    /// The value is no part above 0 and under 1: `{metric}`, `{value}`.
    pub resolution_no_part: String,
    pub none_open: String,
    /// The tests named are known by their earlier fast runs to take longer than the budget, so nothing is run:
    /// `{budget}` in seconds, `{tests}` each as a line of `test` of `[result]` with `{became}` one of the following.
    pub over_budget: String,
    /// A test whose own median is over the budget: `{median}` and `{budget}`, in whole seconds.
    pub refused_over: String,
    /// A test whose median is not over the budget, but whose medians with the others' are: `{median}`, `{sum}` and
    /// `{budget}`, in whole seconds.
    pub refused_sum: String,
    /// A test no earlier fast run timed, named with others that are refused.
    pub refused_untimed: String,
}

/// What `run_tests` says of a run that the push of a call's branch started, of a workflow a request names in
/// `workflows`. A job is said as `job` of `[result]` says it and what a step printed as `output` of it says what a test
/// said, so that a round is given it cut as that is. `{...}` are filled in a run.
#[derive(Clone, Debug, Deserialize)]
pub struct PushedWords {
    /// What opens the run of a workflow: `{workflow}` its file name, `{commit}`, `{url}` of the run, `{came}` one of
    /// the three that follow, or `over_limit` of `[result]` where the engine cancelled the run for taking too long.
    pub head: String,
    /// The run was found cancelled, and who cancelled it is not said: a call asked again finds the run its earlier try
    /// cancelled. Its jobs are as they stood.
    pub came_cancelled: String,
    /// `{outcome}` is the conclusion GitHub gave for the workflow run.
    pub came_concluded: String,
    /// GitHub listed a completed run without a conclusion.
    pub came_unknown: String,
    /// The first attempt still had not completed when last read.
    pub still_running: String,
    /// Why a cancellation did not have a known effect, with `{limit}` and the first attempt's `{status}`.
    pub cancel_unknown: String,
    pub cancel_conflict: String,
    /// GitHub refused cancellation, with its reason in `{why}`.
    pub cancel_refused: String,
    pub cancel_attempt_unknown: String,
    pub cancel_new_attempt: String,
    /// What opens what a step of the workflow printed: `{command}` the line that began it in the job's log.
    pub printed: String,
    /// What opens log lines whose step could not be identified.
    pub unassigned: String,
    /// What opens a recognized runner header, with `{command}` as in `printed`.
    pub step_header: Option<String>,
    /// What opens the output of a confirmed successful checkout, with `{command}` as in `printed`.
    pub checkout_passed: Option<String>,
    /// What opens the output of a confirmed failed checkout, with `{command}` as in `printed`.
    pub checkout_failed: Option<String>,
    /// Said after the jobs of a run the engine cancelled for taking too long while a job of it still waited for a
    /// runner: `{labels}` those the waiting jobs asked for, joined by a comma, or `labels_none` where GitHub gave none.
    pub queued: String,
    pub labels_none: String,
    /// No run of the workflow was listed for the push in the time the CI may take to start: `{workflow}`, `{branch}`
    /// the branch pushed to, `{commit}`, `{waited}` that time, `{pattern}` the branches a workflow must start on.
    pub no_run: String,
    /// GitHub lists only some of the runs the push started, and none is the run of the workflow: `{workflow}`,
    /// `{commit}`.
    pub list_cut: String,
}

/// What `run_tests` says where the host is the local repository.
#[derive(Clone, Debug, Deserialize)]
pub struct LocalWords {
    /// What the project's command said: `{command}`, `{outcome}`, and `{said}`, whole what it printed, said with `output`
    /// of `[result]` as a failed test's output is.
    pub ran: String,
    pub passed: String,
    /// `{status}` how it ended.
    pub failed: String,
    /// It could not be run: `{command}`, `{why}`.
    pub could_not: String,
    /// Said before what it found where tests or checks are named, which are not run apart.
    pub not_apart: String,
    /// Measurements are named, and the command runs the tests alone: nothing was run.
    pub no_measure: String,
    /// Workflows are named, and the command runs the tests alone, with no push to start a workflow: nothing was run.
    pub no_workflow: String,
    /// Jobs' logs are named, and the command runs on no host that keeps jobs: nothing was run.
    pub no_log: String,
}

/// What `run_tests` and the check before a merge say where the run they ask of the host cannot be had: whatever the kind
/// of the run, and whoever asks. `{...}` are filled in a run.
#[derive(Clone, Debug, Deserialize)]
pub struct RunWords {
    /// The host refused to start the workflow: `{workflow}`, `{main}` the branch it runs on, `{commit}`, `{why}` what
    /// the host said.
    pub dispatch_refused: String,
    /// The host listed no run of the call in the time a run may take to be listed: `{workflow}`, `{commit}`, `{waited}`
    /// that time.
    pub not_listed: String,
    /// The run was queued for a runner none of whose kind is online, and the engine cancelled it: `{workflow}`,
    /// `{commit}`, `{waited}` how long it waited, `{url}` the run, `{runner}` the kind of runner it asked for.
    pub no_runner: String,
    /// The same, where the engine could not tell whether a runner is online: also `{why}` what stopped it telling.
    pub runner_unknown: String,
    /// No run was asked for, one of the call having been cancelled and no runner being online still: `{workflow}`,
    /// `{commit}`, `{runner}`.
    pub no_runner_yet: String,
    /// The runs the host lists first are not all of the workflow's, and the time the call began is not known, so that
    /// whether the run was made cannot be told: `{workflow}`.
    pub runs_unknown_began: String,
    /// The host lists at most the latest runs made since a time, and the call began before the oldest of them: whether
    /// the run was made cannot be told. `{workflow}`, `{most}` how many runs the host lists, `{since}` that oldest.
    pub runs_window_passed: String,
    /// The run's results artifact was found and could not be read: `{name}` the artifact, `{why}`.
    pub artifact_unreadable: String,
    /// The run uploaded no results artifact: `{name}`.
    pub artifact_missing: String,
    /// The results artifact could not be fetched: `{name}`, `{why}`.
    pub artifact_not_fetched: String,
}

/// What `run_tests` says of a request for the lock files (`lock`), whatever the host. `{...}` are filled in a run.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct LockWords {
    /// The asking cell may not change the work's branch beyond its tests: nothing was run.
    pub not_its_to_change: String,
    /// The project declares no lock command: nothing was run.
    pub none_declared: String,
    /// A commit is named, and the lock files follow the branch's head: nothing was run.
    pub commit_named: String,
    /// A round of a line that changes only the tests was cut off and has not ended: nothing was run.
    pub testing_unfinished: String,
    /// A testing round changed files outside the tests that the engine has not put back yet, `{files}`: nothing was run.
    pub restore_owed: String,
    /// The same, where what it changed could not be looked for.
    pub restore_unlooked: String,
    /// The worktree is not on the work's branch: nothing was run. `{dir}` the worktree, `{at}` where it is, `{branch}`
    /// the work's branch.
    pub not_on_branch: String,
    /// A merge is under way in the worktree: nothing was run.
    pub merging: String,
    /// The worktree holds changes to tracked files that are not committed, `{changes}`: nothing was run.
    pub uncommitted: String,
    /// A lock file the project declares has changes in the worktree, or is not tracked, `{files}`: nothing was run.
    pub declared_changed: String,
    /// A command failed: `{command}`, `{status}` how it ended, `{said}` the end of what it printed.
    pub failed: String,
    /// A command could not be run: `{command}`, `{why}`.
    pub could_not: String,
    /// Where the lock files stand: `{commit}` the work's head.
    pub standing: String,
    /// Said after it, where the worktree holds files git does not track, which the commands did not see: `{files}`.
    pub untracked: String,
}

/// How much of a tool's result a round is given: the result is kept whole, and given cut where it is longer.
#[derive(Clone, Debug, Deserialize)]
pub struct ResultGiven {
    /// The most bytes of a result a round is given.
    pub bound: usize,
    /// What follows a result cut: `{given}` the bytes of it given, `{size}` the bytes it is whole, `{file}` the file
    /// that holds it whole.
    pub cut: String,
    /// What follows a result in which what a test, a step or a check command printed was cut and which is not cut at
    /// its bound: `{size}` the bytes it is whole, `{file}` the file that holds it whole. Only a tool that says what each
    /// test said (`result`) cuts so,
    /// and holds it; any other leaves it out ([`read`] refuses the file of a tool that has it wrong).
    #[serde(default)]
    pub cut_each: String,
}

impl ResultGiven {
    /// A result as it is given: its end of whitespace left off, and cut at the most bytes `bound` allows, at a whole
    /// character, with what `note` says after it, given the bytes of the result kept and the bytes it is whole; as it
    /// is where it is no longer than the bound. Whoever gives a result, a round or a datum, gives it this way.
    pub fn cut_with(&self, result: &str, note: impl FnOnce(&str, &str) -> String) -> String {
        if result.len() <= self.bound {
            return result.trim_end().to_string();
        }
        let mut at = self.bound;
        while !result.is_char_boundary(at) {
            at -= 1;
        }
        let (kept, size) = (at.to_string(), result.len().to_string());
        format!("{}\n\n{}", &result[..at], note(&kept, &size))
    }
}

/// `agents/message/message.toml`: what the engine sends a cell's agent as it enters the cell, its parts in order.
#[derive(Clone, Debug, Deserialize)]
pub struct Message {
    pub parts: Vec<MessagePart>,
    /// Older flows kept the introduction to the message their hook repeated. Accept it when reading those files.
    #[serde(rename = "compacted")]
    _compacted: Option<String>,
    /// What the owner says to a round while it runs, as its session is given it after its next use of a tool: `{entry}`
    /// the owner's version of the cell's words, `{block}` their name, `{number}` the version's place, `{do}` what the
    /// cell does when its words are new.
    pub said: String,
    /// What the owner says, or answers, to a cell before the one whose round is under way, as its session is given it
    /// after its next use of a tool, telling it to hand in what it has now: `{entry}` what was said, `{block}` the
    /// datum's name, `{number}` the version's place.
    pub hurried: String,
}

/// A part of a message.
#[derive(Clone, Debug, Deserialize)]
pub struct MessagePart {
    /// What the part is.
    pub part: Part,
    /// Of a part the session keeps, as data are kept, the kind it is kept in, as a datum's: it is sent where the
    /// session lacks its latest version, and again when it changes. A part with none is written anew each time.
    pub kind: Option<InputKind>,
    /// Of a part written anew each time, when it is sent at all; each time where none.
    pub only: Option<Only>,
    pub text: Option<String>,
    /// Of the part `main`, what it says in place of `text` where main was not merged into the work's branch: for a
    /// conflict, `{files}` the files in conflict; for changes not committed or a merge under way, `{changes}` the files
    /// the worktree holds changes of; and for any other cause, nothing but that it was not. In each, `{name}` is the
    /// main branch's name and `{main}` its head.
    pub conflict: Option<String>,
    /// Of the part `main`, what it says in place of `text` where main was merged and the engine moved files out of the
    /// worktree to merge it: `{files}` where each now stands, as `conflict` says its files, and the places of `text`.
    pub set_aside: Option<String>,
    /// Of the part `main`, what it says in place of `text` where main merges without a conflict and was left out.
    pub left_out: Option<String>,
    pub uncommitted: Option<String>,
    pub merging: Option<String>,
    pub failed: Option<String>,
    /// Of a part that is a list, each item of it.
    pub each: Option<String>,
    /// Of a part that is a list, or that names one, as the files in conflict: what comes between two of its items.
    pub between: Option<String>,
    /// What is sent in its place where the session holds it already.
    pub held: Option<String>,
    /// Of what is new to the cell: what a datum's line says where the cell worked from a version before, `{last}` that
    /// version's place (design document `data-and-context`, 10 and 11).
    pub since: Option<String>,
    /// Of what is new to the cell: what a datum's line says of the one version that changed its meaning, `{changed}`
    /// its place; none is said where none did.
    pub changed_one: Option<String>,
    /// And of several, `{count}` how many, `{first}` the first and `{to}` the last, so that the line stays short however
    /// many changed.
    pub changed_many: Option<String>,
    /// Of what is new to the cell: where a group's line tells the versions of its blocks, what it says of them,
    /// `{members}` their words, each as `member` says it.
    pub group: Option<String>,
    /// One block of a group that ran the round, `{block}` its name and `{versions}` what `since` and `changed_one` or
    /// `changed_many` say of it, by the block's own numbers.
    pub member: Option<String>,
    /// What comes between two blocks of a group's line.
    pub members_between: Option<String>,
    /// Of what is new to the cell: what a datum's line says the cell does, `{do}` its words.
    #[serde(rename = "do")]
    pub does: Option<String>,
    /// What follows the list.
    pub after: Option<String>,
    /// Of the part `context`, the order of what a round is given, by where the cell's definition gives it: each list
    /// named once, each in the order it names its data (design document `data-and-context`, 14, 15, 21).
    pub order: Option<Vec<Listed>>,
}

/// What a part of a message is: what the engine puts into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    /// What the last return handed in is kept as.
    Taken,
    /// The cell's title.
    Heading,
    /// Which work and which item the session is for.
    Work,
    /// The commit of main taken in, or why it could not be.
    Main,
    /// Each datum of the cell's context the session lacks or that is new to the cell.
    Context,
    /// The blocks the cell writes, as `[outputs]` of `return.toml` says.
    Outputs,
    /// The cell's task.
    Task,
    /// The results of the calls the round is given, where its session lacks them.
    Results,
    /// Why what a round of the run returned was sent back, where its session lacks it.
    SentBack,
    /// The rules of which blocks the round's return holds, as `[hands_in]` of `return.toml` says.
    HandsIn,
    /// Each datum or group the cell watches that is new to it.
    New,
}

impl Part {
    /// Its name, as the files write it.
    pub fn name(self) -> &'static str {
        match self {
            Part::Taken => "taken",
            Part::Heading => "heading",
            Part::Work => "work",
            Part::Main => "main",
            Part::Context => "context",
            Part::Outputs => "outputs",
            Part::Task => "task",
            Part::Results => "results",
            Part::SentBack => "sent_back",
            Part::HandsIn => "hands_in",
            Part::New => "new",
        }
    }
}

/// When a part written anew each time is sent at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Only {
    /// After a return that handed in blocks.
    AfterHandIn,
    /// To a cell that takes main in.
    TakesMain,
}

impl Only {
    /// Its name, as the files write it.
    pub fn name(self) -> &'static str {
        match self {
            Only::AfterHandIn => "after_hand_in",
            Only::TakesMain => "takes_main",
        }
    }
}

/// `agents/message/given.toml`: how a datum a cell is given is put into its session, by its kind.
#[derive(Clone, Debug, Deserialize)]
pub struct Given {
    /// What a text says of a datum that is a choice.
    pub choice: String,
    /// What stands in place of a datum's content where the session holds its latest version already: `held` where the
    /// cell worked from an earlier version, `held_new` where it never worked from it.
    pub held: String,
    pub held_new: String,
    /// What `held` and `held_new` say at `{replied}` of one of the owner's messages to a line that the line's replies
    /// cover; nothing of any other.
    pub replied: String,
    /// What a heading of a version given whole says at `{since}` where the session lacks the version the cell last
    /// worked from, an earlier one: `{last_number}` that version's number. Nothing otherwise.
    pub since: String,
    /// What the places `{against}` of a datum given `last_and_latest` say where the round is told the command that
    /// shows the whole change of the datum's latest version: `{command}` that command. Nothing where it is not told.
    pub against: String,
    /// The command that shows what a head of the work changed, between two commits: `{from}` the commit it starts at,
    /// `{to}` the one it ends at. The one form is given both of what the work itself changed, as the text of
    /// `last_and_latest` says it at `{diff}`, and of the whole change from the main the latest version holds, at
    /// `{command}` of `against`.
    pub command: String,
    /// Who wrote a version, as a round is told it at `{by}` in each heading of a version: the line of the cell whose
    /// run wrote it, `{line}`; of a person, the owner, the architect of `{project}`, a session by `{name}`, or no one the
    /// work kept (`by_unknown`). Nothing where none of them did (design document `data-and-context`, 29).
    pub by_line: String,
    pub by_owner: String,
    pub by_architect: String,
    pub by_session: String,
    pub by_unknown: String,
    /// How a block whose lines name entries of the design tree (`names_tree_entries`) is given in place of its names.
    pub entries: Entries,
    /// How much of a version's content a round is given.
    pub bound: Bound,
    pub latest: GivenKind,
    pub last_and_latest: GivenKind,
    pub all: GivenKind,
    pub latest_entries: GivenKind,
    pub new_entries: GivenKind,
    pub open_and_newly_answered: GivenKind,
    pub open_and_answered: GivenKind,
    /// What stands in place of a file difference of an answered question of the engine's, given as
    /// `open_and_answered`: the line after the version's fence says how much was left out.
    pub diff_left_out: String,
}

/// How the entries a block names are given: the names of each file's entries under `file`, `{path}` the file's path, and an entry
/// named that the tree's latest version does not hold as `gone`, `{reference}` its line, after the files.
#[derive(Clone, Debug, Deserialize)]
pub struct Entries {
    pub file: String,
    pub gone: String,
}

/// How much of a version of a datum, and of what changed in it, a round is given: at most `content_bytes`, its
/// beginning and its end where it is longer, with `inside` between them (`{lines}` how many whole lines and `{bytes}`
/// how many bytes were left out), and after it, outside what the datum holds, one line of words: `cut` where the
/// content is a version's own, which the tool `version` gives whole, `cut_given` where it is what the carrier gives in
/// place of the version's own, and `cut_change` where it is what changed. In them `{left}` is the bytes left out,
/// `{size}` the bytes there were, `{block}` the datum and `{number}` the version's number among the datum's. A result of
/// the tool `version` is given whole up to `content_bytes` too.
#[derive(Clone, Debug, Deserialize)]
pub struct Bound {
    pub content_bytes: usize,
    pub inside: String,
    pub cut: String,
    pub cut_given: String,
    pub cut_change: String,
}

/// How a datum given in one kind is put in.
#[derive(Clone, Debug, Deserialize)]
pub struct GivenKind {
    pub text: String,
    /// What is sent in place of `text` where the session lacks what it needs, or `text` would be longer.
    pub whole: Option<String>,
    /// Of a datum whose versions the engine compares itself, as the design tree, what is sent in place of `text` where
    /// the session holds none of its versions: its latest whole, saying so (design document `data-and-context`, 23).
    pub lacks_compared: Option<String>,
    /// Of a kind that gives the entries new to the cell up to a bound, what is sent after what is given of the datum
    /// where later entries new to the cell wait for a later run: `more_one` where one does, `more` where more do;
    /// `{left}` how many.
    pub more: Option<String>,
    pub more_one: Option<String>,
}

/// `agents/message/results.toml`: what a round is told of the results of the calls it is given. In a text, `{name}` is
/// a tool's name, `{input}` what it was run on, `{call}` a call's number.
#[derive(Clone, Debug, Deserialize)]
pub struct Results {
    pub heading: String,
    /// A tool run on an input.
    pub tool: String,
    /// A tool run on nothing.
    pub tool_alone: String,
    /// The run went on past its limit.
    pub at_limit: String,
    /// A call the work does not hold.
    pub unknown: String,
    /// What stands in place of a result where a call has none.
    pub none: String,
    /// What follows the results.
    pub after: String,
    /// The most bytes of tool results a round is given whole, counted from the latest, which is always given whole, so
    /// that a round, which after a new session is given every result of its run again, is given a bounded share
    /// (principle what-grows-is-read-in-bounded-parts).
    pub bytes: usize,
    /// What stands in place of the result of a tool that would pass `bytes`, where its whole is written to a file:
    /// `{size}` the bytes it is whole, `{file}` the file that holds it whole.
    pub left_out: String,
    /// What stands in place of such a result of a tool that keeps none, which is worked out again when asked again and
    /// written to no file: `{most}` the bound.
    pub not_given: String,
}

/// What the engine writes as it works: into the blocks its acts write, and in the commits it makes.
#[derive(Clone, Debug)]
pub struct Writes {
    pub acts: Acts,
    pub commits: Commits,
}

/// `agents/commits.toml`: the words of each of the engine's commits. Who they are by is the installation's
/// (`[commits]` of its settings), not the flow's.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Commits {
    /// A run's merge of main into the work's branch.
    pub run: String,
    /// The merge of the work's branch into main where the local repository is the host: the commit the check makes for
    /// the merge to land, and the merge of a flow that has no check.
    pub merge: String,
    /// The name of a work's merge, where the work has written none.
    pub unnamed: String,
    /// The line that names the item, which every commit of a work ends with: `{item_number}` its number alone.
    pub item_line: String,
    /// The line that names the work, which every commit of a work ends with: `{work}` its number as it is written.
    pub work_line: String,
    /// The commit of the lock files an agent's request for them makes.
    pub lock: String,
    /// The commit of an edit that was not committed, of a file a testing round changed outside the tests, before the file
    /// is put back.
    pub kept_edit: String,
    /// The commit that puts back the files a testing round changed outside the tests.
    pub restore: String,
}

/// The place in `item_line` that the engine fills with the item's number alone: no other text of the engine's writes an
/// item's number without its `#`, so no place of [`NUMBER_PLACES`] is it.
const ITEM_NUMBER: &str = "{item_number}";

/// The place in `work_line` that the engine fills with the work's number as it is written.
const WORK_NUMBER: &str = "{work}";

impl Commits {
    /// The line that names the item and the line that names the work, given the numbers as the engine writes each: the
    /// item's alone and the work's as everywhere.
    pub fn lines(&self, item: &str, work: &str) -> (String, String) {
        (
            fill(&self.item_line, &[("item_number", item)]),
            fill(&self.work_line, &[("work", work)]),
        )
    }

    /// The message with the two lines at its end, set apart from it by a blank line: what every commit the engine makes
    /// ends with, as the hook gives the agents' commits the same.
    pub fn ending(&self, message: &str, item: &str, work: &str) -> String {
        let (item_line, work_line) = self.lines(item, work);
        format!("{}\n\n{item_line}\n{work_line}", message.trim_end())
    }

    /// Whether the line is the line that names an item or the line that names a work, of any item or any work: a
    /// commit copied from another work ends with the lines of that one. What stands in the place of the number is the
    /// number of an item where `item` says so, and of a work where `work` says so: how each is written is not the
    /// words' to say.
    pub fn is_one_of_the_lines(&self, line: &str, item: impl Fn(&str) -> bool, work: impl Fn(&str) -> bool) -> bool {
        let is = |form: &String, place: &str, number: &dyn Fn(&str) -> bool| {
            let Some((before, after)) = form.split_once(place) else {
                return false;
            };
            (line.strip_prefix(before))
                .and_then(|rest| rest.strip_suffix(after))
                .is_some_and(number)
        };
        is(&self.item_line, ITEM_NUMBER, &item) || is(&self.work_line, WORK_NUMBER, &work)
    }

    /// What is wrong with the two lines, as one sentence for each: each must name its number, or every commit would
    /// end with a line that names nothing, and be one line, or the trailer block would hold a stray line.
    fn faults(&self) -> Vec<String> {
        let mut faults = Vec::new();
        for (key, line, place) in [
            ("item_line", &self.item_line, ITEM_NUMBER),
            ("work_line", &self.work_line, WORK_NUMBER),
        ] {
            if !line.contains(place) {
                faults.push(format!("{key} does not name {place}"));
            }
            if line.contains('\n') {
                faults.push(format!("{key} is not one line"));
            }
        }
        faults
    }
}

/// What the engine's acts write into the blocks their cells write: `agents/acts/<act>.toml`; and the tree's rules the
/// check before the merge holds the work to, which the rounds of the lines hold it to as well: `agents/tree.toml`.
#[derive(Clone, Debug)]
pub struct Acts {
    pub start: Start,
    pub check: Check,
    pub landable: Landable,
    /// None in a flow kept from before it, which runs nothing ahead.
    pub ahead: Option<Ahead>,
    /// None in a flow kept from before it, which checks no waiting work.
    pub precheck: Option<Precheck>,
    pub merge: Merge,
    pub deliver: Deliver,
    pub conclude: Conclude,
    pub complete: Complete,
    pub completion: Option<Completion>,
    pub adopt: Adopt,
    pub place: Place,
    pub tree: Tree,
}

/// `agents/acts/start.toml`.
#[derive(Clone, Debug, Deserialize)]
pub struct Start {
    pub text: String,
    /// What it writes where the work's item continues a branch or a pull request.
    pub continued: String,
}

/// `agents/acts/ahead.toml`: what the act `ahead` writes, as the file says of each.
#[derive(Clone, Debug, Deserialize)]
pub struct Ahead {
    pub started: String,
    pub work: String,
    pub run: String,
    pub between: String,
    pub partly: String,
    pub failed: String,
    pub not_merging: String,
    pub protected: String,
    pub message: String,
}

/// `agents/acts/precheck.toml`: what the act `precheck` writes, as the file says of each.
#[derive(Clone, Debug, Deserialize)]
pub struct Precheck {
    pub green: String,
    /// The text of the run's block where the work fails, which the check's block says as well where the work is sent
    /// back on it.
    pub red: String,
    pub none: String,
    pub not_merging: String,
    pub protected: String,
    pub held_on_main: String,
    pub moved: String,
    pub message: String,
}

/// `agents/acts/landable.toml`.
#[derive(Clone, Debug, Deserialize)]
pub struct Landable {
    /// What it writes where the commit the check passed cannot land as it is: `{main}` the main branch's name, `{head}`
    /// its head as the engine last read it, `{checked}` the commit the check passed.
    pub text: String,
}

/// `agents/acts/merge.toml`.
#[derive(Clone, Debug, Deserialize)]
pub struct Merge {
    /// Whether a cell the act carries out ends its work as its run finishes: the compiler reads it from the files of a
    /// flow's version ([`crate::source::act_file`]), where the act's file says it.
    #[serde(default)]
    pub ends_work: bool,
    pub text: String,
    pub moved: String,
    /// The work's head moved since the check passed: the merge fails in passing, and the review and the check run first.
    pub unreviewed: String,
    /// A list of changed files with their reasons is one a review has not seen: the merge fails in passing, and the
    /// review and the check run first.
    pub unreviewed_reasons: String,
    /// What the round says, as an observation, where the commit the merge landed has not the tree of the commit the check
    /// passed, so that what the check found of the one is kept as no reading of main: `{main}`, `{checked}` the commit
    /// the check passed, `{commit}` the commit the merge landed.
    pub different_tree: String,
    /// What the round says, as an observation, where the trees of the two commits could not be read, so that nothing is
    /// kept: as `different_tree`, and `{why}` why.
    pub trees_unreadable: String,
    pub lot: MergeLot,
}

/// Why the merge of a work of a lot of more than one, which lands with the others by one push, does not land in its
/// round: `unkept` where the engine did not keep the request of `{work}`, another work of the lot, so that no push was
/// made; `held` where the host held the merge of `{work}`, for `{why}`.
#[derive(Clone, Debug, Deserialize)]
pub struct MergeLot {
    pub unkept: String,
    pub held: String,
}

/// `agents/acts/deliver.toml`.
#[derive(Clone, Debug, Deserialize)]
pub struct Deliver {
    /// Whether a cell the act carries out ends its work as its run finishes: the compiler reads it from the files of a
    /// flow's version ([`crate::source::act_file`]), where the act's file says it.
    #[serde(default)]
    pub ends_work: bool,
    pub none: String,
    pub one: String,
    pub many: String,
    pub between: String,
}

/// `agents/acts/conclude.toml`.
#[derive(Clone, Debug, Deserialize)]
pub struct Conclude {
    /// Whether a cell the act carries out ends its work as its run finishes: the compiler reads it from the files of a
    /// flow's version ([`crate::source::act_file`]), where the act's file says it.
    #[serde(default)]
    pub ends_work: bool,
    pub text: String,
}

/// `agents/acts/complete.toml`.
#[derive(Clone, Debug, Deserialize)]
pub struct Complete {
    /// Whether a cell the act carries out ends its work as its run finishes: the compiler reads it from the files of a
    /// flow's version ([`crate::source::act_file`]), where the act's file says it.
    #[serde(default)]
    pub ends_work: bool,
    pub text: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Completion {
    pub ends_work: String,
    pub submission_stale: String,
    pub reviews_stale: String,
    pub pending_merge: String,
    pub branch_changed: String,
    pub other_branch: String,
    pub workspace_changed: String,
    pub pending_operation: String,
    pub aside: String,
    pub proof_changed: String,
    pub finished: String,
    pub hidden_tracked: String,
}

/// `agents/acts/adopt.toml`: what the act writes, the version it adopts and the owner's answer it follows.
#[derive(Clone, Debug, Deserialize)]
pub struct Adopt {
    pub text: String,
}

/// `agents/acts/place.toml`: what the act writes, where the directory of a work that follows main is and the commit of
/// main it was made at.
#[derive(Clone, Debug, Deserialize)]
pub struct Place {
    pub text: String,
}

/// `agents/acts/check.toml`.
#[derive(Clone, Debug, Deserialize)]
pub struct Check {
    pub first: String,
    pub checked: String,
    pub by: String,
    pub passed: String,
    pub failed: String,
    pub why: String,
    /// What fails the work fails on the head of main as well: the choice alone is written, and the work waits for main.
    pub held: String,
    /// Said where the commit checked is the one the check made for a merge to land, main's head with the work's branch
    /// merged into it, which is on no branch of the work's: `{commit}`, `{main}` and `{head}` as in `first`.
    pub landing: String,
    pub notes: String,
    pub note: String,
    /// The project declares no full workflows for the check to run: nothing was run.
    pub no_full: String,
    /// Main already holds the commit a merge request with no answer asked for: nothing was run and the merge settles
    /// it.
    pub landed: String,
    /// What the check before a merge says where its full workflows failed tests alone, which it runs again by the fast
    /// workflow: why they were not run again, `{why}`; what the run on the commit found, `{run}` as a result says it;
    /// what the run on the head of main found of what failed again, `{main}` the main branch's name, `{head}` its head,
    /// `{run}`; a test that failed and then passed on the commit, `{test}`, `{commit}`, `{failed}` the links of the
    /// full workflows' runs and `{again}` of the run again; the tests that failed again and not on main, and those that
    /// failed on main as well, `{tests}` each as `test_named` says it, `{test}` its name, joined by `tests_between`.
    pub again_not_run: String,
    pub again_on_commit: String,
    pub again_on_main: String,
    /// The failed tests the run on the commit skipped, `{tests}` as in `on_main_too`: whether they are flaky is not
    /// judged. None in a flow kept from before it, which says nothing of it.
    pub skipped_not_judged: Option<String>,
    pub flaky: String,
    /// A check that failed and then passed on the commit, in place of `flaky`: `{check}` its name, `{commit}`, `{failed}`
    /// and `{again}` as in `flaky`.
    pub flaky_check: String,
    /// A job of a full workflow that did not pass with no failed test of its own to explain it, and passed when the check
    /// ran it again on the commit (with the workflow, or alone in its run where it sums up the others), in place of
    /// `flaky`: `{job}` its name, `{workflow}` the workflow's, `{commit}`, `{failed}` the link of the run, or of its
    /// attempt, it did not pass in and `{again}` of the run, or attempt, it was run again in, and `{step}`, what
    /// `step_named` says of the step of the job GitHub lists as the first that failed where it lists one, none where it
    /// lists none.
    pub flaky_job: String,
    /// The step of a job that failed, as `{step}` of `flaky_job` has it: `{step}` its name.
    pub step_named: String,
    /// That a run held more than one artifact of a name and which the check read: `{url}` the run's, `{copies}` how
    /// many, `{name}` the artifacts' name, `{created}` and `{id}` of the one made last.
    pub copy_taken: String,
    /// What the check says of the budgets the project gives the steps its commands took, in files ending `.budgets.csv`
    /// beside their files of seconds, as an observation of the last work of the lot the full workflows judged. Steps that
    /// took longer than their budget: `over_budget`, `{commit}` the commit checked and `{steps}` each as
    /// `over_budget_step` says it, joined by line breaks: `{step}`, `{command}`, `{unit}` as `budget_unit` says it where
    /// the step has one, `{job}`, `{seconds}` it took and `{budget}` it may take, and `{url}` the run's. Where the run
    /// judged a lot of more than one work, `over_budget_lot` follows: `{works}` the works in order.
    pub over_budget: String,
    pub over_budget_step: String,
    pub over_budget_lot: String,
    pub budget_unit: String,
    /// Budgets that no step of a run in which every job passed matches: `budget_unmatched`, `{rows}` each as
    /// `budget_unmatched_row` says it, joined by line breaks: `{step}`, `{command}`, `{unit}` as `budget_unit` says it,
    /// `{budget}` in seconds and `{file}`.
    pub budget_unmatched: String,
    pub budget_unmatched_row: String,
    /// A full workflow that was run again on the commit, once, as a workflow or as the one job that sums up the others in
    /// its own run, and has a job that did not pass again with no failed test of its own to explain it: `{workflow}`,
    /// `{commit}`, `{jobs}` the jobs of the first run that did not pass so, each as `check_named` says it, joined by
    /// `tests_between`, `{failed}` the link of the first run, or attempt, and `{again}` of the run, or attempt, again.
    pub again_whole: String,
    /// Full workflows that did not pass on the commit only by jobs nothing of their own explains, did not pass again when
    /// run again, and did not pass on the head of main either: `{workflows}` each as `check_named` says a check, joined by
    /// `tests_between`, `{main}` and `{head}`.
    pub workflow_on_main_too: String,
    pub only_here: String,
    pub on_main_too: String,
    pub test_named: String,
    /// A check, as it is named among `{tests}`: `{check}` its name.
    pub check_named: String,
    pub tests_between: String,
    /// What the check says of the checks the project runs first beside the full workflows (`first_checks` of
    /// `[ci.full]`): `{checks}` those it says, each as `check_named` says it, joined by `tests_between`, `{commit}`,
    /// `{run}` what their run found as a result says it and `{url}` its link. Where one failed, what the check says opens
    /// with `first_checks_red`; a check that failed there and passed when run again is said as `first_checks_flaky`, in
    /// place of `flaky_check`, `{failed}` the link of their run; where they came to no verdict, a note says
    /// `first_checks_not_judged`, and where the fast workflow could not run them, `first_checks_not_run`, `{why}` why.
    pub first_checks_red: String,
    pub first_checks_flaky: String,
    pub first_checks_not_judged: String,
    pub first_checks_not_run: String,
    /// A note of a verdict given before every full workflow ended, the commit having failed by others: `{workflows}` those
    /// cancelled with no result, each as `check_named` says it, joined by `tests_between`, and `{commit}`.
    pub called_off: String,
    /// A run started before the work's turn (`ahead` of `[ci.full]`) that could not be read, so that the check did not
    /// wait for it: `{workflow}` the workflow, `{why}` why.
    pub early_unread: String,
    /// The same where GitHub listed no such run: `{why}` the time waited.
    pub early_not_listed: String,
    /// A test new to the project that took longer than the limit the project declares for one test (`test_too_long` of
    /// `[ci]`) in the full workflows and in both runs again, which fails the commit: `{test}` its name, `{times}` what it
    /// took in the three runs, in seconds, joined by commas, and `{line}` the limit in seconds.
    pub too_slow: String,
    /// The tests that took longer than the limit in the three runs on the commit, as `only_here` and `on_main_too` say
    /// the tests that failed again: `slow_only_here` those that took the limit or less on the head of main, or that it
    /// does not have, which fail the commit; the note `slow_on_main_too` those that took longer there as well, already
    /// slow on main, which neither fail nor hold it; and `slow_failed_on_main` those that failed there, red on main;
    /// `{main}`, `{head}` and `{tests}` as they have them.
    pub slow_only_here: String,
    pub slow_on_main_too: String,
    pub slow_failed_on_main: String,
    /// A test new to the project that took longer than that limit in the full workflows, which is not judged yet because
    /// the commit failed before it was run again: `{test}`, `{time}` what it took, in seconds, and `{line}`.
    pub unconfirmed: String,
    /// What a step of the search for the first commit of a lot that fails says, which runs on a commit before the lot's
    /// last only what failed the last: `search_ran`, `{commit}` the commit judged and `{run}` what the run found, as a
    /// result says it; a test new to the project that took longer than the limit on the last commit, where the commit
    /// judged has it, `search_new_test`, `{test}`, `{times}` its times on the last commit in seconds joined by commas,
    /// `{line}` the limit in seconds and `{commit}`; and where what failed cannot be judged on the commit, so that the
    /// full workflows judge it, the note `search_not_judged`, `{commit}` and `{why}`, what the search's run found there
    /// or why it could not run.
    pub search_ran: String,
    pub search_new_test: String,
    pub search_not_judged: String,
    /// What the check before a merge says of how long the tests that passed took, against the history of the machine
    /// each ran on. Where the tests of a machine took longer together than its own history says, the check fails with
    /// `slower`: `{machine}`, `{tests}` how many tests the commit shares with each of the machine's last `{checks}`
    /// merged checks, `{sum}` what they took in the commit and `{median}` what they took in those checks at the
    /// median, `{line}` the line the sum is judged by, all in milliseconds, and `{slowest}` the tests furthest above
    /// their own median, each as `slower_test` says it, `{test}`, `{unit}`, `{millis}` and `{median}` of the test,
    /// joined by `slower_between`. Among its notes, a machine with too few merged checks to judge is said with
    /// `not_judged` (`{machine}`, `{checks}` it has, `{needed}`), a machine none of whose tests in the commit is in each
    /// of its last `{checks}` merged checks with `unshared` (`{machine}`, `{checks}`), and the tests that said no machine
    /// with `unnamed` (`{count}`).
    pub slower: String,
    /// Before the check fails by `slower`, it runs the full workflows again once, on the same commit and on the machine
    /// that was past its history. Where the run again is within the history, `slower_passed_again` is said among the
    /// notes: `{machine}` the machines that were past it, joined by commas, `{first}` the links of the first run and
    /// `{again}` of the run again. Where the run again is past the line too, the failure opens with `slower_still`
    /// (`{first}` as above), then `slower` of the run again.
    pub slower_passed_again: String,
    pub slower_still: String,
    pub slower_test: String,
    pub slower_between: String,
    pub not_judged: String,
    pub unshared: String,
    pub unnamed: String,
    pub values: CheckValues,
    pub found: Found,
    pub lot: CheckLot,
    pub record: CheckRecord,
}

/// What the check records on the last commit of a lot that passed it, where the project declares it (`publish_runs` of
/// `[ci.full]`): a check run of the engine's GitHub App that names the runs of the full workflows the check judged the
/// commit by. All of it is written on GitHub, and none of it is sent to an agent.
#[derive(Clone, Debug, Deserialize)]
pub struct CheckRecord {
    /// The check run's name, by which a reader finds it: a text with no place.
    pub name: String,
    pub title: String,
    /// Its summary: `{runs}` a line for each full workflow, each as `run_line` says it.
    pub summary: String,
    /// A workflow's run in the summary: `{workflow}` its file, `{run}` the run's number, `{attempt}` its attempt and `{url}`
    /// the run's address.
    pub run_line: String,
    /// Said among the check's notes once the check run is made: `{commit}` the commit and `{url}` the check run's address.
    pub published: String,
    /// Where GitHub gave no attempt for a run the check judged by: `{workflow}`, `{run}`, `{url}` and `{commit}`.
    pub no_attempt: String,
    /// Where the declaration gave the full workflows no input for the lot manifest, which the record names.
    pub no_manifest: String,
    /// Where GitHub refused the check run: `{commit}` and `{why}`, GitHub's words with its status.
    pub refused: String,
}

/// What the check says of a work checked in a lot of more than one, the works the engine checks and merges together.
#[derive(Clone, Debug, Deserialize)]
pub struct CheckLot {
    /// Said after `first` of a work whose lot was judged: `{works}` the lot's works in order, joined by `between`, and
    /// `{last}` its last commit, the one the full workflows ran on.
    pub together: String,
    pub between: String,
    /// Where the work's branch merges into main but not onto the commit of the works before it in its lot, as its
    /// choice alone says: `{main}`, `{head}`, `{works}`, `{before}` that commit and `{why}` what keeps it from it, as
    /// `conflict` says a conflict, `{files}` and `{kinds}` as in `found`, or as `found` says a fault in the design tree.
    pub left: String,
    pub conflict: String,
    /// Said as what failed of the work whose commit is the first of its lot that fails: `{works}`, `{last}`, `{commit}`
    /// its commit, `{before}` the commit before it, which passed what failed on the last, `{steps}` how many commits were
    /// judged to find it, and `{why}` what failed on its commit.
    pub red: String,
}

/// The values the check writes in its choice.
#[derive(Clone, Debug, Deserialize)]
pub struct CheckValues {
    pub passed: String,
    pub failed: String,
}

/// What the check finds before the host is asked.
#[derive(Clone, Debug, Deserialize)]
pub struct Found {
    pub conflict: String,
    /// The tree the work's head merged into main makes has these faults in the forms of the design tree's files, where
    /// the work's own change, from where it and main last met, changes the tree: `{faults}` each, a line to a fault, as
    /// `agents/tree.toml` words it.
    pub tree_form: String,
    /// The work's own change touches paths the project protects, and the owner has not let it merge.
    pub protected: String,
    /// The change under the paths the project protects could not be looked at.
    pub protected_unreadable: String,
    /// The work holds files the project declares temporary, which never merge: `{files}` them, one to a line.
    pub temporary: String,
    /// The work's head is not one the review dealt with: the check fails in passing, and the review runs first.
    pub unreviewed: String,
    /// A list of changed files with their reasons is one a review has not dealt with: the check fails in passing, and
    /// the review runs first.
    pub unreviewed_reasons: String,
    /// The commit checked changes nothing against main: there is nothing to merge.
    pub empty: String,
}

/// A piece of a text of the engine's words: what is sent as written, or a place filled in a run, by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece<'a> {
    Text(&'a str),
    Place(&'a str),
}

/// A text cut into what is sent as written and its places. A place is `{name}`, its name small letters and
/// underscores. `{{`, to what closes it with `}}`, is sent as written: it is how a text points to a question by its
/// name. A brace that opens no place is sent as written. Every reader of the engine's words finds the places so.
pub fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    // Where the text sent as written that is not yet a piece begins.
    let mut from = 0;
    let mut at = 0;
    while let Some(open) = text[at..].find('{').map(|o| at + o) {
        if text[open..].starts_with("{{") {
            // default: a brace that opens no place is sent as written, as the doc says, for every reader of the
            // engine's words.
            at = text[open..].find("}}").map_or(text.len(), |close| open + close + 2);
            continue;
        }
        let after = &text[open + 1..];
        match after.find('}').map(|close| &after[..close]) {
            Some(name) if !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_') => {
                if open > from {
                    pieces.push(Piece::Text(&text[from..open]));
                }
                pieces.push(Piece::Place(name));
                from = open + name.len() + 2;
                at = from;
            }
            _ => at = open + 1,
        }
    }
    if text.len() > from {
        pieces.push(Piece::Text(&text[from..]));
    }
    pieces
}

/// A text as a sentence: as it is where it ends as a sentence does, in English or in Chinese, else with a full stop; so
/// that reasons said one after another each read as one.
pub fn sentence(text: &str) -> String {
    let text = text.trim_end();
    match text.is_empty() || text.ends_with(['.', '?', '!', '。', '？', '！']) {
        true => text.to_string(),
        false => format!("{text}."),
    }
}

/// A text with its first letter a capital, to begin a sentence; the empty text stays empty.
pub fn capital(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// A text with each place these give filled by its value; a place they do not give stays as it is written. What fills
/// a place is sent as it is: a place in it is not filled again.
pub fn fill(text: &str, slots: &[(&str, &str)]) -> String {
    (pieces(text).into_iter())
        .map(|piece| match piece {
            Piece::Text(text) => text.to_string(),
            Piece::Place(name) => match slots.iter().find(|(n, _)| *n == name) {
                Some((_, value)) => value.to_string(),
                None => format!("{{{name}}}"),
            },
        })
        .collect()
}

/// What fills the place of this name in `filled`, a text that is `text` with its places filled ([`fill`]): each piece
/// sent as written stands in `filled` where it stands in `text`, and a place runs to where the piece after it is first
/// found, or to the end where none follows. None where `filled` is not so made of `text`, where `text` has no such
/// place, or where a place stands right after another, as the two cannot be told apart.
pub fn filled_place<'f>(text: &str, filled: &'f str, place: &str) -> Option<&'f str> {
    let pieces = pieces(text);
    let mut rest = filled;
    let mut found = None;
    for (at, piece) in pieces.iter().enumerate() {
        match piece {
            Piece::Text(words) => rest = rest.strip_prefix(words)?,
            Piece::Place(name) => {
                let value = match pieces.get(at + 1) {
                    None => rest,
                    Some(Piece::Text(next)) => &rest[..rest.find(next)?],
                    Some(Piece::Place(_)) => return None,
                };
                if *name == place {
                    found = Some(value);
                }
                rest = &rest[value.len()..];
            }
        }
    }
    found.filter(|_| rest.is_empty())
}

/// The files beside the flows, in memory: each file of `agents/` whose name ends in `.toml` or `.md`, as deep as it is,
/// by its path from the directory that holds the flows (`agents/rules/general.md`).
pub type Held = BTreeMap<String, String>;

/// The extensions of the files [`read_files`] reads.
const HELD_EXTENSIONS: [&str; 2] = ["toml", "md"];

/// Reads the files of `agents/` from the directory that holds the flows, each into its text, or says which cannot be
/// read, and why. The one place that decides which files beside the flows there are: a flow keeps them with its
/// version ([`crate::source::read`]), and [`read`] reads them as they are.
pub fn read_files(root: &Path) -> Result<Held, String> {
    fn walk(dir: &Path, name: &str, held: &mut Held) -> Result<(), String> {
        let said = |e: std::io::Error| format!("{}: {e}", dir.display());
        for entry in fs::read_dir(dir).map_err(said)? {
            let path = entry.map_err(said)?.path();
            let Some(file) = path.file_name().and_then(|n| n.to_str()) else {
                return Err(format!("a file's name in {} is not UTF-8", dir.display()));
            };
            let within = format!("{name}/{file}");
            if path.is_dir() {
                walk(&path, &within, held)?;
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| HELD_EXTENSIONS.contains(&e))
            {
                held.insert(
                    within,
                    fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?,
                );
            }
        }
        Ok(())
    }
    let mut held = Held::new();
    walk(&root.join(AGENTS_DIR), AGENTS_DIR, &mut held)?;
    Ok(held)
}

/// What the files of a flow hold of what is beside the flows: each file under `../agents/`, by its path from the
/// directory that holds the flows ([`Held`]). The files a flow is kept by are the ones it was compiled from, so what the
/// engine says is what the version keeps.
pub fn held_of(files: &[(String, String)]) -> Held {
    (files.iter())
        .filter_map(|(path, text)| Some((beside_name(path)?.to_string(), text.clone())))
        .collect()
}

/// What the files a [`crate::Source`] holds hold of what is beside the flows, as [`held_of`] gives it of a compiled
/// flow's: the files the source is compiled from, so that what is read of them is what compiling it reads.
pub fn held_in(files: &BTreeMap<String, String>) -> Held {
    (files.iter())
        .filter_map(|(path, text)| Some((beside_name(path)?.to_string(), text.clone())))
        .collect()
}

/// The path from the directory that holds the flows of a file a flow keeps under `../agents/`; none for any other file.
fn beside_name(path: &str) -> Option<&str> {
    let beside = path.strip_prefix("../")?;
    beside.starts_with(&format!("{AGENTS_DIR}/")).then_some(beside)
}

/// Reads it all from the directory that holds the flows, anew each time, so that an edit of a file shows; or says which
/// file cannot be read, and why. A name in the form or in `how_you_return` that is no field of `return/fields/` is
/// refused as well, on the file that names them.
pub fn read(root: &Path) -> Result<Agents, String> {
    from_files(root, &read_files(root)?)
}

/// Reads it all from the files held, as [`read`] does from the directory `root`, which only names where they were read
/// from; or says which file is not among them or cannot be read, and why.
pub fn from_files(root: &Path, held: &Held) -> Result<Agents, String> {
    let from = Reading { root, held };
    let mut faults = Vec::new();
    // The waits check uses the act declaration even if another agents file cannot be read. Keep its faults here
    // before those other reads and pass the value on so the tools are read without reporting the act twice.
    let act = held.get(ACT_TOOL_FILE).and_then(|text| {
        let read = crate::strict::text::<Tool>(text);
        faults.extend(read.lines(&root.join(ACT_TOOL_FILE).display().to_string()));
        read.value
    });
    let read = agents_of(&from, act, &mut faults);
    said_with(faults, read)
}

/// The act tool's file, relative to the directory holding the flows.
pub(crate) const ACT_TOOL_FILE: &str = "agents/tools/act.toml";

/// The files a read takes its text from.
struct Reading<'a> {
    /// The directory that holds the flows, which the paths of the files in messages begin with.
    root: &'a Path,
    held: &'a Held,
}

impl Reading<'_> {
    /// A path under `root`, as the held files name it: from `root`, its parts joined by `/`; or why it is none.
    fn held_name(&self, path: &Path) -> Result<String, String> {
        match path.strip_prefix(self.root) {
            Ok(within) => (within.to_str())
                .map(|within| within.replace('\\', "/"))
                .ok_or_else(|| format!("{}: its name is not UTF-8", path.display())),
            Err(_) => Err(format!("{}: not beside the flows", path.display())),
        }
    }

    /// The text of a file, whose path is from `root`.
    fn text(&self, path: &Path) -> Result<String, String> {
        match self.held.get(&self.held_name(path)?) {
            Some(text) => Ok(text.clone()),
            None => Err(format!("{}: no such file among those beside the flows", path.display())),
        }
    }

    /// A file read into its shape, every fault of it said at once: each key it has that the shape does not, or why it
    /// does not fit.
    fn file<T: DeserializeOwned>(&self, path: &Path, unknown: &mut Vec<String>) -> Result<T, String> {
        let read = crate::strict::text::<T>(&self.text(path)?);
        let lines = read.lines(&path.display().to_string());
        match read.value {
            // A key the shape does not have is said at the end of the read, with those of the other files.
            Some(value) if read.error.is_none() => {
                unknown.extend(lines);
                Ok(value)
            }
            _ => Err(lines.join("; ")),
        }
    }

    /// Each `.toml` file directly in a directory, by its name without `.toml`, except the one already read.
    fn each<T: DeserializeOwned>(
        &self,
        dir: &Path,
        already_read: Option<&str>,
        unknown: &mut Vec<String>,
    ) -> Result<BTreeMap<String, T>, String> {
        let within = self.held_name(dir)?;
        let before = format!("{within}/");
        let names: Vec<&str> = (self.held.keys())
            .filter_map(|key| key.strip_prefix(&before))
            .filter_map(|rest| rest.strip_suffix(".toml"))
            .filter(|name| !name.contains('/'))
            .collect();
        if names.is_empty() && !self.held.keys().any(|key| key.starts_with(&before)) {
            return Err(format!(
                "{}: no such directory among those beside the flows",
                dir.display()
            ));
        }
        let mut out = BTreeMap::new();
        for name in names.into_iter().filter(|name| Some(*name) != already_read) {
            out.insert(name.to_string(), self.file(&dir.join(format!("{name}.toml")), unknown)?);
        }
        Ok(out)
    }
}

/// What [`from_files`] reads: every key of a file that its shape does not have goes into `unknown`, and the read goes on
/// past it, so that the keys of every file are said at once (principle report-all-at-once).
fn agents_of(from: &Reading, act: Option<Tool>, unknown: &mut Vec<String>) -> Result<Agents, String> {
    let root = from.root;
    let at = root.join(AGENTS_DIR);
    let session_file = at.join("session.toml");
    let session: Session = from.file(&session_file, unknown)?;
    let mut words = BTreeMap::new();
    for part in &session.parts {
        if let SessionPart::Words(WordsPart { words: name }) = part {
            words.insert(name.clone(), from.text(&at.join(name))?);
        }
    }
    let rules_file = root.join(RULES_FILE);
    let sets: BTreeMap<String, RuleSetFile> = from.file(&rules_file, unknown)?;
    // default: a rules file under the root always has a parent, so the root is never the answer.
    let beside = rules_file.parent().unwrap_or(root);
    let mut rules = BTreeMap::new();
    for (name, set) in sets {
        let text = from.text(&beside.join(&set.file))?;
        rules.insert(name, RuleSet { file: set.file, text });
    }
    let return_file = at.join("return").join("return.toml");
    let returns: Return = from.file(&return_file, unknown)?;
    let fields: BTreeMap<String, Field> = from.each(&at.join("return").join("fields"), None, unknown)?;
    let named = (returns.form.outcome.iter())
        .chain(&returns.form.tools)
        .chain(&returns.how_you_return.listed)
        .chain(&returns.how_you_return.reads);
    for name in named {
        if !fields.contains_key(name) {
            let what = format!("names the field {name}, which return/fields/ does not have");
            return Err(format!("{}: {what}", return_file.display()));
        }
    }
    let mut tools: BTreeMap<String, Tool> = from.each(&at.join("tools"), Some("act"), unknown)?;
    tools.extend(act.map(|act| ("act".to_string(), act)));
    let act_has = |property| tools.get("act").is_some_and(|act| act.act_property(property));
    for (name, known) in TOOL_TEXTS {
        let Some(tool) = tools.get(*name) else { continue };
        let file = at.join("tools").join(format!("{name}.toml"));
        let required = |key| match (*name, key) {
            ("act", "bad_item_choice" | "no_question_bound" | "question_too_long") => act_has("ask_item"),
            ("act", "controls_off") => ["hold_before_merge", "new_session"].into_iter().any(act_has),
            ("act", "merge_check_started" | "hold_set_by_someone_else") => act_has("hold_before_merge"),
            (
                "act",
                "invalid_insert" | "insert_with_write" | "insert_missing" | "insert_unreadable" | "insert_stale"
                | "insert_line",
            ) => act_has("insert"),
            ("act", "long_notice") => act_has("publish_notice"),
            ("act", "notice_not_current" | "notice_revision") => act_has("withdraw_notice"),
            ("look", key) if key.starts_with("project_notice_") => tool.look_property("project_notice"),
            ("look", "course_new_session") => act_has("new_session"),
            ("look", key) if key.starts_with("numbered_") => tool.look_property("numbered"),
            ("look", "recipients_unavailable") => tool.look_part("recipients") || tool.look_property("messages"),
            ("look", key) if key == "recipients" || key.starts_with("recipients_") => tool.look_part("recipients"),
            ("look", key) if key.starts_with("messages_") => tool.look_property("messages"),
            ("look", "view_too_small") => {
                tool.look_part("recipients") || tool.look_property("numbered") || tool.look_property("messages")
            }
            _ => true,
        };
        let lacks: Vec<&str> = known
            .iter()
            .copied()
            .filter(|&key| required(key) && !tool.texts.contains_key(key))
            .collect();
        // A set, so that each text the file gives is looked up in the time of one name, not of all the names.
        let known: BTreeSet<&str> = known.iter().copied().collect();
        let more: Vec<&str> = (tool.texts.keys().map(String::as_str))
            .filter(|k| !known.contains(k))
            .collect();
        if !lacks.is_empty() || !more.is_empty() {
            let (lacks, more) = (lacks.join(", "), more.join(", "));
            let what = format!("[texts] lacks: {lacks}; has what the engine does not say: {more}");
            return Err(format!("{}: {what}", file.display()));
        }
    }
    for (name, tool) in &tools {
        let file = at.join("tools").join(format!("{name}.toml"));
        if tool.requests == 0 {
            return Err(format!("{}: requests is 0: a return could ask none", file.display()));
        }
        // The words of one `tell` are bounded where the tool takes them, the tool `act` as `TOOL_TEXTS` names it, and
        // only there.
        let acts = name == "act";
        if acts != tool.tell_bytes.is_some() {
            let what = match acts {
                true => "gives no tell_bytes, the most bytes of the words of one `tell`",
                false => "gives tell_bytes, which only the tool `act` takes",
            };
            return Err(format!("{}: {what}", file.display()));
        }
        if let Some(fast) = &tool.fast
            && let Err(why) = budget_of(&fast.budget)
        {
            return Err(format!("{}: fast.budget: {why}", file.display()));
        }
        // What follows a result in which what a test, a step or a command printed was cut is said only of a tool that says
        // what each test said.
        if let Some(given) = &tool.given
            && given.cut_each.is_empty() == tool.result.is_some()
        {
            let what = match tool.result.is_some() {
                true => {
                    "[given] lacks cut_each, which follows a result in which what a test, a step or a command printed was cut"
                }
                false => "[given] has cut_each, which only a tool with a [result] says",
            };
            return Err(format!("{}: {what}", file.display()));
        }
    }
    let message_file = at.join("message").join("message.toml");
    let message: Message = from.file(&message_file, unknown)?;
    for part in &message.parts {
        // default: a part with no `order` names no list, and the context part is then faulted for not naming each list
        // once.
        let order = part.order.as_deref().unwrap_or_default();
        let wrong = match part.part {
            Part::Context => {
                let named = |list: Listed| order.iter().filter(|l| **l == list).count();
                let lists: Vec<&str> = (Listed::ALL.into_iter())
                    .filter(|l| named(*l) != 1)
                    .map(Listed::name)
                    .collect();
                (!lists.is_empty()).then(|| {
                    format!(
                        "the part context names in `order` not once each of: {}",
                        lists.join(", ")
                    )
                })
            }
            _ => part
                .order
                .is_some()
                .then(|| format!("the part {} has an `order`, which only context has", part.part.name())),
        };
        // The parts that tell an item for each block taken or each datum new say it in `each`: without it each would be
        // told as an empty line.
        let wrong = wrong.or_else(|| {
            let lists = matches!(part.part, Part::Taken | Part::New);
            (lists && part.each.as_deref().is_none_or(|each| each.trim().is_empty())).then(|| {
                format!(
                    "the part {} has no `each`, the words of each item it tells",
                    part.part.name()
                )
            })
        });
        // The part that tells each datum new says how it tells a group's blocks in `group`, `member` and
        // `members_between`: without them a group would be told with no block, or with its blocks run together.
        let wrong = wrong.or_else(|| {
            let says = |words: &Option<String>| words.as_deref().is_some_and(|words| !words.trim().is_empty());
            let missing = [
                ("group", says(&part.group)),
                ("member", says(&part.member)),
                ("members_between", says(&part.members_between)),
            ];
            let missing = (missing.iter()).find(|(_, there)| !there).map(|(key, _)| *key);
            (part.part == Part::New).then_some(missing).flatten().map(|key| {
                format!(
                    "the part {} has no `{key}`, the words that tell the blocks of a group",
                    part.part.name()
                )
            })
        });
        if let Some(wrong) = wrong {
            return Err(format!("{}: {wrong}", message_file.display()));
        }
    }
    let writes = writes_files(from, unknown)?;
    Ok(Agents {
        root: root.to_path_buf(),
        session,
        words,
        your_line: from.file(&at.join(YOUR_LINE_FILE), unknown)?,
        installation: from.file(&at.join(INSTALLATION_FILE), unknown)?,
        refused: refused(from, &at.join(REFUSED_FILE), unknown)?,
        allowed: allowed(from, &at.join(ALLOWED_FILE), unknown)?,
        rules,
        returns,
        sent_back: from.file(&at.join("return").join("sent_back.toml"), unknown)?,
        fields,
        tools,
        message,
        given: from.file(&at.join("message").join("given.toml"), unknown)?,
        results: from.file(&at.join("message").join("results.toml"), unknown)?,
        acts: writes.acts,
        commits: writes.commits,
        asks: asks_file(from, &at.join(ASKS_FILE), unknown)?,
        cost: cost_file(from, &at.join(COST_FILE), unknown)?,
        pull_request: pull_request_file(from, &at.join(PULL_REQUEST_FILE), unknown)?,
        halts: halts(from, &at.join(HALTS_FILE), unknown)?,
    })
}

/// The texts a file gives, each of which must say something: a file whose text is empty would have the engine say
/// nothing where it speaks, which is refused (principle nothing-passes-for-normal).
fn filled(path: &Path, texts: &[(&str, &str)]) -> Result<(), String> {
    let empty: Vec<&str> = (texts.iter())
        .filter(|(_, text)| text.trim().is_empty())
        .map(|(key, _)| *key)
        .collect();
    match empty.is_empty() {
        true => Ok(()),
        false => Err(format!("{}: {} must not be empty", path.display(), empty.join(", "))),
    }
}

/// What the engine says of the agents' program, its rounds' cost and their sessions' caches, read from its file.
fn cost_file(from: &Reading, path: &Path, unknown: &mut Vec<String>) -> Result<Cost, String> {
    let cost: Cost = from.file(path, unknown)?;
    let (program, check, work) = (&cost.program, &cost.check, &cost.work);
    filled(
        path,
        &[
            ("program.no_stream_result", &program.no_stream_result),
            ("program.unreadable_result", &program.unreadable_result),
            ("program.no_return", &program.no_return),
            ("program.error_kind", &program.error_kind),
            ("program.error", &program.error),
            ("program.last_attempt", &program.last_attempt),
            ("program.refused", &program.refused),
            ("program.too_long", &program.too_long),
            ("program.lines_too_long", &program.lines_too_long),
            ("program.not_a_result", &program.not_a_result),
            ("program.no_reason", &program.no_reason),
            ("program.unregistered", &program.unregistered),
            ("program.stopped", &program.stopped),
            ("check.request", &check.request),
            ("work.failed", &work.failed),
        ],
    )?;
    Ok(cost)
}

/// What the engine writes on a work's pull request, read from its file.
fn pull_request_file(from: &Reading, path: &Path, unknown: &mut Vec<String>) -> Result<PullRequest, String> {
    let words: PullRequest = from.file(path, unknown)?;
    filled(
        path,
        &[
            ("about", &words.about),
            ("body", &words.body),
            ("cut", &words.cut),
            ("merged", &words.merged),
            ("closed", &words.closed),
            ("landed", &words.landed),
            ("superseded", &words.superseded),
            ("withheld.data", &words.withheld.data),
            ("withheld.repository", &words.withheld.repository),
            ("withheld.home", &words.withheld.home),
        ],
    )?;
    Ok(words)
}

/// The result a halt has where the engine ends it itself, read from its file.
fn halts(from: &Reading, path: &Path, unknown: &mut Vec<String>) -> Result<Halts, String> {
    let words: Halts = from.file(path, unknown)?;
    filled(
        path,
        &[
            ("withdrawn", &words.withdrawn),
            ("waited", &words.waited),
            ("no_such_tool", &words.no_such_tool),
        ],
    )?;
    Ok(words)
}

/// What every agent is refused, read from its file, whose entries hold no slot but [`PROGRAM_SLOT`]: any other `{...}`
/// would be given to the program as it is; and whose variables are each named as a shell names a variable and hold no
/// NUL, which ends a string of a process's environment.
fn refused(from: &Reading, path: &Path, unknown: &mut Vec<String>) -> Result<Refused, String> {
    let refused: Refused = from.file(path, unknown)?;
    for (name, value) in &refused.environment {
        let shell = name.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
            && name.chars().all(|c| c == '_' || c.is_ascii_alphanumeric());
        if !shell {
            return Err(format!("{}: {name:?} is no name of a variable", path.display()));
        }
        if value.contains('\0') {
            return Err(format!(
                "{}: {name} holds a NUL in its value, with which no program can be started",
                path.display()
            ));
        }
    }
    for entry in &refused.commands {
        let rest = entry.replace(PROGRAM_SLOT, "");
        if rest.contains(['{', '}']) {
            let what = format!("{entry:?} holds a slot; the only slot is {PROGRAM_SLOT}");
            return Err(format!("{}: {what}", path.display()));
        }
    }
    Ok(refused)
}

/// What every agent may do, read from its file, each word once.
fn allowed(from: &Reading, path: &Path, unknown: &mut Vec<String>) -> Result<Allowed, String> {
    let allowed: Allowed = from.file(path, unknown)?;
    for (i, ability) in allowed.may.iter().enumerate() {
        if allowed.may[..i].contains(ability) {
            let what = format!("`may` names {} twice", ability.word());
            return Err(format!("{}: {what}", path.display()));
        }
    }
    Ok(allowed)
}

/// The questions the engine asks, read from their file, whose option that lets a change merge must be one of the
/// question's options.
fn asks_file(from: &Reading, path: &Path, unknown: &mut Vec<String>) -> Result<Asks, String> {
    let asks: Asks = from.file(path, unknown)?;
    let protected = &asks.protected;
    let count = protected.options.len() as u64;
    if !(1..=count).contains(&protected.merges) {
        let what = format!(
            "[protected] merges is {}, which is not the number of one of its {count} options",
            protected.merges
        );
        return Err(format!("{}: {what}", path.display()));
    }
    let hold = &asks.hold;
    let count = hold.options.len() as u64;
    if !(1..=count).contains(&hold.merges) {
        let what = format!(
            "[hold] merges is {}, which is not the number of one of its {count} options",
            hold.merges
        );
        return Err(format!("{}: {what}", path.display()));
    }
    if hold.name == asks.protected.name {
        let what = format!("[hold] and [protected] both name the question `{}`", hold.name);
        return Err(format!("{}: {what}", path.display()));
    }
    if let Some(texts) = &asks.texts {
        let others = [&protected.name, &hold.name];
        let others = others
            .into_iter()
            .chain(asks.completion_hold.iter().map(|ask| &ask.name));
        if !texts.owner_only || others.into_iter().any(|name| *name == texts.name) {
            return Err(format!(
                "{}: [texts] must be owner-only and name a question of its own",
                path.display()
            ));
        }
    }
    if let Some(completion) = &asks.completion_hold {
        if completion.name == hold.name || completion.name == protected.name {
            return Err(format!(
                "{}: [completion_hold] must name a question of its own",
                path.display()
            ));
        }
        if !completion.owner_only || !(1..=completion.options.len() as u64).contains(&completion.completes) {
            return Err(format!(
                "{}: [completion_hold] must be owner-only and name an option that lets the work complete",
                path.display()
            ));
        }
    }
    Ok(asks)
}

/// What the engine writes on a work's pull request, read from its file alone in the directory that holds the flows, as
/// [`read`] reads that file: its texts must be filled, and a key it does not have is said.
pub fn pull_request(root: &Path) -> Result<PullRequest, String> {
    alone(root, PULL_REQUEST_FILE, pull_request_file)
}

/// The questions the engine itself asks the owner, read from their file alone in the directory that holds the flows, as
/// [`read`] reads that file: the options that let a change merge are among the questions' options, and the two
/// questions have names of their own.
pub fn asks(root: &Path) -> Result<Asks, String> {
    alone(root, ASKS_FILE, asks_file)
}

/// What the engine says as it runs the agents' program and guards its rounds' cost, read from its file alone in the
/// directory that holds the flows, as [`read`] reads that file: its texts must be filled, and a key it does not have is
/// said.
pub fn cost(root: &Path) -> Result<Cost, String> {
    alone(root, COST_FILE, cost_file)
}

/// One file of `agents/`, read by the reader of its part as [`read`] reads it, holding no other file: what a part reads
/// of the one file is all it needs, and the other files are read for nothing.
fn alone<T>(
    root: &Path,
    file: &str,
    part: fn(&Reading, &Path, &mut Vec<String>) -> Result<T, String>,
) -> Result<T, String> {
    let path = root.join(AGENTS_DIR).join(file);
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let held = Held::from([(format!("{AGENTS_DIR}/{file}"), text)]);
    let from = Reading { root, held: &held };
    let mut unknown = Vec::new();
    let read = part(&from, &path, &mut unknown);
    said_with(unknown, read)
}

/// What the engine writes as it works, read from the directory that holds the flows, as [`read`] reads it.
pub fn writes(root: &Path) -> Result<Writes, String> {
    let held = read_files(root)?;
    let from = Reading { root, held: &held };
    let mut unknown = Vec::new();
    let read = writes_files(&from, &mut unknown);
    said_with(unknown, read)
}

fn writes_files(from: &Reading, unknown: &mut Vec<String>) -> Result<Writes, String> {
    let at = from.root.join(AGENTS_DIR);
    Ok(Writes {
        acts: acts_files(from, unknown)?,
        commits: commits(from, &at.join(COMMITS_FILE), unknown)?,
    })
}

/// `agents/commits.toml`, read, and refused where a line it gives names no number.
fn commits(from: &Reading, path: &Path, unknown: &mut Vec<String>) -> Result<Commits, String> {
    let commits: Commits = from.file(path, unknown)?;
    let faults = commits.faults();
    if !faults.is_empty() {
        return Err(format!("{}: {}", path.display(), faults.join("; ")));
    }
    Ok(commits)
}

/// The acts' words and the tree's rules alone, read from the directory that holds the flows, as [`read`] reads them.
pub fn acts(root: &Path) -> Result<Acts, String> {
    let held = read_files(root)?;
    let from = Reading { root, held: &held };
    let mut unknown = Vec::new();
    let read = acts_files(&from, &mut unknown);
    said_with(unknown, read)
}

fn acts_files(from: &Reading, unknown: &mut Vec<String>) -> Result<Acts, String> {
    let tree_file = from.root.join(AGENTS_DIR).join(TREE_FILE);
    let tree: Tree = from.file(&tree_file, unknown)?;
    let faults = tree.faults();
    if !faults.is_empty() {
        return Err(format!("{}: {}", tree_file.display(), faults.join("; ")));
    }
    let at = from.root.join(AGENTS_DIR).join(ACTS_DIR);
    let completion = at.join("complete_unchanged.toml");
    let ahead = at.join("ahead.toml");
    let precheck = at.join("precheck.toml");
    Ok(Acts {
        start: from.file(&at.join("start.toml"), unknown)?,
        check: from.file(&at.join("check.toml"), unknown)?,
        landable: from.file(&at.join("landable.toml"), unknown)?,
        ahead: from
            .held
            .contains_key(&from.held_name(&ahead)?)
            .then(|| from.file(&ahead, unknown))
            .transpose()?,
        precheck: from
            .held
            .contains_key(&from.held_name(&precheck)?)
            .then(|| from.file(&precheck, unknown))
            .transpose()?,
        merge: from.file(&at.join("merge.toml"), unknown)?,
        deliver: from.file(&at.join("deliver.toml"), unknown)?,
        conclude: from.file(&at.join("conclude.toml"), unknown)?,
        complete: from.file(&at.join("complete.toml"), unknown)?,
        completion: from
            .held
            .contains_key(&from.held_name(&completion)?)
            .then(|| from.file(&completion, unknown))
            .transpose()?,
        adopt: from.file(&at.join("adopt.toml"), unknown)?,
        place: from.file(&at.join("place.toml"), unknown)?,
        tree,
    })
}

/// The result of a read of these files, with faults found along the way reported before a fault that stopped the read.
fn said_with<T>(faults: Vec<String>, read: Result<T, String>) -> Result<T, String> {
    match (faults.is_empty(), read) {
        (true, read) => read,
        (false, Ok(_)) => Err(faults.join("; ")),
        (false, Err(why)) => Err(format!("{}; {why}", faults.join("; "))),
    }
}
