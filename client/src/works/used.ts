// What a made-up work used, as the engine works it out from a work's records (`crates/web/src/usage.rs`, whose tests
// hold the rules), worked out here from the made-up work's page, which holds every step: what the made-up source gives
// for the Usage tab, where no engine runs. A round under way counts to `now`.

import {
  type RanOn,
  type SessionWhy,
  type Spent,
  type UsageAsked,
  type UsagePage,
  type UsedRecent,
  type UsedRound,
  type UsedSession,
  type UsedStretch,
  type WorkPage,
  USAGE_SESSIONS,
} from '../works-api';

/// The span a work that never ends draws its time and context over, as the engine's `RECENT_MS`.
const RECENT_MS = 7 * 24 * 60 * 60 * 1000;

/// A round of the work, with what the usage reads of it.
interface RoundOf {
  cell: string;
  agent: boolean;
  began: number;
  ended: number;
  spent: Spent | null;
  context: number | null;
  compactions: number;
  session: { line: string; number: number } | null;
  ran: RanOn | null;
  sentBack: boolean;
}

/// A call of a tool, from when it was made to when it was done.
interface CallOf {
  halt: number;
  tool: string;
  made: number;
  done: number;
}

const nothing = (): Spent => ({
  usdMicros: 0,
  inputTokens: 0,
  cacheWrittenTokens: 0,
  unsplitTokens: 0,
  cachedTokens: 0,
  outputTokens: 0,
  workingMs: 0,
  rounds: 0,
});

function add(a: Spent, b: Spent): Spent {
  return {
    usdMicros: a.usdMicros + b.usdMicros,
    inputTokens: a.inputTokens + b.inputTokens,
    cacheWrittenTokens: a.cacheWrittenTokens + b.cacheWrittenTokens,
    unsplitTokens: a.unsplitTokens + b.unsplitTokens,
    cachedTokens: a.cachedTokens + b.cachedTokens,
    outputTokens: a.outputTokens + b.outputTokens,
    workingMs: a.workingMs + b.workingMs,
    rounds: a.rounds + b.rounds,
  };
}

const usedRound = (r: RoundOf): UsedRound => ({
  cell: r.cell,
  usdMicros: r.spent === null ? null : r.spent.usdMicros,
  compactions: r.compactions,
});

/// How long models, the tools, the engine's acts and nothing ran from `from` to `until`, and the stretches of that time
/// in order, cut to the span.
function split(rounds: RoundOf[], calls: CallOf[], from: number, until: number): [UsedRecent['time'], UsedStretch[]] {
  const time = { model: 0, tool: 0, engine: 0, notRunning: 0 };
  const ran: UsedStretch[] = [];
  const within = (start: number, end: number): [number, number] | null =>
    end >= from && start <= until ? [Math.max(start, from), Math.min(end, until)] : null;
  for (const r of rounds) {
    const cut = within(r.began, r.ended);
    if (cut === null) continue;
    if (r.agent) time.model += cut[1] - cut[0];
    else time.engine += cut[1] - cut[0];
    ran.push({ kind: r.agent ? 'model' : 'tool', start: cut[0], end: cut[1], round: usedRound(r), call: null });
  }
  for (const c of calls) {
    const cut = within(c.made, c.done);
    if (cut === null) continue;
    time.tool += cut[1] - cut[0];
    ran.push({ kind: 'tool', start: cut[0], end: cut[1], round: null, call: { halt: c.halt, tool: c.tool } });
  }
  if (rounds.length === 0) return [time, []];
  ran.sort((a, b) => a.start - b.start || a.end - b.end);
  const stretches: UsedStretch[] = [];
  let reached = from;
  const gap = (end: number) => {
    time.notRunning += end - reached;
    stretches.push({ kind: 'gap', start: reached, end, round: null, call: null });
  };
  for (const s of ran) {
    if (s.start > reached) gap(s.start);
    reached = Math.max(reached, s.end);
    stretches.push(s);
  }
  if (until > reached) gap(until);
  return [time, stretches];
}

/// What the made-up work used, from its page, with the page of its sessions asked for.
export function usagePageOf(page: WorkPage, now: number, asked: UsageAsked = {}): UsagePage {
  const rounds: RoundOf[] = [];
  const calls: CallOf[] = [];
  for (const s of page.steps) {
    if (s.kind !== 'run') continue;
    const cell = page.outline.cells.find((c) => c.id === s.cell);
    for (const r of s.rounds) {
      rounds.push({
        cell: s.cell,
        agent: cell !== undefined && cell.title !== null ? cell.agent : r.tries.length > 0,
        began: r.began,
        // default: a round with no end yet ends now.
        ended: Math.max(r.began, r.ended ?? now),
        spent: r.spent,
        context: r.context,
        compactions: r.compactions,
        session: r.session,
        // default: a round with no try has no model recorded.
        ran: r.tries[r.tries.length - 1]?.ran ?? null,
        sentBack: r.given.kind === 'sentBack',
      });
    }
    for (const h of s.halts) {
      if (h.what.kind !== 'tool') continue;
      // default: a call not done yet runs until now.
      calls.push({ halt: h.halt, tool: h.what.name, made: h.made, done: Math.max(h.made, h.done ?? now) });
    }
  }
  rounds.sort((a, b) => a.began - b.began);
  const start = rounds.length > 0 ? Math.min(...rounds.map((r) => r.began)) : 0;
  const end = rounds.length > 0 ? Math.max(...rounds.map((r) => r.ended)) : 0;
  const [life] = split(rounds, calls, start, end);

  // The recent span: the whole time, or of a work that never ends, as the page tells one by what it spent lately, its
  // latest days to now.
  const never = page.summary.lately != null && rounds.length > 0;
  const until = never ? Math.max(end, now) : end;
  const since = never && until - RECENT_MS > start ? until - RECENT_MS : null;
  // default: a work that ends, or one whose time is shorter than the recent days, shows its whole time.
  const from = since ?? start;
  const [time, stretches] = split(rounds, calls, from, until);
  const within = rounds.filter((r) => r.ended >= from);
  const context: UsedRecent['context'] = [];
  within.forEach((r, at) => {
    if (r.session === null || r.context === null) return;
    const { line, number } = r.session;
    const point = { at, context: r.context, compacted: r.compactions > 0, round: usedRound(r) };
    const held = context.find((c) => c.line === line && c.number === number);
    if (held === undefined) context.push({ line, number, points: [point] });
    else held.points.push(point);
  });

  const models: UsagePage['models'] = [];
  const cells: UsagePage['cells'] = [];
  for (const r of rounds) {
    let cell = cells.find((c) => c.cell === r.cell);
    if (cell === undefined) cells.push((cell = { cell: r.cell, rounds: 0, usdMicros: 0 }));
    cell.rounds += 1;
    // default: a round under way has spent nothing the records know yet.
    cell.usdMicros += r.spent?.usdMicros ?? 0;
    if (!r.agent || r.spent === null) continue;
    const ran = r.ran;
    const same = (a: RanOn | null) =>
      a === null || ran === null
        ? a === ran
        : a.model === ran.model && a.level === ran.level && a.effort === ran.effort;
    const row = models.find((m) => same(m.ran));
    if (row === undefined) models.push({ ran: r.ran, spent: r.spent });
    else row.spent = add(row.spent, r.spent);
  }

  // Each session of a line, in the order its first round began, why it began: the line's new sessions of an id of their
  // own, in order; a session lost and begun again, or compacted, goes on as the one it was.
  const whys = (line: string): SessionWhy[] =>
    page.steps.flatMap((s) =>
      s.kind === 'session' && s.line === line && s.why.kind !== 'lost' && s.why.kind !== 'compacted' ? [s.why] : [],
    );
  const sessions: UsedSession[] = [];
  for (const r of rounds) {
    if (r.session === null) continue;
    const { line, number } = r.session;
    let s = sessions.find((x) => x.line === line && x.number === number);
    if (s === undefined) {
      // default: a session whose reason the steps do not hold says none.
      const why = number > 0 ? (whys(line)[number - 1] ?? null) : null;
      sessions.push((s = { line, number, why, spent: nothing(), context: null, compactions: 0 }));
    }
    if (r.spent !== null) s.spent = add(s.spent, r.spent);
    s.compactions += r.compactions;
    if (r.context !== null) s.context = r.context;
  }
  // default: no place asked for is the latest page.
  const below = Math.min(asked.before ?? sessions.length, sessions.length);
  // default: no count asked for is a page's.
  const first = Math.max(0, below - (asked.count ?? USAGE_SESSIONS));

  const tools: UsagePage['tools'] = [];
  for (const c of calls) {
    let t = tools.find((x) => x.name === c.tool);
    if (t === undefined) tools.push((t = { name: c.tool, calls: 0, ms: 0 }));
    t.calls += 1;
    t.ms += c.done - c.made;
  }

  const ofRounds = rounds.reduce((n, r) => (r.spent === null ? n : add(n, r.spent)), nothing());
  // default: made-up data that keeps no pings spent nothing on them.
  const pinged = page.summary.pinged ?? nothing();
  // default: made-up data that keeps no forks spent nothing on them.
  const forked = page.summary.forked ?? nothing();
  return {
    spent: { ...add(add(ofRounds, pinged), forked), workingMs: ofRounds.workingMs, rounds: ofRounds.rounds },
    pinged,
    forked,
    rounds: rounds.length,
    agentRounds: rounds.filter((r) => r.agent).length,
    sentBack: rounds.filter((r) => r.sentBack).length,
    compactions: rounds.reduce((n, r) => n + r.compactions, 0),
    start,
    end,
    underWay: life.model + life.tool + life.engine,
    models: models.sort((a, b) => b.spent.usdMicros - a.spent.usdMicros),
    cells: cells.sort((a, b) => b.usdMicros - a.usdMicros),
    tools: tools.sort((a, b) => b.ms - a.ms),
    recent: { start: from, end: until, since, time, stretches, rounds: within.length, context },
    sessions: sessions.slice(first, below).reverse(),
    sessionCount: sessions.length,
    earlier: first,
  };
}
