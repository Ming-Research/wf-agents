//! Measurement only, never merged: what the debug-only code of the branch costs, site by site. Each site timed is a
//! phase, with what was nested in it kept apart, in nanoseconds and in the instructions its thread retired in user
//! space; each site only counted adds to its count. Allocations are counted by the site under way on the thread (0:
//! none) by the global allocator this module sets for every program that links `decide`. Each thread counts its
//! instructions by `perf_event_open`, where the system lets it, on each kind of core of the processor. The process that runs a test prints the totals as it
//! exits; a program a test starts prints nothing, as the test may read its standard error. One process in 64, at its
//! first phase, measures by loops what one empty phase costs and what the depth read of `count_entries` costs.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, RefCell};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::Instant;

pub const N: usize = 100;

/// The names of the sites, by their number; a number with no name is unused.
pub const NAMES: [&str; N] = {
    let mut names = [""; N];
    names[0] = "outside";
    names[1] = "check_catch_up";
    names[2] = "check_questions";
    names[3] = "check_view_seen_by";
    names[4] = "check_view_version_places";
    names[5] = "check_view_version_number";
    names[6] = "check_view_latest_version";
    names[7] = "check_view_version_count";
    names[8] = "check_view_version_view";
    names[9] = "check_walk_finish_fault";
    names[10] = "check_walk_stalled";
    names[11] = "check_walk_told";
    names[12] = "check_work_tick";
    names[13] = "check_work_name";
    names[14] = "assert_index_before_orderly";
    names[15] = "assert_index_cells";
    names[16] = "assert_index_blocks";
    names[17] = "assert_history";
    names[18] = "assert_judged";
    names[19] = "assert_news_1";
    names[20] = "assert_news_2";
    names[21] = "assert_outage";
    names[22] = "assert_time_spans";
    names[23] = "assert_time_stops";
    names[24] = "assert_time_agents_first";
    names[25] = "assert_time_in_order";
    names[26] = "assert_store_order";
    names[27] = "assert_keyed_once";
    names[28] = "plumb_depth_read";
    names[29] = "plumb_uncounted";
    names[30] = "plumb_kept_clone_befores";
    names[31] = "plumb_copy_before";
    names[40] = "calibrate_empty_phase";
    names[41] = "calibrate_depth_read_loop";
    names[42] = "calibrate_twin_loop";
    names[44] = "sub_catch_up_build";
    names[45] = "sub_catch_up_compare";
    names[46] = "sub_catch_up_check";
    names[47] = "sub_tick_latest_place";
    names[48] = "sub_tick_own_walk";
    names[49] = "probe_catch_up_key";
    names[50] = "count_catch_up_distinct";
    names[51] = "count_catch_up_entries";
    names[52] = "count_catch_up_added";
    names[53] = "count_tick_own_entries";
    names[54] = "count_catch_up_distinct_records";
    names[55] = "count_catch_up_with_check";
    names[56] = "of_latest";
    names[57] = "of_runs";
    names[58] = "of_did_halts";
    names[59] = "of_blocks";
    names[60] = "of_cells";
    names[61] = "of_let_go";
    names[62] = "of_questions";
    names[63] = "of_pauses_clears_marks";
    names[64] = "of_orderly";
    names[65] = "check_runs_named";
    names[66] = "check_finished_rounds";
    names[67] = "check_done_held";
    names[68] = "check_places";
    names[69] = "check_put_in";
    names[70] = "check_answers";
    names[71] = "check_reopens_halts_dealt";
    names[73] = "eq_scalars";
    names[74] = "eq_runs";
    names[75] = "eq_did";
    names[76] = "eq_cells";
    names[77] = "eq_blocks";
    names[78] = "eq_halts";
    names[79] = "eq_questions";
    names[80] = "eq_pauses_clears_marks";
    names[81] = "count_distinct_by_id_lengths";
    names[82] = "count_distinct_by_id_lengths_added";
    names[83] = "eq_by_field";
    names[84] = "latest_version_copy";
    names[85] = "latest_version_versions";
    names[86] = "stalled_copy";
    names[87] = "stalled_decide";
    names[88] = "told_copy_now";
    names[89] = "told_reading";
    names[90] = "count_copies_made";
    names[91] = "count_copied_entries";
    names[92] = "count_latest_version_copies_made";
    names[94] = "count_latest_version_kept_reads";
    names[95] = "count_latest_version_fresh_copies";
    names[96] = "max_copies_kept_at_once";
    names
};

/// The calls of each loop that calibrates.
const LOOP: u32 = 1000;

const ZERO: AtomicU64 = AtomicU64::new(0);
/// Per site: calls, nanoseconds with what was nested in it, nanoseconds of its own, instructions with what was nested
/// and of its own, allocations, bytes allocated.
static CALLS: [AtomicU64; N] = [ZERO; N];
static INCL: [AtomicU64; N] = [ZERO; N];
static OWN: [AtomicU64; N] = [ZERO; N];
static INS_INCL: [AtomicU64; N] = [ZERO; N];
static INS_OWN: [AtomicU64; N] = [ZERO; N];
static ALLOCS: [AtomicU64; N] = [ZERO; N];
static BYTES: [AtomicU64; N] = [ZERO; N];
/// 0 before the process's first allocation, 1 while it is being looked at, 2 after.
static STARTED: AtomicU8 = AtomicU8::new(0);
/// Whether this process prints the totals: a test process does, and a program it starts, whose standard error the test
/// may read, does not.
static PRINTS: AtomicBool = AtomicBool::new(false);
/// Whether this process has measured what an empty phase and the depth read cost, or is not to.
static CALIBRATED: AtomicBool = AtomicBool::new(false);
/// Whether a thread was refused a counter of its instructions.
static REFUSED: AtomicBool = AtomicBool::new(false);
/// What a process that prints the totals sets for the programs it starts.
const STARTED_BY_A_PROBE: &std::ffi::CStr = c"DEBUG_CODE_PROBE_PARENT";

thread_local! {
    /// The site under way on this thread, for the allocations.
    static CURRENT: Cell<usize> = const { Cell::new(0) };
    /// For each phase under way on this thread, the nanoseconds and instructions the phases nested in it spent.
    static STACK: RefCell<Vec<(u64, u64)>> = const { RefCell::new(Vec::new()) };
    /// The files of this thread's counters of instructions, one for each kind of core ([`units`]): -1 before they are
    /// opened, -2 where the system refused one or there is no second kind.
    static COUNTER: Cell<[i64; 2]> = const { Cell::new([-1, -2]) };
}

/// The global allocator of every program that links `decide`, counting each allocation by the site under way.
pub struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note(new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

fn note(size: usize) {
    if STARTED.load(Ordering::Relaxed) == 0 {
        started();
    }
    // default: a thread whose locals are gone allocates outside every site.
    let site = CURRENT.try_with(Cell::get).unwrap_or(0);
    ALLOCS[site].fetch_add(1, Ordering::Relaxed);
    BYTES[site].fetch_add(size as u64, Ordering::Relaxed);
}

/// At the process's first allocation, on its main thread before any other starts: whether it prints, and printing the
/// totals as it exits. It allocates nothing, as the allocator calls it.
fn started() {
    if STARTED
        .compare_exchange(0, 1, Ordering::Relaxed, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    #[cfg(target_os = "linux")]
    {
        if unsafe { libc::getenv(STARTED_BY_A_PROBE.as_ptr()) }.is_null() {
            PRINTS.store(true, Ordering::Relaxed);
            // The file the programs this process starts add their totals to, named by its process id, written
            // without allocating: /tmp/debug-code-probe-<pid>.
            let mut path = [0u8; 64];
            let lead = b"/tmp/debug-code-probe-";
            path[..lead.len()].copy_from_slice(lead);
            let mut digits = [0u8; 20];
            let mut pid = std::process::id();
            let mut n = 0;
            loop {
                digits[n] = b'0' + (pid % 10) as u8;
                n += 1;
                pid /= 10;
                if pid == 0 {
                    break;
                }
            }
            for i in 0..n {
                path[lead.len() + i] = digits[n - 1 - i];
            }
            unsafe { libc::setenv(STARTED_BY_A_PROBE.as_ptr(), path.as_ptr().cast(), 1) };
        }
        unsafe { libc::atexit(at_exit) };
    }
    STARTED.store(2, Ordering::Relaxed);
}

/// Adds one call to a site only counted.
pub fn count(site: usize) {
    CALLS[site].fetch_add(1, Ordering::Relaxed);
}

/// The count of a site so far.
pub fn calls(site: usize) -> u64 {
    CALLS[site].load(Ordering::Relaxed)
}

/// Raises the count of a site to `n` where it is lower: the most of something at once.
pub fn max_of(site: usize, n: u64) {
    CALLS[site].fetch_max(n, Ordering::Relaxed);
}

/// Adds `n` to the count of a site only counted.
pub fn count_n(site: usize, n: u64) {
    CALLS[site].fetch_add(n, Ordering::Relaxed);
}

thread_local! {
    /// How long each list of the records was, by the kept index, before the catch-up under way on this thread.
    static FROM: Cell<[u64; 24]> = const { Cell::new([0; 24]) };
}

thread_local! {
    /// The number of the kept index the catch-up under way on this thread began from.
    static FROM_ID: Cell<u64> = const { Cell::new(0) };
}

/// The number a kept index is given as it is made, copied or caught up, so that one number names one state of it.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// A number no kept index of this process had.
pub fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

/// Notes the kept index, by its number, and how long each list was, before the catch-up this thread is to make.
pub fn set_from(id: u64, from: [u64; 24]) {
    FROM_ID.with(|f| f.set(id));
    FROM.with(|f| f.set(from));
}

/// How long each list was before the catch-up under way on this thread.
pub fn from_lengths() -> [u64; 24] {
    FROM.with(Cell::get)
}

/// A phase of `site`, where the site under way on this thread is `parent`; none otherwise.
pub fn sub(parent: usize, site: usize) -> Option<Phase> {
    if CURRENT.with(Cell::get) == parent {
        Some(Phase::start(site))
    } else {
        None
    }
}

/// The catch-ups checked so far in this process by a key read in O(24): the kept index they began from, by its number,
/// the lengths they reached and whether a check was kept; and by that key with the entries added.
static SEEN_BY_ID: std::sync::Mutex<
    Option<(
        std::collections::HashSet<(u64, [u64; 24], bool)>,
        std::collections::HashSet<(u64, [u64; 24], bool, u64)>,
    )>,
> = std::sync::Mutex::new(None);

/// Counts a catch-up by the keys of [`SEEN_BY_ID`]: whether this process checked one with the same key before.
pub fn catch_up_id_key(to: [u64; 24], checked: bool, added: u64) {
    let id = FROM_ID.with(Cell::get);
    let mut seen = match SEEN_BY_ID.lock() {
        Ok(seen) => seen,
        // default: a panic elsewhere leaves the sets whole.
        Err(poisoned) => poisoned.into_inner(),
    };
    let (by_id, with_added) = seen.get_or_insert_with(Default::default);
    if by_id.insert((id, to, checked)) {
        count(81);
    }
    if with_added.insert((id, to, checked, added)) {
        count(82);
    }
}

/// The catch-ups checked so far in this process, by what they are: the records' entries as they stand, how long each
/// list was before, and whether a check was kept; and by the records alone.
static SEEN: std::sync::Mutex<
    Option<(
        std::collections::HashSet<(u64, [u64; 24], bool)>,
        std::collections::HashSet<u64>,
    )>,
> = std::sync::Mutex::new(None);

/// Counts a catch-up the debug check holds to the index built anew: whether this process checked the same one before
/// (the same records, from the same lengths, with a check kept or not), and how many entries it holds and added.
pub fn catch_up_key<R: std::fmt::Debug>(records: &R, checked: bool, to: [u64; 24]) {
    let _site = Phase::start(49);
    let from = FROM.with(Cell::get);
    let mut hasher = std::hash::DefaultHasher::new();
    std::hash::Hash::hash(&format!("{records:?}"), &mut hasher);
    let content = std::hash::Hasher::finish(&hasher);
    count_n(51, to.iter().sum());
    count_n(
        52,
        to.iter().zip(from).map(|(t, f)| t.saturating_sub(f)).sum(),
    );
    if checked {
        count(55);
    }
    let mut seen = match SEEN.lock() {
        Ok(seen) => seen,
        // default: a panic elsewhere leaves the sets whole.
        Err(poisoned) => poisoned.into_inner(),
    };
    let (keys, contents) = seen.get_or_insert_with(Default::default);
    if keys.insert((content, from, checked)) {
        count(50);
    }
    if contents.insert(content) {
        count(54);
    }
}

/// A site under way, timed until it is dropped.
pub struct Phase {
    site: usize,
    was: usize,
    start: Instant,
    instructions: u64,
}

impl Phase {
    pub fn start(site: usize) -> Phase {
        units();
        if !CALIBRATED.swap(true, Ordering::Relaxed) && std::process::id() % 64 == 0 {
            calibrate();
        }
        STACK.with(|s| s.borrow_mut().push((0, 0)));
        let was = CURRENT.with(|c| c.replace(site));
        Phase {
            site,
            was,
            instructions: instructions(),
            start: Instant::now(),
        }
    }
}

impl Drop for Phase {
    fn drop(&mut self) {
        let took = self.start.elapsed().as_nanos() as u64;
        let ran = instructions().saturating_sub(self.instructions);
        CURRENT.with(|c| c.set(self.was));
        // default: a phase always pushed its entry, so the pop finds one.
        let (nested, nested_ran) = STACK.with(|s| s.borrow_mut().pop()).unwrap_or((0, 0));
        STACK.with(|s| {
            if let Some(parent) = s.borrow_mut().last_mut() {
                parent.0 += took;
                parent.1 += ran;
            }
        });
        CALLS[self.site].fetch_add(1, Ordering::Relaxed);
        INCL[self.site].fetch_add(took, Ordering::Relaxed);
        OWN[self.site].fetch_add(took.saturating_sub(nested), Ordering::Relaxed);
        INS_INCL[self.site].fetch_add(ran, Ordering::Relaxed);
        INS_OWN[self.site].fetch_add(ran.saturating_sub(nested_ran), Ordering::Relaxed);
    }
}

#[cfg(target_os = "linux")]
#[repr(C)]
struct Attr {
    kind: u32,
    size: u32,
    config: u64,
    sample_period: u64,
    sample_type: u64,
    read_format: u64,
    flags: u64,
    wakeup_events: u32,
    bp_type: u32,
    config1: u64,
}

/// The kinds of counter of instructions retired a thread opens, one for each kind of core: on a processor with two
/// kinds of core, each of the system's two processor units, counting the raw event of instructions retired (0xc0),
/// since a counter of one unit counts nothing while its thread runs on a core of the other; else the generic counter.
fn units() -> &'static [(u32, u64)] {
    static UNITS: std::sync::OnceLock<Vec<(u32, u64)>> = std::sync::OnceLock::new();
    UNITS.get_or_init(|| {
        let of = |unit: &str| {
            let read =
                std::fs::read_to_string(format!("/sys/bus/event_source/devices/{unit}/type"));
            match read.map(|kind| kind.trim().parse::<u32>()) {
                Ok(Ok(kind)) => Some(kind),
                // default: a processor with no unit of this name has one kind of core.
                _ => None,
            }
        };
        match (of("cpu_core"), of("cpu_atom")) {
            (Some(core), Some(atom)) => vec![(core, 0xc0), (atom, 0xc0)],
            _ => vec![(0, 1)],
        }
    })
}

/// The instructions this thread retired in user space since its counters were opened, the counters opened at its first
/// call; 0 where the system refused them.
fn instructions() -> u64 {
    #[cfg(target_os = "linux")]
    {
        let mut fds = COUNTER.with(Cell::get);
        if fds[0] == -1 {
            for (i, &(kind, config)) in units().iter().enumerate().take(2) {
                let attr = Attr {
                    kind,
                    size: std::mem::size_of::<Attr>() as u32,
                    config,
                    sample_period: 0,
                    sample_type: 0,
                    read_format: 0,
                    // exclude_kernel (bit 5), exclude_hv (bit 6)
                    flags: (1 << 5) | (1 << 6),
                    wakeup_events: 0,
                    bp_type: 0,
                    config1: 0,
                };
                let opened = unsafe {
                    libc::syscall(
                        libc::SYS_perf_event_open,
                        &attr as *const Attr,
                        0 as libc::c_int,
                        -1 as libc::c_int,
                        -1 as libc::c_int,
                        0 as libc::c_ulong,
                    )
                };
                fds[i] = if opened < 0 { -2 } else { opened };
                if opened < 0 {
                    REFUSED.store(true, Ordering::Relaxed);
                }
            }
            COUNTER.with(|c| c.set(fds));
        }
        let mut sum = 0;
        for fd in fds.into_iter().filter(|&fd| fd >= 0) {
            let mut value: u64 = 0;
            let read = unsafe { libc::read(fd as i32, (&mut value as *mut u64).cast(), 8) };
            if read == 8 {
                sum += value;
            }
        }
        return sum;
    }
    #[cfg(not(target_os = "linux"))]
    0
}

/// Runs the loops that calibrate on this thread: empty phases, and the depth read of `count_entries` against the same
/// loop without it (site 43 is never counted: it keeps the loops' results from being thrown away).
fn calibrate() {
    for _ in 0..LOOP {
        let _site = Phase::start(40);
    }
    {
        let _site = Phase::start(41);
        if std::hint::black_box(crate::index::calibrate_depth_read(LOOP)) == u32::MAX {
            count(43);
        }
    }
    {
        let _site = Phase::start(42);
        if std::hint::black_box(crate::index::calibrate_twin_loop(LOOP)) == u32::MAX {
            count(43);
        }
    }
}

#[cfg(target_os = "linux")]
extern "C" fn at_exit() {
    let mut text = Vec::new();
    totals(&mut text);
    let file = std::env::var_os("DEBUG_CODE_PROBE_PARENT").map(std::path::PathBuf::from);
    if !PRINTS.load(Ordering::Relaxed) {
        let opened = file.map(|file| {
            std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(file)
        });
        // default: a program whose file is not named or cannot be opened leaves its totals out.
        if let Some(Ok(mut out)) = opened {
            // default: a write that fails leaves this program's totals out.
            let _ = out.write_all(&text);
        }
        return;
    }
    let read = file.as_ref().map(std::fs::read_to_string);
    // default: with no file, no program this test started added its totals.
    if let Some(Ok(children)) = read {
        let mut sums = [[0u64; 7]; N];
        let mut programs = 0;
        for line in children.lines() {
            if line.starts_with("probe final refused=") {
                programs += 1;
                continue;
            }
            let mut words = line.split(' ');
            let (Some("probe"), Some("final"), Some(name)) =
                (words.next(), words.next(), words.next())
            else {
                continue;
            };
            let Some(site) = NAMES.iter().position(|n| *n == name) else {
                continue;
            };
            for (i, word) in words.enumerate().take(7) {
                let value = word.split('=').nth(1).map(str::parse::<u64>);
                if let Some(Ok(value)) = value {
                    sums[site][i] += value;
                } else {
                    panic!("{line} does not read");
                }
            }
        }
        // default: writing to a vector does not fail.
        let _ = writeln!(text, "probe children programs={programs}");
        for (site, name) in NAMES.iter().enumerate() {
            if !name.is_empty() {
                let [c, incl, own, iincl, iown, allocs, bytes] = sums[site];
                // default: writing to a vector does not fail.
                let _ = writeln!(
                    text,
                    "probe child {name} calls={c} incl_ns={incl} own_ns={own} ins_incl={iincl} ins_own={iown} allocs={allocs} bytes={bytes}"
                );
            }
        }
        if let Some(file) = &file {
            // default: a file that cannot be removed is left in the runner's temporary directory.
            let _ = std::fs::remove_file(file);
        }
    }
    unsafe { libc::write(2, text.as_ptr().cast(), text.len()) };
}

/// Every site's totals, one line each.
#[cfg(target_os = "linux")]
fn totals(out: &mut Vec<u8>) {
    let refused = REFUSED.load(Ordering::Relaxed);
    // default: writing to a vector does not fail.
    let _ = writeln!(out, "probe final refused={refused}");
    for (site, name) in NAMES.iter().enumerate() {
        if name.is_empty() {
            continue;
        }
        // default: writing to a vector does not fail.
        let _ = writeln!(
            out,
            "probe final {name} calls={} incl_ns={} own_ns={} ins_incl={} ins_own={} allocs={} bytes={}",
            CALLS[site].load(Ordering::Relaxed),
            INCL[site].load(Ordering::Relaxed),
            OWN[site].load(Ordering::Relaxed),
            INS_INCL[site].load(Ordering::Relaxed),
            INS_OWN[site].load(Ordering::Relaxed),
            ALLOCS[site].load(Ordering::Relaxed),
            BYTES[site].load(Ordering::Relaxed),
        );
    }
}
