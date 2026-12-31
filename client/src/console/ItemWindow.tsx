// The item's card and formal choices, one paged conversation and one draft.
// The draft keeps its recipient when a line closes. Pressing a shortcut never sends.
// The engine gives each message its original identity and orders both old sources
// by work place. The same list supplies marks and the m and M walk.
//
// A work's page shows the same window for the work's item, with the row of the work's history chosen and the title
// leading to the item in the console, which the page gives (`row`, `titleHref`), and its own choice of tab (`tab`).

import './console.css';

import {
  createContext,
  createRef,
  Fragment,
  type KeyboardEvent as KeyOnBox,
  type MouseEvent,
  type ReactNode,
  type RefObject,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from 'react';

import { linkItemNumbers, useItemTitles } from '../itemNumbers';
import { CHOICE_KEYS, useKept } from '../kept';
import { LevelMark, LinesChanged, ReceiptMark } from '../marks';
import { mocksShown } from '../mock-data';
import { Button, Coded, Fold, FoldLine, ListRow, NewMark, Switch, TICK, Tabs } from '../parts';
import {
  type Act,
  type Actor,
  type BlockPage,
  type ChangesPage,
  type DiffPage,
  type FileChange,
  type Item,
  type ItemChanges,
  type ItemHold,
  loadVersion as loadVersionOf,
  type MessageOf,
  type NewTalkMessage,
  type Question,
  type Recipient,
  type Region,
  type Summary,
  TALK_PAGE,
  type TalkAdded,
  type TalkAsked,
  type TalkMessage,
  type TalkPage,
  type WorkPage,
} from '../works-api';
import { CallsTook, type Got, Loaded, Parts, Strip, useNow, useWanted } from '../works/marks';
import { type HistoryRow, placeSteps, standingRun } from '../works/placing';
import { type Reader, readerOf, useSource } from '../works/source';
import { ChosenRound } from '../works/chosen-round';
import { StepTab } from '../works/StepPanel';
import { UsageTab } from '../works/Usage';
import { type Wait, actOf, aheadOf, drawnInBody, waitsOf } from '../works/waiting';
import {
  ANSWERED_WORD,
  ASK_CANCEL,
  BAR_WORDS,
  DIFF_WORDS,
  ITEM_STANDING_WORDS,
  ITEM_TAB_NAMES,
  ITEM_WINDOW_WORDS,
  READ_WORDS,
  CANCEL_DOES,
  CANCEL_WHY,
  CANCEL_WORK,
  CANCELLED_WHY,
  ENDS_WORDS,
  MERGED_OUTSIDE_WHY,
  REASON_WORDS,
  FOLD_WORDS,
  HOLD_WORDS,
  QUEUE_WORDS,
  MESSAGE_BOX,
  REMARK_WORDS,
  REPLY_READ,
  SHOW_QUESTION,
  optionTakenBy,
  TALK_WORDS,
  type Tone as WorkTone,
  PART_WORDS,
  QUOTE_WORDS,
  UNREADABLE_FIGURE,
  UNREAD_WORD,
  VERSION_WORDS,
  WINDOW_SECTIONS,
  WRITE_WORDS,
  actorSaid,
  clock,
  count,
  fullTime,
  itemName,
  stateOf,
  stateParts,
  mqWords,
  waitMakersLine,
  waitedWords,
  workName,
} from '../works/words';
import { type CardDatum, type CardEntry, cardData, cardEntries, versionsShown } from './card';
import { DidPart, EarlierVersions, VersionLine, Who } from './CardParts';
import { DID_MOST, DID_PAGE, type DidHeld, firstHeld, heldBefore, heldSince, sinceOf } from './did';
import { ChangesPart } from './Changes';
import { Diff } from './diff';
import { DraftTextarea } from './draft-fields';
import { useDraft } from './drafts';
import { type ItemStanding, age, dollars, linesOf, standingOf } from './items';
import { changedSince, Markdown, type Pointers } from './markdown';
import {
  firstBody,
  itemOf,
  type LoadVersion,
  readBody,
  readRulings,
  type Ruling,
  workTierOf,
} from './real';
import { answeredNow, cursor, identity, nextRead, reachBack, recipient, type TalkHeld, took } from './talk';
import { useRecipient } from './recipient';
export { draftKey } from './recipient';
import { barSpans, TimeTrack } from './track';
import {
  type Body,
  type BodySection,
  type Choice,
  heldAt,
  type Part,
  type Pointing,
  holdNews,
  quoteOf,
  replyIsUnread,
  sectionIsNew,
  shutAtFirst,
  talkIsUnread,
  turned,
} from './window';
import { LOOKED_MS, useLooking } from './looking';

const ago = (at: number) => age(Date.now() - at).label;

/// How many milliseconds a day holds.
const DAY_MS = 24 * 60 * 60 * 1000;

/// What the track says of the span of a work's bar where it lays out only the latest days of a work that never ends:
/// the days, as many as the engine laid out, and how long ago they begin and end.
const spanWords = (span: { since: number; until: number }): string =>
  BAR_WORDS.span(Math.round((span.until - span.since) / DAY_MS), ago(span.since), ago(span.until));

/// Whether a work has ended: merged, completed without changes or cancelled.
const ended = (s: Summary) => s.now.kind === 'merged' || s.now.kind === 'completed' || s.now.kind === 'cancelled';

/// The work's page as the panel has it: read, not read, or still being read.
export type PageState = { page: WorkPage } | { failed: string } | null;

const pageIn = (p: PageState): WorkPage | null => (p !== null && 'page' in p ? p.page : null);

/// The window's tabs, in the order its switch shows them, on the console and on a work's page alike.
export const WINDOW_TABS = ['item', 'work', 'step', 'usage'] as const;
export type WindowTab = (typeof WINDOW_TABS)[number];

/// What a tab that draws the work's page says until it is read, or where it could not be.
function WorkNotRead({ page }: { page: PageState }) {
  return page !== null && 'failed' in page ? (
    <p className="failed small">{ITEM_WINDOW_WORDS.couldNotReadWork(page.failed)}</p>
  ) : (
    <p className="muted">{ITEM_WINDOW_WORDS.readingWork}</p>
  );
}

/// What a question's card says of the engine's wait for its answer, where the engine's list names one: that it holds
/// the work.
function holding(s: Summary, key: string): Pick<Choice, 'holds' | 'waitFor'> {
  const wait = waitsOf(s).find((w) => w.key === key);
  return wait === undefined ? { holds: false } : { holds: true, waitFor: waitMakersLine(wait.architect) };
}

/// The key the engine's list gives the wait for a question of the work's own, by its name.
const answerKey = (question: string) => `answer-${question}`;

/// Whether the architect of a project made the thing, as the engine kept who did it: a person, or no one kept, did not.
const architectAnswered = (actor: Actor | null | undefined): actor is Extract<Actor, { Architect: unknown }> =>
  typeof actor === 'object' && actor !== null && 'Architect' in actor;

/// The questions put to the owner, those that stand and those withdrawn, as the work's page gives them, each as a
/// choice: what it asks, its options, the one it recommends, and the answer to its latest version, which confirms it,
/// or why it was withdrawn, after which nothing of it can be picked. One the engine's list names holds the work, at its
/// cell or at the merge.
function questionsShown(questions: Question[] | undefined, s: Summary): Choice[] {
  // default: an item read with no questions has none to show.
  return (questions ?? []).flatMap((q): Choice[] => {
    // A question no version of its cell's questions names cannot be answered by one.
    if (q.ask === null || q.version === null) return [];
    const withdrawn = q.withdrawn !== null;
    const answered = q.answer !== null;
    const held = answered || withdrawn ? { holds: false } : holding(s, answerKey(q.name));
    return [
      {
        kind: 'choice',
        question: q.ask,
        options: q.options.map((o) => ({ label: o.does, detail: o.follows })),
        recommended: q.recommends === null ? null : q.recommends - 1,
        chosen: q.answer === null ? null : q.answer.option - 1,
        confirmed: answered,
        asks: { cell: q.cell, question: q.name, version: q.version },
        // One withdrawn says why, and nothing of what stood in the way of its answer.
        ...(q.withdrawn !== null ? { withdrawn: q.withdrawn } : {}),
        ...(!withdrawn && q.skipped ? { skipped: q.skipped } : {}),
        ...(!withdrawn && q.remark ? { remark: q.remark } : {}),
        ...(!withdrawn && q.reservation ? { reservation: q.reservation } : {}),
        ...(!withdrawn && q.awaits ? { awaits: q.awaits } : {}),
        ...(q.answer !== null ? { answer: q.answer } : {}),
        ...held,
      },
    ];
  });
}

/// Whether nothing of a question can be picked any more: the owner answered it, or it was withdrawn.
const settled = (c: Choice): boolean => c.confirmed === true || c.withdrawn !== undefined;

/// Where a text that may hold a question stands, as `heldAt` names it: a passage of a section, by the section's title
/// and its place there, or a message, by its key (`messageKeys`).
const partKey = (section: string, at: number) => `${at}:${section}`;

/// What the owner's pick of a question is kept by: the version of the question.
const pickKey = (c: Choice): string => (c.asks === undefined ? '' : `${c.asks.question}@${c.asks.version}`);

/// The key of the wait in the engine's list that a question's choice answers, which its card carries.
const waitKeyOf = (c: Choice): string | undefined => (c.asks === undefined ? undefined : answerKey(c.asks.question));

/// A cell as the page shows one: its id in the monospace, muted, and its title semibold, which the version of the flow
/// the work runs on gives.
function CellName({ cell, page }: { cell: string; page: WorkPage | null }) {
  // default: a cell the outline does not list has no title to show.
  const title = page?.outline.cells.find((c) => c.id === cell)?.title ?? undefined;
  return (
    <span>
      <span className="cell-id">{cell}</span>
      {title !== undefined && (
        <>
          {' '}
          <span className="cell-title">{title}</span>
        </>
      )}
    </span>
  );
}

/// The tone of a dot: an item's standing, or what its work does.
type Tone = ItemStanding | WorkTone;

/// The dot of each tone, as the look's status line colours it: red for a stop, a work that waits for the owner or one
/// the engine stopped, as its card is; the yellow of a call for one that waits for the calls of tools; the orange of a
/// hold for one its item's hold keeps back; grey for one that waits for anything else.
const DOT_TONES: Partial<Record<Tone, string>> = {
  open: 'dot-running',
  running: 'dot-running',
  calling: 'dot-calling',
  onHold: 'dot-hold',
  done: 'dot-added',
  owner: 'dot-removed',
  failed: 'dot-removed',
};

/// The classes of the dot of a tone: the dot, and its colour where the tone has one.
export const dotClass = (tone: Tone): string => {
  const colour = DOT_TONES[tone];
  return colour === undefined ? 'dot' : `dot ${colour}`;
};

/// A status line of the panel, the look's (`StatusLine`), but with the tones of a work, and room at its right end for
/// the strip of the work's cells.
function Line({ tone, word, children }: { tone: Tone; word: ReactNode; children?: ReactNode }) {
  return (
    <div className="status-line">
      <span className={dotClass(tone)} aria-hidden="true" />
      <span className="status-word">{word}</span>
      {children}
    </div>
  );
}

/// Sends what the owner does or says, once at a time: while one is under way, nothing else is sent; a refusal is kept
/// to say.
function useSending<T = Act>(act: (what: T) => Promise<unknown>) {
  const [waiting, setWaiting] = useState(false);
  const [refused, setRefused] = useState<string | null>(null);
  // What the engine answered, where it took the act; none where it was not sent or was refused.
  const send = (what: T): Promise<{ answer: unknown } | null> => {
    if (waiting) return Promise.resolve(null);
    setWaiting(true);
    setRefused(null);
    // default: the refusal is said to the owner by `setRefused`, and is no answer.
    return act(what).then(
      (answer) => {
        setWaiting(false);
        return { answer };
      },
      (e: unknown) => {
        setWaiting(false);
        setRefused(refusal(e));
        return null;
      },
    );
  };
  return { waiting, refused, send };
}

/// Why what the owner did was refused, in words.
const refusal = (e: unknown): string => (e instanceof Error ? e.message : String(e));

/// Where a message of a work stands in the window, to jump to it.
const messageId = (work: number, at: number) => `cw-message-${work}-${at}`;

export type ItemPanelProps = {
  /// The item selected, as the interface gives it.
  item: Item;
  /// Its work's page, which says the flow.
  page: PageState;
  /// `keepalive` lets the request finish after the page is gone, which only the clear sent as it is left asks for.
  act: (work: number, what: Act, keepalive?: boolean) => Promise<unknown>;
  /// Reads the content of a version of a block of its work, for its body and messages.
  loadVersion?: LoadVersion;
  /// Reads one page of the item conversation. A send returns the number the new message was
  /// given there.
  loadTalk: (item: number, asked?: TalkAsked) => Promise<TalkPage>;
  sayInTalk: (item: number, said: NewTalkMessage) => Promise<TalkAdded | null>;
  /// Whether the window is out, which lets F follow the item.
  open?: boolean;
  /// Keeps the visible item's time bar current until the window closes.
  watchBar?: (item: number) => () => void;
  /// Told with the item's number once its body and its talk are drawn, read or failed, and with none when it is not
  /// drawn any more: the window brings back where it was scrolled only to what it has drawn.
  onDrawn?: (item: number | null) => void;
  /// Tells the messages of the item's conversation that are unread once the owner turned one, by a press on its mark or
  /// by words said to the one who wrote it, to stand in the page until the engine says them too; told again with none
  /// where the engine refused it.
  onUnread?: (unread: Region[] | null) => void;
  /// Tells that the owner followed the item, or stopped following it, as `followed` says; told again with what it was
  /// where the engine refused it.
  onFollow?: (followed: boolean) => void;
  /// Brings the item into view in the tree, where the window stands beside it, and flashes its card.
  onTitle?: () => void;
  /// Where the title leads instead, where the window stands on another page than the tree's.
  titleHref?: string;
  /// The row of the work's history the owner chose, which Step shows, where the page draws the history and one is
  /// chosen.
  row?: HistoryRow;
  /// The tab shown, where the page chooses it, and what is told of the owner's choice of another; else the window keeps
  /// the console's choice itself.
  tab?: WindowTab;
  onTab?: (tab: WindowTab) => void;
  /// The card of what the work waits for that the window is to show, by its key (`Wait.key`), where the address names
  /// one.
  wait?: string;
  /// The stop of the work the window is to bring to the top of what it shows, by its place among the stops it draws,
  /// -1 for the last; asked again each time `seq` changes ([`STOP`]).
  stop?: { at: number; seq: number };
  /// Told that the owner chose the stop at `at` by a click on its frame, from which the walk goes on.
  onStopChosen?: (at: number) => void;
  /// The unread message that the page asks the window to bring into view, as m and M walk: the first (`way` 1) or the last
  /// (`way` -1) of the item's unread messages where `begin`, else the next after, or before, the one brought last; asked
  /// again each time `seq` changes.
  area?: { way: 1 | -1; begin: boolean; seq: number };
  /// Told, for each ask of `area`, whether the window brought a message into view; it brings none where the item has no
  /// other unread message, from which the walk goes on to the next item.
  onArea?: (found: boolean) => void;
  /// The asks of `stop` and `area` the windows of the page took ([`AsksTaken`]); a window given none keeps its
  /// own while it is drawn.
  taken?: { current: AsksTaken };
};

/// The latest ask of each kind that a window of the page took, by its `seq`: kept by the page and not by the window, so
/// that a window drawn anew for its item, as one is each time the item selected changes, does not take again an ask it
/// took before, and leaves the owner where the owner was (principle owner-keeps-their-place).
export type AsksTaken = { stop: number; area: number };

/// What the window draws as a message of the conversation the owner has not read: a reply of a cell or a message of the
/// architect, which m and M walk. What is new in the card is lit but not walked.
const UNREAD_MESSAGE = '[data-unread]';

/// The nearest ancestor of an element drawn in the window that scrolls it, that is, whose content is taller than it and
/// which scrolls it; none where the page's own view does. The window stands in the console's panel, which scrolls it,
/// and on a work's page, where the page does.
function scrollerOf(el: HTMLElement): HTMLElement | null {
  for (let up = el.parentElement; up !== null; up = up.parentElement) {
    const flow = getComputedStyle(up).overflowY;
    if ((flow === 'auto' || flow === 'scroll') && up.scrollHeight > up.clientHeight) return up;
  }
  return null;
}

/// A message of the talk the window keeps where it stands on the screen once the messages held above it change: its
/// number, where its top stood, and the oldest message held then.
type TalkAnchor = { n: number; top: number; oldest: number };

/// The talk's oldest or newest message held, where it is drawn within `within`, as an anchor; none where it is not.
function anchorOf(within: HTMLElement | null, held: TalkHeld | null, end: 'oldest' | 'newest'): TalkAnchor | null {
  if (held === null || held.messages.length === 0) return null;
  const oldest = cursor(held.messages[0]);
  const n = identity(end === 'oldest' ? held.messages[0] : held.messages[held.messages.length - 1]);
  if (oldest === undefined || n === undefined) return null;
  const drawn = within?.querySelector<HTMLElement>(`[data-talk="${n}"]`);
  return drawn == null ? null : { n, top: drawn.getBoundingClientRect().top, oldest };
}

/// A run of what the work did the window keeps where it stands on the screen once a read gives runs above it: the run,
/// and where its top stood.
type DidAnchor = { run: number; top: number };

/// The run held that a read since a place does not give again (`again`) that the owner sees first, where it is drawn
/// within `within`, as an anchor: the first such run that reaches into the view, else the newest such run drawn; none
/// where none is drawn. Whether the owner reads the top of what the work did or further down, a run read comes in above
/// what they read and moves nothing of it.
function didAnchorOf(within: HTMLElement | null, held: DidHeld, again: readonly { run: number }[]): DidAnchor | null {
  const given = new Set(again.map((b) => b.run));
  const staying = held.blocks.flatMap((b) => {
    const drawn = given.has(b.run) ? null : within?.querySelector<HTMLElement>(`[data-did-run="${b.run}"]`);
    return drawn == null ? [] : [{ run: b.run, drawn }];
  });
  const newest = staying.at(0);
  if (newest === undefined) return null;
  const scroller = scrollerOf(newest.drawn);
  const viewTop = scroller === null ? 0 : scroller.getBoundingClientRect().top;
  // default: where no run staying reaches into the view, the newest of them stands for them all.
  const seen = staying.find((s) => s.drawn.getBoundingClientRect().bottom > viewTop) ?? newest;
  return { run: seen.run, top: seen.drawn.getBoundingClientRect().top };
}

/// Scrolls what shows an element drawn in the window by as much as the element moved since its top stood at `top`, so
/// that it stands where it stood (principle owner-keeps-their-place).
function keepAt(drawn: HTMLElement, top: number) {
  const moved = drawn.getBoundingClientRect().top - top;
  if (moved === 0) return;
  const scroller = scrollerOf(drawn);
  if (scroller === null) window.scrollBy(0, moved);
  else scroller.scrollTop += moved;
}

/// What of the page shows an element drawn in the window: what scrolls it (`scrollerOf`), else the page's own view,
/// each cut to the screen.
function viewOf(el: HTMLElement): { top: number; bottom: number } {
  const screen = { top: 0, bottom: window.innerHeight };
  const up = scrollerOf(el);
  if (up === null) return screen;
  const box = up.getBoundingClientRect();
  return { top: Math.max(box.top, screen.top), bottom: Math.min(box.bottom, screen.bottom) };
}

/// The stops of a work as the window draws them, in its order from the top: each card of what the work waits on the
/// owner for, and each question to answer, whether or not it holds the work; not a question answered. They are what
/// the red and the orange counts of the item's card count, and what n and N walk on the console.
const STOP = '.cw-choice[data-wait]:not(.cw-choice-done)';

/// What a question's card needs to send the answers picked: how many questions are picked and how many stand to be
/// answered, whether a send is under way, why the last was refused, the card it was pressed on, and the send itself.
type Answers = {
  picked: number;
  all: number;
  waiting: boolean;
  refused: string | null;
  pressed: string | null;
  send: (from: string) => void;
};

/// The keys of the stops the window draws, in its order; what the button under one does; the key of the stop chosen,
/// which stands in a soft light; and what a question's card needs to send the answers picked.
const StopsContext = createContext<{
  keys: string[];
  next: (at: number) => void;
  chosen: string | null;
  answers: Answers | null;
}>({ keys: [], next: () => undefined, chosen: null, answers: null });

/// The class a stop's frame takes while it is the one chosen.
function useChosen(at: string | undefined): string {
  const { chosen } = useContext(StopsContext);
  return at !== undefined && at === chosen ? ' cw-stop-chosen' : '';
}

/// Under a stop of the work, the button that goes to the work's next stop, the last going back to the first: on a
/// question always, greyed where the work has only the one; on another stop only where there is another.
function NextStop({ at, beside = false }: { at: string | undefined; beside?: boolean }) {
  const { keys, next } = useContext(StopsContext);
  const k = at === undefined ? -1 : keys.indexOf(at);
  if (k < 0 || (!beside && keys.length < 2)) return null;
  const button = (
    <Button
      title={keys.length > 1 ? ITEM_WINDOW_WORDS.nextQuestion : ITEM_WINDOW_WORDS.noOtherQuestion}
      disabled={keys.length < 2}
      onClick={() => next(k)}
    >
      {ITEM_WINDOW_WORDS.next}
    </Button>
  );
  // On a question's last row it stands before Send and Discuss; on a card with no such row, on a row of its own.
  return beside ? <span className="cw-next">{button}</span> : <div className="cw-stop-acts">{button}</div>;
}

/// On a question's last row, the button that sends every question picked, saying how many are and of how many, wherever
/// the question stands; and what the engine refused of it, under the row of the card it was pressed on.
function SendAnswers({ at }: { at: string }) {
  const { answers } = useContext(StopsContext);
  if (answers === null) return null;
  return (
    <Button
      title={ITEM_WINDOW_WORDS.sendAll}
      disabled={answers.waiting || answers.picked === 0}
      onClick={() => answers.send(at)}
    >
      {`Send (${answers.picked}/${answers.all})`}
    </Button>
  );
}

/// Why the engine refused the answers the card `at` was pressed to send.
function SendRefused({ at }: { at: string }) {
  const { answers } = useContext(StopsContext);
  if (answers === null || answers.refused === null || answers.pressed !== at) return null;
  return <p className="failed small">{answers.refused}</p>;
}

/// The window's item. Its lines and its body are the item's own: what one item was sending, or was refused, is not
/// shown under another.
export function ItemPanel(props: ItemPanelProps) {
  return <ItemView key={props.item.number} {...props} />;
}

function ItemView({
  item,
  page,
  act,
  loadVersion = loadVersionOf,
  loadTalk,
  sayInTalk,
  open = true,
  watchBar,
  onDrawn,
  onUnread,
  onFollow,
  onTitle,
  titleHref,
  row,
  tab: chosenTab,
  onTab,
  wait,
  stop,
  onStopChosen,
  area,
  onArea,
  taken: takenByPage,
}: ItemPanelProps) {
  const work = item.work;
  useEffect(() => {
    if (open) return watchBar?.(item.number);
  }, [open, item.number, watchBar]);
  const ownTaken = useRef<AsksTaken>({ stop: 0, area: 0 });
  // default: a window the page keeps no asks for, as the works page draws it, keeps what it took while it is drawn.
  const taken = takenByPage ?? ownTaken;
  const read = pageIn(page);
  const send = (what: Act) => act(work.number, what);
  // What Step and Usage read of the work: the rows of its history, and its contents, each read once.
  const source = useSource();
  const reader = useMemo(() => readerOf(source, work.number), [source, work.number]);
  const rows = useMemo(() => (read === null ? [] : placeSteps(read)), [read]);
  // The data the card of the version the work runs on names, each as the window draws it now (`cardData`); an item not
  // read yet has none.
  const data = useMemo(() => (read === null ? [] : cardData(read)), [read]);
  const standing = read === null ? null : standingRun(read);
  // default: no row chosen is the row of the run now standing; a run asked for by its number stands for any row.
  const stepRow = row ?? rows.find((r) => r.step.kind === 'run' && r.step.run === standing);
  const mock = itemOf(item);
  // What is new in the item's card as the window shows it: what the engine says is new. Where this window cleared it by
  // the owner's look, it keeps lit what it lit until it goes, and what the engine says is new after it (`holdNews`);
  // what the owner cleared elsewhere, as at the command line, is lit no more.
  const [litNews, setLitNews] = useState<{ work: number; news: readonly Region[] } | null>(null);
  const holding = litNews !== null && litNews.work === work.number && open;
  const news: readonly Region[] = holding ? holdNews(litNews.news, mock.news) : mock.news;
  if (litNews !== null) {
    if (!holding) setLitNews(null);
    else if (news !== litNews.news) setLitNews({ work: work.number, news });
  }
  const newsRead = useRef(news);
  newsRead.current = news;
  // Names what the window holds as new, so that a read of the body is made again when it changes and not at each draw.
  const newsKey = JSON.stringify(news);
  const [body, setBody] = useState<Body>(() => firstBody(item));
  // Without the mocks, the body is read from the work's blocks each time its page is read: whether it was read yet,
  // and why it could not be.
  const [bodyRead, setBodyRead] = useState(mocksShown());
  const [bodyFailed, setBodyFailed] = useState<string | null>(null);
  // Without the mocks, the names of the questions of the work's own in the page the body was last read from, or could
  // not be: the questions the window draws, a question asked since waiting for the texts that may point to it, so
  // that no card stands after the body and then moves into a text that points to it.
  const [readWith, setReadWith] = useState<ReadonlySet<string>>(new Set());
  // Without the mocks, what the owner may rule of the preconditions the work waits for, read with the body.
  const [rulings, setRulings] = useState<Ruling[]>([]);

  useEffect(() => {
    if (mocksShown() || read === null) return;
    let alive = true;

    const failed = (e: unknown) => alive && setBodyFailed(e instanceof Error ? e.message : String(e));
    // default: an item with no questions has none to name.
    const names = new Set((read.questions ?? []).map((q) => q.name));
    // default: the failure of the read is said by failed and no body is shown in its place.
    readBody(read, loadVersion, newsRead.current).then(
      (b) => {
        if (!alive) return;
        setBody(b);

        setBodyRead(true);
        setBodyFailed(null);
        setReadWith(names);
      },
      (e: unknown) => {
        failed(e);
        if (alive) setReadWith(names);
      },
    );
    // default: the failure of the read is said by `failed`, and no rulings are shown in their place.
    readRulings(read, waitsOf(read.summary), loadVersion).then((r) => alive && setRulings(r), failed);
    return () => {
      alive = false;
    };
  }, [read, loadVersion, newsKey]);
  // The messages of the item's conversation the owner has not read.
  const unread: Region[] = mock.unreadMessages;
  // What the unread messages are as the latest draw has them, for the words said after it.
  const unreadNow = useRef(unread);
  useEffect(() => {
    unreadNow.current = unread;
  });
  // What the owner last asked of following the item from this window, until the item read says the same.
  const [followAsked, setFollowAsked] = useState<boolean | null>(null);
  // default: no ask made from this window leaves what the item read says is followed.
  const followed = followAsked ?? mock.followed;
  useEffect(() => {
    if (followAsked === mock.followed) setFollowAsked(null);
  }, [followAsked, mock.followed]);
  // A change to a work can change eligibility or answer coverage without adding a message.
  const [talk, setTalk] = useState<TalkHeld | null>(null);
  const talkNow = useRef(talk);
  useEffect(() => {
    talkNow.current = talk;
  });
  const inner = useRef<HTMLDivElement>(null);
  // The message of the talk drawn that stays where it stands on the screen once a page read is taken: the oldest held
  // where a page is added above it, the newest held where messages are added below it and the oldest go from the top
  // (principle owner-keeps-their-place).
  const talkAnchor = useRef<TalkAnchor | null>(null);
  const [talkFailed, setTalkFailed] = useState<{ why: string; at: number; question?: string } | null>(null);
  const [talkSaid, setTalkSaid] = useState<TalkMessage[]>([]);
  // default: an item not read yet, or made-up data that says no number, has said nothing in its talk, so 0.
  const talked = Math.max(read?.summary.talked ?? 0, work.talked ?? 0);
  // default: an item not read yet has seen nothing, so its latest place is the work's own or 0.
  const latestPlace = Math.max(read?.summary.seen ?? 0, work.seen ?? 0);
  const placeNow = useRef(latestPlace);
  useEffect(() => {
    placeNow.current = latestPlace;
  });
  // A read that failed is made again once the work has changed since.
  const again = talkFailed !== null && latestPlace > talkFailed.at ? latestPlace : null;
  useEffect(() => {
    const next = nextRead(talkNow.current, item.number, talked, latestPlace);
    if (next === null) return;
    let alive = true;
    // default: the failure of the read is said by `setTalkFailed`, and the talk held stays as it was.
    loadTalk(item.number, next.asked).then(
      (t) => {
        const held = talkNow.current;
        if (!alive || (held?.item === t.item && held.atQuestion)) return;
        talkAnchor.current = next.how === 'after' ? anchorOf(inner.current, talkNow.current, 'newest') : null;
        setTalk((was) => was?.item === t.item && was.atQuestion ? was : took(was, t, next.how));
        setTalkSaid((was) => was.filter((m) => !t.messages.some((x) => x.n === m.n)));
        setTalkFailed(null);
      },
      (e: unknown) => alive && setTalkFailed({ why: refusal(e), at: placeNow.current }),
    );
    return () => {
      alive = false;
    };
  }, [loadTalk, item.number, talked, latestPlace, again]);
  // The talk held of this item, each message marked answered as the latest read says.
  const talkHere = talk !== null && talk.item === item.number ? talk : null;
  const answerReads = useRef(new Map<string, { at: number; failed: boolean }>());
  // A question is read again on a page of its own, which ends at its place in the conversation, `at`.
  const refreshTalkQuestion = useCallback(async (message: number, version: number, at: number) => {
    const key = `${message}/${version}`;
    const request = { at: placeNow.current, failed: false };
    answerReads.current.set(key, request);
    try {
      const page = await loadTalk(item.number, { before: at + 1, count: 1 });
      if (answerReads.current.get(key) !== request) return;
      const updated = page.messages.find((m) => m.n === message);
      if (updated?.question?.version !== version) throw new Error(TALK_WORDS.questionMissing);
      setTalkFailed((was) => was?.question === key ? null : was);
      if (updated.question.answer === null && updated.question.withdrawn === undefined) return;
      setTalk((was) => was?.item !== item.number ? was : {
        ...was,
        messages: was.messages.map((m) =>
          m.n === message && m.question?.version === version && m.question.answer === null ? updated : m),
      });
      // default: a failed read leaves the current page in view and shows the error beside it.
    } catch (e) {
      request.failed = true;
      if (answerReads.current.get(key) === request) setTalkFailed({ why: refusal(e), at: request.at, question: key });
    }
  }, [item.number, loadTalk]);
  // A choice made elsewhere ends its wait without adding a talk message. Re-read only the displayed questions
  // whose waits are gone and whose answers are missing. Retry a failed read at the next change of the work.
  useEffect(() => {
    const current = new Set<string>();
    const waiting = new Set(waitsOf(work).flatMap((w) => w.ends.kind === 'itemAnswer' ? [w.ends.message] : []));
    // default: a talk that has not been read yet has no displayed questions to refresh.
    for (const m of talkHere?.messages ?? []) {
      if (m.question?.answer !== null || m.question.withdrawn !== undefined) continue;
      const key = `${m.n}/${m.question.version}`;
      current.add(key);
      // A question that waits is read anew when its wait goes, whatever an earlier read of it found: the talk and the
      // waits arrive on reads of their own, so it can have been read before its wait was there.
      if (waiting.has(m.n)) {
        answerReads.current.delete(key);
        continue;
      }
      const request = answerReads.current.get(key);
      if (request === undefined || (request.failed && latestPlace > request.at)) {
        // default: a message with no place is a talk message, whose number orders it as a place does.
        void refreshTalkQuestion(m.n, m.question.version, cursor(m) ?? m.n);
      }
    }
    for (const key of answerReads.current.keys()) {
      if (!current.has(key)) answerReads.current.delete(key);
    }
  }, [again, latestPlace, talkHere, work, refreshTalkQuestion]);
  const talkHeld = talkHere === null ? [] : talkHere.messages.map((m) => answeredNow(m, talkHere.answered));
  const talkShown = [...talkHeld, ...talkSaid.filter((m) => !talkHeld.some((x) => x.n === m.n))];
  // What the owner says covers the talk up to its latest message; from a page opened at an older question, only the
  // messages held, and the owner's own replies that follow them with no gap.
  const readUpTo = talkHere?.atQuestion === true
    ? Math.max(0, ...talkHeld.flatMap((m) => (m.words === undefined ? [m.n] : [])))
    // default: before a first read, only sends accepted in this window are known.
    : (talkHere?.latest ?? 0);
  const talkAfter = talkSaid.reduce((after, m) => (m.n === after + 1 ? m.n : after), readUpTo);
  // default: an older engine gives no total, its latest number counting the talk; before a first read none is known.
  const talkCount = (talkHere?.total ?? talkHere?.latest ?? 0) + talkShown.length - talkHeld.length;
  // default: before a first read no message is held, so none is the oldest.
  const talkOldest = cursor(talkHere?.messages[0]) ?? null;
  const talkRead = talkHere !== null || talkFailed !== null;
  // What the work did, where the card names the part `@did`, read from the engine a page at a time (`did.ts`): the
  // first page as the window opens the item; then, each time the engine says the work's latest change of what it did
  // moved, the runs from the oldest held that was open, or after the newest held, a run read again standing once, at
  // its latest doing; the first page again where such a read may have left runs out, or once the owner's clear left
  // nothing of what is held new; and the page before the oldest held at a press. Why the last read could not be made,
  // where it could not, until a read is made again at the work's next change.
  const didNamed = useMemo(
    // default: an item not read yet has no card.
    () => cardEntries(read?.outline.card ?? []).some((e) => e.kind === 'part' && e.part === 'did'),
    [read],
  );
  const [did, setDid] = useState<{ work: number; held: DidHeld } | null>(null);
  const [didFailed, setDidFailed] = useState<{ why: string; at: number } | null>(null);
  const didNow = useRef(did);
  useEffect(() => {
    didNow.current = did;
  });
  // default: an item not read yet, or whose card does not name the part, says no change of what the work did, so 0.
  const didChanged = Math.max(read?.summary.didChanged ?? 0, work.didChanged ?? 0);
  const didNew = news.some((r) => r.kind === 'part' && r.part === 'did');
  const didAgain = didFailed !== null && latestPlace > didFailed.at ? latestPlace : null;
  // The run drawn that stays where it stands on the screen once a read gives runs above it.
  const didAnchor = useRef<DidAnchor | null>(null);
  useEffect(() => {
    if (!didNamed) return;
    const was = didNow.current;
    // What is held of this item, where the owner's clear left none of it new that was.
    const held =
      was !== null && was.work === work.number && (didNew || !was.held.blocks.some((b) => b.new)) ? was.held : null;
    const since = held === null ? null : sinceOf(held);
    let alive = true;
    const readFirst = async () => {
      const first = firstHeld(await reader.did());
      if (!alive) return;
      setDid({ work: work.number, held: first });
      setDidFailed(null);
    };
    const readDid = async () => {
      if (held === null || since === null) return readFirst();
      const part = await reader.did({ since, count: DID_MOST });
      if (heldSince(held, since, DID_MOST, part) === null) return readFirst();
      if (!alive) return;
      didAnchor.current = didAnchorOf(inner.current, held, part.blocks);
      // The runs read join what is held when they come, so that a page a press read before the oldest meanwhile stays.
      setDid((now) => {
        const base = now !== null && now.work === work.number ? now.held : held;
        const joined = heldSince(base, since, DID_MOST, part);
        return joined === null ? now : { work: work.number, held: joined };
      });
      setDidFailed(null);
    };
    // default: the failure of a read is said by `setDidFailed`, and what is held stays as it was.
    readDid().catch((e: unknown) => alive && setDidFailed({ why: refusal(e), at: placeNow.current }));
    return () => {
      alive = false;
    };
  }, [didNamed, reader, work.number, didChanged, didNew, didAgain]);
  useLayoutEffect(() => {
    const anchor = didAnchor.current;
    if (anchor === null) return;
    didAnchor.current = null;
    const drawnRun = inner.current?.querySelector<HTMLElement>(`[data-did-run="${anchor.run}"]`);
    if (drawnRun != null) keepAt(drawnRun, anchor.top);
  }, [did]);
  // Reads the page before the oldest run held, joined under it: nothing in view moves.
  const didMore = () => {
    const was = didNow.current;
    const oldest = was !== null && was.work === work.number ? was.held.blocks.at(-1) : undefined;
    if (oldest === undefined) return;
    // default: the failure of the read is said by `setDidFailed`, and what is held stays as it was.
    reader.did({ before: oldest.at, count: DID_PAGE }).then(
      (part) => {
        setDid((now) => (now === null || now.work !== work.number ? now : { ...now, held: heldBefore(now.held, part) }));
        setDidFailed(null);
      },
      (e: unknown) => setDidFailed({ why: refusal(e), at: placeNow.current }),
    );
  };
  const didHere = did !== null && did.work === work.number ? did.held : null;
  const didRead = !didNamed || didHere !== null || didFailed !== null;
  // The window is drawn once the body, the talk and what the work did are read, or could not be: until then it is not
  // as the owner reads it.
  const drawn = (bodyRead || bodyFailed !== null) && talkRead && didRead;
  const drawnTold = useRef(onDrawn);
  drawnTold.current = onDrawn;
  useEffect(() => {
    if (!drawn) return;
    drawnTold.current?.(item.number);
    return () => drawnTold.current?.(null);
  }, [drawn, item.number]);
  // What the owner said in the talk, once the engine took it: it stands in the talk at once, and the item is followed,
  // as the engine follows an item the owner speaks in, here and on the console at once.
  const saidInTalk = (m: TalkMessage) => {
    setTalkSaid((was) => [...was, m]);
    if (!followed) {
      setFollowAsked(true);
      onFollow?.(true);
    }
    // Optimistically clear only known messages from this correspondent.
    const stands = unreadNow.current;
    const read = new Set(talkShown.filter((x) => recipient(x) === 'owner' && x.from === m.to).map(identity));
    // Old replies still use the owner's cell-specific marks.
    const left = stands.filter((r) => r.kind !== 'talk' || !read.has(r.n));
    if (left.length !== stands.length) onUnread?.(left);
  };
  // What starts folded as the window opens the item, decided once then, and the sections of it the owner opened since,
  // which stay open from tab to tab.
  const [shut] = useState(() =>
    shutAtFirst(news, unread, waitsOf(work).length > 0 || aheadOf(work) > 0),
  );
  const [unshut, setUnshut] = useState<ReadonlySet<string>>(new Set());
  const folds = (title: string, starts: boolean) => ({
    shut: starts && !unshut.has(title),
    onTurn: (open: boolean) => {
      if (open) setUnshut((was) => new Set(was).add(title));
    },
  });
  const [ownTab, setOwnTab] = useKept(CHOICE_KEYS.consoleTab, 'item', WINDOW_TABS);
  // default: no tab chosen from outside is the tab kept.
  const tab = chosenTab ?? ownTab;
  const setTab = (to: WindowTab) => {
    if (chosenTab === undefined) setOwnTab(to);
    onTab?.(to);
  };
  // The run the owner opened from what the work did, by its number, which Step reads by itself and shows until the page
  // or the owner chooses another row, no round of it named.
  const [runAsked, setRunAsked] = useState<number>();
  // The round the work's page names by its address, which Step shows open and lit where no run is asked for.
  const namedByPage = useContext(ChosenRound);
  const roundShown = runAsked === undefined ? namedByPage : null;
  useEffect(() => setRunAsked(undefined), [row]);
  // The passage quoted and the box it is held for. It is kept with the item until it is replaced, taken off or its
  // send is accepted (`writeQuote`), so that it is there when the item is drawn again. The effect below reads and
  // numbers a kept quote before the page is painted. The page holds one quote per item and tells each window when it
  // changes (`setPageQuote`), so a send accepted after its window was replaced can still clear the quote now shown.
  const [quoteNow, setQuoteNow] = useState<{ item: number; held: Held | null } | null>(null);
  const [focusRequest, focusComposer] = useState(0);
  const focused = useRef(0);
  const quoteHeld = quoteNow?.item === item.number ? quoteNow.held : null;
  useLayoutEffect(() => {
    if (quoteNow?.item === item.number) return;
    const held = heldOf(item.number);
    if (held !== null) setQuoteNow({ item: item.number, held });
  }, [item.number, quoteNow]);
  // Registered in the layout phase, with the read above, so that no take can land between the read and the registration.
  useLayoutEffect(() => {
    const tell = () => {
      // default: without a saved quote there is no passage to show.
      setQuoteNow({ item: item.number, held: heldInPage.get(item.number) ?? null });
    };
    return watchQuote(item.number, tell);
  }, [item.number]);
  // Uses the page's copy because the sending window may be gone. The press number protects later quotes in this page.
  // Shared storage compares text and box, so an accepted send can also clear a later matching quote from another tab.
  const takeQuote = (sent: Held | null) => {
    if (sent === null) return;
    takePageQuote(item.number, sent);
  };
  // default: without a held quote there is no quoted text to show.
  const quote = quoteHeld?.text ?? null;
  const [offer, setOffer] = useState<{ x: number; y: number; text: string } | null>(null);
  const talkBox = useRef<HTMLTextAreaElement>(null);
  // Only the conversation read knows which roles are offered on this item, and which can take a message now.
  // Only the numbered two-party fixtures omit recipients.
  // default: the architect is the sole destination on those pages.
  const offered = talkHere === null ? undefined : talkHere.recipients ?? [{ role: 'architect', refused: null }];
  const roles = offered?.filter((r) => r.refused === null).map((r) => r.role);
  const address = useRecipient(item.number, work.number, read, offered, quoteHeld?.to);
  const talkSection = useRef<HTMLElement>(null);
  // The oldest message held before which `m` last had a page read, so that it asks for each page once.
  const talkReached = useRef<number | null>(null);
  // Reads the page of the talk before the oldest message held, of this many messages; the oldest drawn stays where it
  // stands on the screen once the page is drawn above it.
  const talkBefore = useCallback(
    (count: number) => {
      const held = talkNow.current;
      const oldest = held !== null && held.item === item.number ? cursor(held.messages[0]) : undefined;
      if (oldest === undefined || oldest <= 1) return;
      // default: the failure of the read is said by `setTalkFailed`, and the talk held stays as it was.
      loadTalk(item.number, { before: oldest, count }).then(
        (t) => {
          talkAnchor.current = anchorOf(inner.current, talkNow.current, 'oldest');
          setTalk((was) => took(was, t, 'before'));
          setTalkFailed(null);
        },
        (e: unknown) => {
          talkReached.current = null;
          setTalkFailed({ why: refusal(e), at: placeNow.current });
        },
      );
    },
    [loadTalk, item.number],
  );
  useLayoutEffect(() => {
    const anchor = talkAnchor.current;
    if (anchor === null || talkOldest === null || talkOldest === anchor.oldest) return;
    talkAnchor.current = null;
    const drawn = inner.current?.querySelector<HTMLElement>(`[data-talk="${anchor.n}"]`);
    if (drawn != null) keepAt(drawn, anchor.top);
  }, [talkOldest]);

  const cardSections = useRef(new Map<string, RefObject<HTMLElement | null>>());
  const cardSectionRefOf = useCallback((title: string) => {
    let ref = cardSections.current.get(title);
    if (ref === undefined) {
      ref = createRef<HTMLElement>();
      cardSections.current.set(title, ref);
    }
    return ref;
  }, []);
  useEffect(() => {
    if (focused.current === focusRequest) return;
    const head = talkSection.current?.querySelector<HTMLButtonElement>(':scope > .cw-fold-head[aria-expanded="false"]');
    if (head != null) {
      head.click();
      return;
    }
    const field = talkBox.current;
    if (field === null) return;
    focused.current = focusRequest;
    field.scrollIntoView({ block: 'center', behavior: 'smooth' });
    field.focus({ preventScroll: true });
  }, [focusRequest, tab, unshut]);
  // The stops the window draws, read again whenever what it draws changes.
  const [stops, setStops] = useState<string[]>([]);
  useLayoutEffect(() => {
    const el = inner.current;
    if (el === null) return;
    const read = () => {
      // default: a card with no wait named is named by the empty text, which no stop uses.
      const keys = [...el.querySelectorAll<HTMLElement>(STOP)].map((c) => c.dataset.wait ?? '');
      setStops((was) => (was.join('\n') === keys.join('\n') ? was : keys));
    };
    read();
    const drawing = new MutationObserver(read);
    drawing.observe(el, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'data-wait'] });
    return () => drawing.disconnect();
  }, []);
  // The stop chosen, by n and N or by a click on its frame outside its buttons and fields; one at a time, and none
  // once Escape is pressed. Another item is another window, with none chosen.
  const [chosenStop, setChosenStop] = useState<string | null>(null);
  // The button under a stop goes to the work's next, the last back to the first, and the console's walk with n goes on
  // from there.
  const nextStop = useCallback(
    (at: number) => {
      // default: no element yet has no cards.
      const cards = [...(inner.current?.querySelectorAll<HTMLElement>(STOP) ?? [])];
      if (cards.length === 0) return;
      const to = (at + 1) % cards.length;
      // default: a card with no wait named chooses none.
      setChosenStop(cards[to].dataset.wait ?? null);
      cards[to].scrollIntoView({ block: 'start' });
      onStopChosen?.(to);
    },
    [onStopChosen],
  );
  const walk = useMemo(() => ({ keys: stops, next: nextStop, chosen: chosenStop }), [stops, nextStop, chosenStop]);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setChosenStop(null);
    };
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, []);
  const chooseStop = (e: MouseEvent) => {
    const target = e.target as HTMLElement;
    if (target.closest('button, a, input, textarea, select, label') !== null) return;
    const card = target.closest<HTMLElement>(STOP);
    if (card === null) return;
    // default: no element yet has no cards.
    const cards = [...(inner.current?.querySelectorAll<HTMLElement>(STOP) ?? [])];
    // default: a card with no wait named chooses none.
    setChosenStop(card.dataset.wait ?? null);
    onStopChosen?.(cards.indexOf(card));
  };
  // The stop the page asks for is brought to the top of what the window shows, on the tab that draws the body, once it
  // is drawn, once each time it is asked: tried again as the stops the window draws change.
  useEffect(() => {
    if (stop === undefined || taken.current.stop === stop.seq) return;
    if (tab !== 'item') {
      if (chosenTab === undefined) setOwnTab('item');
      return;
    }
    // default: no element yet has no cards.
    const cards = [...(inner.current?.querySelectorAll<HTMLElement>(STOP) ?? [])];
    const card = cards[stop.at < 0 ? cards.length - 1 : stop.at];
    if (card === undefined) return;
    taken.current.stop = stop.seq;
    // default: a card with no wait named chooses none.
    setChosenStop(card.dataset.wait ?? null);
    card.scrollIntoView({ block: 'start' });
  }, [stop, tab, chosenTab, setOwnTab, stops, taken]);
  // The card the address names is brought into view once it is drawn, once.
  const shownWait = useRef<string | undefined>(undefined);
  const openedTalkWait = useRef<number | undefined>(undefined);
  const opening = waitsOf(work).find((w) => w.key === wait)?.ends;
  const talkQuestion = opening?.kind === 'itemAnswer' ? opening.message : undefined;
  const talkQuestionAt = opening?.kind === 'itemAnswer' ? opening.place : undefined;
  const hasTalk = talkHere !== null;
  const hasQuestion = talkHere?.messages.some((m) => m.words === undefined && m.n === talkQuestion) === true;
  useEffect(() => {
    if (talkQuestion === undefined) {
      openedTalkWait.current = undefined;
      return;
    }
    setUnshut((was) => was.has(WINDOW_SECTIONS.talk) ? was : new Set(was).add(WINDOW_SECTIONS.talk));
    if (hasQuestion) openedTalkWait.current = talkQuestion;
    if (!hasTalk || openedTalkWait.current === talkQuestion) return;
    let alive = true;
    // default: a failed read leaves the current page in view and shows why the question could not be loaded.
    // default: made-up data says no place of the question, whose number orders it as a place does.
    void loadTalk(item.number, { before: (talkQuestionAt ?? talkQuestion) + 1, count: TALK_PAGE }).then(
      (page) => {
        if (!alive) return;
        openedTalkWait.current = talkQuestion;
        talkAnchor.current = null;
        setTalk(took(null, page, 'question'));
        setTalkFailed(null);
      },
      (e: unknown) => alive && setTalkFailed({ why: refusal(e), at: placeNow.current }),
    );
    return () => { alive = false; };
  }, [item.number, loadTalk, talkQuestion, talkQuestionAt, hasTalk, hasQuestion]);
  useEffect(() => {
    if (wait === undefined || shownWait.current === wait) return;
    // default: no element yet has no cards.
    const card = [...(inner.current?.querySelectorAll<HTMLElement>('[data-wait]') ?? [])].find((c) => c.dataset.wait === wait);
    if (!card) return;
    shownWait.current = wait;
    card.scrollIntoView({ block: 'center' });
  });
  // Discuss and Reply choose a recipient only where it can take a message, and send nothing.
  const prepare = (role?: string) => {
    if (role && !address.draft.waiting && (roles === undefined || roles.includes(role))) address.choose(role);
    focusComposer((n) => n + 1);
  };
  const quoteInto = (text: string, role?: string) => {
    setPageQuote(item.number, { text, to: { to: 'item' } });
    prepare(role);
  };
  const discuss = (choice: Choice) => {
    const line = read?.outline.cells.find((c) => c.id === choice.asks?.cell)?.line;
    // A root has one architect address, including for its policy cell.
    // default: a question of no cell, or of a cell with no line, selects no recipient, and the owner chooses one.
    quoteInto(quoteOf(choice), talkHere?.root ? 'architect' : line || undefined);
  };
  const discussInto = () => QUOTE_WORDS.discuss;
  const jump = (at: number) =>
    document.getElementById(messageId(work.number, at))?.scrollIntoView({ block: 'center', behavior: 'smooth' });
  const about = (c: Choice) => talkShown.flatMap((m, i) =>
    m.text.split('\n').some((line) => line.startsWith('> ') && line.includes(c.question)) ? [i] : []);
  const isUnread = (m: TalkMessage) => recipient(m) === 'owner' && (m.words
    ? replyIsUnread(unread, { block: m.words.block, at: Number(m.place) })
    : talkIsUnread(unread, m.n));
  // The latest place of the item's work the page saw, up to which what is new in its card is cleared as the owner looks
  // at it, leaves it, hides the tab or leaves the page, so that what was written after the window looked stays new.
  // default: an item not read yet is seen as far as the list says.
  const seen = read?.summary.seen ?? work.seen;
  const [actRefused, setActRefused] = useState<string | null>(null);
  // Turns a message of the conversation read or not read, and takes it so here and on the console at once.
  const mark = (of: MessageOf, region: Region, readNow: boolean) => {
    setActRefused(null);
    onUnread?.(turned(unread, of, region, readNow));
    // default: the refusal is said to the owner by `setActRefused`, and the mark is taken back.
    act(work.number, { kind: 'mark', of, read: readNow }).catch((e: unknown) => {
      onUnread?.(null);
      setActRefused(refusal(e));
    });
  };
  // What is new in the item's card is cleared in the engine as the owner has looked at the window for `LOOKED_MS` with
  // something new in it, the tab shown and in front, and as the owner shuts the window, goes to another item, hides the
  // tab or leaves the page. Where the look cleared it, the window keeps it lit as it was until it goes (`holdNews`). What it clears is what the
  // window showed: a window never out has shown nothing to read, and what arrives while it is shut is not read. A look
  // that begins when something new is drawn clears up to the place the window had then, and begins again where another
  // area is new, so that what arrives while the owner looks is not cleared unseen. Once cleared up to a place, it is not
  // cleared again up to that place.
  // default: nothing was shown, so no place was seen and no section was new.
  const shown = useRef<{ seen: number | undefined; sections: number }>({ seen: undefined, sections: 0 });
  useEffect(() => {
    if (open) shown.current = { seen, sections: mock.news.length };
  });
  const clearedTo = useRef<number | null>(null);
  const clearUpTo = useCallback(
    (upto: number, keepalive: boolean) => {
      // default: nothing was cleared yet, so no place is cleared up to.
      if ((clearedTo.current ?? -Infinity) >= upto) return;
      clearedTo.current = upto;
      // default: a refused clear leaves the sections new, which the window lights again as the item is opened.
      (keepalive ? act(work.number, { kind: 'clear', upto }, true) : act(work.number, { kind: 'clear', upto })).catch(() => {
        clearedTo.current = null;
      });
    },
    [act, work.number],
  );
  const clearNew = useCallback(
    (keepalive = false) => {
      const { seen: upto, sections } = shown.current;
      // default: nothing was shown, or nothing in it was new.
      if (upto === undefined || sections === 0) return;
      clearUpTo(upto, keepalive);
    },
    [clearUpTo],
  );
  // Keeps lit what the window lights as the owner's look clears it, until the window goes (`holdNews`).
  const openNow = useRef(open);
  openNow.current = open;
  const holdLit = useCallback(() => {
    if (openNow.current && shown.current.sections > 0) setLitNews({ work: work.number, news: newsRead.current });
  }, [work.number]);
  const looked = useLooking();
  // Names the areas the engine says are new now, which begin the look again where one is added.
  const engineNews = JSON.stringify(mock.news);
  const seenNow = useRef(seen);
  seenNow.current = seen;
  useEffect(() => {
    if (!open || !looked || engineNews === '[]') return;
    const upto = seenNow.current;
    // default: an item not read yet has no place seen, so none to clear up to.
    if (upto === undefined) return;
    const timer = setTimeout(() => {
      holdLit();
      clearUpTo(upto, false);
    }, LOOKED_MS);
    return () => clearTimeout(timer);
  }, [open, looked, engineNews, clearUpTo, holdLit]);
  const wasOpen = useRef(open);
  useEffect(() => {
    if (wasOpen.current && !open) clearNew();
    wasOpen.current = open;
  }, [open, clearNew]);
  // A tab hidden, or a page closed or reloaded, runs nothing of the window's, which a browser may not even draw again: the
  // clear goes as the tab is hidden and as the page is left, both by a request the browser lets finish, since closing a
  // tab hides it before it is left, and the clear sent first stops the one after it.
  useEffect(() => {
    const hidden = () => {
      if (document.visibilityState !== 'hidden') return;
      holdLit();
      clearNew(true);
    };
    const left = () => clearNew(true);
    document.addEventListener('visibilitychange', hidden);
    window.addEventListener('pagehide', left);
    return () => {
      document.removeEventListener('visibilitychange', hidden);
      window.removeEventListener('pagehide', left);
    };
  }, [clearNew, holdLit]);
  // The clear for the window going is sent once it is gone for good, not where it is mounted again at once, as strict
  // mode does.
  const stays = useRef(false);
  useEffect(() => {
    stays.current = true;
    return () => {
      stays.current = false;
      setTimeout(() => {
        if (!stays.current) clearNew();
      }, 0);
    };
  }, [clearNew]);
  // Follows the item, or stops following it, and takes it so here and on the console at once.
  const follow = useCallback(() => {
    const to = !followed;
    setFollowAsked(to);
    setActRefused(null);
    onFollow?.(to);
    // default: the refusal is said to the owner by `setActRefused`, and the follow is taken back.
    act(work.number, { kind: to ? 'follow' : 'unfollow' }).catch((e: unknown) => {
      setFollowAsked(!to);
      onFollow?.(!to);
      setActRefused(refusal(e));
    });
  }, [act, followed, onFollow, work.number]);
  useEffect(() => {
    if (!open) return;
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'f' || e.ctrlKey || e.metaKey || e.altKey) return;
      const to = e.target as HTMLElement | null;
      if (to && (to.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(to.tagName))) return;
      e.preventDefault();
      follow();
    };
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, [open, follow]);
  // The message the owner has not read that the page asks for, as m and M walk, is brought into view: the first or the last
  // of the item's, or the next one after (or before) the one brought last, once they are drawn, once each time it is
  // asked. Where a reply or a message of the architect is unread and its section is folded away, the section is opened,
  // which draws its messages.
  const lastArea = useRef<HTMLElement | null>(null);
  const opened = useRef(0);
  const [redrawn, setRedrawn] = useState(0);
  const unreadIds = unread.flatMap((r) => r.kind === 'reply' ? [-r.at] : r.kind === 'talk' ? [r.n] : []);
  const unreadTalk = unreadIds.length;
  const talkReach = reachBack(talkHere, unreadIds);
  const reachBefore = talkReach === null ? null : talkReach.before;
  const reachCount = talkReach === null ? 0 : talkReach.count;

  const talkAgain = talkFailed === null || latestPlace > talkFailed.at;
  useEffect(() => {
    if (area === undefined || taken.current.area === area.seq) return;
    if (tab !== 'item') {
      if (chosenTab === undefined) setOwnTab('item');
      return;
    }
    if (!bodyRead || (unreadTalk > 0 && !talkRead)) return;
    const folded = [{ drawn: '[data-talk]', count: unreadTalk, section: talkSection }]
      // default: no element yet has nothing drawn.
      .filter((s) => s.count > 0 && (inner.current?.querySelectorAll(s.drawn).length ?? 0) === 0)
      .map((s) => s.section.current?.querySelector<HTMLButtonElement>('.cw-fold-head[aria-expanded="false"]'))
      .filter((head): head is HTMLButtonElement => head != null);
    if (folded.length > 0 && opened.current !== area.seq) {
      opened.current = area.seq;
      folded.forEach((head) => head.click());
      setRedrawn((n) => n + 1);
      return;
    }
    // A message of the architect's the owner has not read that is older than the oldest held is read first, a page
    // before the oldest at a time, so that m and M reach every one the blue number counts.
    if (reachBefore !== null && talkAgain) {
      if (talkReached.current !== reachBefore) {
        talkReached.current = reachBefore;
        talkBefore(reachCount);
      }
      return;
    }

    // default: no element yet has no unread messages.
    const all = [...(inner.current?.querySelectorAll<HTMLElement>(UNREAD_MESSAGE) ?? [])];
    // The message brought last may have been marked read since, so the next is found by where it stands in the window.
    const from = lastArea.current;
    const toward = area.way > 0 ? Node.DOCUMENT_POSITION_FOLLOWING : Node.DOCUMENT_POSITION_PRECEDING;
    const beyond = (el: HTMLElement) => from !== null && (from.compareDocumentPosition(el) & toward) !== 0;
    const to =
      area.begin || from === null || !from.isConnected
        ? all.at(area.way > 0 ? 0 : -1)
        : area.way > 0
          ? all.find(beyond)
          : all.findLast(beyond);
    taken.current.area = area.seq;
    if (to === undefined) {
      onArea?.(false);
      return;
    }
    lastArea.current = to;
    const view = viewOf(to);
    to.scrollIntoView({ block: to.getBoundingClientRect().height > view.bottom - view.top ? 'start' : 'center' });
    onArea?.(true);
  }, [
    area,
    tab,
    chosenTab,
    setOwnTab,
    bodyRead,
    talkRead,
    unreadTalk,
    redrawn,
    onArea,
    reachBefore,
    reachCount,
    talkAgain,
    talkBefore,
    taken,
  ]);
  // The sections of text the card of the version the work runs on names: as read, or, until the body is read, each with
  // nothing in it yet.
  const sections: BodySection[] = bodyRead
    ? body.sections
    : data.flatMap((d) => (d.kind === 'text' ? [{ title: d.block, parts: [] }] : []));
  // Those drawn now: a datum of a cell whose questions the card names stands only while a question of the cell waits
  // for an answer (`cardData`).
  // default: a section the card does not name, as one of the made-up body, stands.
  const shownSections = sections.filter((s) => data.find((d) => d.block === s.title)?.stands ?? true);
  // What a section with nothing in it says.
  const nothingYet = bodyRead ? ITEM_WINDOW_WORDS.nothingWritten : READ_WORDS.reading;
  // The questions put to the owner, those withdrawn too, once the texts that may point to them are read, or could not
  // be; each still to be answered with the option picked, by the version it answers.
  const [answers, setAnswers] = useState<Record<string, number | null>>({});
  const placed = (c: Choice) => mocksShown() || (c.asks !== undefined && readWith.has(c.asks.question));
  const questions = questionsShown(read?.questions, work)
    .filter(placed)
    // default: a question with no pick yet has none chosen.
    .map((c) => (settled(c) ? c : { ...c, chosen: answers[pickKey(c)] ?? null }));
  // Those still to answer.
  const toAnswer = questions.filter((q) => !settled(q));
  // Whether a question has its answer: an option picked.
  const answered = (q: Choice) => q.chosen !== null;
  // Whether the card names the questions of the cell that asked a question: it then stands there and nowhere else, and
  // only while it waits for an answer: answered or withdrawn, it leaves the card.
  const onCard = (q: Choice) => data.some((d) => d.kind === 'questions' && d.cell === q.asks?.cell);
  const shownQuestions = questions.filter((q) => !settled(q) || !onCard(q));
  // The questions of the work's own the window draws, by their names, which a pointer names; and where each a text
  // points to is drawn, of those the card does not place: at the first pointer to it in the passages of the card's
  // sections and then in the messages an agent wrote, in the order the window draws them.
  const named = new Map(
    shownQuestions.flatMap((q): [string, Choice][] => (q.asks !== undefined ? [[q.asks.question, q]] : [])),
  );
  // A question stays where it was drawn while the text that holds it is drawn and points to it (`heldAt`).
  const heldWas = useRef<ReadonlyMap<string, string>>(new Map());
  const held = heldAt(
    [
      ...shownSections.flatMap((s) =>
        s.parts.flatMap((p, i): Pointing[] => (p.kind === 'text' ? [{ key: partKey(s.title, i), text: p.text }] : [])),
      ),
      ...talkShown.flatMap((m): Pointing[] => (m.from === 'owner' ? [] : [{ key: String(identity(m)), text: m.text }])),
    ],
    new Set(shownQuestions.flatMap((q) => (q.asks !== undefined && !onCard(q) ? [q.asks.question] : []))),
    heldWas.current,
  );
  useEffect(() => {
    heldWas.current = held;
  });
  // A press on an option of a question picks it, and a press on the one picked lets it go.
  const pickQuestion = (q: Choice, option: number) => {
    const key = pickKey(q);
    setAnswers((was) => ({ ...was, [key]: was[key] === option ? null : option }));
  };
  // The cell a question belongs to, and the line that cell runs on, as the version of the flow the work runs on names
  // it; none of a choice of the plan, which belongs to no cell.
  const askedBy = (q: Choice) => {
    const asks = q.asks;
    if (asks === undefined) return undefined;
    const cell = read?.outline.cells.find((c) => c.id === asks.cell);
    // default: a cell the outline lacks has no line.
    return { cell: asks.cell, line: cell?.line ?? null };
  };
  // A question's card, wherever it stands.
  const card = (q: Choice) => (
    <ChoiceBox
      p={q}
      by={askedBy(q)}
      pick={settled(q) ? undefined : (o) => pickQuestion(q, o)}
      discuss={() => discuss(q)}
      discussTitle={discussInto()}
      messages={about(q)}
      jump={jump}
      links={pointersOf(null)}
    />
  );
  // What the text of this key draws at its pointers: the card of each question it holds, and a link to any other
  // question that stands; a text of no key holds none.
  const pointersOf = (key: string | null): Pointers => ({
    hold: (name) => {
      const q = named.get(name);
      return key !== null && q !== undefined && held.get(name) === key ? card(q) : null;
    },
    link: (name) => (named.has(name) ? <QuestionLink name={name} show={() => showQuestion(name)} /> : null),
  });
  // Brings a question's card into view, by the key of the wait its answer ends, which it carries.
  const showQuestion = (name: string) =>
    // default: no element yet has no cards.
    [...(inner.current?.querySelectorAll<HTMLElement>('[data-wait]') ?? [])]
      .find((c) => c.dataset.wait === answerKey(name))
      ?.scrollIntoView({ block: 'center', behavior: 'smooth' });
  // The last section as drawn: its own parts, then the questions neither the card nor a text places; with no section,
  // those questions alone.
  const last = shownSections.at(-1);
  // default: no section has no parts.
  const own = last?.parts ?? [];
  const after = shownQuestions.filter((q) => !onCard(q) && !(q.asks !== undefined && held.has(q.asks.question)));
  const asked: Part[] = [...own, ...after];
  // What the card of the version the work runs on names, in its order: its data and the parts of every work, which the
  // window draws where the card puts them. A card that names no part is drawn as it always was: its sections, then the
  // talk.
  // default: an item not read yet has no card.
  const entries = useMemo(() => cardEntries(read?.outline.card ?? []), [read]);
  // A card that names a cell's questions or words is drawn by its names too, as those are no sections of text.
  const parted = entries.some((e) => e.kind !== 'datum') || data.some((d) => d.kind !== 'text');
  const talkAt = entries.findIndex((e) => e.kind === 'part' && e.part === 'talk');
  const talkNamed = talkAt >= 0;
  const beforeTalk = talkNamed ? entries.slice(0, talkAt) : entries;
  const afterTalk = talkNamed ? entries.slice(talkAt + 1) : [];
  // Whether the card puts the last section somewhere; where it does not, the questions it would hold stand at the end
  // of the body.
  const lastPlaced =
    last !== undefined &&
    entries.some(
      (e) => (e.kind === 'datum' && e.block === last.title) || (e.kind === 'section' && e.data.includes(last.title)),
    );
  // Whether the last section drawn stands in a section of the card that starts folded: the questions no text places
  // and the rulings, which it would hold, then stand in view at the end of the body instead, not folded away.
  const lastFolded =
    last !== undefined && entries.some((e) => e.kind === 'section' && e.folded && e.data.includes(last.title));
  // A press on an option of a question after the last section's own parts, by its place.
  const choose = (at: number, option: number) => {
    const q = after[at - own.length];
    if (q !== undefined) pickQuestion(q, option);
  };
  // The architect's questions in the talk drawn that wait for an answer, each by the message that asks it, with the
  // wait its answer ends, which its card carries, and the option the owner picked and has not sent, kept by the message
  // and the version it answers, as a cell's question's pick is.
  const itemWaits = new Map(
    waitsOf(work).flatMap((w): [number, string][] => (w.ends.kind === 'itemAnswer' ? [[w.ends.message, w.key]] : [])),
  );
  const [itemPicks, setItemPicks] = useState<Record<string, number | null>>({});
  const itemPickKey = (message: number, version: number) => `${message}/${version}`;
  const itemToAnswer = talkShown.flatMap((m) =>
    m.question !== undefined && m.question.answer === null && m.question.withdrawn === undefined && itemWaits.has(m.n)
      // default: a question with no pick yet has none chosen.
      ? [{ message: m.n, version: m.question.version, chosen: itemPicks[itemPickKey(m.n, m.question.version)] ?? null }]
      : [],
  );
  // A press on an option of the architect's question picks it, and a press on the one picked lets it go.
  const pickItemQuestion = (key: string, option: number) =>
    setItemPicks((was) => ({ ...was, [key]: was[key] === option ? null : option }));
  // An answer to the architect's question is sent, and the question read again, so that it shows as settled.
  const answerTalkQuestion = async (what: Extract<Act, { kind: 'answerItemQuestion' }>) => {
    await send(what);
    // default: a question the window no longer holds is read again where its number places it.
    const asked = cursor(talkNow.current?.messages.find((m) => m.words === undefined && m.n === what.message)) ?? what.message;
    await refreshTalkQuestion(what.message, what.version, asked);
  };
  // Every question picked is sent, from whichever card: each answer, one after another, as the option picked, counted
  // from one, to the version of the work's question or of the architect's. Those not picked stay as they stand.
  const answering = useSending((what: Act) =>
    what.kind === 'answerItemQuestion' ? answerTalkQuestion(what) : send(what),
  );
  const [sentFrom, setSentFrom] = useState<string | null>(null);
  const picked = toAnswer.filter(answered);
  const itemPicked = itemToAnswer.filter((q) => q.chosen !== null);
  const sendAnswers = async (from: string) => {
    setSentFrom(from);
    for (const q of picked) {
      if (q.asks === undefined) continue;
      const taken = await answering.send({
        kind: 'answer',
        question: q.asks.question,
        version: q.asks.version,
        // default: only the questions picked are sent, so a choice is always there and 0 is never taken.
        option: (q.chosen ?? 0) + 1,
      });
      if (!taken) return;
    }
    for (const q of itemPicked) {
      const taken = await answering.send({
        kind: 'answerItemQuestion',
        message: q.message,
        version: q.version,
        // default: only the questions picked are sent, so a choice is always there and 0 is never taken.
        option: (q.chosen ?? 0) + 1,
      });
      if (!taken) return;
    }
  };
  const answersToSend = {
    picked: picked.length + itemPicked.length,
    all: toAnswer.length + itemToAnswer.length,
    waiting: answering.waiting,
    refused: answering.refused,
    pressed: sentFrom,
    send: (from: string) => void sendAnswers(from),
  };
  // A passage selected in the body offers to be quoted, by a button just above it.
  const selected = () => {
    const sel = window.getSelection();
    // default: no selection is no text.
    const text = sel?.toString().trim() ?? '';
    const host = inner.current;
    if (sel === null || text === '' || host === null || sel.rangeCount === 0) {
      setOffer(null);
      return;
    }
    const at = sel.getRangeAt(0).getBoundingClientRect();
    const frame = host.getBoundingClientRect();
    setOffer({ x: at.left - frame.left + at.width / 2, y: at.top - frame.top, text });
  };
  // Each section of a datum the card names but the last, with the version it shows, who wrote it and when, and its
  // earlier versions a press away where it has them.
  const earlierOf = (block: string): ReactNode => {
    const versions = versionsShown(read, block);
    // default: made-up data gives every version of a datum, so those holding something are those given.
    const held = read?.blocks.find((b) => b.name === block)?.held ?? versions.length;
    return held > 1 ? <EarlierVersions block={block} versions={versions} held={held} reader={reader} /> : undefined;
  };
  // What the version of the flow the work runs on says of a block in place of the words the page says of every block.
  // default: a version that says nothing of the block says nothing in their place.
  const pageOf = (block: string): BlockPage => read?.outline.page?.[block] ?? {};
  // Of a datum in a section of the card, its earlier versions a press away, with no line of the version shown, which
  // stands over its text (`VersionLine`), in the words its block's file gives where it gives them.
  const earlierApart = (block: string): ReactNode => {
    const versions = versionsShown(read, block);
    // default: made-up data gives every version of a datum, so those holding something are those given.
    const held = read?.blocks.find((b) => b.name === block)?.held ?? versions.length;
    return held > 1 ? (
      <EarlierVersions block={block} versions={versions} held={held} reader={reader} words={pageOf(block)} apart />
    ) : undefined;
  };
  // Of a datum in a section of the card, the line of the version it shows, in the words its block's file gives where
  // it gives them.
  const versionLineOf = (block: string, muted: boolean, isNew = false): ReactNode => {
    const shown = versionsShown(read, block).at(-1);
    return shown === undefined ? null : <VersionLine version={shown} words={pageOf(block)} muted={muted} isNew={isNew} />;
  };
  const sectionOf = (s: BodySection, titled = true) => (
    <Section
      key={s.title}
      title={titled ? s.title : undefined}
      {...folds(s.title, shut.section(s.title))}
      isNew={sectionIsNew(news, s.title)}
      before={s.before}
      parts={s.parts}
      empty={nothingYet}
      pointers={(i) => pointersOf(partKey(s.title, i))}
      links={pointersOf(null)}
      askedBy={askedBy}
      earlier={titled ? earlierOf(s.title) : undefined}
    />
  );
  // The last section, which holds after its own parts the questions no text holds, and the rulings; with no section,
  // those alone.
  // `against` is the text it is lit against, where it is a later datum of a section of the card.
  const lastSectionOf = (titled: boolean, against?: string) => (
    <Section
      // default: with no section, the questions alone stand under no title.
      key={last?.title ?? ''}
      title={titled ? last?.title : undefined}
      {...(last === undefined ? {} : folds(last.title, shut.section(last.title)))}
      isNew={against !== undefined || (last !== undefined && sectionIsNew(news, last.title))}
      // default: a section that is no later datum of a card's section is lit against what the owner read.
      before={against ?? last?.before}
      parts={asked}
      keep={rulings.length > 0 || toAnswer.length > 0}
      empty={last === undefined ? undefined : nothingYet}
      choose={toAnswer.length > 0 ? choose : undefined}
      discuss={discuss}
      discussInto={discussInto}
      about={about}
      jump={jump}
      pointers={(i) => pointersOf(last === undefined ? null : partKey(last.title, i))}
      links={pointersOf(null)}
      askedBy={askedBy}
      earlier={last === undefined || !titled ? undefined : earlierOf(last.title)}
      after={
        <>
          {rulings.map((r) => (
            <RulingBox key={r.key} ruling={r} act={send} links={pointersOf(null)} />
          ))}
        </>
      }
    />
  );
  // The questions no text places and the rulings, at the end of the body, where the last section drawn stands in a
  // section of the card that starts folded.
  const unplaced = (
    <Section
      key="unplaced"
      parts={after}
      keep={rulings.length > 0}
      choose={(at, option) => {
        const q = after[at];
        if (q !== undefined) pickQuestion(q, option);
      }}
      discuss={discuss}
      discussInto={discussInto}
      about={about}
      jump={jump}
      links={pointersOf(null)}
      askedBy={askedBy}
      after={
        <>
          {rulings.map((r) => (
            <RulingBox key={r.key} ruling={r} act={send} links={pointersOf(null)} />
          ))}
        </>
      }
    />
  );
  // The latest page of the talk, read in place of an older page opened at a question.
  const readLatestTalk = () => {
    // default: a failed read leaves the current page in view and shows the error beside it.
    void loadTalk(item.number, { count: TALK_PAGE }).then(
      (page) => {
        setTalk(took(null, page, 'latest'));
        setTalkSaid((was) => was.filter((m) => m.n > page.latest));
        setTalkFailed(null);
      },
      (e: unknown) => setTalkFailed({ why: refusal(e), at: placeNow.current }),
    );
  };
  // An old reply retains its original block and version when marked.
  const talkPart = (
    <Talk
      key="talk"
      section={talkSection}
      {...folds(WINDOW_SECTIONS.talk, shut.talk && unreadTalk === 0 && quote === null)}
      work={work.number}
      pointers={(m) => pointersOf(m.from === 'owner' ? null : String(identity(m)))}
      reply={(role) => prepare(role)}
      roles={roles}
      messages={talkShown}
      count={talkCount}
      // default: a talk not read yet has nothing before the oldest held.
      earlier={talkHere?.earlier ?? (talkOldest ?? 1) - 1}
      onEarlier={() => talkBefore(TALK_PAGE)}
      // default: a talk with no messages held has its newest held at none, 0.
      onLatest={talkHere?.atQuestion === true ? readLatestTalk : undefined}
      read={talkHere !== null}
      failed={talkFailed === null ? null : talkFailed.why}
      isUnread={isUnread}
      followed={followed}
      mark={(m, readNow) => {
        if (m.words) {
          const of = { kind: 'reply' as const, block: m.words.block, at: Number(m.place) };
          mark(of, { ...of, version: m.words.version }, readNow);
        } else {
          const of = { kind: 'talk' as const, n: m.n };
          mark(of, of, readNow);
        }
      }}
      question={(m) => {
        if (m.question === undefined) return null;
        const picks = itemPickKey(m.n, m.question.version);
        return (
          <ItemQuestionCard
            key={`${m.n}-${m.question.version}`}
            question={m.question}
            wait={itemWaits.get(m.n)}
            // default: a question with no pick yet has none chosen.
            chosen={itemPicks[picks] ?? null}
            pick={(option) => pickItemQuestion(picks, option)}
            discuss={() => m.question !== undefined && quoteInto(m.question.ask, 'architect')}
          />
        );
      }}
    >
      <TalkBox
        address={address}
        offered={offered}
        after={talkAfter}
        say={(said) => sayInTalk(item.number, said)}
        sent={saidInTalk}
        quote={quote}
        unquote={() => takeQuote(quoteHeld)}
        box={talkBox}
      />
    </Talk>
  );

  // The section of a cell's questions the card names: those of its questions that wait for an answer, each answered
  // where it stands.
  const questionsOf = (d: CardDatum, titled = true) => {
    const waiting = shownQuestions.filter((q) => q.asks?.cell === d.cell);
    return (
      <Section
        key={d.block}
        title={titled ? d.block : undefined}
        {...folds(d.block, shut.section(d.block))}
        isNew={sectionIsNew(news, d.block)}
        parts={waiting}
        choose={(at, option) => {
          const q = waiting[at];
          if (q !== undefined) pickQuestion(q, option);
        }}
        discuss={discuss}
        discussInto={discussInto}
        about={about}
        jump={jump}
        links={pointersOf(null)}
        askedBy={askedBy}
      />
    );
  };

  // A datum drawn in a section of the card, with no fold of its own: a text with the questions no text places where it
  // is the last section drawn and stands in view, a cell's questions, or a cell's words. A text new as a whole is told
  // by the word New in its section's head, and the ground lies only under what changed in it.
  const inSection = (d: CardDatum): ReactNode => {
    if (d.kind === 'questions') return questionsOf(d, false);

    const s = shownSections.find((x) => x.title === d.block);
    if (s === undefined) return null;
    const drawn = s === last && !lastFolded ? lastSectionOf(false) : sectionOf(s, false);
    return <Fragment key={d.block}>{drawn}</Fragment>;
  };
  // The text of a section of the body, where it holds one.
  const textOf = (s: BodySection): string | undefined => {
    const part = s.parts.find((p) => p.kind === 'text');
    return part?.kind === 'text' ? part.text : undefined;
  };
  // A section of the card lights only the data that changed.

  const sectionPartOf = (e: Extract<CardEntry, { kind: 'section' }>, at: number): ReactNode => {
    const of = e.data.flatMap((block) => data.filter((d) => d.block === block));
    const [first, ...later] = of;
    if (first === undefined) return null;
    const frames = later.filter((d) => d.kind === 'text' && d.stands);
    const inFrame = (d: CardDatum) => d.kind !== 'text' && frames.some((f) => f.cell !== null && f.cell === d.cell);
    const loose = later.filter((d) => d.kind !== 'text' && d.stands && !inFrame(d));
    // The text of the version of the first datum shown, which a later text is lit against.
    const firstShown = shownSections.find((x) => x.title === first.block);
    const against = firstShown === undefined ? undefined : textOf(firstShown);
    const fresh = e.data.some((b) => sectionIsNew(news, b));
    return (
      <Fold
        key={at}
        title={e.title}
        isNew={e.data.some((b) => sectionIsNew(news, b))}
        section={cardSectionRefOf(e.title)}
        {...folds(e.title, e.folded || (shut.anyFolded && !fresh))}
        note={e.folded ? foldedNote(first.block) : undefined}
      >
        {versionLineOf(first.block, true)}
        {inSection(first)}
        {loose.map((d) => inSection(d))}
        {frames.map((f) => {
          const s = shownSections.find((x) => x.title === f.block);
          const drawn =
            s === undefined ? null : s === last && !lastFolded ? (
              lastSectionOf(false, against)
            ) : (
              <Section
                parts={s.parts}
                isNew={against !== undefined}
                before={against}
                pointers={(i) => pointersOf(partKey(s.title, i))}
                links={pointersOf(null)}
                askedBy={askedBy}
              />
            );
          return (
            <Fragment key={f.block}>
              <div className="cw-section-frame">
                {versionLineOf(f.block, false, sectionIsNew(news, f.block))}
                {drawn}
                {later.filter((d) => inFrame(d) && d.cell === f.cell).map((d) => inSection(d))}
              </div>
              {earlierApart(f.block)}
            </Fragment>
          );
        })}
        {earlierApart(first.block)}
      </Fold>
    );
  };
  // What a section folded at first says of its first datum in its head: how many lines its latest version holds, as
  // the engine counts them, and when it was written, or rewritten where it has earlier versions.
  const foldedNote = (block: string): string | undefined => {
    const shown = versionsShown(read, block).at(-1);
    // default: a block the page was not given has no count of its lines.
    const lines = read?.blocks.find((b) => b.name === block)?.lines ?? null;
    if (shown === undefined) return undefined;
    // default: made-up data gives every version of a datum, so those holding something are those given.
    const held = read?.blocks.find((b) => b.name === block)?.held ?? versionsShown(read, block).length;
    const when = held > 1 ? VERSION_WORDS.rewritten(ago(shown.time)) : VERSION_WORDS.written(ago(shown.time));
    return lines === null ? when : `${VERSION_WORDS.lines(lines)} · ${when}`;
  };
  // A run opened from what the work did is shown on the Step tab, asked for by its number.
  const openRun = (run: number) => {
    setRunAsked(run);
    setTab('step');
  };
  // What brings into view the section of the card that draws a datum, opening it where it is folded, with the
  // section's title; none where no section of the card draws it.
  const showOnCard = (block: string): { title: string; go: () => void } | null => {
    const e = entries.find((x) => x.kind === 'section' && x.data.includes(block));
    if (e?.kind !== 'section') return null;
    const go = () => {
      const section = cardSectionRefOf(e.title).current;
      if (section == null) return;
      section.querySelector<HTMLButtonElement>(':scope > .cw-fold-head[aria-expanded="false"]')?.click();
      section.scrollIntoView({ block: 'start', behavior: 'smooth' });
    };
    return { title: e.title, go };
  };
  // What the card names, each where it puts it: a section of a text, the last of them drawn holding the questions
  // neither the card nor a text places; the section of a cell's questions or of its words, while it stands; a part of
  // every work; or what the window says of a part it does not know.
  const drawEntry = (e: CardEntry, at: number): ReactNode => {
    switch (e.kind) {
      case 'datum': {
        const d = data.find((x) => x.block === e.block);
        if (d !== undefined && d.kind !== 'text') {
          if (!d.stands || d.cell === null) return null;
          return questionsOf(d);
        }
        const s = shownSections.find((x) => x.title === e.block);
        if (s === undefined) return null;
        return s === last ? lastSectionOf(true) : sectionOf(s);
      }
      case 'section':
        return sectionPartOf(e, at);
      case 'part':
        if (e.part === 'did') {
          return (
            <DidPart
              key={at}
              held={didHere}
              failed={didFailed === null ? null : didFailed.why}
              isNew={didNew}
              open={openRun}
              show={showOnCard}
              more={didMore}
              {...folds(WINDOW_SECTIONS.did, shut.part('did'))}
            />
          );
        }
        return null;
      case 'unknown':
        return (
          <p key={at} className="muted">
            {PART_WORDS.unknownPart(e.name)}
          </p>
        );
    }
  };
  // What stands at the end of the body, after what the card names last: the last section, where the card puts it
  // nowhere; and the questions no text places and the rulings, where the last section drawn is folded at first.
  const bodyEnd = (
    <>
      {!lastPlaced && lastSectionOf(true)}
      {lastFolded && unplaced}
    </>
  );

  return (
    <StopsContext.Provider value={{ ...walk, answers: answersToSend }}>
      <div className="cw-item" ref={inner} onClick={chooseStop}>
        <header className="drawer-head">
          <span className="drawer-id">{itemName(item.number)}</span>
          <h2 className="drawer-title">
            {titleHref !== undefined ? (
              <a className="cw-title-link" href={titleHref} title={ITEM_WINDOW_WORDS.openInConsole}>
                <ItemTitle item={item} />
              </a>
            ) : (
              <button type="button" className="cw-title-link" title={ITEM_WINDOW_WORDS.showInTree} onClick={onTitle}>
                <ItemTitle item={item} />
              </button>
            )}
          </h2>
          {item.project !== null && <span className="drawer-belongs mono">{item.project}</span>}
          {item.account != null && (
            <span className="drawer-belongs mono" title={ITEM_WINDOW_WORDS.account}>
              {`${item.account.account} (${item.account.program})`}
            </span>
          )}
          {item.holdsBeforeMerge === true && (
            <span className="drawer-belongs" title={ITEM_WINDOW_WORDS.holdsTitle}>
              {ITEM_WINDOW_WORDS.holds}
            </span>
          )}
        </header>
        <ItemLine
          item={item}
          tier={mock.tier}
          level={
            <LevelMark
              // default: a work with no level shows none.
              level={work.level ?? null}
              // default: a work with no raise has none.
              raise={work.raise ?? 0}
              // default: a work with no held level shows none.
              held={work.held ?? null}
              // default: a work with no cell level shows none.
              cellLevel={work.cellLevel ?? null}
            />
          }
        >
          <Progress w={work} />
        </ItemLine>
        <WorkLine w={work} page={read} />
        <ReasonLine w={work} page={read} />
        {!ended(work) && <QueueLine item={item} />}
        {!ended(work) && (
          <Acts
            key={work.number}
            work={work.number}
            item={item.number}
            // default: an item an engine too old to say its hold gives is not on hold.
            hold={item.hold ?? null}
            act={send}
            change={source.changeItems}
          />
        )}
        <StopCards work={work} act={send} />
        <div className="drawer-body">
          <div className="cw-tabs">
            <Tabs
              label={ITEM_WINDOW_WORDS.windowShows}
              choices={WINDOW_TABS.map((value) => ({ value, name: ITEM_TAB_NAMES[value] }))}
              value={tab}
              onChange={setTab}
            />
          </div>
          {actRefused !== null && <p className="failed small">{actRefused}</p>}
          {tab === 'step' ? (
            read === null ? (
              <WorkNotRead page={page} />
            ) : (
              <ChosenRound.Provider value={roundShown}>
                <StepTab page={read} row={stepRow} run={runAsked} reader={reader} shown={open} />
              </ChosenRound.Provider>
            )
          ) : tab === 'usage' ? (
            read === null ? <WorkNotRead page={page} /> : <UsageTab page={read} />
          ) : tab === 'work' ? (
            <WorkFacts w={work} verdicts={mock.verdicts} reader={reader} />
          ) : (
            <>
              {/* The card's sections are the work's: where it could not be read, the tab says why. */}
              {page !== null && 'failed' in page && <WorkNotRead page={page} />}
              {parted ? (
                <>
                  <div className="cw-body" onMouseUp={selected}>
                    {bodyFailed !== null && (
                      <p className="failed small">{ITEM_WINDOW_WORDS.couldNotReadItem(bodyFailed)}</p>
                    )}
                    {beforeTalk.map(drawEntry)}
                    {afterTalk.length === 0 && bodyEnd}
                  </div>
                  {talkNamed && talkPart}
                  {afterTalk.length > 0 && (
                    <div className="cw-body" onMouseUp={selected}>
                      {afterTalk.map(drawEntry)}
                      {bodyEnd}
                    </div>
                  )}
                </>
              ) : (
                <div className="cw-body" onMouseUp={selected}>
                  {bodyFailed !== null && <p className="failed small">{ITEM_WINDOW_WORDS.couldNotReadItem(bodyFailed)}</p>}
                  {shownSections.slice(0, -1).map((s) => sectionOf(s))}
                  {lastSectionOf(true)}
                </div>
              )}
              {offer !== null ? (
                <button
                  type="button"
                  className="button cw-quote-offer"
                  style={{ left: offer.x, top: offer.y }}
                  onMouseDown={(e: MouseEvent) => e.preventDefault()}
                  title={QUOTE_WORDS.intoTalk}
                  onClick={() => {
                    quoteInto(offer.text);
                    setOffer(null);
                    window.getSelection()?.removeAllRanges();
                  }}
                >
                  <QuoteSign />
                  {ITEM_WINDOW_WORDS.quote}
                </button>
              ) : null}
              {!talkNamed && talkPart}

              {/* The record of changes is read now and then, so it starts folded, a press away. */}
              <ChangesPart
                work={work.number}
                entries={read === null ? null : read.record}
                {...folds(WINDOW_SECTIONS.changes, true)}
              />
            </>
          )}
        </div>
      </div>
    </StopsContext.Provider>
  );
}

/// A pointer to a question drawn elsewhere in the window: the question's name, as the text wrote it, a link that
/// brings its card into view.
function QuestionLink({ name, show }: { name: string; show: () => void }) {
  return (
    <button type="button" className="link mono cw-pointer" title={SHOW_QUESTION} onClick={show}>
      {name}
    </button>
  );
}

/// The sign of a quote, 12 pixels square, as Primer's octicon.
function QuoteSign() {
  return (
    <svg width="12" height="12" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
      <path d="M1.75 2.5h10.5a.75.75 0 0 1 0 1.5H1.75a.75.75 0 0 1 0-1.5Zm4 5h8.5a.75.75 0 0 1 0 1.5h-8.5a.75.75 0 0 1 0-1.5Zm0 5h8.5a.75.75 0 0 1 0 1.5h-8.5a.75.75 0 0 1 0-1.5ZM2.5 7.75v6a.75.75 0 0 1-1.5 0v-6a.75.75 0 0 1 1.5 0Z" />
    </svg>
  );
}

/// The sign of a cross, 12 pixels square, as Primer's octicon.
function CrossSign() {
  return (
    <svg width="12" height="12" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
      <path d="M3.72 3.72a.75.75 0 0 1 1.06 0L8 6.94l3.22-3.22a.749.749 0 0 1 1.275.326.749.749 0 0 1-.215.734L9.06 8l3.22 3.22a.749.749 0 0 1-.326 1.275.749.749 0 0 1-.734-.215L8 9.06l-3.22 3.22a.751.751 0 0 1-1.042-.018.751.751 0 0 1-.018-1.042L6.94 8 3.72 4.78a.75.75 0 0 1 0-1.06Z" />
    </svg>
  );
}

/// The item's title, in the look the page gives a cancelled item's title everywhere (`.title-cancelled`) where it was
/// cancelled, so that the window says it as the item's card in the tree does.
function ItemTitle({ item }: { item: Item }) {
  return <span className={standingOf(item) === 'cancelled' ? 'title-cancelled' : undefined}>{item.title}</span>;
}

/// The item's line: where it stands, and when it was added; at its right, what follows it (its work's progress). The
/// items it waits for are said once, on its work's line.
function ItemLine({
  item,
  tier,
  level,
  children,
}: {
  item: Item;
  tier: string | null;
  /// The level its work's cell runs at, as the card writes it under its number, after the item's standing.
  level: ReactNode;
  children?: ReactNode;
}) {
  const standing = standingOf(item);
  return (
    <Line tone={standing} word={ITEM_STANDING_WORDS[standing]}>
      {level}
      {tier !== null ? <span className="muted">{ITEM_WINDOW_WORDS.tier(tier)}</span> : null}
      <span className="muted">{ITEM_WINDOW_WORDS.added(ago(item.added))}</span>
      {children}
    </Line>
  );
}

/// How far the work has come and where its time went, together at the right end of the item's line, which its own
/// line, holding the cell's title, has no room left for: the cell it stands at, by its id, before the strip.
function Progress({ w }: { w: Summary }) {
  const { cell } = stateOf(w);
  return (
    <span className="cw-progress">
      <span className="cw-at">
        {cell !== null && <span className="mono muted">{cell}</span>}
        <Strip work={w} />
      </span>
      <span className="cw-track">
        <TimeTrack
          // default: made-up data that gives no bar draws an empty track, and the engine always gives one.
          spans={barSpans(w.bar ?? '', w.barLots)}
          note={w.barSpan === undefined ? undefined : spanWords(w.barSpan)}
        />
      </span>
    </span>
  );
}

/// The reason of a work's present state, as a person or the engine gave it: its words, who gave it and when, and what
/// pointing at it says it is.
export type StateReason = { text: string; by: Actor | null; time: number; title: string };

/// The reason of the work's present state that no other part of the window says: where its item's hold keeps it from
/// its next round, why the hold was put on, by whom and when, naming the item it was put on where that is another;
/// where its item was cancelled, or ended as merged outside the engine, why, by whom and when, as the latest such step
/// of the work's records says it, while the work's page is read. None for a state that carries no reason, for a cancel
/// or an end whose maker gave none, and for the engine's pause, whose reason its stop card says with the button that
/// ends it.
export function reasonOf(w: Pick<Summary, 'item' | 'now'>, page: WorkPage | null): StateReason | null {
  const now = w.now;
  if (now.kind === 'onHold') {
    const { from, reason, by, time } = now.hold;
    const title = from === w.item ? HOLD_WORDS.reasonTitle : HOLD_WORDS.reasonWithTitle(from);
    // default: a hold kept before who put it on was kept names no one, which `Who` says.
    return { text: reason, by: by ?? null, time, title };
  }
  // The work's page says the end only where it was read after it.
  if (page === null || (now.kind !== 'cancelled' && now.kind !== 'merged') || page.summary.now.kind !== now.kind) {
    return null;
  }
  const ended = page.steps.findLast((s) => s.kind === 'cancelled' || s.kind === 'mergedOutside' || s.kind === 'reopened');
  const kind = now.kind === 'cancelled' ? 'cancelled' : 'mergedOutside';
  if (ended === undefined || ended.kind !== kind || ended.why === null || ended.why.trim() === '') return null;
  const title = kind === 'cancelled' ? CANCELLED_WHY.title : MERGED_OUTSIDE_WHY;
  // default: a step kept before who made it was kept names no one, which `Who` says.
  return { text: ended.why, by: ended.actor ?? null, time: ended.time, title };
}

/// The reason of the work's present state ([`reasonOf`]), whole, on a line of its own under the item's line and the
/// work's, which say the state: the reason in the text's colour, as the reason given, then who gave it and when, muted,
/// as the item's record says who did a thing. No line where the state carries no reason.
function ReasonLine({ w, page }: { w: Summary; page: WorkPage | null }) {
  const reason = reasonOf(w, page);
  if (reason === null) return null;
  return (
    <p className="cw-reason">
      <span title={reason.title}>
        <Coded text={reason.text} />
      </span>
      <span className="muted">{REASON_WORDS.by}</span>
      <Who by={reason.by} />
      <span className="muted">{REASON_WORDS.at}</span>
      <span className="mono muted" title={fullTime(reason.time)}>
        {clock(reason.time)}
      </span>
    </p>
  );
}

/// Why the item's work goes first in its project's merge queue, who put it there and when, on a line of its own like
/// the reason of a state. No line where it is not first.
function QueueLine({ item }: { item: Item }) {
  const put = item.queueFirst;
  if (put == null) return null;
  return (
    <p className="cw-reason">
      <span title={QUEUE_WORDS.reasonTitle}>
        {QUEUE_WORDS.lead}
        {put.reason !== null && <Coded text={put.reason} />}
      </span>
      <span className="muted">{REASON_WORDS.by}</span>
      {/* default: a change that kept no maker names no one, which `Who` says. */}
      <Who by={put.by ?? null} />
      <span className="muted">{REASON_WORDS.at}</span>
      <span className="mono muted" title={fullTime(put.time)}>
        {clock(put.time)}
      </span>
    </p>
  );
}

/// The work's state line, one line, the same part for every state: its dot and the word of its state, the calls of
/// tools it waits for with a link to where each runs, and how long it has waited for them, and where its item is on
/// hold with another, the item the hold was put on, a link to it; the cell it stands at where the engine's state names
/// one, as a cell is shown everywhere; where it waits for the items its item depends on, on hold or not, which, as the
/// engine gives them, those cancelled said so; the work; its pull request, where it has one, a link to it on the host
/// of its repository; and at its right end, where the work changed lines, those it added and removed, as its card says
/// them. Why the work stands as it does is said on a line of its own (`ReasonLine`).
function WorkLine({ w, page }: { w: Summary; page: WorkPage | null }) {
  const { tone, cell } = stateOf(w);
  const time = useNow(tone === 'calling');
  const now = w.now;
  const items = (now.kind === 'waits' || now.kind === 'onHold' ? now.on : []).filter((x) => x.kind === 'items');
  const lines = linesOf(w);
  return (
    <Line tone={tone} word={w.mq === undefined ? <Parts parts={stateParts(w, time)} /> : mqWords(w.mq, w.number)}>
      {tone === 'calling' && <CallsTook work={w} />}
      {cell !== null && <CellName cell={cell} page={page} />}
      {items.map((x, i) => (
        <span key={i} className="muted">
          {waitedWords(x)}
        </span>
      ))}
      <a href={`#/works/${w.number}`} className="link mono" title={ITEM_WINDOW_WORDS.open(workName(w.number))}>
        {workName(w.number)}
      </a>
      {w.pull != null && (
        <a
          href={w.pull.url}
          className="link mono"
          target="_blank"
          rel="noreferrer"
          title={ITEM_WINDOW_WORDS.openPull(w.pull.number)}
        >
          {ITEM_WINDOW_WORDS.pullNumber(w.pull.number)}
        </a>
      )}
      {lines !== null && (
        <span className="cw-lines">
          <LinesChanged added={lines.added} removed={lines.removed} files={lines.files} />
        </span>
      )}
    </Line>
  );
}

/// The words of an act that asks the owner why before it is sent: its button and what it does on pointing at it; the
/// question, what the act does, the box's label and what it asks for; the button that confirms it, and what the confirm
/// says while there is no reason; and what the act's box and both buttons say while it is sent. Every such box is closed
/// by the same Cancel (`ASK_CANCEL`).
type ReasonedWords = {
  trigger: string;
  title: string;
  question: string;
  does: string;
  reason: string;
  why: string;
  confirm: string;
  needReason: string;
  pending: string;
};

/// The words of a cancel, as the one form of an act that asks why says them.
const CANCEL_ASKED: ReasonedWords = { ...CANCEL_WORK, does: CANCEL_DOES, why: CANCEL_WHY };

/// The state of an act that asks why: whether its box shows, the reason the owner has typed, and where focus goes as
/// the box opens and closes. `asking` is whether the owner has the box open, and `ask` opens or closes it; the box also
/// shows while the act is sent, and opens again where the act is refused. The reason stays under `key` until the act is
/// sent (principle typed-words-are-kept).
function useReasoned(key: string, words: ReasonedWords, asking: boolean, ask: (open: boolean) => void) {
  const draft = useDraft(key);
  const [wasWaiting, setWasWaiting] = useState(draft.waiting);
  if (wasWaiting !== draft.waiting) {
    setWasWaiting(draft.waiting);
    if (!draft.waiting) ask(draft.refused !== null);
  }
  const showing = asking || draft.waiting;
  const blank = draft.text.trim() === '';
  const trigger = useRef<HTMLButtonElement>(null);
  const reason = useRef<HTMLTextAreaElement>(null);
  const pending = useRef<HTMLSpanElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const focusedOnRemoval = useRef(false);
  const previous = useRef({ showing: false, waiting: false });
  const boxRef = useCallback((node: HTMLDivElement | null) => {
    const shown = box.current;
    // The browser clears focus when the box is removed.
    if (node === null && shown !== null) focusedOnRemoval.current = shown.contains(shown.ownerDocument.activeElement);
    box.current = node;
  }, []);
  useLayoutEffect(() => {
    const before = previous.current;
    previous.current = { showing, waiting: draft.waiting };
    const shown = box.current;
    const restore = focusedOnRemoval.current;
    focusedOnRemoval.current = false;
    const lost = () => {
      const doc = trigger.current?.ownerDocument;
      return doc !== undefined && (doc.activeElement === null || doc.activeElement === doc.body);
    };
    if (draft.waiting) pending.current?.focus();
    else if (shown !== null && (!before.showing || shown.contains(shown.ownerDocument.activeElement))) reason.current?.focus();
    // A box closed while it held the focus gives it back to its button, unless the other act's box, which replaced
    // it, has taken it.
    else if (!showing && before.showing && restore && lost()) trigger.current?.focus();
  }, [draft.waiting, showing]);
  return { draft, ask, showing, blank, trigger, reason, pending, boxRef, words };
}

/// The button of an act that asks why, which opens its box, or brings the owner to the box where it is open. While an
/// act is sent, `sending` says so, and neither act's button can be pressed.
function ReasonedButton({ asked, sending }: { asked: ReturnType<typeof useReasoned>; sending: string | null }) {
  const { ask, showing, trigger, reason, words } = asked;
  return (
    <Button
      ref={trigger}
      title={sending === null ? words.title : sending}
      disabled={sending !== null}
      onClick={() => (showing ? reason.current?.focus() : ask(true))}
    >
      {words.trigger}
    </Button>
  );
}

/// The box of an act that asks why, under the acts row, in the page's plain frame: the question and what the act does,
/// the reason, then the confirm, which sends the act for the reason typed, and Cancel, which closes the box, as Escape
/// does, changing nothing and keeping the reason; while the act is sent, what it waits for; and why it was refused
/// (decision an-items-acts-ask-in-a-framed-box-under-them).
function ReasonedBox({ asked, send }: { asked: ReturnType<typeof useReasoned>; send: (why: string) => Promise<unknown> }) {
  const { draft, ask, blank, reason, pending, boxRef, words } = asked;
  return (
    <div
      className="cw-ask"
      ref={boxRef}
      role="group"
      aria-label={draft.waiting ? words.pending : words.question}
      onKeyDown={(e) => {
        if (e.key !== 'Escape') return;
        e.preventDefault();
        e.stopPropagation();
        if (!draft.waiting) ask(false);
      }}
    >
      <span className="small" role={draft.waiting ? 'status' : undefined} tabIndex={-1} ref={pending}>
        {draft.waiting ? words.pending : <>{words.question} {words.does}.</>}
      </span>
      <DraftTextarea
        ref={reason}
        draft={draft}
        rows={2}
        aria-label={words.reason}
        placeholder={words.why}
        readOnly={draft.waiting}
      />
      <div className="cw-ask-acts">
        <Button
          disabled={draft.waiting || blank}
          title={draft.waiting ? words.pending : blank ? words.needReason : words.title}
          onClick={() => {
            void draft.send(send).then((done) => {
              if (done !== null) ask(false);
            });
          }}
        >
          {words.confirm}
        </Button>
        <Button disabled={draft.waiting} title={draft.waiting ? words.pending : ASK_CANCEL.title} onClick={() => ask(false)}>
          {ASK_CANCEL.label}
        </Button>
      </div>
      {draft.refused !== null && <p className="failed small" role="status">{draft.refused}</p>}
    </div>
  );
}

/// The acts that ask why, by the box each opens.
type Asked = 'hold' | 'cancel';

/// What the owner does to the work and its item, each asking why in a box under the acts row: put the item on hold, a
/// project's root as any, or take its own hold off; and cancel the work and its item. An item on hold with another is
/// put on a hold of its own, which keeps it on hold when the other is let go, and says so on pointing at it; the other's
/// hold is taken off that item. One box shows at a time: pressing the other act's button puts its box in place of the
/// open one, each keeping its reason. An engine pause is let on from its card.
function Acts({ work, item, hold, act, change }: {
  work: number;
  item: number;
  hold: ItemHold | null;
  act: (what: Act) => Promise<unknown>;
  change: ((changes: ItemChanges) => Promise<unknown>) | undefined;
}) {
  const own = hold !== null && hold.from === item;
  const holdWords = own
    ? HOLD_WORDS.unhold
    : hold === null
      ? HOLD_WORDS.hold
      : { ...HOLD_WORDS.hold, title: HOLD_WORDS.holdWithTitle(hold.from) };
  const [open, setOpen] = useState<Asked | null>(null);
  const asker = (which: Asked) => (on: boolean) => setOpen((was) => (on ? which : was === which ? null : was));
  const holding = useReasoned(holdKey(item), holdWords, open === 'hold', asker('hold'));
  const cancelling = useReasoned(cancelKey(work), CANCEL_ASKED, open === 'cancel', asker('cancel'));
  const sending = holding.draft.waiting ? holdWords.pending : cancelling.draft.waiting ? CANCEL_ASKED.pending : null;
  // The hold is a change of the item, kept with the reason given; a source that changes no items refuses it.
  const sendHold = (why: string): Promise<unknown> =>
    change === undefined
      ? Promise.reject(new Error(HOLD_WORDS.cannot))
      : change({ why, changes: [own ? { kind: 'unhold', item } : { kind: 'hold', item, why }] });
  return (
    <>
      <div className="acts cw-acts">
        <ReasonedButton asked={holding} sending={sending} />
        <ReasonedButton asked={cancelling} sending={sending} />
      </div>
      {holding.showing && <ReasonedBox asked={holding} send={sendHold} />}
      {cancelling.showing && <ReasonedBox asked={cancelling} send={(why) => act({ kind: 'cancel', why })} />}
    </>
  );
}

/// The work's stops that are not drawn in its body, each a card under the state line in the look of every stop: what
/// the engine's list says it waits on the owner for, one sentence of why and the button that ends it, each saying on
/// pointing at it what it does; and a fault, a state that cannot be worked out or a stall, which no one waits on, with
/// what is wrong.
function StopCards({ work, act }: { work: Summary; act: (what: Act) => Promise<unknown> }) {
  // The wait whose button was pressed: from the press until the work's next read no longer has it, its button stays
  // disabled, so that the press shows at once and the button does not come back before its card goes.
  const [sent, setSent] = useState<string | null>(null);
  const [refused, setRefused] = useState<string | null>(null);
  const now = work.now;
  const stuck = now.kind === 'fault' || now.kind === 'broken' ? now.words : now.kind === 'stalled' ? now.why : null;
  const waits = waitsOf(work).filter((w) => !drawnInBody(w));
  const stands = sent !== null && waits.some((w) => w.key === sent);
  useEffect(() => {
    if (sent !== null && !stands) setSent(null);
  }, [sent, stands]);
  const send = (key: string, what: Act) => {
    if (stands) return;
    setSent(key);
    setRefused(null);
    // default: the refusal is said to the owner by `setRefused`.
    act(what).catch((e: unknown) => {
      setSent(null);
      setRefused(refusal(e));
    });
  };
  if (waits.length === 0 && stuck === null) return null;
  return (
    <div className="cw-waits">
      {stuck !== null && <StopCard why={stuck} />}
      {waits.map((w) => (
        <StopCard key={w.key} wait={w.key} why={w.why} who={waitMakersLine(w.architect)}>
          <WaitButton wait={w} waiting={stands} send={(what) => send(w.key, what)} />
        </StopCard>
      ))}
      {refused !== null && <p className="failed small">{refused}</p>}
    </div>
  );
}

/// A stop of a work, the one look of every stop: on the red tint, framed in red; its reason as the engine gives it, its
/// marked names and values in the monospace and the rest plain text, then what stands under it and the buttons that
/// end it, inside the card.
function StopCard({ wait, why, who, children }: { wait?: string; why: string; who?: string; children?: ReactNode }) {
  const lit = useChosen(wait);
  return (
    <div className="cw-part">
      <div className={`cw-choice cw-choice-holds${lit}`} data-wait={wait}>
        <div className="cw-choice-q">
          <p>
            <Coded text={why} />
            {who === undefined ? null : <> {who}</>}
          </p>
        </div>
        {children}
        <NextStop at={wait} />
      </div>
    </div>
  );
}

/// The button that ends a wait, inside its card, saying on pointing at it what it does; for what no control of the
/// page does, what the owner does, in the engine's words.
function WaitButton({ wait, waiting, send }: { wait: Wait; waiting: boolean; send: (what: Act) => void }) {
  const ends = wait.ends;
  if (ends.kind === 'outside') return <p className="cw-stop-do">{ends.what}</p>;
  const todo = actOf(ends);
  const words = ENDS_WORDS[ends.kind];
  if (todo === null || !('label' in words)) return null;
  return (
    <>
      {ends.kind === 'resume' && ends.canDeliver === true && (
        <p className="cw-stop-do">{ENDS_WORDS.resume.delivery}</p>
      )}
      <div className="cw-stop-acts">
        <Button title={words.title} disabled={waiting} onClick={() => send(todo)}>
          {words.label}
        </Button>
      </div>
    </>
  );
}

/// Where why a work is to be cancelled is kept while it is typed.
const cancelKey = (work: number) => `wf-agents.console-cancel.${work}`;

/// Where the reason the owner types for a hold of the item, or for taking its hold off, is kept until it is sent.
const holdKey = (item: number) => `wf-agents.console-hold.${item}`;

function Section({
  title,
  isNew = false,
  before,
  shut = false,
  onTurn,
  parts,
  keep = false,
  choose,
  discuss,
  discussInto,
  about,
  jump,
  after,
  empty,
  pointers,
  links,
  askedBy,
  earlier,
}: {
  /// Its name, over it; with none, its parts are drawn with no fold.
  title?: string;
  /// Whether the engine says it is new to the owner: its fold then stands as new (`Fold`).
  isNew?: boolean;
  /// The text of the version of it the engine counts as read, where it says there is one: a new section is then lit
  /// only where its text differs from it (`changedSince`), and whole where it does not differ in every part.
  before?: string;
  /// Whether its fold is drawn folded at first, and what is told of each press of its head (`Fold`).
  shut?: boolean;
  onTurn?: (open: boolean) => void;
  parts: Part[];
  /// Draws the section with no parts, for what stands under them.
  keep?: boolean;
  /// Picks an option of a question.
  choose?: (at: number, option: number) => void;
  /// Takes a choice to Agents.
  discuss?: (c: Choice) => void;
  /// What the Discuss button of a choice says of the box it goes into.
  discussInto?: (c: Choice) => string;
  /// The messages about a choice, by where they stand.
  about?: (c: Choice) => number[];
  /// Brings a message into view.
  jump?: (at: number) => void;
  /// What stands under its parts, inside the section, and is folded away with it.
  after?: ReactNode;
  /// What the section says, muted, where it has no parts; where this is not given, it is not drawn.
  empty?: string;
  /// What a passage of it, by its place, draws at its pointers to the questions.
  pointers?: (at: number) => Pointers;
  /// What a choice's words draw at theirs: links alone.
  links?: Pointers;
  /// The cell a choice belongs to, and the line it is on; none where it belongs to no cell.
  askedBy?: (c: Choice) => { cell: string; line: string | null } | undefined;
  /// Who wrote the version shown and when, with its earlier versions a press away, drawn after its last passage, or
  /// first where it has none.
  earlier?: ReactNode;
}) {
  const text = parts.findIndex((p) => p.kind === 'text');
  const lastText = parts.findLastIndex((p) => p.kind === 'text');
  const part = parts[text];
  const written = part?.kind === 'text' ? part.text : undefined;
  // What changed is worked out once for the texts, not at each draw of the window, which draws often.
  const lit = useMemo(
    () => (isNew && before !== undefined && written !== undefined ? changedSince(before, written) : null),
    [isNew, before, written],
  );
  if (parts.length === 0 && !keep && empty === undefined) return null;
  const drawn = (
    <>
      {parts.length === 0 && empty !== undefined ? <p className="muted">{empty}</p> : null}
      {lastText < 0 && earlier}
      {parts.map((p, i) => (
        <Fragment key={i}>
          <div className="cw-part">
            {p.kind === 'text' ? (
              // default: no lit mark lights nothing.
              <Markdown text={p.text} pointers={pointers?.(i)} lit={i === text ? (lit ?? undefined) : undefined} />
            ) : (
              <ChoiceBox
                p={p}
                by={askedBy?.(p)}
                links={links}
                pick={choose === undefined || settled(p) ? undefined : (o) => choose(i, o)}
                discuss={discuss === undefined ? undefined : () => discuss(p)}
                discussTitle={discussInto === undefined ? undefined : discussInto(p)}
                // default: a part nothing is said about has no messages.
                messages={about?.(p) ?? []}
                jump={jump}
              />
            )}
          </div>
          {i === lastText && earlier}
        </Fragment>
      ))}
      {parts.length > 0 || keep ? after : null}
    </>
  );
  return title === undefined ? (
    drawn
  ) : (
    <Fold title={title} isNew={isNew} shut={shut} onTurn={onTurn}>
      {drawn}
    </Fold>
  );
}

/// The options of a card that offers them, drawn as choices and told apart by shape from what stands above them: under
/// a hairline, each a grey frame with a radio mark at its left, the one picked framed in the accent with its mark
/// filled; the one recommended tagged. Each option is one button, in which no link can stand, so the number of an item
/// in its words is plain here and a link once the question is settled (`Settled`).
function Options({ options, chosen, recommended = null, pick, code = false }: {
  options: { label: string; detail: string }[];
  chosen: number | null;
  recommended?: number | null;
  pick?: (option: number) => void;
  /// Whether each label is a key and its value, set in the monospace as the files write it.
  code?: boolean;
}) {
  return (
    <div className="cw-options" role="radiogroup">
      {options.map((o, i) => (
        <button
          key={o.label}
          type="button"
          role="radio"
          disabled={pick === undefined}
          aria-checked={chosen === i}
          aria-pressed={chosen === i}
          className={chosen === i ? 'cw-option on' : 'cw-option'}
          onClick={() => pick?.(i)}
        >
          <span className="cw-radio" aria-hidden="true" />
          <span className="cw-option-text">
            <span className="cw-option-label">
              {code ? <code>{o.label}</code> : o.label}
              {recommended === i ? <span className="tag cw-tag">{ITEM_WINDOW_WORDS.recommended}</span> : null}
            </span>
            {o.detail !== '' && <span className="cw-option-detail">{o.detail}</span>}
          </span>
        </button>
      ))}
    </div>
  );
}

/// The options of a question answered, which is settled: under the same hairline, each its words alone, with nothing
/// that can be pressed; the one taken in the text's colour, marked at its left by a drawn tick that says on pointing at
/// it that it was taken, the others muted; the one recommended tagged. Nothing here is a button, so the number of an
/// item in an option's words is a link, as in the other texts of the window.
function Settled({ options, chosen, recommended, actor }: {
  options: { label: string; detail: string }[];
  chosen: number | null;
  recommended: number | null;
  actor: Actor | null | undefined;
}) {
  const titles = useItemTitles();
  return (
    <ul className="cw-options">
      {options.map((o, i) => (
        <li key={o.label} className={chosen === i ? 'cw-settled cw-settled-taken' : 'cw-settled'}>
          {chosen === i ? <TickSign words={optionTakenBy(actor)} /> : <span className="cw-tick" aria-hidden="true" />}
          <span className="cw-option-text">
            <span className="cw-option-label">
              {linkItemNumbers(o.label, titles)}
              {recommended === i ? <span className="tag cw-tag">{ITEM_WINDOW_WORDS.recommended}</span> : null}
            </span>
            {o.detail !== '' && <span className="cw-option-detail">{linkItemNumbers(o.detail, titles)}</span>}
          </span>
        </li>
      ))}
    </ul>
  );
}

/// The tick that marks the option taken, the page's tick (`TICK`), as wide as an option's radio mark.
function TickSign({ words }: { words: string }) {
  return (
    <svg
      className="cw-tick"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="3"
      role="img"
      aria-label={words}
    >
      <title>{words}</title>
      <path d={TICK} />
    </svg>
  );
}

/// A time as a style gives it, in milliseconds: `240ms` or `0.24s`; none where it says neither.
function millisecondsOf(value: string): number {
  const said = /^([+-]?(?:\d+\.?\d*|\.\d+))(ms|s)$/.exec(value.trim());
  return said === null ? 0 : Number.parseFloat(said[1]) * (said[2] === 's' ? 1000 : 1);
}

/// A question: a press on an option picks it, on another changes the pick, and on the one picked lets it go, until it is
/// answered; once answered, it is settled, and its options are words with the one taken marked. A question to answer
/// ends with the buttons Next, which goes to the work's next, Send, which sends every question picked, and Discuss,
/// which takes it to Agents, answered or not; under its options, how many messages are about it, which brings the first
/// into view. A question the engine's list names holds the work, at its cell or at the merge: on the
/// red tint, framed in red, the look of every stop.
function ChoiceBox({ p, by, pick, discuss, discussTitle, messages, jump, links, ownerWait, reason, withdrawn }: {
  p: Choice;
  /// The cell it belongs to and the line that cell is on; none of a choice of the plan, which belongs to no cell.
  by?: { cell: string; line: string | null };
  pick?: (option: number) => void;
  discuss?: () => void;
  /// What the Discuss button says of the box its question goes into, when pointed at.
  discussTitle?: string;
  messages: number[];
  jump?: (at: number) => void;
  /// What its words draw at a pointer to another question: a link.
  links?: Pointers;
  /// The wait of the architect's question it shows, which a press on Send answers; none of a cell's question, which
  /// carries its own.
  ownerWait?: string;
  reason?: string;
  /// Why the architect withdrew its question, which then can no longer be answered; none where it stands. A cell's
  /// question carries its own reason.
  withdrawn?: string;
}) {
  // A question the owner has answered opens folded, down to the first lines of what it asks; every other card, a stop
  // and a question that waits among them, opens whole. Answering one here leaves it open: what was just done stays in
  // view, and it is folded when the window is read again.
  const [open, setOpen] = useState(p.confirmed !== true);
  const box = useRef<HTMLFieldSetElement>(null);
  // default: a question without an item wait carries the wait of its asking cell, if it has one.
  const stopKey = p.confirmed === true ? undefined : ownerWait ?? (pick === undefined ? undefined : waitKeyOf(p));
  const lit = useChosen(stopKey);
  // Its last row, while it is open: how many messages are about it, then Next, Send and Discuss.
  const foot = open && (messages.length > 0 || discuss !== undefined);
  // default: the architect's question is given its reason by the prop, a cell's question carries its own.
  const why = withdrawn ?? p.withdrawn;
  // The card's height before the press, which the turn is drawn from.
  const was = useRef<number | null>(null);
  const turn = () => {
    // default: no box has no height to remember.
    was.current = box.current?.getBoundingClientRect().height ?? null;
    setOpen((now) => !now);
  };
  // The card's height is drawn from what it was to what it now is, so that the cards under it rise or give way with
  // it, and the card is brought into view: folded from above the panel's top, it would otherwise be left off-screen.
  useLayoutEffect(() => {
    const el = box.current;
    const from = was.current;
    was.current = null;
    if (el === null || from === null) return;
    const to = el.getBoundingClientRect().height;
    const look = getComputedStyle(el);
    const time = millisecondsOf(look.getPropertyValue('--turn-time'));
    // A host with no such drawing, as the tests', turns at once.
    if (typeof el.animate === 'function' && time > 0 && Math.round(from) !== Math.round(to)) {
      const held = { height: `${from}px`, overflow: 'hidden' };
      el.animate([held, { ...held, height: `${to}px` }], {
        duration: time,
        // default: a look that gives no easing is eased by the standard `ease`.
        easing: look.getPropertyValue('--turn-ease').trim() || 'ease',
      });
    }
    el.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
  }, [open]);
  return (
    <fieldset
      ref={box}
      className={`cw-choice${pick === undefined && stopKey === undefined ? ' cw-choice-done' : ''}${p.holds === true ? ' cw-choice-holds' : ''}${lit}`}
      // default: keep the cell question's address when its card is answered.
      data-wait={stopKey ?? waitKeyOf(p)}
    >
      <Asked by={by} />
      <div className={open ? 'cw-choice-q' : 'cw-choice-q cw-choice-few'}>
        <Markdown text={p.question} pointers={links} />
        {p.waitFor === undefined ? null : <p>{p.waitFor}</p>}
      </div>
      {p.skipped !== undefined ? <div className="muted small cw-choice-skipped">{p.skipped}</div> : null}
      {!open ? <FoldLine open={false} says={FOLD_WORDS.show} onTurn={turn} /> : null}
      {open && reason !== undefined && (
        <div>
          <span className="status-word">{TALK_WORDS.recommendation}</span>
          <Markdown text={reason} />
        </div>
      )}
      {open &&
        p.options.length > 0 &&
        (p.confirmed === true ? (
          <Settled
            options={p.options}
            chosen={p.chosen}
            recommended={p.recommended}
            actor={p.answer?.actor}
          />
        ) : (
          <Options options={p.options} chosen={p.chosen} recommended={p.recommended} pick={pick} />
        ))}
      {open && p.answer !== undefined && (p.answer.why !== null || architectAnswered(p.answer.actor)) ? (
        <AnswerReason answer={p.answer} />
      ) : null}
      {open && why !== undefined ? (
        <div className="cw-remark">
          <div className="status-line">
            <span className="status-word">
              {withdrawn === undefined ? TALK_WORDS.cellWithdrawn : TALK_WORDS.withdrawn}
            </span>
          </div>
          <Markdown text={why} />
        </div>
      ) : null}
      {open && p.reservation !== undefined ? <Remark remark={p.reservation} asks={p.asks} /> : null}
      {open && p.remark !== undefined ? <Remark remark={p.remark} asks={p.asks} /> : null}
      {open && p.awaits !== undefined ? <p className="cw-awaits muted">{REMARK_WORDS.awaits(p.awaits)}</p> : null}
      {foot ? (
        <div className="cw-choice-foot">
          {messages.length > 0 ? (
            <button type="button" className="link muted small" onClick={() => jump?.(messages[0])}>
              {ITEM_WINDOW_WORDS.messagesAbout(messages.length)}
            </button>
          ) : (
            <span />
          )}
          <NextStop at={stopKey} beside />
          {stopKey !== undefined ? <SendAnswers at={stopKey} /> : null}
          {discuss !== undefined ? (
            <Button title={discussTitle} onClick={discuss}>
              {ITEM_WINDOW_WORDS.discuss}
            </Button>
          ) : null}
        </div>
      ) : null}
      {stopKey !== undefined ? <SendRefused at={stopKey} /> : null}
      {!foot && <NextStop at={stopKey} />}
      {open ? (
        <FoldLine open says={FOLD_WORDS.fold} onTurn={turn} />
      ) : null}
    </fieldset>
  );
}

/// The answerer's reason, drawn as a remark under the options.
function AnswerReason({ answer }: { answer: NonNullable<Choice['answer']> }) {
  return (
    <div className="cw-remark">
      <div className="status-line">
        <span className="status-word">{actorSaid(answer.actor)}</span>
        <span className="muted">{ANSWERED_WORD}</span>
        {answer.time !== undefined && <span className="mono muted">{ITEM_WINDOW_WORDS.ago(ago(answer.time))}</span>}
      </div>
      {answer.why !== null && <Markdown text={answer.why} />}
    </div>
  );
}

/// The remark and its author, muted where the question was asked anew since it was written.
function Remark({ remark, asks }: { remark: NonNullable<Choice['remark']>; asks: Choice['asks'] }) {
  const before = asks !== undefined && remark.version !== asks.version;
  return (
    <div className={before ? 'cw-remark muted' : 'cw-remark'}>
      <div className="status-line">
        <span className="status-word">{actorSaid(remark.actor)}</span>
        {before && <span className="muted">{REMARK_WORDS.before}</span>}
        <span className="mono muted">{ITEM_WINDOW_WORDS.ago(ago(remark.at))}</span>
      </div>
      <Markdown text={remark.text} />
    </div>
  );
}

/// Whose question it is, on the frame of its card: the cell it belongs to, by its id, and the line that cell runs on
/// after it. A card that belongs to no cell draws none, and its frame is unbroken.
function Asked({ by }: { by?: { cell: string; line: string | null } }) {
  if (by === undefined) return null;
  return (
    <legend className="cw-choice-by">
      <span className="mono">{by.cell}</span>
      {by.line !== null && <span className="muted"> {by.line}</span>}
    </legend>
  );
}

/// A block the owner may write that keeps a precondition the work waits for from holding, as the engine's list names
/// it, drawn as a question that holds the work is: why, in the engine's words, and what the block's latest version
/// says; its values but the one it has now as the options, the one that makes the precondition hold picked first; and
/// inside the card the button that writes the one picked. To have the cell judge again, the owner writes to it in
/// Agents.
function RulingBox({ ruling, act, links }: {
  ruling: Ruling;
  act: (what: Act) => Promise<unknown>;
  /// What its words draw at a pointer to a question: a link.
  links: Pointers;
}) {
  const { waiting, refused, send } = useSending(act);
  const options = ruling.values.filter((v) => v !== ruling.now);
  const first = ruling.holding === null ? -1 : options.indexOf(ruling.holding);
  const [chosen, setChosen] = useState<number | null>(first < 0 ? null : first);
  const value = chosen === null ? null : options[chosen];
  const lit = useChosen(ruling.key);
  return (
    <>
      <div className="cw-part">
        <div className={`cw-choice cw-choice-holds${lit}`} data-wait={ruling.key}>
          <div className="cw-choice-q">
            <p>
              <Coded text={ruling.why} /> {waitMakersLine(ruling.architect)}
            </p>
            {ruling.text !== '' && <Markdown text={ruling.text} pointers={links} />}
          </div>
          {options.length > 0 && (
            <Options
              options={options.map((v) => ({ label: `${ruling.block} = ${v}`, detail: '' }))}
              chosen={chosen}
              pick={(o) => setChosen((was) => (was === o ? null : o))}
              code
            />
          )}
          {options.length > 0 && (
            <div className="cw-stop-acts">
              <Button
                title={value === null ? WRITE_WORDS.none : WRITE_WORDS.writes(ruling.block, value)}
                disabled={waiting || value === null}
                onClick={() => {
                  if (value !== null) void send({ kind: 'write', block: ruling.block, content: '', value });
                }}
              >
                {WRITE_WORDS.label}
              </Button>
            </div>
          )}
          <NextStop at={ruling.key} />
        </div>
      </div>
      {refused !== null && <p className="failed small">{refused}</p>}
    </>
  );
}

/// Older saved quotes named their box. New ones belong to the item.
type QuoteTo = { to: 'item' } | { to: 'agents' } | { to: 'talk' } | { to: 'words'; block: string };

/// The text and box kept in the browser for an item.
interface KeptQuote {
  text: string;
  to: QuoteTo;
}

/// A quote in this page and the box where it was last successfully saved, if it was saved at all.
interface Held extends KeptQuote {
  keptTo: QuoteTo | null;
  /// A move keeps this number so a send can still take the quote it carried.
  pressed: number;
}

/// The number of the last press of Quote, or of a kept quote drawn, in this page. Each number is given once in the page, so
/// a quote and a press made later in the page never share one. Numbers are compared only within a page.
let lastPress = 0;
const nextPress = (): number => {
  lastPress += 1;
  return lastPress;
};

/// The quote each item holds in this page, numbered as it was pressed or first read. A send compares its number here.
const heldInPage = new Map<number, Held | null>();

/// Replaced or removed quotes whose saved copy still needs to be checked and cleared once storage allows it.
const quotesToRemove = new Map<number, KeptQuote>();

/// The tells of the windows drawn for each item: each is called when the item's quote changes in this page.
const quoteWatchers = new Map<number, Set<() => void>>();

/// Calls `tell` each time the quote of an item changes in this page. Returns what stops the calls when the window goes.
function watchQuote(item: number, tell: () => void): () => void {
  // default: the first window watching this item's quote starts with an empty set of callbacks.
  const watchers = quoteWatchers.get(item) ?? new Set<() => void>();
  watchers.add(tell);
  quoteWatchers.set(item, watchers);
  return () => {
    watchers.delete(tell);
    if (watchers.size === 0 && quoteWatchers.get(item) === watchers) quoteWatchers.delete(item);
  };
}

/// Keeps a new press in this page and, where the browser allows it, in storage.
function setPageQuote(item: number, quote: KeptQuote) {
  const saved = writeQuote(item, quote);
  if (saved) {
    quotesToRemove.delete(item);
  } else {
    const previous = keptQuoteOf(heldInPage.get(item));
    if (previous !== null) quotesToRemove.set(item, previous);
  }
  heldInPage.set(item, { ...quote, keptTo: saved ? quote.to : null, pressed: nextPress() });
  tellWatchers(item);
}

/// Whether two quotes have the same text and the same box.
const sameQuote = (a: KeptQuote, b: KeptQuote) =>
  a.text === b.text && JSON.stringify(a.to) === JSON.stringify(b.to);

/// What this page last saved for the press, which can still name the box it moved from.
const keptQuoteOf = (held: Held | null | undefined): KeptQuote | null =>
  held?.keptTo == null ? null : { text: held.text, to: held.keptTo };

/// Takes the sent press from the page, including after it moves, and checks its last saved record.
function takePageQuote(item: number, sent: Held) {
  const held = heldInPage.get(item);
  if (held?.pressed !== sent.pressed) return;
  heldInPage.set(item, null);
  const kept = keptQuoteOf(held);
  if (kept !== null) quotesToRemove.set(item, kept);
  if (quotesToRemove.has(item)) readCurrentQuote(item);
  tellWatchers(item);
}

function tellWatchers(item: number) {
  // default: an item with no window has no watchers.
  for (const tell of quoteWatchers.get(item) ?? []) tell();
}

/// The key the quote held for an item is kept under, as what is typed in a box is kept under its own (`draftKey`).
const quoteKey = (item: number) => `wf-agents.console-quote.${item}`;

/// The box a kept quote names, if it names one of the boxes a quote goes into; none otherwise.
function asQuoteTo(value: unknown): QuoteTo | null {
  if (typeof value !== 'object' || value === null) return null;
  const { to, block } = value as { to?: unknown; block?: unknown };
  if (to === 'item' || to === 'agents') return { to };
  if (to === 'talk') return { to: 'talk' };
  return to === 'words' && typeof block === 'string' ? { to: 'words', block } : null;
}

/// The text and the box of the quote an item holds as the browser kept it: none where nothing is kept. A kept value that is
/// not a quote is taken away. `undefined` where the browser refuses to read the store. The number of a press is not kept: a
/// kept quote is numbered in this page when its item is drawn (`heldOf`).
function readQuote(item: number): KeptQuote | null | undefined {
  const key = quoteKey(item);
  let kept: string | null;
  try {
    kept = localStorage.getItem(key);
  } catch { // default: a store that cannot be read keeps no quote to read; the page's copy stands
    return undefined;
  }
  if (kept === null || kept === '') return null;
  let value: unknown = null;
  try {
    value = JSON.parse(kept);
  } catch { // default: a kept text that is not JSON is no quote
    value = null;
  }
  const held = value as { text?: unknown; to?: unknown } | null;
  const to = asQuoteTo(held?.to);
  if (typeof held?.text === 'string' && to !== null) return { text: held.text, to };
  try {
    localStorage.removeItem(key);
  } catch { // default: a store that refuses the removal keeps the value, which reads as no quote again
    // Kept as it is.
  }
  return null;
}

/// Keeps the quote's text and box, or takes the saved quote off, and says whether the browser allowed it.
function writeQuote(item: number, held: KeptQuote | null): boolean {
  const key = quoteKey(item);
  try {
    if (held === null) localStorage.removeItem(key);
    else localStorage.setItem(key, JSON.stringify({ text: held.text, to: held.to }));
    return true;
  } catch { // default: a quote the browser refuses to keep is kept by the page, for this page only
    return false;
  }
}

/// Reads the shared draft and clears a matching old quote. A failed removal keeps that quote from returning in this page.
function readCurrentQuote(item: number): KeptQuote | null | undefined {
  const kept = readQuote(item);
  const old = quotesToRemove.get(item);
  if (kept === undefined || old === undefined) return kept;
  if (kept !== null && sameQuote(kept, old)) {
    if (writeQuote(item, null)) quotesToRemove.delete(item);
    return null;
  }
  quotesToRemove.delete(item);
  return kept;
}

/// The quote an item holds when it is drawn. Where the browser keeps it: a quote read as it was kept, with the number the page
/// already gave it where it is the same quote, and a new number where it is not, so a quote drawn again keeps its number.
/// Where the browser refuses to read or to keep it, the page's copy stands. Called from an effect only: it reads storage and
/// numbers the quote.
function heldOf(item: number): Held | null {
  // default: an item absent from the page's map has no in-memory quote. The saved quote is read below.
  const known = heldInPage.get(item) ?? null;
  if (known?.keptTo === null) return known;
  const kept = readCurrentQuote(item);
  if (kept === undefined) return known;
  if (kept === null) {
    if (known !== null) {
      heldInPage.set(item, null);
      tellWatchers(item);
    }
    return null;
  }
  if (known !== null) {
    const previous = keptQuoteOf(known);
    if (previous !== null && sameQuote(previous, kept)) {

      return known;
    }
  }
  const held = { ...kept, keptTo: kept.to, pressed: nextPress() };
  heldInPage.set(item, held);
  tellWatchers(item);
  return held;
}

/// Forgets the quotes this page holds, as a page loaded again holds none. The tests of the window draw many windows in one
/// page, so they call it between tests.
export function forgetQuotesOfPage() {
  heldInPage.clear();
  quotesToRemove.clear();
}

/// What a message says when a quote goes with its words: each line of the quote marked, a blank line, then the words.
const withQuote = (quote: string, words: string) => `> ${quote.replace(/\r\n|[\r\n\u2028\u2029]/g, '$&> ')}\n\n${words}`;

/// A passage quoted into a box, over the box, with the mark that takes it off: the one look of a quote in any box.
function QuotedBlock({ quote, unquote }: { quote: string; unquote: () => void }) {
  return (
    <div className="cw-quoted">
      <span className="cw-quote">{quote}</span>
      <button type="button" className="cw-unquote" aria-label={QUOTE_WORDS.remove} title={QUOTE_WORDS.remove} onClick={unquote}>
        <CrossSign />
      </button>
    </div>
  );
}

/// Command and Enter, or Control and Enter, press Send, but not while a word is still being composed, as in Chinese.
/// Enter alone starts a new line, as in any box.
const sendsOnKey = (submit: () => void) => (e: KeyOnBox<HTMLTextAreaElement>) => {
  if (e.key !== 'Enter' || !(e.metaKey || e.ctrlKey) || e.nativeEvent.isComposing || e.nativeEvent.keyCode === 229) return;
  e.preventDefault();
  submit();
};

/// What a box's Send says on pointing at it: the keys that press it from the box.
const SEND_KEYS = `${MESSAGE_BOX.key}: ${MESSAGE_BOX.keyDoes}`;

/// The item's conversation, drawn with the parts of Agents: each message a block across the window, who said it to whom
/// and when on its first line, the owner's on the accent's tint with a clock until its recipient has answered it, then
/// a tick; a message to the owner as a cell's reply is, on the ground of what is unread with the word Unread while the
/// engine says it is unread, a click on the mark turning it either way; a question of the architect's as a card of its
/// options. The fold counts every message of the conversation; above the oldest held, a button reads the page before
/// it, and below a page opened at an older question, one reads the latest. Under them, the composer (`TalkBox`).
function Talk({ work, roles, reply, pointers, section, shut, onTurn, messages, count, earlier, onEarlier, onLatest, read, failed, isUnread, followed, mark, question, children }: {
  work: number;
  roles: string[] | undefined;
  reply: (role: string) => void;
  pointers: (m: TalkMessage) => Pointers;
  /// The section's element, for the one that opens it where the owner is taken to a message in it.
  section: RefObject<HTMLElement | null>;
  /// Whether it is drawn folded at first, and what is told of each press of its head (`Fold`).
  shut: boolean;
  onTurn: (open: boolean) => void;
  /// Those held, in the order they were said.
  messages: TalkMessage[];
  /// How many messages the talk holds, those not held among them.
  count: number;
  /// How many were said before the oldest held, which a press reads a page at a time.
  earlier: number;
  onEarlier: () => void;
  onLatest?: () => void;
  /// Whether the talk was read; and why it could not be, where it could not.
  read: boolean;
  failed: string | null;
  /// Whether a message is one of the architect's that the engine says the owner has not read.
  isUnread: (m: TalkMessage) => boolean;
  /// Whether the owner follows the item: a message of an item not followed is unread to none, and cannot be marked.
  followed: boolean;
  /// Marks a message of the architect read or not read.
  mark: (m: TalkMessage, read: boolean) => void;
  question: (m: TalkMessage) => ReactNode;
  children: ReactNode;
}) {
  return (
    <Fold title={WINDOW_SECTIONS.talk} count={count} section={section} shut={shut} onTurn={onTurn}>
      {failed !== null ? (
        <p className="failed small">{TALK_WORDS.unreadable(failed)}</p>
      ) : !read && messages.length === 0 ? (
        <p className="muted">{TALK_WORDS.reading}</p>
      ) : null}
      {earlier > 0 && (
        <button type="button" className="link small cw-earlier-above" onClick={onEarlier}>
          {PART_WORDS.earlier(Math.min(TALK_PAGE, earlier))}
        </button>
      )}
      {messages.map((m, i) => {
        const unreadNow = isUnread(m);
        return (
          <div
            key={identity(m)}
            id={messageId(work, i)}
            className={
              m.from === 'owner' ? 'cw-message cw-message-owner' : unreadNow ? 'cw-message cw-message-unread' : 'cw-message'
            }
            data-talk={identity(m)}
            data-unread={unreadNow ? '' : undefined}
            {...(recipient(m) !== 'owner' ? {} : turnsReadProps(followed, !unreadNow, () => mark(m, unreadNow)))}
          >
            <div className="status-line">
              <span className="status-word">{m.from} → {recipient(m)}</span>
              <span className="muted small">{actorSaid(m.actor)}</span>
              {m.words && <span className="mono muted">{m.words.cell} · {m.words.original} #{m.words.version}</span>}
              {unreadNow && <NewMark word={UNREAD_WORD} />}
              <span className="mono muted">{ITEM_WINDOW_WORDS.ago(ago(m.at))}</span>
              {m.from === 'owner' && (
                <ReceiptMark taken={m.answered} words={m.answered ? TALK_WORDS.answered : TALK_WORDS.waiting} />
              )}
            </div>
            {m.question === undefined ? <Markdown text={m.text} pointers={pointers(m)} /> : question(m)}
            {m.from !== 'owner' && roles?.includes(m.from) && (
              <button type="button" className="link small" onClick={() => reply(m.from)}>
                {TALK_WORDS.reply(m.from)}
              </button>
            )}
          </div>
        );
      })}
      {onLatest !== undefined && <button type="button" className="link small" onClick={onLatest}>{TALK_WORDS.latest}</button>}
      {children}
    </Fold>
  );
}

/// A question the architect asked in the item's talk, answered as a cell's question is: a press on an option picks it,
/// and the window's Send sends it with every other question picked. One that no wait names can no longer be answered,
/// and one the architect withdrew stays in place, its options not to be pressed, and says so with the reason.
function ItemQuestionCard({ question, wait, chosen, pick, discuss }: {
  question: NonNullable<TalkMessage['question']>;
  wait?: string;
  /// The option the owner picked and has not sent, counted from 0; none where none is picked.
  chosen: number | null;
  pick: (option: number) => void;
  discuss: () => void;
}) {
  const confirmed = question.answer !== null;
  const withdrawn = question.withdrawn !== undefined;
  const choice: Choice = {
    kind: 'choice',
    question: question.ask,
    options: question.options.map(({ does, follows }) => ({ label: does, detail: follows })),
    recommended: question.recommends - 1,
    // default: a withdrawn question has no option chosen, whatever was picked before it was withdrawn.
    chosen: withdrawn ? null : question.answer === null ? chosen : question.answer - 1,
    confirmed,
    // Who chose it and why, as a cell's question shows them.
    ...(question.answer === null
      ? {}
      // default: a choice with no reason has none to show.
      : { answer: { option: question.answer, at: 0, why: question.answeredWhy ?? null, wrote: null, actor: question.answeredBy } }),
    holds: !confirmed && !withdrawn && wait !== undefined,
  };
  const open = !confirmed && !withdrawn;
  return (
    <ChoiceBox
      p={choice}
      ownerWait={open ? wait : undefined}
      reason={question.why}
      withdrawn={question.withdrawn}
      pick={!open || wait === undefined ? undefined : pick}
      discuss={discuss}
      discussTitle={QUOTE_WORDS.intoTalk}
      messages={[]}
    />
  );
}

/// The item's draft: a choice of its recipient among buttons, one for each role the owner may write to, the one chosen
/// lit and those that cannot take a message now greyed, saying why; the box; and Send. Choosing never sends. The
/// keyboard and the button share one availability check.
function TalkBox({ address, offered, after, say, sent, quote, unquote, box }: {
  address: ReturnType<typeof useRecipient>;
  /// Each role the owner may write to, in order, with why it cannot take a message now; none until the talk is read.
  offered: Recipient[] | undefined;
  after: number;
  say: (said: NewTalkMessage) => Promise<TalkAdded | null>;
  /// Told of the message the engine took, by the number it gave it.
  sent: (message: TalkMessage) => void;
  /// The passage quoted into this box, where it is held for it; and the taking of it off.
  quote: string | null;
  unquote: () => void;
  /// The box's textarea, which a press of Quote takes the focus into.
  box: RefObject<HTMLTextAreaElement | null>;
}) {
  const { draft, chosen, ready, blocked } = address;
  const { text, waiting } = draft;
  const submit = () => {
    if (!ready || waiting || text.trim() === '') return;
    const to = chosen;
    void draft.send(async (words) => {
      const content = quote === null ? words : withQuote(quote, words);
      try {
        const receipt = await say({ to, after, text: content });
        if (receipt === null) throw new Error(TALK_WORDS.noReceipt);
        return { receipt, content };
      } catch (error) {
        address.refused(refusal(error));
        throw error;
      }
    }).then((done) => {
      if (done === null) return;
      address.accepted();
      if (quote !== null) unquote();
      const { receipt, content } = done.answer;
      sent({ n: receipt.n, at: Date.now(), from: 'owner', to, actor: 'Owner', after, text: content, answered: false });
    });
  };
  return (
    <div className="write-box cw-compose">
      {offered !== undefined && (
        <div className="cw-recipient">
          <Switch<string>
            label={TALK_WORDS.recipient}
            value={chosen}
            onChange={(role) => address.choose(role)}
            choices={offered.map(({ role, refused }) => ({
              value: role,
              name: role,
              disabled: waiting || refused !== null,
              title: waiting ? MESSAGE_BOX.waiting : refused === null ? TALK_WORDS.writeTo(role) : TALK_WORDS.cannot(role, refused),
            }))}
          />
        </div>
      )}
      {blocked && <p className="failed small" role="alert">{blocked}</p>}
      {address.others.map((other) => (
        <button key={other.key} type="button" className="link small" disabled={waiting} onClick={other.open}>
          {TALK_WORDS.recover(other.label)}
        </button>
      ))}
      {quote !== null ? <QuotedBlock quote={quote} unquote={unquote} /> : null}
      <DraftTextarea
        draft={draft}
        ref={box}
        rows={3}
        aria-label={TALK_WORDS.box}
        placeholder={MESSAGE_BOX.empty}
        onKeyDown={sendsOnKey(submit)}
      />
      <div className="write-line write-line-end">
        <Button
          disabled={!ready || waiting || text.trim() === ''}
          title={waiting ? MESSAGE_BOX.waiting : ready ? SEND_KEYS : TALK_WORDS.choose}
          keys={MESSAGE_BOX.key}
          onClick={submit}
        >
          {MESSAGE_BOX.send}
        </Button>
      </div>
    </div>
  );
}

/// What the work changed, file by file, as git in its project's repository says: each file's path, and its lines added
/// and removed or that it is binary; a press on a file's path opens its diff, drawn as a diff in a passage is. Read
/// while the tab shows it, and again each time the work's count of what it changed changes, what was read standing
/// meanwhile; nothing where the work has nothing to tell, as before its branch is made; that git is still being read
/// where the engine's first look has not ended; and, where git could not say, the reason, in the look of a refusal.
function Changes({ w, reader }: { w: Summary; reader: Reader }) {
  // default: a work with no change counts says none.
  const changed = w.changed ?? null;
  const of = changed === null ? null : `${changed.files} ${changed.added} ${changed.removed}`;
  const [read, setRead] = useState<{ of: string; got: Got<ChangesPage> } | null>(null);
  useEffect(() => {
    if (of === null) return;
    let alive = true;
    // default: the failure of the read is said as `failed`, and no changes are shown in its place.
    reader.changes().then(
      (value) => alive && setRead({ of, got: { value } }),
      (e: unknown) => alive && setRead({ of, got: { failed: refusal(e) } }),
    );
    return () => {
      alive = false;
    };
  }, [reader, of]);
  if (w.lookFailed != null) {
    return <p className="failed small">{ITEM_WINDOW_WORDS.gitUnreadable(w.lookFailed)}</p>;
  }
  if (w.lookPending === true) {
    return <p className="muted small">{ITEM_WINDOW_WORDS.gitPending}</p>;
  }
  if (changed === null) return null;
  return (
    <Fold title={ITEM_WINDOW_WORDS.filesChanged} count={changed.files}>
      <Loaded
        // default: nothing read yet shows nothing.
        got={read?.got ?? null}
        show={(page) =>
          page.files.length === 0 ? (
            <p className="muted">{ITEM_WINDOW_WORDS.none}</p>
          ) : (
            <ul>
              {page.files.map((f) => (
                <FileRow key={f.path} file={f} reader={reader} of={read?.of} />
              ))}
            </ul>
          )
        }
      />
    </Fold>
  );
}

/// A file the work changed: its path, which opens its diff at a press and lets it go at another, the diff read when it
/// is first opened and again once the work's count of what it changed changes (`of`); and its lines added and removed,
/// or that it is binary.
function FileRow({ file, reader, of }: { file: FileChange; reader: Reader; of: string | undefined }) {
  const [open, setOpen] = useState(false);
  const got = useWanted(open, () => reader.diff(file.path), of);
  return (
    <ListRow>
      <button
        type="button"
        className="mono cw-file"
        aria-expanded={open}
        title={open ? DIFF_WORDS.hide : DIFF_WORDS.show}
        onClick={() => setOpen(!open)}
      >
        {file.path}
      </button>
      {file.binary ? <span className="muted">{ITEM_WINDOW_WORDS.binary}</span> : <LinesChanged added={file.added} removed={file.removed} />}
      {open && (
        <div className="opener">
          <Loaded got={got} show={(d) => <FileDiff page={d} />} />
        </div>
      )}
    </ListRow>
  );
}

/// The diff of a file, drawn as a diff in a passage is, and where it was cut, how long it is whole.
function FileDiff({ page }: { page: DiffPage }) {
  return (
    <>
      <Diff text={page.diff} path={page.path} />
      {page.cut !== null && <p className="muted small">{ITEM_WINDOW_WORDS.cutShort(count(page.cut))}</p>}
    </>
  );
}

/// What of the work the lines do not say, and what the work changed.
function WorkFacts({ w, verdicts, reader }: {
  w: Summary;
  verdicts: [string, string][];
  reader: Reader;
}) {
  const tier = workTierOf();
  const unreadable = w.unreadable === true;
  const rows: [string, ReactNode][] = [
    [ITEM_WINDOW_WORDS.rounds, unreadable ? UNREADABLE_FIGURE.shown : String(w.spent.rounds)],
    [ITEM_WINDOW_WORDS.cost, unreadable ? UNREADABLE_FIGURE.shown : dollars(w.spent.usdMicros)],
    // default: a work with no first run began when it was added.
    [ITEM_WINDOW_WORDS.started, unreadable ? UNREADABLE_FIGURE.shown : w.from === null ? ITEM_WINDOW_WORDS.notYet : ITEM_WINDOW_WORDS.ago(ago(w.from ?? w.added))],
    ...(tier === null ? [] : [[ITEM_WINDOW_WORDS.tierName, tier] as [string, ReactNode]]),
    // default: made-up data that gives no count of the rounds sent back says none is known; the engine always gives one.
    [ITEM_WINDOW_WORDS.sentBack, unreadable || w.sentBack === undefined ? UNREADABLE_FIGURE.shown : String(w.sentBack)],
    [ITEM_WINDOW_WORDS.flow, w.flow],
    ...verdicts,
  ];
  return (
    <>
      <dl className="pairs panel-part panel-part-last">
        {rows.map(([key, value]) => (
          <Fragment key={key}>
            <dt>{key}</dt>
            <dd>{value}</dd>
          </Fragment>
        ))}
      </dl>
      <Changes w={w} reader={reader} />
    </>
  );
}

/// Turns a message read or not read where the owner clicks it, and leaves it as it is where the click is on a link, a
/// control or a diff inside it, or ends a selection of its words, so that following a link, opening or reading a diff
/// or copying a passage marks nothing.
export function clickTurnsRead(e: { target: EventTarget | null }, turn: () => void): void {
  const at = e.target instanceof Element ? e.target : null;
  if (at?.closest('a, button, input, textarea, select, summary, .cw-folded-diff') != null) return;
  const chosen = window.getSelection();
  if (chosen !== null && !chosen.isCollapsed && chosen.toString() !== '') return;
  turn();
}

/// What a message that a click turns read says on pointing at it, and how the keyboard turns it: Enter or Space, as a
/// button takes them.
export function turnsReadProps(enabled: boolean, read: boolean, turn: () => void) {
  return {
    title: !enabled ? REPLY_READ.notFollowed : read ? REPLY_READ.read : REPLY_READ.unread,
    'data-turns': enabled ? '' : undefined,
    role: enabled ? 'button' : undefined,
    tabIndex: enabled ? 0 : undefined,
    'aria-pressed': enabled ? read : undefined,
    onClick: enabled ? (e: { target: EventTarget | null }) => clickTurnsRead(e, turn) : undefined,
    onKeyDown: enabled
      ? (e: { key: string; target: EventTarget | null; currentTarget: EventTarget | null; preventDefault: () => void }) => {
          if ((e.key === 'Enter' || e.key === ' ') && e.target === e.currentTarget) {
            e.preventDefault();
            turn();
          }
        }
      : undefined,
  };
}
