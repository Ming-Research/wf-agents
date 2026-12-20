// The items as the console shows them: a tree by their dependencies, each item under the item whose dependency on it is
// its main one, at the top the items nothing depends on; under each other item that depends on it, after the items
// standing there, a shadow of it that points to its place, a done or a cancelled item as any other. The tree holds the
// items that stand as one of the kinds the owner ticks, the items the owner follows whatever the boxes say, and what
// stands over them. Each item with items under it folds them away, as the owner last chose or else where neither it nor
// any of them is open and none of them is followed, and counts them by how they stand, and apart the shadows among
// them, which fold with them. Each item carries its own state, its work while it
// goes on, whether the work has begun, and how many of the things its work waits for wait for the owner; and a work's
// age and what it has taken, as a card and the item's window say them. Pure, so that it is tested on its own.
//
// It reads the items as `works-api.ts` gives them, each with its main dependent as the engine's store keeps it.

import type { Actor, CellNow, Held, Item, Items, Lately, Now, Pauser, Region, StateOf, Summary, Wait } from '../works-api';
import { mocksShown } from '../mock-data';
import { aheadOf, waitsOf } from '../works/waiting';
import { NO_PROJECT_NAME, stateOf } from '../works/words';
import { itemOf } from './real';

/// What the item is to deliver: not yet, delivered, or given up.
export type ItemStanding = 'open' | 'done' | 'cancelled';

/// The kinds of item by how they stand, in the order the console lists them: every item is one of them.
export const STANDINGS: readonly ItemStanding[] = ['open', 'done', 'cancelled'];

/// The work going on on an item, as its node shows it: what it does now, how each cell of its flow stands, when it was
/// added, what it has taken, when something last happened to it, the level its cell runs at, and the lines it changed.
export type ShownWork = {
  number: number;
  now: Now;
  /// Which state it is in, as the engine works it out (`Summary.state`).
  state: StateOf;
  /// Who paused it, where it is paused: only a note to a cell is answered; a round under way goes on.
  paused: Pauser | null;
  /// Who paused it, where a person did and the engine kept who it was.
  pausedBy?: Actor | null;
  cells: CellNow[];
  /// What it waits on the owner for, as the engine's one list of it says.
  waits: Wait[];
  /// When its first round began; none before it has run a round, when the card has no row of it.
  from: number | null;
  /// Where its time went, in equal cells (`Summary.bar`); empty where the engine does not say.
  bar: string;
  /// How many of its returns were sent back.
  sentBack: number;
  usdMicros: number;
  last: number | null;
  /// The level its rounds run at, none where the engine gives none; how many levels above it the cell it stands at
  /// really runs, none counted as nought; the level that cell runs at; and what held it below what its line asks.
  level: string | null;
  raise: number;
  cellLevel: string | null;
  held: Held | null;
  /// The lines it added and removed, none where it changed none (`linesOf`).
  lines: Lines | null;
  /// Of a work whose flow never ends, as a project's architect's: what it spent over the last 24 hours, against what it
  /// usually spends in 24 hours (`Summary.lately`), which the project's root card writes. None of any other work.
  lately?: Lately | null;
};

/// The lines a work added and removed, and in how many files.
export type Lines = { added: number; removed: number; files: number };

/// How many items stand under an item, at every depth, by how they stand; and apart, how many shadows stand there,
/// each of an item that stands elsewhere and is counted where it stands.
export type Under = Record<ItemStanding, number> & { elsewhere: number };

/// Whether the items under an item are folded away, and how many stand there by how they stand.
export type Fold = { folded: boolean; under: Under };

/// The lines a work added and removed, as its summary counts them; none where it changed no line, or the engine has
/// nothing to tell.
export function linesOf(w: Pick<Summary, 'changed'>): Lines | null {
  const c = w.changed;
  return c == null || c.added + c.removed === 0 ? null : { added: c.added, removed: c.removed, files: c.files };
}

/// How long a work has gone on: how long the rounds of it that ended were under way in all, in milliseconds; and since
/// when one is under way now, none while none is, when the time stands still.
export type Went = { ms: number; since: number | null };

/// How long a work has gone on, as its summary says; none before it has run a round, and where the engine does not read
/// its rounds.
export const wentOf = (w: Summary): Went | null =>
  started(w) && w.unreadable !== true
    ? { ms: w.spent.workingMs, since: w.now.kind === 'round' ? w.now.since : null }
    : null;

export type Shown = {
  id: number;
  title: string;
  standing: ItemStanding;
  /// Of an item whose work has ended and which draws none of it, the lines that work added and removed; none where it
  /// changed none, or the card draws the work, whose own `lines` say them.
  endedLines?: Lines | null;
  /// How long its work has gone on, which its card writes; none of an item with no work of its own, of a work that has
  /// run no round, of one whose rounds the engine does not read, and of a work whose flow never ends, whose card writes
  /// its spend over the last 24 hours in its place.
  went?: Went | null;
  /// How many things its work waits on the owner for, as the engine's one list of it counts them.
  asks: number;
  /// How many questions put to the owner its work has standing that hold it at nothing yet, which the owner may answer
  /// ahead, as the engine counts them (`Summary.ahead`): none that `asks` counts.
  ahead: number;
  /// It is a deliverable: an item that says what is to be delivered and is made of the items under it, with no work
  /// of its own to show. Its flow says so (`deliver`); until the engine has that flow, the page's rule above does.
  deliver: boolean;
  /// How many messages of its conversation the owner has not read (`Summary.unreadMessages`). What is new in its card is
  /// shown nowhere on the card, and no count reads it.
  unread: number;
  /// Whether the owner follows it (`Summary.followed`), which its card marks by a star. Never a shadow, whose item's
  /// card is marked where it stands.
  followed: boolean;
  /// Whether it was put on hold itself (`Item.hold`, from its own number), which its card marks beside the star; not
  /// where it is on hold only with the items that depend on it. Never a shadow, whose item's card is marked where it
  /// stands.
  held: boolean;
  /// Whether its work is under way: it has begun, has not ended, and is not paused ([`underWay`]). Never of a shadow.
  underWay: boolean;
  /// A shadow of the item under an item that depends on it by a dependency that is not its main one: it points to the
  /// item's place, and carries none of its work, its questions or the items under it.
  shadow: boolean;
  /// How its work stands as the engine says, whether or not the card draws the work: what pointing at the card says
  /// (`stateSaid`). None for a shadow, and for an item with no work.
  stands: Pick<Summary, 'item' | 'state' | 'now' | 'cells' | 'waits' | 'pausedBy'> | null;
  /// Its work while it goes on, once it has run a round, or before that while it is stuck or waits for the owner, the
  /// card then of one row ([`drawn`]), and once it has merged, where it ran; else none, the card of one row.
  work: ShownWork | null;
  /// Every item under it, whether or not they are folded away.
  children: Shown[];
  /// Of an item with items or shadows under it: whether they are folded away, and how many stand there as the tree
  /// holds them. None for an item with nothing under it, and for a shadow.
  fold?: Fold | null;
};

/// Whether the owner has something to read of an item: a message of its conversation is unread. The one test of what the
/// map marks of an item, and of a folded item for what is under it; the card says only how many are unread.
export const hasUnread = (s: Pick<Shown, 'unread'>): boolean => s.unread > 0;

/// What an item's work makes of it.
export function standingOf(i: Item | undefined): ItemStanding {
  const now = i?.work.now;
  return now?.kind === 'merged' || now?.kind === 'completed' ? 'done' : now?.kind === 'cancelled' ? 'cancelled' : 'open';
}

/// How many things a work waits on the owner for.
export const asksOf = (w: Pick<Summary, 'waits'>): number => waitsOf(w).length;

/// Whether a work has begun: it has run a round, so that the engine says when its first round began. A cell can stand
/// done with no round of it, as the first cell of an item brought over from elsewhere does; that is no beginning.
export const started = (w: Summary): boolean => w.from != null;

/// Whether a work still goes on: not merged and not cancelled.
const live = (w: Summary) => w.now.kind !== 'merged' && w.now.kind !== 'completed' && w.now.kind !== 'cancelled';

/// Whether a work is under way: it has begun ([`started`]), has not ended, and is not paused.
export const underWay = (w: Summary): boolean =>
  started(w) && live(w) && w.paused === null && w.now.kind !== 'paused';

/// Whether a card draws the work, in the colours of how it stands: while it goes on, once it has begun, and before
/// that while it is stuck or waits for the owner, which a card says in red whether or not the work has run; and once it
/// has merged, where it ran. Its second row it draws only once the work has run a round (`ShownWork.from`); one paused
/// or waiting for other items before its first round draws no work, as an open item with none, and neither does one
/// cancelled.
const drawn = (w: Summary) => {
  if (!live(w)) return started(w) && (w.now.kind === 'merged' || w.now.kind === 'completed');
  const { tone } = stateOf(w);
  return started(w) || tone === 'owner' || tone === 'failed';
};

/// The name the console gives the project of an item added before items had projects.
export const NO_PROJECT = NO_PROJECT_NAME;

/// The project an item is of, as the console names it.
// default: an item with no project is of `NO_PROJECT`, the name the console gives them.
export const projectOf = (i: Item): string => i.project ?? NO_PROJECT;

/// Whether the owner follows an item, as the engine says: a followed item stands in the tree whatever the boxes say.
export const followedOf = (i: Item): boolean => itemOf(i).followed;

/// The items as the engine read them, with what the owner asked of following some of them that the engine does not say
/// yet: each item of `asked` followed or let go as asked, nothing new or unread in one let go. So the page draws a follow or an
/// unfollow at once, before the items are read again.
export function withFollows(data: Items, asked: ReadonlyMap<number, boolean>): Items {
  if (asked.size === 0) return data;
  return {
    ...data,
    items: data.items.map((i) => {
      const followed = asked.get(i.number);
      if (followed === undefined || followed === (i.work.followed === true)) return i;
      return {
        ...i,
        work: {
          ...i.work,
          followed,
          news: followed ? i.work.news : [],
          unreadMessages: followed ? i.work.unreadMessages : [],
        },
      };
    }),
  };
}

/// What the owner turned of the unread messages of one item from its window that the engine does not say yet: the unread
/// messages as the window says them (`now`), and as the engine said them when the owner turned the first (`base`).
export type UnreadAsked = { base: Region[]; now: Region[] };

/// The items as the engine read them, with what the owner marked read or unread from an item's window that the engine does
/// not say yet: the item's messages unread as the window says them, so that the tree draws a card's count as the window
/// does at once. It holds while the engine still says what it said when the owner turned the message; once it says
/// anything else, the engine's word holds again.
export function withUnread(data: Items, asked: ReadonlyMap<number, UnreadAsked>): Items {
  if (asked.size === 0) return data;
  return {
    ...data,
    items: data.items.map((i) => {
      const a = asked.get(i.number);
      if (a === undefined || !sameUnread(i.work.unreadMessages, a.base)) return i;
      return { ...i, work: { ...i.work, unreadMessages: a.now } };
    }),
  };
}

/// Whether the engine says these messages are unread, in whatever order: the same messages of an item's conversation.
export const sameUnread = (a: readonly Region[] | undefined, b: readonly Region[]): boolean => {
  const keys = (rs: readonly Region[]) =>
    rs.map((r) => (r.kind === 'reply' ? `reply:${r.block}:${r.at}` : r.kind === 'talk' ? `talk:${r.n}` : 'section')).sort();
  // default: `unreadMessages` is an optional wire field: none when absent.
  const [x, y] = [keys(a ?? []), keys(b)];
  return x.length === y.length && x.every((k, n) => k === y[n]);
};

/// The projects the installation names (`named`) and those the items are of, in the order the owner last put them in
/// (`kept`), and those not in it after them, by name, the items of no project last.
export function projectsIn(data: Items, kept: readonly string[], named: readonly string[] = []): string[] {
  const all = new Set([...named, ...data.items.map(projectOf)]);
  const known = kept.filter((p, k) => all.has(p) && kept.indexOf(p) === k);
  const rest = [...all]
    .filter((p) => !known.includes(p))
    .sort((a, b) => (a === NO_PROJECT ? 1 : 0) - (b === NO_PROJECT ? 1 : 0) || a.localeCompare(b));
  return [...known, ...rest];
}

/// Each item's main dependent, which it stands under in the tree: the item whose dependency on it the engine's store
/// keeps as its main one (`Item.mainDependent`), where that item is of its own project. An item whose main dependent is
/// of another project stands at the top of its own project's tree, and a shadow of it under each item that depends on
/// it.
function mainDependents(data: Items): Map<number, number> {
  const byId = new Map(data.items.map((i) => [i.number, i]));
  const main = new Map<number, number>();
  for (const i of data.items) {
    if (i.mainDependent === null) continue;
    const dependent = byId.get(i.mainDependent);
    if (dependent !== undefined && projectOf(dependent) === projectOf(i)) main.set(i.number, i.mainDependent);
  }
  return main;
}

/// What the search of the console finds for `query`, at most `most`, as the query stands while it is typed a digit at a
/// time: where it is a number, `65` or `#65`, the items whose number begins with it, the item of that very number first;
/// then every item whose title holds the query, in any case, by number. Every item counts, open, done or cancelled.
export function findItems(data: Items, query: string, most = 8): Item[] {
  const q = query.trim();
  if (q === '') return [];
  const found: Item[] = [];
  const taken = new Set<number>();
  const take = (item: Item) => {
    if (taken.has(item.number)) return;
    taken.add(item.number);
    found.push(item);
  };
  const byNumber = [...data.items].sort((a, b) => a.number - b.number);
  const typed = /^#?\d+$/.test(q) ? q.replace(/^#/, '') : null;
  if (typed !== null) {
    const begins = byNumber.filter((i) => String(i.number).startsWith(typed));
    for (const item of [...begins.filter((i) => String(i.number) === typed), ...begins]) take(item);
  }
  const words = q.toLocaleLowerCase();
  for (const item of byNumber) if (item.title.toLocaleLowerCase().includes(words)) take(item);
  return found.slice(0, most);
}

/// The tree of the items that stand as one of `shown` stands, the items the owner follows however they stand, and what
/// stands over them; each item the owner folded or unfolded in `folds` as he last chose, the others folded where neither
/// they nor anything under them is open and nothing under them is followed. Given `project`, the tree of that project's
/// items alone. The items under an item and the shadows beside it stand in its order of what it depends on, the first
/// to be done first (`Item.order`, decision the-order-is-each-items-order-of-what-it-depends-on); of an item an engine
/// too old to say its order gives, the items under it by number, then the shadows by number.
export function shownTree(
  data: Items,
  shown: ReadonlySet<ItemStanding> = new Set(['open']),
  folds: ReadonlyMap<number, boolean> = new Map(),
  project?: string,
): Shown[] {
  const byId = new Map(data.items.map((i) => [i.number, i]));
  const standing = (id: number): ItemStanding => standingOf(byId.get(id));
  const follows = new Set(data.items.filter(followedOf).map((i) => i.number));
  const main = mainDependents(data);
  const under = new Map<number, number[]>();
  const besides = new Map<number, number[]>();
  const above = new Set<number>();
  for (const i of data.items)
    for (const d of new Set(i.dependsOn)) {
      if (!byId.has(d) || d === i.number) continue;
      if (main.get(d) !== i.number) {
        // default: the first item beside another has none before it.
        besides.set(i.number, [...(besides.get(i.number) ?? []), d]);
        continue;
      }
      // default: the first item under another has none before it.
      under.set(i.number, [...(under.get(i.number) ?? []), d]);
      above.add(d);
    }
  // An item is kept when it or something under it stands as one of those shown, or is followed. An item met again on
  // its own way down, which only a cycle of dependencies does, is not gone down again.
  const kept = new Map<number, boolean>();
  const keep = (id: number): boolean => {
    const known = kept.get(id);
    if (known !== undefined) return known;
    const own = shown.has(standing(id)) || follows.has(id);
    kept.set(id, own);
    // default: an item with no items under it has none.
    const children = (under.get(id) ?? []).map(keep);
    const k = own || children.some((c) => c);
    kept.set(id, k);
    return k;
  };
  const making = new Set<number>();
  const make = (id: number): Shown => {
    const i = byId.get(id);
    const w = i?.work;
    making.add(id);
    const mock = i === undefined ? null : itemOf(i);
    // MOCK rule, until the engine says what kind an item is: an item with open items under it whose own work has not
    // begun is a deliverable, made of what is under it. It shows no state of its own: no row of its work.
    // With the mocks off the engine's own word decides alone: the item's flow, which delivers where it has no agent's
    // cell.
    const deliverable =
      mocksShown() &&
      w !== undefined &&
      !started(w) &&
      // default: an item with no items under it has none.
      (under.get(id) ?? []).some((c) => keep(c) && !making.has(c));
    // The place of each item it depends on in its order; none where the engine gives no order, every item then taking
    // the same place and so standing by its number.
    const placed = i?.order === undefined ? null : new Map(i.order.map((n, k) => [n, k]));
    // default: an item the order does not hold, or of an item with no order, stands after those it holds.
    const rank = (n: number): number => placed?.get(n) ?? Number.MAX_SAFE_INTEGER;
    const byPlace = (a: number, b: number) => rank(a) - rank(b) || a - b;
    // default: an item with no items under it has none.
    const children = [...(under.get(id) ?? [])]
      .filter((c) => keep(c) && !making.has(c))
      .sort(byPlace)
      .map(make);
    // default: an item with no shadows beside it has none.
    const shadows = [...(besides.get(id) ?? [])]
      .filter(keep)
      .sort(byPlace)
      .map(shadow);
    const shown: Shown = {
      id,
      // default: every id walked comes from `byId`, so its item is there; the empty title is for the type only.
      title: i?.title ?? '',
      standing: standing(id),
      asks: w === undefined ? 0 : asksOf(w),
      // Only a work that goes on has questions to answer.
      ahead: w === undefined ? 0 : aheadOf(w),
      deliver: deliverable || w?.delivers === true,
      // default: a work with no unread messages from the engine has none unread.
      unread: mock?.unread ?? 0,
      followed: follows.has(id),
      held: i?.hold?.from === id,
      underWay: w !== undefined && underWay(w),
      shadow: false,
      stands:
        w === undefined
          ? null
          : { item: w.item, state: w.state, now: w.now, cells: w.cells, waits: waitsOf(w), pausedBy: w.pausedBy },
      work:
        w !== undefined && drawn(w) && !deliverable && !w.delivers
          ? {
              number: w.number,
              now: w.now,
              state: w.state,
              paused: w.paused,
              pausedBy: w.pausedBy,
              cells: w.cells,
              waits: waitsOf(w),
              // default: `from` is an optional wire field: none when absent.
              from: w.from ?? null,
              // default: `bar` is an optional wire field: empty when absent.
              bar: w.bar ?? '',
              // default: `sentBack` is an optional wire field: 0 when absent.
              sentBack: w.sentBack ?? 0,
              usdMicros: w.spent.usdMicros,
              last: w.last,
              // default: `level` is an optional wire field: none when absent.
              level: w.level ?? null,
              // default: `raise` is an optional wire field: 0 when absent.
              raise: w.raise ?? 0,
              // default: `cellLevel` is an optional wire field: none when absent.
              cellLevel: w.cellLevel ?? null,
              // default: `held` is an optional wire field: none when absent.
              held: w.held ?? null,
              lines: linesOf(w),
              // default: `lately` is an optional wire field, given only of a work whose flow never ends: none when absent.
              lately: w.lately ?? null,
            }
          : null,
      endedLines: w !== undefined && !drawn(w) ? linesOf(w) : null,
      // A work whose flow never ends, which the engine gives a spend over the last 24 hours of, goes on for good: how long
      // it has gone on tells nothing, and its card writes that spend in its place.
      went: w !== undefined && !deliverable && !w.delivers && w.lately == null ? wentOf(w) : null,
      children: placed === null ? [...children, ...shadows] : [...children, ...shadows].sort((a, b) => byPlace(a.id, b.id)),
      fold:
        children.length + shadows.length === 0 ? null : foldOf(standing(id), children, shadows.length, folds.get(id)),
    };
    making.delete(id);
    return shown;
  };
  const shadow = (id: number): Shown => ({
    id,
    // default: every id walked comes from `byId`, so its item is there; the empty title is for the type only.
    title: byId.get(id)?.title ?? '',
    standing: standing(id),
    asks: 0,
    ahead: 0,
    deliver: false,
    unread: 0,
    followed: false,
    held: false,
    underWay: false,
    shadow: true,
    stands: null,
    work: null,
    children: [],
  });
  return data.items
    .filter((i) => !above.has(i.number) && keep(i.number) && (project === undefined || projectOf(i) === project))
    .sort((a, b) => a.number - b.number)
    .map((i) => make(i.number));
}

/// Why the tree of a project shows no item: the project has none; or it has some, every one of a kind whose box is not
/// ticked, `count` of them, the boxes `unticked` being those of the kinds they are of, in the order of [`STANDINGS`].
export type Empty = { kind: 'none' } | { kind: 'hidden'; count: number; unticked: ItemStanding[] };

/// Why the tree of `project` shows no item with the boxes `shown` ticked; none where it shows one, and where the items
/// it has stand in the trees of other projects, under the items those depend on, which the boxes do not hide.
export function emptyOf(data: Items, shown: ReadonlySet<ItemStanding>, project: string): Empty | null {
  if (shownTree(data, shown, new Map(), project).length > 0) return null;
  const own = data.items.filter((i) => projectOf(i) === project);
  if (own.length === 0) return { kind: 'none' };
  const hidden = own.filter((i) => !shown.has(standingOf(i)));
  const unticked = STANDINGS.filter((s) => hidden.some((i) => standingOf(i) === s));
  return hidden.length === 0 ? null : { kind: 'hidden', count: hidden.length, unticked };
}

/// The items of the tree `roots` in its order, each before the items under it, with how many stops each has: by default
/// each thing its red and its orange counts count, which n and N walk on the console; with `count` another count, as the
/// replies not read, which m and M walk. A shadow stands for an item placed elsewhere, and is left out.
export function walkOrder(
  roots: Shown[],
  count: (s: Shown) => number = (s) => s.asks + s.ahead,
): { id: number; stops: number }[] {
  const order: { id: number; stops: number }[] = [];
  const go = (s: Shown) => {
    if (s.shadow) return;
    order.push({ id: s.id, stops: count(s) });
    s.children.forEach(go);
  };
  roots.forEach(go);
  return order;
}

/// The items of the tree `roots` that have a fold, which `O` unfolds.
export function foldable(roots: Shown[]): number[] {
  const ids: number[] = [];
  const go = (s: Shown) => {
    if (s.fold != null) ids.push(s.id);
    s.children.forEach(go);
  };
  roots.forEach(go);
  return ids;
}

/// The items of the tree `roots` that `o` folds: each with a fold under which no item, at any depth, has its work under
/// way or is followed, at every level, so that unfolding one shows the next level folded. Whether the item's own work is
/// under way, or the item itself followed, does not count: folding it hides only what is under it. A shadow's item stands
/// elsewhere, and is shown there, so a shadow counts for nothing.
export function quietFolds(roots: Shown[]): number[] {
  const ids: number[] = [];
  // Whether `s` or an item under it has its work under way or is followed.
  const busy = (s: Shown): boolean => {
    if (s.shadow) return false;
    const under = s.children.map(busy).some((b) => b);
    if (s.fold != null && !under) ids.push(s.id);
    return s.underWay || s.followed || under;
  };
  roots.forEach(busy);
  return ids;
}

/// Whether an item under `s`, at any depth, is followed; a shadow's item stands elsewhere, and is not under it.
const followedUnder = (s: Shown): boolean => s.children.some((c) => !c.shadow && (c.followed || followedUnder(c)));

/// The fold of an item that stands as `own` stands, with `children` standing under it and `shadows` shadows beside
/// them: how many items stand under it by how they stand, at every depth, and how many shadows; folded as the owner
/// last chose (`chosen`), or else where neither it nor any item under it is open and no item under it is followed, so
/// that what still has open work in it shows how far it has come, and what the owner follows shows how it ended. A
/// shadow's item, which stands elsewhere, does not count for that.
function foldOf(own: ItemStanding, children: Shown[], shadows: number, chosen: boolean | undefined): Fold {
  const under: Under = { open: 0, done: 0, cancelled: 0, elsewhere: shadows };
  for (const c of children) {
    under[c.standing] += 1;
    // default: a child with no fold has nothing under it.
    for (const s of STANDINGS) under[s] += c.fold?.under[s] ?? 0;
    // default: a child with no fold has nothing under it.
    under.elsewhere += c.fold?.under.elsewhere ?? 0;
  }
  const followed = children.some((c) => c.followed || followedUnder(c));
  // default: an item the owner has not folded or opened is folded by what stands under it.
  return { folded: chosen ?? (own !== 'open' && under.open === 0 && !followed), under };
}

/// How long a work has gone on, as a short label and the tone of its age: under half an hour, under an hour, or an
/// hour and more, however much more.
export function age(ms: number): {
  label: string;
  tone: 'success' | 'attention' | 'danger';
} {
  const minutes = ms / 60000;
  if (minutes < 60)
    return {
      label: `${Math.max(1, Math.round(minutes))}m`,
      tone: minutes < 30 ? 'success' : 'attention',
    };
  const hours = minutes / 60;
  if (hours < 24) return { label: `${Math.round(hours * 10) / 10}h`, tone: 'danger' };
  return { label: `${Math.round((hours / 24) * 10) / 10}d`, tone: 'danger' };
}

/// What a work has taken, in dollars.
export const dollars = (usdMicros: number) => `$${(usdMicros / 1e6).toFixed(2)}`;
