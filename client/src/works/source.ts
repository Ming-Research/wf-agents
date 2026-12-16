// Where the works page reads the items and the works from, and sends what the owner does: the interface
// (works-api.ts), or, when the page's address has `?fixtures`, the fixtures (fixtures.ts), so that the page can be
// looked at before the interface serves the works. The page reaches it through a context, which a test sets to its
// own source. The item's window reads a work's contents through it, each that does not change read once (`Reader`).
//
// The page is to stay quick with several hundred works, each change of any of them read again. So the interface's
// changes come on the page's one stream (changes.ts); a part reads again at most once at a time, and once more after
// a read where changes came while it was under way; and the items, which the bar, the list of works and the console
// all show, are read once for all of them, and after the first read only the items that changed are read, each item
// that did not change kept as the very object it was, so that what draws it is not drawn again. While the page is
// hidden (seen.ts) the parts read nothing and read once when it is seen again; only the items are still read at each
// notice, since the browser's notifications of what waits on the owner come from them (notify.ts).

import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from 'react';

import { listenShared } from '../changes';
import { projectsAsked, usesFixtures } from '../mock-data';
import { pageSeen, usePageSeen, watchSeen } from '../seen';
import * as api from '../works-api';
import type {
  Act,
  HaltPage,
  Changed,
  ChangesPage,
  Copies,
  DidAsked,
  DidPart,
  DiffPage,
  DoingPage,
  Done,
  Following,
  Engine,
  EngineAct,
  Item,
  Items,
  ItemsRead,
  NewTalkMessage,
  Projects,
  RecordAsked,
  RecordPart,
  RoundPage,
  RunPage,
  Said,
  SystemPage,
  TalkAdded,
  TalkAsked,
  TalkPage,
  ToldPage,
  UsageAsked,
  UsagePage,
  StepsPart,
  VersionPage,
  VersionsPart,
  WordsAsked,
  WordsPart,
  WorkPage,
} from '../works-api';
import type { Source as ConsoleSource } from '../console/source';
import { earlierRuns, joinParts, staleParts } from './history-parts';
import { isMessage, latestPartOf, partOf, runPageOf, versionsPartOf, wordsPartOf } from './pages';
import { SOURCE_WORDS, workName } from './words';

export interface Source {
  loadCopies(): Promise<Copies>;
  /// The items; with `since`, the cursor an earlier read gave, only those that changed since.
  loadItems(since?: string, bar?: number): Promise<ItemsRead>;
  /// The projects the installation names.
  loadProjects(): Promise<Projects>;
  /// The work, with the latest part of its history.
  loadWork(work: number): Promise<WorkPage>;
  /// The part of the work's history before the place `before`, as the engine gives it. Absent from a source that gives
  /// no parts, whose reader says so.
  loadSteps?(work: number, before: number): Promise<StepsPart>;
  /// The content of the block's version of this number.
  loadVersion(work: number, block: string, number: number): Promise<VersionPage>;
  /// A page of the block's versions that hold something, those numbered below `before`, or the latest, ten or `count`;
  /// and a page of a cell's words, as the engine gives them. Absent from a source that gives no pages, whose readers
  /// say so.
  loadVersions?(work: number, block: string, before?: number, count?: number): Promise<VersionsPart>;
  loadWords?(work: number, block: string, asked?: WordsAsked): Promise<WordsPart>;
  /// A page of what the work did, as the engine gives it. Absent from a source that gives none, whose reader says so.
  loadDid?(work: number, asked?: DidAsked): Promise<DidPart>;
  /// One run in full, as the engine gives it. Absent from a source that gives no runs, whose reader says so.
  loadRun?(work: number, run: number): Promise<RunPage>;
  loadRound(work: number, run: number, round: number): Promise<RoundPage>;
  loadTold(work: number, run: number, round: number): Promise<ToldPage>;
  loadDoing(work: number, run: number, round: number): Promise<DoingPage>;
  /// Follows what the round's agent does, from the round's start, as it comes; gives the way to stop following.
  followDoing(work: number, run: number, round: number, following: Following): () => void;
  /// Each file the work changed, and the diff of one of them.
  loadChanges(work: number): Promise<ChangesPage>;
  loadDiff(work: number, path: string): Promise<DiffPage>;
  /// A page of the record of the work's item, the latest entries made before the time asked for, as the engine gives it.
  /// Absent from a source that gives no record, whose reader says so.
  loadRecord?(work: number, asked?: RecordAsked): Promise<RecordPart>;
  /// What the work used, as the engine works it out, with a page of its sessions. Absent from a source that gives no
  /// usage, whose reader says so.
  loadUsage?(work: number, asked?: UsageAsked): Promise<UsagePage>;
  loadSystem(work: number, line: string, session: number): Promise<SystemPage>;
  loadHalt(work: number, call: number): Promise<HaltPage>;
  /// What the owner does to a work: words said answer with the cell the engine gave them to, every other act with
  /// nothing.
  act(work: number, what: Act): Promise<Said | null>;
  /// A page of the item's talk between the owner and the architect; and what is said in it, which answers with the
  /// number it was given there.
  loadTalk(item: number, asked?: TalkAsked): Promise<TalkPage>;
  sayInTalk(item: number, said: NewTalkMessage): Promise<TalkAdded | null>;
  /// How the engine stands as a whole, and the works paused together; a source that has no engine has neither.
  loadEngine?(): Promise<Engine>;
  actOnEngine?(what: EngineAct): Promise<null>;
  /// Tells `onChanged` each time something happened, and `onOpened` each time the stream of changes opens again after
  /// it was lost, when changes may have been missed; gives the way to stop.
  changes(onChanged: (changed: Changed) => void, onOpened: () => void): () => void;
}

/// The interface: its routes, and its stream of changes.
export const INTERFACE: Source = {
  loadCopies: api.loadCopies,
  loadItems: api.loadItems,
  loadProjects: api.loadProjects,
  loadWork: api.loadWork,
  loadSteps: api.loadSteps,
  loadVersion: api.loadVersion,
  loadVersions: api.loadVersions,
  loadWords: api.loadWords,
  loadDid: api.loadDid,
  loadRun: api.loadRun,
  loadRound: api.loadRound,
  loadTold: api.loadTold,
  loadDoing: api.loadDoing,
  followDoing: api.followDoing,
  loadChanges: api.loadChanges,
  loadDiff: api.loadDiff,
  loadRecord: api.loadRecord,
  loadUsage: api.loadUsage,
  loadSystem: api.loadSystem,
  loadHalt: api.loadHalt,
  act: api.act,
  loadTalk: api.loadTalk,
  sayInTalk: api.sayInTalk,
  loadEngine: api.loadEngine,
  actOnEngine: api.actOnEngine,
  changes(onChanged, onOpened) {
    return listenShared((heard) => (heard === 'everything' ? onOpened() : onChanged(heard)));
  },
};

/// The console's made-up items with its project of every state a work can stand in (console/fixtures.ts), made once,
/// when first asked for.
let statesMade: Promise<ConsoleSource> | null = null;

function statesSource(): Promise<ConsoleSource> {
  if (statesMade === null) {
    statesMade = import('../console/fixtures').then((f) => f.fixtureSource(Date.now(), 1, true));
  }
  return statesMade;
}

/// The items of the console's made-up project of every state a work can stand in.
async function stateItems(): Promise<Item[]> {
  const [source, f] = await Promise.all([statesSource(), import('../console/fixtures')]);
  return (await source.items.loadItems()).items.filter((i) => i.project === f.STATES_PROJECT);
}

/// The fixtures, of as many projects as the address asks for (`projectsAsked`) or else of their own number of them,
/// loaded only when asked for, so that the page as built for the interface does not carry them; with `states`, the
/// console's made-up project of every state a work can stand in as well (`?fixtures&states`), whose works and talks are
/// read from the console's made-up items. What the owner does to a fixture, and says in an item's talk, is only
/// logged, and no stream of changes is opened.
export const fixturesOf = (projects: number | null, states = false): Source => {
  const made: Source = fixturesWithout(projects, states);
  // The versions of a block of a made-up work, in the order written.
  const versionsOf = async (work: number, block: string) =>
    // default: a block the made-up work does not hold has no version.
    (await made.loadWork(work)).blocks.find((b) => b.name === block)?.versions ?? [];
  return {
    ...made,
    // A made-up work is told whole, and given a part at a time as the engine gives it.
    loadWork: async (work) => latestPartOf(await made.loadWork(work)),
    loadSteps: async (work, before) => partOf(await made.loadWork(work), before),
    loadRun: async (work, run) => runPageOf(await made.loadWork(work), run),
    loadVersions: async (work, block, before, count) => versionsPartOf(await versionsOf(work, block), before, count),
    loadWords: async (work, block, asked) => {
      const versions = await versionsOf(work, block);
      const contents = new Map(
        await Promise.all(
          versions.filter(isMessage).map(async (v) => [v.number, (await made.loadVersion(work, block, v.number)).content] as const),
        ),
      );
      // default: a version the made-up work holds no content of holds nothing.
      return wordsPartOf(versions, (n) => contents.get(n) ?? '', asked);
    },
    loadUsage: async (work, asked) => (await import('./used')).usagePageOf(await made.loadWork(work), Date.now(), asked),
  };
};

/// The made-up source but for its pages, which `fixturesOf` works out of it.
const fixturesWithout = (projects: number | null, states: boolean): Source => ({
  loadCopies: async () => (await import('./fixtures')).fixtureCopies(),
  loadItems: async () => {
    // default: `projects` is the optional number of made-up projects, handed on, and the fixtures have their own.
    const made = (await import('./fixtures')).fixtureItems(projects ?? undefined);
    return states ? { ...made, items: [...made.items, ...(await stateItems())] } : made;
  },
  // default: `projects` is the optional number of made-up projects, handed on, and the fixtures have their own.
  loadProjects: async () => (await import('./fixtures')).fixtureProjects(projects ?? undefined),
  loadWork: async (work) => {
    if (states && (await stateItems()).some((i) => i.work.number === work)) {
      return (await statesSource()).loadWork(work);
    }
    // default: `projects` is the optional number of made-up projects, handed on, and the fixtures have their own.
    return (await import('./fixtures')).fixtureWork(work, projects ?? undefined);
  },
  loadVersion: async (work, block, number) => (await import('./fixtures')).fixtureVersion(work, block, number),
  loadRound: async (work, run, round) => (await import('./fixtures')).fixtureRound(work, run, round),
  loadTold: async (work, run, round) => (await import('./fixtures')).fixtureTold(work, run, round),
  loadDoing: async (work, run, round) => (await import('./fixtures')).fixtureDoing(work, run, round),
  // What the round did is told at once, and no more comes: the fixtures stand still.
  followDoing: (work, run, round, following) => {
    let stopped = false;
    void import('./fixtures').then((f) => {
      if (stopped) return;
      try {
        f.fixtureDoing(work, run, round).doing.forEach((d) => following.done(d));
      } catch (e) { // default: a failure of the made-up doing is handed to `following.failed`
        following.failed(message(e));
      }
    });
    return () => {
      stopped = true;
    };
  },
  loadChanges: (work) => Promise.reject(new Error(SOURCE_WORDS.madeUpChangedNoFiles(workName(work)))),
  loadDiff: (work) => Promise.reject(new Error(SOURCE_WORDS.madeUpChangedNoFiles(workName(work)))),
  loadRecord: async (work, asked) => {
    const item = states ? (await stateItems()).find((i) => i.work.number === work) : undefined;
    if (item !== undefined) {
      const { recordPartOf } = await import('./record');
      // The made-up items of every state hold no change since they were added.
      const history = { first: { title: item.title, level: item.level, dependsOn: item.dependsOn }, changes: [] };
      return recordPartOf({ added: item.added, history }, (await (await statesSource()).loadWork(work)).steps, asked);
    }
    // default: `projects` is the optional number of made-up projects, handed on, and the fixtures have their own.
    return (await import('./fixtures')).fixtureRecord(work, projects ?? undefined, asked);
  },
  loadSystem: async (work, line, session) => (await import('./fixtures')).fixtureSystem(work, line, session),
  loadHalt: async (work, call) => (await import('./fixtures')).fixtureHalt(work, call),
  act: async (work, what) => {
    console.info(`works/${work}/acts`, what);
    return null;
  },
  loadTalk: async (item, asked) => {
    if (states && (await stateItems()).some((i) => i.number === item)) {
      return (await statesSource()).loadTalk(item, asked);
    }
    // default: `projects` is the optional number of made-up projects, handed on, and the fixtures have their own.
    return (await import('./fixtures')).fixtureTalk(item, projects ?? undefined, asked);
  },
  // What is said is only logged, as an act is, and given the number after the last one read, which no read holds.
  sayInTalk: async (item, said) => {
    console.info(`items/${item}/talk`, said);
    return { n: said.after + 1 };
  },
  changes: () => () => undefined,
});

/// The fixtures, of their own number of projects.
export const FIXTURES: Source = fixturesOf(null);

/// What the item's window reads a work's contents through, each read once.
export interface Reader {
  /// One run in full; read anew each time, as a run still open has more to come.
  run(run: number): Promise<RunPage>;
  /// The content of the block's version of this number.
  version(block: string, number: number): Promise<string>;
  /// A page of the block's versions that hold something, those numbered below `before`, ten or `count`; read anew each
  /// time, as later versions come.
  versions(block: string, before: number, count?: number): Promise<VersionsPart>;
  /// A page of what the work did; read anew each time, as runs still open do more.
  did(asked?: DidAsked): Promise<DidPart>;
  /// A round in full; kept once read only where the round had ended, since one under way has more to come.
  round(run: number, number: number, ended: boolean): Promise<RoundPage>;
  /// What a round was told and returned, as its carrier kept them; kept once read only where the round had ended.
  told(run: number, number: number, ended: boolean): Promise<ToldPage>;
  halt(halt: number): Promise<string | null>;
  /// The system prompt the line's session of this number, the line's first being none, began with; kept once read.
  system(line: string, session: number): Promise<string>;
  /// What the agent of a round that ended did, from its start, every try in order; kept once read.
  doing(run: number, number: number): Promise<Done[]>;
  /// Follows what the agent of a round does, from its start, as it comes; gives the way to stop following.
  follow(run: number, number: number, following: Following): () => void;
  /// Each file the work changed, and the diff of one of them; read anew each time, as the work's head moves.
  changes(): Promise<ChangesPage>;
  diff(path: string): Promise<DiffPage>;
}

/// The reads of a work's contents, each made once: a version, an ended round, what it was told and returned and what
/// its agent did, and a call's result do not change once there. A round under way is read again each time, since it
/// has more to come, and what its agent does is followed as it comes.
export function readerOf(source: Source, work: number): Reader {
  const once = new Map<string, Promise<unknown>>();
  const cached = <T,>(key: string, load: () => Promise<T>): Promise<T> => {
    let p = once.get(key) as Promise<T> | undefined;
    if (!p) {
      p = load();
      once.set(key, p);
      // default: the entry is forgotten so that the next ask reads again, and the failed read itself reaches the
      // caller.
      p.catch(() => once.delete(key));
    }
    return p;
  };
  return {
    run: (run) =>
      source.loadRun === undefined
        ? Promise.reject(new Error(SOURCE_WORDS.noRuns))
        : source.loadRun(work, run),
    version: (block, number) =>
      cached(`v:${block}/${number}`, async () => (await source.loadVersion(work, block, number)).content),
    versions: (block, before, count) =>
      source.loadVersions === undefined
        ? Promise.reject(new Error(SOURCE_WORDS.noVersionPages))
        : source.loadVersions(work, block, before, count),
    did: (asked) =>
      source.loadDid === undefined
        ? Promise.reject(new Error(SOURCE_WORDS.noDidPages))
        : source.loadDid(work, asked),
    round: (run, number, ended) =>
      ended
        ? cached<RoundPage>(`r:${run}/${number}`, () => source.loadRound(work, run, number))
        : source.loadRound(work, run, number),
    told: (run, number, ended) =>
      ended
        ? cached<ToldPage>(`t:${run}/${number}`, () => source.loadTold(work, run, number))
        : source.loadTold(work, run, number),
    halt: (halt) => cached(`c:${halt}`, async () => (await source.loadHalt(work, halt)).result),
    system: (line, session) =>
      cached(`s:${line}/${session}`, async () => (await source.loadSystem(work, line, session)).text),
    doing: (run, number) =>
      cached(`d:${run}/${number}`, async () => (await source.loadDoing(work, run, number)).doing),
    follow: (run, number, following) => source.followDoing(work, run, number, following),
    changes: () => source.loadChanges(work),
    diff: (path) => source.loadDiff(work, path),
  };
}

/// The source the page's address names.
export function sourceOf(search: string): Source {
  if (!usesFixtures(search)) return INTERFACE;
  return fixturesOf(projectsAsked(search), new URLSearchParams(search).has('states'));
}

export const SourceContext = createContext<Source>(
  typeof window === 'undefined' ? INTERFACE : sourceOf(window.location.search),
);

export function useSource(): Source {
  return useContext(SourceContext);
}

/// Whether a change says only that what the calls of an agent's round under way have come to changed: it names no work
/// and sets no other flag, since no record of a work holds it, and only a part that shows it has anything to read.
export function onlyGoing(changed: Changed): boolean {
  return (
    changed.going === true &&
    changed.works.length === 0 &&
    !changed.items &&
    !changed.copies &&
    !changed.accounts &&
    !changed.observations &&
    changed.nightly !== true &&
    changed.main !== true
  );
}

/// Calls `onChanged` each time the source says something happened, and `onOpened` each time its stream opens, for as
/// long as the part that asks is shown. A change that says only what the rounds under way have come to is not told to
/// it ([`useGoings`] is told): it comes with every call of every round, and a part that reads the engine, the items or
/// a work again for each would read for nothing. While the page is hidden nothing is told, and `onOpened` is called
/// once when it is seen again, for what was not told.
export function useChanges(onChanged: (changed: Changed) => void, onOpened: () => void) {
  const source = useSource();
  const latest = useRef({ onChanged, onOpened });
  useEffect(() => {
    latest.current = { onChanged, onOpened };
  });
  useEffect(
    () =>
      source.changes(
        (c) => {
          if (!onlyGoing(c) && pageSeen()) latest.current.onChanged(c);
        },
        () => {
          if (pageSeen()) latest.current.onOpened();
        },
      ),
    [source],
  );
  useEffect(
    () =>
      watchSeen((seen) => {
        if (seen) latest.current.onOpened();
      }),
    [],
  );
}

/// Calls `onGoing` each time the source says what the calls of the rounds under way have come to changed, and each
/// time its stream opens, while `shown` and the page is seen: a part that is hidden, or on a page that is, is told
/// nothing, and is told once it is shown and seen again by reading when it is.
export function useGoings(onGoing: () => void, shown: boolean) {
  const source = useSource();
  const seen = usePageSeen();
  const on = shown && seen;
  const latest = useRef(onGoing);
  useEffect(() => {
    latest.current = onGoing;
  });
  // Shown again after being hidden, a part reads once for what it was not told.
  const was = useRef(on);
  useEffect(() => {
    if (on && !was.current) latest.current();
    was.current = on;
  }, [on]);
  useEffect(() => {
    if (!on) return undefined;
    return source.changes(
      (c) => {
        if (c.going === true) latest.current();
      },
      () => latest.current(),
    );
  }, [source, on]);
}

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

/// A read that runs at most once at a time: asked for while it is under way, it runs once more after it, however many
/// times it was asked for meanwhile; and once stopped, it runs no more, the read under way left to end.
export interface OneAtATime {
  ask: () => void;
  stop: () => void;
}

/// Runs `read` at most once at a time ([`OneAtATime`]). `read` says itself what came of it: what it gives is not read.
export function oneAtATime(read: () => Promise<unknown>): OneAtATime {
  let going = false;
  let again = false;
  let stopped = false;
  const ask = () => {
    if (stopped) return;
    if (going) {
      again = true;
      return;
    }
    going = true;
    const done = () => {
      going = false;
      if (again && !stopped) {
        again = false;
        ask();
      }
    };
    // default: `read` says itself what came of it, and what it gives is not read, as the comment above says.
    read().then(done, done);
  };
  return {
    ask,
    stop: () => {
      stopped = true;
    },
  };
}

/// The reads of one load, at most one at a time.
interface Flight<T> {
  load: () => Promise<T>;
  reads: OneAtATime;
}

/// What a view shows, read at once and again on `read`. A read that fails keeps what was shown and says why. One read
/// is under way at a time: a read asked for meanwhile is made once, after it, however many were asked; and once the
/// view reads something else (another `load`), what comes of the reads before is dropped, so that the view never goes
/// back to an older state. `keepPrevious` is false where a new load asks for a different selection of the data.
export function useReading<T>(load: () => Promise<T>, keepPrevious = true): { value: T | null; failed: string | null; read: () => void } {
  const [state, setState] = useState<{ load: (() => Promise<T>) | null; value: T | null; failed: string | null }>(
    { load: null, value: null, failed: null },
  );
  const flight = useRef<Flight<T> | null>(null);
  const read = useCallback(() => {
    if (flight.current === null || flight.current.load !== load) {
      flight.current?.reads.stop();
      const mine: Flight<T> = {
        load,
        reads: oneAtATime(() =>
          // default: a failed read is kept as `failed` in the state and drawn.
          load().then(
            (value) => {
              if (flight.current === mine) setState({ load, value, failed: null });
            },
            (e: unknown) => {
              if (flight.current === mine) setState((s) => ({
                load,
                value: keepPrevious || s.load === load ? s.value : null,
                failed: message(e),
              }));
            },
          ),
        ),
      };
      flight.current = mine;
    }
    flight.current.reads.ask();
  }, [load, keepPrevious]);
  useEffect(read, [read]);
  return keepPrevious || state.load === load ? { value: state.value, failed: state.failed, read }
    : { value: null, failed: null, read };
}

/// The parts before a work's latest part the owner asked for, of the work they were read of, each by the place it was
/// read before, the part right before the latest first.
interface Held {
  work: number;
  parts: { before: number; part: StepsPart }[];
}

/// What the history chart's row of earlier runs says and does: how many runs came before the parts read that the page
/// does not draw; whether the part before them is being read, or why it could not be; and the read of it, none where
/// the source reads no parts.
export interface EarlierRuns {
  runs: number;
  reading: boolean;
  failed: string | null;
  read: (() => void) | null;
}

/// A work's page as the parts of its history read make it (`history-parts.ts`): its latest part, read at once and
/// again on `read`, as `useReading` reads; and the parts before it the owner asked for at the row of earlier runs
/// (`more`), each read again once a run it held open has ended, joined with it, with no gap between them: as the latest
/// part moves on, the part right before it is read where it reaches the parts held, and they are dropped where it does
/// not. `more` is none while nothing comes before the parts read. The parts asked for are dropped where another work is
/// read.
export function useWorkParts(work: number): {
  value: WorkPage | null;
  failed: string | null;
  read: () => void;
  more: EarlierRuns | null;
} {
  const source = useSource();
  const load = useCallback(() => source.loadWork(work), [source, work]);
  const latest = useReading(load);
  const [held, setHeld] = useState<Held>({ work, parts: [] });
  const [asked, setAsked] = useState<{ work: number; reading: boolean; failed: string | null }>({
    work,
    reading: false,
    failed: null,
  });
  const parts = held.work === work ? held.parts : NO_PARTS;
  const page = useMemo(
    () => (latest.value === null ? null : joinParts(latest.value, parts.map((p) => p.part))),
    [latest.value, parts],
  );
  // The work the view reads now, which a part read of another is dropped by.
  const reading = useRef(work);
  useEffect(() => {
    reading.current = work;
  }, [work]);
  // The part read before a place, put in its place among those held: after the others, or in place of the one read
  // before the same place again; dropped where the view reads another work meanwhile.
  const take = useCallback(
    (before: number, part: StepsPart) => {
      if (reading.current !== work) return;
      setHeld((h) => {
        const kept = h.work === work ? h.parts : [];
        const at = kept.findIndex((p) => p.before === before);
        const parts = at < 0 ? [...kept, { before, part }] : kept.map((p, i) => (i === at ? { before, part } : p));
        return { work, parts };
      });
    },
    [work],
  );
  const loadSteps = source.loadSteps;
  // default: a page with nothing before its parts has no place to read before.
  const before = page?.earlier?.before ?? null;
  const readMore = useCallback(() => {
    if (loadSteps === undefined || before === null) return;
    setAsked({ work, reading: true, failed: null });
    // default: a part that could not be read is said in the row of earlier runs, which reads it again at a press.
    loadSteps(work, before).then(
      (part) => {
        take(before, part);
        setAsked({ work, reading: false, failed: null });
      },
      (e: unknown) => setAsked({ work, reading: false, failed: message(e) }),
    );
  }, [loadSteps, work, before, take]);
  // As the work goes on, its latest part moves on, and leaves a gap above the parts held: the part right before the
  // latest is read, and put above them where it reaches them; where it does not, more ran meanwhile than a part holds,
  // and the parts held are dropped, the owner reading them again at a press.
  useEffect(() => {
    if (latest.value === null || loadSteps === undefined || parts.length === 0) return;
    // default: a latest part nothing comes before holds every step, and leaves no gap.
    const from = latest.value.earlier?.before ?? null;
    const top = parts[0].before;
    if (from === null || from <= top) return;
    // default: a part that cannot be read keeps the parts held as they were; the next change tries again.
    loadSteps(work, from).then((part) => {
      if (reading.current !== work) return;
      const reaches = part.earlier === null || part.earlier.before <= top;
      setHeld((h) => {
        if (h.work !== work) return h;
        const kept = h.parts.filter((p) => p.before !== from);
        return { work, parts: reaches ? [{ before: from, part }, ...kept] : [] };
      });
    }, () => undefined);
  }, [latest.value, parts, loadSteps, work]);
  // A part that held a run still open as it was read, which has ended since, is read again.
  useEffect(() => {
    if (latest.value === null || loadSteps === undefined) return;
    for (const i of staleParts(latest.value, parts.map((p) => p.part))) {
      const again = parts[i].before;
      // default: a part that cannot be read again keeps what it was read as; the next change tries again.
      loadSteps(work, again).then((part) => take(again, part), () => undefined);
    }
  }, [latest.value, parts, loadSteps, work, take]);
  const runs = page === null ? 0 : earlierRuns(page);
  const state = asked.work === work ? asked : { reading: false, failed: null };
  const more: EarlierRuns | null =
    runs === 0 ? null : { runs, reading: state.reading, failed: state.failed, read: loadSteps === undefined ? null : readMore };
  return { value: page, failed: latest.failed, read: latest.read, more };
}

/// No part asked for, the same list each time, so that what is worked out from it is not worked out again.
const NO_PARTS: Held['parts'] = [];

/// No change the stream tells of is a change of the projects.
const noChange = () => undefined;

/// No project read, the same list each time, so that what is worked out from it is not worked out again.
const NO_NAMES: string[] = [];

/// The projects the installation names, in order of their names, for a list grouped by project: read at once and again
/// whenever the stream of changes opens again; none while they are not read, or where they cannot be, when the list
/// has only the projects its rows name, and `failed` says why they could not be, for the list to say so.
export function useProjects(): { names: string[]; failed: string | null } {
  const source = useSource();
  const load = useCallback(() => source.loadProjects(), [source]);
  const names = useReading(load);
  useChanges(noChange, names.read);
  // default: projects not read yet, or that cannot be, are none, and `failed` says why.
  return { names: names.value?.names ?? NO_NAMES, failed: names.failed };
}

/// Where the items are read from, and what says when to read them again. A source of the works page is one; the
/// console's source names the one it reads its items from (console/source.ts).
export type ItemsFeed = Pick<Source, 'loadItems' | 'changes'>;

/// The items as read for every part that shows them, and the parts to tell when they are read again.
interface ItemsStore {
  state: { value: Items | null; failed: string | null };
  shown: Set<() => void>;
  reads: OneAtATime;
  stop: (() => void) | null;
  /// Where the engine's items stood at the last read that ended well, handed back as `since` at the next; none where
  /// the source gave none.
  cursor: string | null;
  /// The open item window whose time bar should be refreshed.
  bar: { item: number } | null;
  /// How long to wait before reading its bar again, as the last read said.
  again: number | null;
  /// The wait for that, while one is set.
  timer: ReturnType<typeof setTimeout> | null;
}

const itemsStores = new WeakMap<ItemsFeed, ItemsStore>();

function itemsStore(feed: ItemsFeed): ItemsStore {
  let store = itemsStores.get(feed);
  if (store === undefined) {
    const made: ItemsStore = {
      state: { value: null, failed: null },
      shown: new Set(),
      reads: oneAtATime(() => readItems(feed, made)),
      stop: null,
      cursor: null,
      bar: null,
      again: null,
      timer: null,
    };
    store = made;
    itemsStores.set(feed, store);
  }
  return store;
}

/// The items read anew, each that is as it was kept as the object it was, and the list kept whole where none changed:
/// what draws an item that did not change is not drawn again.
export function keptSame(before: Items, now: Items): Items {
  const was = new Map(before.items.map((item) => [item.number, item]));
  let changed = before.items.length !== now.items.length;
  const items = now.items.map((item, i) => {
    const old = was.get(item.number);
    if (old !== undefined && (old === item || JSON.stringify(old) === JSON.stringify(item))) {
      if (before.items[i] !== old) changed = true;
      return old;
    }
    changed = true;
    return item;
  });
  // default: `outage` is an optional wire field, compared only to find out whether it changed.
  const outage = JSON.stringify(before.outage ?? null) === JSON.stringify(now.outage ?? null) ? before.outage : now.outage;
  // default: `waits` is an optional wire field, compared only to find out whether it changed.
  const waits = JSON.stringify(before.waits ?? null) === JSON.stringify(now.waits ?? null) ? before.waits : now.waits;
  // default: `runouts` is an optional wire field, compared only to find out whether it changed.
  const sameRunouts = JSON.stringify(before.runouts ?? null) === JSON.stringify(now.runouts ?? null);
  const runouts = sameRunouts ? before.runouts : now.runouts;
  if (!changed && outage === before.outage && waits === before.waits && runouts === before.runouts) return before;
  return { ...now, items, outage, waits, runouts };
}

/// The items the page holds once `read` came after `before`: all of them where `read` says it is the whole list, or
/// says nothing of it as a source of made-up items does, else each item it gives in the place of the one of its number
/// (a new one after the others), every other as the object it was.
export function mergedItems(before: Items | null, read: ItemsRead): Items {
  const given: Items = {
    items: read.items,
    ...(read.outage === undefined ? {} : { outage: read.outage }),
    ...(read.waits === undefined ? {} : { waits: read.waits }),
    ...(read.runouts === undefined ? {} : { runouts: read.runouts }),
  };
  if (before === null) return given;
  if (read.full !== false) return keptSame(before, given);
  const changed = new Map(read.items.map((item) => [item.number, item]));
  const had = new Set(before.items.map((item) => item.number));
  const items = [
    // default: an item the read does not give again stays as it was.
    ...before.items.map((item) => changed.get(item.number) ?? item),
    ...read.items.filter((item) => !had.has(item.number)),
  ];
  return keptSame(before, { ...given, items });
}

/// Sets the wait while the owner can see a time bar and the engine said it changes with the clock.
function arm(store: ItemsStore) {
  if (store.timer !== null) clearTimeout(store.timer);
  store.timer = null;
  if (store.bar === null || store.again === null || store.shown.size === 0 || !pageSeen()) return;
  store.timer = setTimeout(() => {
    store.timer = null;
    store.reads.ask();
  }, store.again);
}

/// Reads the items for every part that shows them, and tells each what came of it. The store's reads run it at most
/// once at a time.
function readItems(feed: ItemsFeed, store: ItemsStore): Promise<void> {
  const set = (state: ItemsStore['state']) => {
    store.state = state;
    [...store.shown].forEach((tell) => tell());
    arm(store);
  };
  const bar = pageSeen() ? store.bar : null;
  // default: no cursor reads every item, and a failed read keeps the items shown and says why in `failed`.
  return feed.loadItems(store.cursor ?? undefined, bar?.item).then(
    (fresh) => {
      // default: `cursor` is an optional wire field: none when absent.
      store.cursor = fresh.cursor ?? null;
      // default: `againAfterMs` is an optional wire field: none when absent.
      if (bar === store.bar) store.again = fresh.againAfterMs ?? null;
      set({ value: mergedItems(store.state.value, fresh), failed: null });
    },
    (e: unknown) => set({ value: store.state.value, failed: message(e) }),
  );
}

/// The engine's state as read for every part that shows it, and the parts to tell when it is read again.
interface EngineStore {
  state: { value: Engine | null; failed: string | null };
  shown: Set<() => void>;
  reads: OneAtATime;
  stop: (() => void) | null;
}

const engineStores = new WeakMap<Source, EngineStore>();

function engineStore(source: Source): EngineStore {
  let store = engineStores.get(source);
  if (store === undefined) {
    const made: EngineStore = {
      state: { value: null, failed: null },
      shown: new Set(),
      reads: oneAtATime(() => readEngine(source, made)),
      stop: null,
    };
    store = made;
    engineStores.set(source, store);
  }
  return store;
}

/// Reads the engine's state for every part that shows it, and tells each what came of it. A read that fails keeps the
/// state shown and says why. The store's reads run it at most once at a time.
function readEngine(source: Source, store: EngineStore): Promise<void> {
  if (source.loadEngine === undefined) return Promise.resolve();
  const set = (state: EngineStore['state']) => {
    store.state = state;
    [...store.shown].forEach((tell) => tell());
  };
  // default: a read that fails keeps the state shown and says why in `failed`, so that no part takes it for no engine.
  return source.loadEngine().then(
    (value) => set({ value, failed: null }),
    (e: unknown) => set({ value: store.state.value, failed: message(e) }),
  );
}

/// The engine's state, read once for every part of the page that shows it: at once, then each time something happened
/// that the page is seen for, each time the stream of changes opens again and once when the page is seen again, and on
/// `read`. None while it is not read, or where the source has no engine; `failed` says why a read failed.
export function useEngine(): { value: Engine | null; failed: string | null; read: () => void } {
  const source = useSource();
  const store = engineStore(source);
  const subscribe = useCallback(
    (tell: () => void) => {
      store.shown.add(tell);
      if (store.shown.size === 1) {
        const stopChanges = source.changes(
          (changed) => {
            if (!onlyGoing(changed) && pageSeen()) store.reads.ask();
          },
          () => {
            if (pageSeen()) store.reads.ask();
          },
        );
        const stopSeen = watchSeen((seen) => {
          if (seen) store.reads.ask();
        });
        store.stop = () => {
          stopChanges();
          stopSeen();
        };
        store.reads.ask();
      }
      return () => {
        store.shown.delete(tell);
        if (store.shown.size === 0) {
          store.stop?.();
          store.stop = null;
        }
      };
    },
    [source, store],
  );
  const state = useSyncExternalStore(subscribe, () => store.state);
  const read = useCallback(() => store.reads.ask(), [store]);
  return { ...state, read };
}

/// The items of the page's source, read once for every part of the page that shows them ([`useItemsOf`]).
export function useItems() {
  return useItemsOf(useSource());
}

/// The items `feed` gives, read once for every part of the page that reads them from it: at once, then only what
/// changed since the last read, each time an item or a work changed and each time the stream of changes opens again,
/// and on `read`; also each time the engine's wait says (`arm`), and once when the page is seen again. A hidden page
/// still reads at each change, since the notifications of what waits on the owner are told from the items. A read that
/// fails keeps what was shown and says why.
export function useItemsOf(feed: ItemsFeed) {
  const store = itemsStore(feed);
  const subscribe = useCallback(
    (tell: () => void) => {
      store.shown.add(tell);
      if (store.shown.size === 1) {
        const stopChanges = feed.changes(
          (changed) => {
            if (changed.items || changed.works.length > 0) store.reads.ask();
          },
          () => store.reads.ask(),
        );
        const stopSeen = watchSeen((seen) => {
          if (seen) store.reads.ask();
          else arm(store);
        });
        store.stop = () => {
          stopChanges();
          stopSeen();
        };
        store.reads.ask();
      }
      return () => {
        store.shown.delete(tell);
        if (store.shown.size === 0) {
          store.stop?.();
          store.stop = null;
          arm(store);
        }
      };
    },
    [feed, store],
  );
  const state = useSyncExternalStore(subscribe, () => store.state);
  const read = useCallback(() => store.reads.ask(), [store]);
  const watchBar = useCallback((item: number) => {
    const bar = { item };
    store.bar = bar;
    store.again = null;
    arm(store);
    store.reads.ask();
    return () => {
      if (store.bar !== bar) return;
      store.bar = null;
      store.again = null;
      arm(store);
    };
  }, [store]);
  return { ...state, read, watchBar };
}
