// What the window beside the console shows of the item selected: its number, its title, which brings the item into view
// in the tree, grey and struck through where the item was cancelled, and its project; a line of where the item stands,
// with the level the work's cell runs at, the works page's strip of the work's cells and where its time went at its
// right, and a line of what its work does, with why where its item was cancelled, the lines it changed at its right end;
// what the owner does to the work (let it on, pause it, cancel it); four tabs, Item, Work,
// Step and Usage, the same on the console and on a work's page. The first tab holds the body (a section for each datum the work's flow's card names, in its order and by its name,
// with each choice that waits for the owner where it stands in it, and each question put to the owner that stands, once
// and only there: at the first pointer to it, `{{name}}`, in a passage of the body or in a message an agent wrote, a
// later pointer to it being a link to it, and after the last section where no text points to it; drawn as they are:
// what it asks, as it was written, its options with what each does and what follows, and the one it recommends; one the
// engine's one list of what waits on the owner names on the red tint, framed in red, the look of every stop, an
// answered one settled, its options words, the number of an item in them a link, with the one taken marked and nothing
// to press. Each is picked by a press on an option and let go by another, and each card that has a question to answer
// ends with Next, which goes to the work's next question, Send, which sends every question picked and counts them, and
// Discuss; and last, each block the owner may write that keeps the work from going on, drawn as such a question is, its
// values the options, with a button that writes the one picked), the word New by the title of each section the engine says is new to the owner, with the ground of what is new
// under the blocks of it that changed; under the body, Architect, the item's talk with the architect, which no agent is given: its messages, the
// owner's and the architect's, and a box to say something to the architect, which keeps what is typed until the engine
// takes it, saying it follows the item, into which a passage selected in the body is quoted where Agents draws no box;
// and under it Agents, the messages of the owner and the work's cells: the
// owner's and the replies, what the owner said from the window standing under them until a read of the work brings
// it, and a box to write one to a line of the work's flow, picked above it among those on which the engine has a cell
// to give the words to, which a passage selected in the body can be quoted into and which names that cell, of the
// cells whose words the card does not name, not drawn where the card names the words of every cell that takes them;
// and last, Changes, the item's record of changes, folded at first. Where the card names a section, its data stand
// under the title the flow writes, the first shown and each later text that stands in a frame inside it, lit against
// the first, with its cell's questions and words, in the words the blocks' files give the page where they give them
// (`[page]`): the line of the version shown, the button of the earlier versions and the box's title; a section the card
// folds says in its head how many lines its datum holds and when it was written. Where the card names parts the page
// shows of every work (`card.ts`), each stands where the card puts it among the sections (`CardParts.tsx`): what the
// work did, its runs that did something read from the engine a page at a time, newest first, those new to the owner
// lit with the line of what the owner read under them, read again from the oldest open run each time the engine says
// what the work did changed, a run read again standing once, at the top, and the run held under the owner's eye
// staying where it stands (`did.ts`), each run opening on the Step tab, read there by itself where the page's history
// does not hold it; and the talk, which then stands there and not under the body. Where the card names a cell's questions, those of
// them that wait for an answer stand there and nowhere else, and one answered is not shown; where it names a cell's
// words, the owner's words to the cell and its replies stand there, not in Agents, with a box to write to the cell,
// into which Discuss quotes a question of that cell, read a page at a time as the talk is, the latest first and the
// earlier ones a press away, each message keeping its place as a page is read above it; and where it names a cell's
// questions, each datum of that cell stands only while one of them waits for an answer (`cardData`), its words then
// standing in Agents, a page at a time still. A section of a datum with earlier versions says who wrote the version
// shown and when, and shows the earlier ones a press away, a page at a time, as the talk does its earlier pages. As the
// window opens an item with something new and nothing that waits on the owner, each section that holds nothing new
// starts folded (`shutAtFirst`). Under the work's state line, each other stop of the work, in the same look:
// one sentence of why and the buttons that end it, from the engine's list, and a fault or a stall, which no one waits
// on, said as the engine gives it. The second tab holds what of the work the lines do not say, and what the work
// changed, file by file, each opening its diff; the third, Step, everything about the row of the work's history the
// page chose, else the run the work stands at; the fourth, Usage, what the work used. Each page keeps its own choice of
// tab. A reply or a message of the architect the engine says is new to the owner stands on the ground of what is new.
// While the window is out, R marks the item read, as its link does, and F follows the
// item or stops following it, unless a box has the keys. What the owner sends is sent once: its button cannot be
// pressed while it is under way, and a refusal is said under the item it was for, and only there.
//
// What the engine does not give yet comes from the console's made-up data (`mock.ts`), which says what of it is made
// up, when the page shows the mocks; otherwise the body and the messages are read from the work's blocks, and the rest
// is not drawn (`real.ts`). The window holds the work line's facts, the row of what the owner does to the work under
// the lines, the block a message is written in over its box, and the flow's name among the work's facts.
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
import { Button, Coded, Fold, FoldLine, ListRow, NewMark, Switch, SwitchTaken, TICK, Tabs } from '../parts';
import {
  type Act,
  type Actor,
  type BlockPage,
  type ChangesPage,
  type DiffPage,
  type FileChange,
  type Item,
  loadVersion as loadVersionOf,
  type MessageOf,
  type NewTalkMessage,
  type Question,
  type Region,
  type Said,
  type Speaking,
  type SpokenTo,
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
import { hashOf } from '../route';
import { ChosenRound, type NamedRound } from '../works/chosen-round';
import { StepTab } from '../works/StepPanel';
import { UsageTab } from '../works/Usage';
import { type Wait, actOf, aheadOf, drawnInBody, waitsOf } from '../works/waiting';
import {
  ANSWERED_WORD,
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
  OWNER_PAUSE_WORDS,
  FOLD_WORDS,
  MESSAGE_BOX,
  WORK_PAUSE,
  REMARK_WORDS,
  REPLY_READ,
  SHOW_QUESTION,
  SPEAKING_WORDS,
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
  count,
  itemName,
  projectArchitect,
  roundName,
  stateOf,
  stateParts,
  waitMakersLine,
  waitedWords,
  workName,
  writerWords,
} from '../works/words';
import { type CardDatum, type CardEntry, cardData, cardEntries, versionsShown } from './card';
import { DidPart, EarlierVersions, VersionLine } from './CardParts';
import { DID_MOST, DID_PAGE, type DidHeld, firstHeld, heldBefore, heldSince, sinceOf } from './did';
import { ChangesPart } from './Changes';
import { Diff } from './diff';
import { DraftTextarea } from './draft-fields';
import { useDraft } from './drafts';
import { type ItemStanding, age, dollars, linesOf, standingOf } from './items';
import { changedSince, Markdown, type Pointers } from './markdown';
import {
  firstBody,
  heldMessages,
  itemOf,
  type LoadVersion,
  readBody,
  readRulings,
  type Ruling,
  type WordsBlock,
  workTierOf,
} from './real';
import { answeredNow, nextRead, reachBack, type TalkHeld, took } from './talk';
import { nextWordsRead, reachBackWords, tookWords, type WordsHeld } from './words-paged';
import { barSpans, TimeTrack } from './track';
import {
  type Body,
  type BodySection,
  type Choice,
  heldAt,
  heldWords,
  inThreads,
  latestNotTaken,
  type Message,
  type MessageCell,
  messagesAbout,
  type Part,
  type Pointing,
  afterWords,
  holdNews,
  quoteOf,
  replyIsUnread,
  sectionIsNew,
  shutAtFirst,
  talkIsUnread,
  turned,
  type Who,
} from './window';
import { LOOKED_MS, useLooking } from './looking';

const ago = (at: number) => age(Date.now() - at).label;

/// How many milliseconds a day holds.
const DAY_MS = 24 * 60 * 60 * 1000;

/// What the track says of the span of a work's bar where it lays out only the latest days of a work that never ends:
/// the days, as many as the engine laid out, and how long ago they begin and end.
const spanWords = (span: { since: number; until: number }): string =>
  BAR_WORDS.span(Math.round((span.until - span.since) / DAY_MS), ago(span.since), ago(span.until));

/// Whether a work has ended: merged or cancelled.
const ended = (s: Summary) => s.now.kind === 'merged' || s.now.kind === 'cancelled';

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

/// A cell's title in the version of the flow the work runs on, or its id where that version does not name it.
const titleOf = (page: WorkPage | null, cell: string) =>
  // default: a cell the outline does not list is shown by its id.
  page?.outline.cells.find((c) => c.id === cell)?.title ?? cell;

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

/// The questions put to the owner that stand, as the work's page gives them, each as a choice: what it asks, its
/// options, the one it recommends, and the answer to its latest version, which confirms it. One the engine's
/// list names holds the work, at its cell or at the merge.
function questionsStanding(questions: Question[] | undefined, s: Summary): Choice[] {
  // default: an item read with no questions has none to stand.
  return (questions ?? []).flatMap((q): Choice[] => {
    // A question no version of its cell's questions names cannot be answered by one.
    if (q.withdrawn !== null || q.ask === null || q.version === null) return [];
    const answered = q.answer !== null;
    const held = answered ? { holds: false } : holding(s, answerKey(q.name));
    return [
      {
        kind: 'choice',
        question: q.ask,
        options: q.options.map((o) => ({ label: o.does, detail: o.follows })),
        recommended: q.recommends === null ? null : q.recommends - 1,
        chosen: q.answer === null ? null : q.answer.option - 1,
        confirmed: answered,
        asks: { cell: q.cell, question: q.name, version: q.version },
        ...(q.skipped ? { skipped: q.skipped } : {}),
        ...(q.remark ? { remark: q.remark } : {}),
        ...(q.answer !== null ? { answer: q.answer } : {}),
        ...held,
      },
    ];
  });
}

/// Where a text that may hold a question stands, as `heldAt` names it: a passage of a section, by the section's title
/// and its place there, or a message, by its key (`messageKeys`).
const partKey = (section: string, at: number) => `${at}:${section}`;

/// The key of each message the window draws, by its place among them, which names it as a text that may hold a
/// question and as an element: a message read from a version of a cell's words by the block and the number of the
/// version, so that a page read above it moves no key; any other, what the owner said from the window that no read
/// holds yet and a made-up message, by its place among those, which are only ever added after the rest.
function messageKeys(messages: Message[]): string[] {
  let other = 0;
  return messages.map((m) => {
    if (m.of !== undefined) return `message ${m.of.block}/${m.of.version}`;
    other += 1;
    return `message ${other}`;
  });
}

/// The cells' words the card of the version the work runs on names, which the window reads a page at a time: each
/// block, with the places of the texts its entries are written by, and its cell.
function wordsOnCard(page: WorkPage): (WordsBlock & { cell: string })[] {
  return cardData(page).flatMap((d) => {
    const cell = page.outline.cells.find((c) => c.id === d.cell);
    return d.kind === 'words' && cell !== undefined && cell.words !== null
      ? [{ name: d.block, writes: cell.words.writes, cell: cell.id }]
      : [];
  });
}

/// A cell's words as the window holds them, by their blocks, with those of one block as given.
const withWords = (held: ReadonlyMap<string, WordsHeld>, words: WordsHeld): ReadonlyMap<string, WordsHeld> =>
  new Map(held).set(words.block, words);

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
/// the engine stopped, as its card is; the yellow of a call for one that waits for the calls of tools; grey for one that
/// waits for anything else.
const DOT_TONES: Partial<Record<Tone, string>> = {
  open: 'dot-running',
  running: 'dot-running',
  calling: 'dot-calling',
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

/// Who writes a message or is named in one, in words: a cell, such as one that asked a question, by its title in the
/// work's flow.
function writerOf(x: Who | MessageCell, page: WorkPage | null): string {
  switch (x) {
    case 'owner':
      return actorSaid('Owner');
    case 'architect':
      return projectArchitect(page?.project);
    default:
      return titleOf(page, x);
  }
}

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
  /// Reads a page of the item's talk with the architect; and says something in it, which answers with the number it was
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
  /// The round the window is to open on Step, its run read by its number whatever part of the history is read, as a
  /// click on a root card's mark of runs abandoned for the run guard asks; asked again each time `seq` changes.
  round?: { run: number; round: number; seq: number };
  /// The unread message that the page asks the window to bring into view, as m and M walk: the first (`way` 1) or the last
  /// (`way` -1) of the item's unread messages where `begin`, else the next after, or before, the one brought last; asked
  /// again each time `seq` changes.
  area?: { way: 1 | -1; begin: boolean; seq: number };
  /// Told, for each ask of `area`, whether the window brought a message into view; it brings none where the item has no
  /// other unread message, from which the walk goes on to the next item.
  onArea?: (found: boolean) => void;
  /// The asks of `stop`, `round` and `area` the windows of the page took ([`AsksTaken`]); a window given none keeps its
  /// own while it is drawn.
  taken?: { current: AsksTaken };
};

/// The latest ask of each kind that a window of the page took, by its `seq`: kept by the page and not by the window, so
/// that a window drawn anew for its item, as one is each time the item selected changes, does not take again an ask it
/// took before, and leaves the owner where the owner was (principle owner-keeps-their-place).
export type AsksTaken = { stop: number; round: number; area: number };

/// What names a reply among the item's, as the engine does: its block and the number of its version.
const replyKey = (r: { block: string; version: number }): string => `${r.block}/${r.version}`;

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

/// A run asked for by its number, which the Step reads by itself: the round of it named, where one is, which the Step
/// shows open and lit with its name above it, as a round asked for from outside is; none of a run the owner opened from
/// what the work did.
type RunAsked = { run: number; named: NamedRound | null };

/// A message of the talk the window keeps where it stands on the screen once the messages held above it change: its
/// number, where its top stood, and the oldest message held then.
type TalkAnchor = { n: number; top: number; oldest: number };

/// The talk's oldest or newest message held, where it is drawn within `within`, as an anchor; none where it is not.
function anchorOf(within: HTMLElement | null, held: TalkHeld | null, end: 'oldest' | 'newest'): TalkAnchor | null {
  const oldest = held?.messages[0]?.n;
  const n = end === 'oldest' ? oldest : held?.messages.at(-1)?.n;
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

/// A message of a cell's words the window keeps where it stands on the screen once the messages held of the words
/// change: its key (`messageKeys`) and where its top stood.
type WordsAnchor = { key: string; top: number };

/// The oldest or the newest message of the block's words drawn within `within`, as an anchor; none where none is.
function wordsAnchorOf(within: HTMLElement | null, block: string, end: 'oldest' | 'newest'): WordsAnchor | null {
  // default: no element yet has no message drawn.
  const drawn = [...(within?.querySelectorAll<HTMLElement>(`[data-block="${block}"]`) ?? [])];
  const at = end === 'oldest' ? drawn[0] : drawn.at(-1);
  // default: a message drawn always has its key.
  return at === undefined ? null : { key: at.dataset.message ?? '', top: at.getBoundingClientRect().top };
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
  round: roundAsked,
  area,
  onArea,
  taken: takenByPage,
}: ItemPanelProps) {
  const work = item.work;
  useEffect(() => {
    if (open) return watchBar?.(item.number);
  }, [open, item.number, watchBar]);
  const ownTaken = useRef<AsksTaken>({ stop: 0, round: 0, area: 0 });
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
  // What the owner said from this window, which stands under the messages the body was read with until a read begun
  // after it was said brings it: the engine wrote the words as it took them, so a later read holds them, while the
  // body of a read already under way cannot, and what the owner said must not go out of view.
  const [said, setSaid] = useState<Message[]>([]);
  // The words of each cell the card names, read a page at a time as the item's talk is (`words-paged.ts`), by their
  // blocks: the latest page as the window opens the item, then, with the body, the messages written since what is held,
  // only where the block's count of versions changed; a page before the oldest held where the owner asks for it, or
  // where `m` needs it to reach a reply the owner has not read; and why the last page asked for could not be read. The
  // words of every other cell are read whole with the body (`readBody`), as are all where the source gives no pages.
  const loadWords = source.loadWords;
  const [words, setWords] = useState<ReadonlyMap<string, WordsHeld>>(new Map());
  const wordsNow = useRef(words);
  useEffect(() => {
    wordsNow.current = words;
  });
  const [wordsFailed, setWordsFailed] = useState<{ why: string; at: number } | null>(null);
  // The message of a cell's words drawn that stays where it stands on the screen once a page read is taken: the oldest
  // drawn of the block where a page is added above it, the newest where messages are added below it and the oldest go
  // from the top (principle owner-keeps-their-place).
  const wordsAnchor = useRef<WordsAnchor | null>(null);
  useEffect(() => {
    if (mocksShown() || read === null) return;
    let alive = true;
    const begun = Date.now();
    const failed = (e: unknown) => alive && setBodyFailed(e instanceof Error ? e.message : String(e));
    // default: an item with no questions has none to name.
    const names = new Set((read.questions ?? []).map((q) => q.name));
    const work = read.summary.number;
    const paged = loadWords === undefined ? [] : wordsOnCard(read).map((w) => w.name);
    // What of each cell's words the card names is read with the body: what was written since what is held.
    const reads = paged.flatMap((block) => {
      const given = read.blocks.find((b) => b.name === block);
      // default: made-up data gives every version of a block, so it has as many as it gives; one not written has none.
      const written = given?.count ?? given?.versions.length ?? 0;
      // default: words not held yet have their latest page read.
      const next = nextWordsRead(wordsNow.current.get(block) ?? null, work, block, written);
      return next === null || loadWords === undefined
        ? []
        : [loadWords(work, block, next.asked).then((page) => ({ block, page, ...next }))];
    });
    // default: the failure of the read is said by `failed`, and no body is shown in its place.
    Promise.all([readBody(read, loadVersion, new Set(paged), newsRead.current), Promise.all(reads)]).then(
      ([b, pages]) => {
        if (!alive) return;
        if (pages.length > 0) {
          // The newest message drawn of the first words read after what was held stays where it stands.
          const kept = pages.find((p) => p.how === 'after');
          wordsAnchor.current = kept === undefined ? null : wordsAnchorOf(inner.current, kept.block, 'newest');
          setWords((was) =>
            pages.reduce(
              // default: words not held yet are taken as their latest page.
              (held, p) => withWords(held, tookWords(held.get(p.block) ?? null, work, p.block, p.page, p.how, p.asked)),
              was,
            ),
          );
        }
        setBody(b);
        setSaid((was) => was.filter((m) => m.at >= begun));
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
  }, [read, loadVersion, loadWords, newsKey]);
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
  // The item's talk with the architect, read a page at a time (`talk.ts`): the latest page as the window opens the item,
  // then what is said in it, only when the number of the talk's latest message changes, added after what is held, the
  // oldest going from the top past `TALK_MOST`, or past as many as the owner's own reads made it hold; a page before the
  // oldest held where the owner asks for it, or where `m` needs it to reach a message the owner has not read. None until
  // it is read, and why where it could not be, with the latest place of the work then: the read is made again at the
  // work's next change. What the owner said in it from this window stands under it until a read holds it, by its number.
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
    const next = nextRead(talkNow.current, item.number, talked);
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
  }, [loadTalk, item.number, talked, again]);
  // The talk held of this item, each message marked answered as the latest read says.
  const talkHere = talk !== null && talk.item === item.number ? talk : null;
  const answerReads = useRef(new Map<string, { at: number; failed: boolean }>());
  const refreshTalkQuestion = useCallback(async (message: number, version: number) => {
    const key = `${message}/${version}`;
    const request = { at: placeNow.current, failed: false };
    answerReads.current.set(key, request);
    try {
      const page = await loadTalk(item.number, { before: message + 1, count: 1 });
      if (answerReads.current.get(key) !== request) return;
      const updated = page.messages.find((m) => m.n === message);
      if (updated?.question?.version !== version) throw new Error(TALK_WORDS.questionMissing);
      setTalkFailed((was) => was?.question === key ? null : was);
      if (updated.question.answer === null) return;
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
      if (m.question?.answer !== null) continue;
      const key = `${m.n}/${m.question.version}`;
      current.add(key);
      if (waiting.has(m.n)) continue;
      const request = answerReads.current.get(key);
      if (request === undefined || (request.failed && latestPlace > request.at)) {
        void refreshTalkQuestion(m.n, m.question.version);
      }
    }
    for (const key of answerReads.current.keys()) {
      if (!current.has(key)) answerReads.current.delete(key);
    }
  }, [again, latestPlace, talkHere, work, refreshTalkQuestion]);
  const talkHeld = talkHere === null ? [] : talkHere.messages.map((m) => answeredNow(m, talkHere.answered));
  const talkShown = [...talkHeld, ...talkSaid.filter((m) => !talkHeld.some((x) => x.n === m.n))];
  // The owner can say a reply from an older page. Its number only extends what was read if it follows the page
  // or a previous reply with no gap in between.
  // default: a talk not yet read has no message to say was read.
  const talkAfter = talkSaid.reduce((after, m) => m.n === after + 1 ? m.n : after, talkHeld.at(-1)?.n ?? 0);
  // default: a talk not read yet counts what the owner said in it from this window.
  const talkCount = Math.max(talked, talkHere?.latest ?? 0, talkShown.at(-1)?.n ?? 0);
  // default: a talk not read yet has nothing before the oldest held.
  const talkOldest = talkHere?.messages[0]?.n ?? null;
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
    // The engine reads the architect's messages as it takes the owner's words to the architect.
    const stands = unreadNow.current;
    if (stands.some((r) => r.kind === 'talk')) onUnread?.(afterWords(stands, [], { architect: true, cells: [] }));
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
  // The run asked for by its number, which Step shows until the page or the owner chooses another row, read by its
  // number: a round asked for from outside (`round`), its round open and lit and its name above it, which the owner can
  // copy; or a run the owner opened from what the work did, no round of it named. One way opens a run by its number.
  const [runAsked, setRunAsked] = useState<RunAsked | null>(null);
  // The round the work's page names by its address, which Step shows open and lit where no run is asked for.
  const namedByPage = useContext(ChosenRound);
  const roundShown = runAsked === null ? namedByPage : runAsked.named;
  useEffect(() => setRunAsked(null), [row]);
  const setTabNow = useRef(setTab);
  useEffect(() => {
    setTabNow.current = setTab;
  });
  // Each ask is taken once, by whichever window of the item is drawn, and asked again as its `seq` changes.
  useEffect(() => {
    if (roundAsked === undefined || taken.current.round === roundAsked.seq) return;
    taken.current.round = roundAsked.seq;
    const named = { run: roundAsked.run, round: roundAsked.round, scrolled: { current: false } };
    setRunAsked({ run: roundAsked.run, named });
    setTabNow.current('step');
  }, [roundAsked, taken]);
  // The passage quoted and the box it is held for. It is kept with the item until it is replaced, taken off or its
  // send is accepted (`writeQuote`), so that it is there when the item is drawn again. The effect below reads and
  // numbers a kept quote before the page is painted. The page holds one quote per item and tells each window when it
  // changes (`setPageQuote`), so a send accepted after its window was replaced can still clear the quote now shown.
  const [quoteNow, setQuoteNow] = useState<{ item: number; held: Held | null } | null>(null);
  // The last quote action and whether it opens the section alone or also focuses the box.
  const [quotePress, setQuotePress] = useState<{ n: number; to: QuoteTo | null; focus: boolean }>(
    { n: 0, to: null, focus: false },
  );
  const quoteHandled = useRef({ opened: 0, focused: 0 });
  const quoteHeld = quoteNow?.item === item.number ? quoteNow.held : null;
  useLayoutEffect(() => {
    if (quoteNow?.item === item.number) return;
    const held = heldOf(item.number);
    if (held !== null) setQuoteNow({ item: item.number, held });
  }, [item.number, quoteNow]);
  // Registered in the layout phase, with the read above, so that no take can land between the read and the registration.
  useLayoutEffect(() => {
    const tell = (moved: boolean) => {
      // default: without an entry for this item, the page has no quote to show.
      setQuoteNow({ item: item.number, held: heldInPage.get(item.number) ?? null });
      setQuotePress((was) => {
        if (moved) return { n: was.n + 1, to: { to: 'talk' }, focus: false };
        return was.to === null ? was : { ...was, to: null };
      });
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
  // default: without a held quote there is no box to mark as its destination.
  const quoteTo = quoteHeld?.to ?? null;
  const wordsBlock = quoteTo?.to === 'words' ? quoteTo.block : null;
  const [offer, setOffer] = useState<{ x: number; y: number; text: string } | null>(null);
  // Whom the message being written goes to, where the owner chose; and how many times a question was taken to Agents,
  // to bring the box into view once it is drawn for the cell chosen, opening the section first where it is folded.
  const [messageTo, setMessageTo] = useState<string | null>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  const talkBox = useRef<HTMLTextAreaElement>(null);
  const agents = useRef<HTMLElement>(null);
  const talkSection = useRef<HTMLElement>(null);
  // The oldest message held before which `m` last had a page read, so that it asks for each page once.
  const talkReached = useRef<number | null>(null);
  // Reads the page of the talk before the oldest message held, of this many messages; the oldest drawn stays where it
  // stands on the screen once the page is drawn above it.
  const talkBefore = useCallback(
    (count: number) => {
      const held = talkNow.current;
      const oldest = held !== null && held.item === item.number ? held.messages[0]?.n : undefined;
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
  // The block and the oldest message held before which `m` last had a page of a cell's words read, so that it asks for
  // each page once.
  const wordsReached = useRef<string | null>(null);
  // Reads the page of the block's words before the oldest message held, of as many versions as `count`; the oldest
  // drawn of the block stays where it stands on the screen once the page is drawn above it.
  const wordsBefore = useCallback(
    (block: string, count: number) => {
      const held = wordsNow.current.get(block);
      const oldest = held?.versions[0]?.version.number;
      if (held === undefined || oldest === undefined || loadWords === undefined) return;
      const asked = { before: oldest, count };
      // default: the failure of the read is said by `setWordsFailed`, and the words held stay as they were.
      loadWords(held.work, block, asked).then(
        (page) => {
          wordsAnchor.current = wordsAnchorOf(inner.current, block, 'oldest');
          setWords((was) => {
            const now = was.get(block);
            return now === undefined ? was : withWords(was, tookWords(now, held.work, block, page, 'before', asked));
          });
          setWordsFailed(null);
        },
        (e: unknown) => {
          wordsReached.current = null;
          setWordsFailed({ why: refusal(e), at: placeNow.current });
        },
      );
    },
    [loadWords],
  );
  useLayoutEffect(() => {
    const anchor = wordsAnchor.current;
    if (anchor === null) return;
    wordsAnchor.current = null;
    const drawn = inner.current?.querySelector<HTMLElement>(`[data-message="${anchor.key}"]`);
    if (drawn != null) keepAt(drawn, anchor.top);
  }, [words]);
  // The box and the section of each cell's words the card names, by the datum, each made once as it is first drawn.
  const wordsRefs = useRef(
    new Map<string, { box: RefObject<HTMLTextAreaElement | null>; section: RefObject<HTMLElement | null> }>(),
  );
  const cardSections = useRef(new Map<string, RefObject<HTMLElement | null>>());
  const cardSectionRefOf = useCallback((title: string) => {
    let ref = cardSections.current.get(title);
    if (ref === undefined) {
      ref = createRef<HTMLElement>();
      cardSections.current.set(title, ref);
    }
    return ref;
  }, []);
  const wordsRefOf = useCallback((block: string) => {
    let refs = wordsRefs.current.get(block);
    if (refs === undefined) {
      refs = { box: createRef<HTMLTextAreaElement>(), section: createRef<HTMLElement>() };
      wordsRefs.current.set(block, refs);
    }
    return refs;
  }, []);
  // Open the section named by the quote action once, then focus its box once if asked. Card words can have a box
  // directly inside another section. A fold opening updates `unshut` and draws its box. A tab change may draw it too.
  useEffect(() => {
    const to = quotePress.to;
    if (to === null) return;
    const refs = to.to === 'words' ? wordsRefOf(to.block)
      : to.to === 'talk' ? { section: talkSection, box: talkBox }
      : { section: agents, box };
    const section = refs.section.current;
    const field = refs.box.current;
    if (section === null && field === null) return;
    if (quoteHandled.current.opened !== quotePress.n) {
      quoteHandled.current.opened = quotePress.n;
      const head = section?.querySelector<HTMLButtonElement>(':scope > .cw-fold-head[aria-expanded="false"]');
      if (head != null) {
        head.click();
        return;
      }
    }
    if (quotePress.focus && field !== null && quoteHandled.current.focused !== quotePress.n) {
      quoteHandled.current.focused = quotePress.n;
      field.scrollIntoView({ block: 'center', behavior: 'smooth' });
      field.focus({ preventScroll: true });
    }
  }, [quotePress, tab, unshut, wordsRefOf]);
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
  const hasTalk = talkHere !== null;
  const hasQuestion = talkHere?.messages.some((m) => m.n === talkQuestion) === true;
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
    void loadTalk(item.number, { before: talkQuestion + 1, count: TALK_PAGE }).then(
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
  }, [item.number, loadTalk, talkQuestion, hasTalk, hasQuestion]);
  useEffect(() => {
    if (wait === undefined || shownWait.current === wait) return;
    // default: no element yet has no cards.
    const card = [...(inner.current?.querySelectorAll<HTMLElement>('[data-wait]') ?? [])].find((c) => c.dataset.wait === wait);
    if (!card) return;
    shownWait.current = wait;
    card.scrollIntoView({ block: 'center' });
  });
  // Where a question taken to be discussed goes: into the box of its cell's words where that box is drawn, else as Quote
  // puts a passage (Agents where Agents draws its box, else the talk).
  const discussTo = (c: Choice): QuoteTo => {
    const words = data.find((d) => d.kind === 'words' && d.cell === c.asks?.cell && wordsBoxDrawn(data, read, d.block));
    if (words !== undefined) return { to: 'words', block: words.block };
    return composeDrawn ? { to: 'agents' } : { to: 'talk' };
  };
  // A question taken to be discussed is quoted into the box discussTo gives. An Agents box goes to the line of the cell that
  // asked it, or for a question of the plan to the line the work stands at. Nothing else changes: the work is not paused.
  const discuss = (c: Choice) => {
    const to = discussTo(c);
    if (to.to !== 'words') {
      // default: a cell the outline lacks has no line to message.
      setMessageTo(read?.outline.cells.find((x) => x.id === c.asks?.cell)?.line ?? null);
    }
    quoteInto(quoteOf(c), to);
  };
  // What the Discuss button of a question says of its box, when pointed at.
  const discussInto = (c: Choice): string => {
    const to = discussTo(c);
    return to.to === 'words' ? QUOTE_WORDS.intoWords : to.to === 'agents' ? QUOTE_WORDS.intoAgents : QUOTE_WORDS.intoTalk;
  };
  // Quotes a passage into the box it goes to: the quote is held for that box, and the press opens the box's section where
  // it is folded and takes the focus into the box (the effect above).
  const quoteInto = (text: string, to: QuoteTo) => {
    setPageQuote(item.number, { text, to });
    setQuotePress((was) => ({ n: was.n + 1, to, focus: true }));
  };
  const jump = (at: number) =>
    document.getElementById(messageId(work.number, at))?.scrollIntoView({ block: 'center', behavior: 'smooth' });
  // The messages the window draws, in one list: those the body was read with and those of the cells' words held a page
  // at a time, in the order they were said; and under them what the owner said that no read holds yet. Each with its
  // key, by its place.
  const paged = useMemo(() => (read === null || loadWords === undefined ? [] : wordsOnCard(read)), [read, loadWords]);
  const messages = useMemo(() => {
    const held = paged.flatMap((w) => {
      const now = words.get(w.name);
      return now === undefined || read === null ? [] : heldMessages(now, read, w, w.cell);
    });
    const readSo = held.length === 0 ? body.messages : [...body.messages, ...held].sort((a, b) => a.at - b.at);
    return inThreads(said.length === 0 ? readSo : [...readSo, ...said]);
  }, [paged, words, read, body, said]);
  const keys = useMemo(() => messageKeys(messages), [messages]);
  // Under the owner's latest words to each cell that it has not taken, why it has not: which cell takes them, and what
  // the work does now.
  const notTaken = useMemo(() => latestNotTaken(messages), [messages]);
  const heldNote = (i: number): string | null => {
    const cell = messages[i].to.find((c) => notTaken.get(c) === i);
    return cell === undefined ? null : heldWords(work, cell, titleOf(read, cell));
  };
  const about = (c: Choice) => messagesAbout(messages, c);
  // Whether a message is a reply the engine says the owner has not read.
  const isUnread = (m: Message): boolean => m.reply !== undefined && replyIsUnread(unread, m.reply);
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
  const unreadReplies = unread.filter((r) => r.kind === 'reply').length;
  const unreadTalk = unread.filter((r) => r.kind === 'talk').length;
  // Each words datum the card names with a reply the owner has not read, as `block:count`, so that the walk opens the
  // fold that holds it, a section of the card among them, as it opens Agents and the talk.
  const unreadOnCard = data
    .filter((d) => d.kind === 'words')
    .map((d) => `${d.block}:${unread.filter((r) => r.kind === 'reply' && r.block === d.block).length}`)
    .join(' ');
  // The page before the oldest message of the talk held that the walk needs, to reach a message of the architect's the
  // owner has not read that is older: none where every one is held.
  const talkReach = reachBack(talkHere, unread.flatMap((r) => (r.kind === 'talk' ? [r.n] : [])));
  const reachBefore = talkReach === null ? null : talkReach.before;
  const reachCount = talkReach === null ? 0 : talkReach.count;
  // And the page before the oldest message held of a cell's words the card names that the walk needs, to reach a reply
  // the owner has not read that is older: of the first such cell's words, none where every one is held.
  const [wordsReach] = paged.flatMap((w) => {
    const versions = unread.flatMap((r) => (r.kind === 'reply' && r.block === w.name ? [r.version] : []));
    // default: words not held yet hold no reply to reach before.
    const reach = reachBackWords(words.get(w.name) ?? null, versions);
    return reach === null ? [] : [{ block: w.name, ...reach }];
  });
  const reachWords = wordsReach === undefined ? null : wordsReach.block;
  const reachWordsBefore = wordsReach === undefined ? 0 : wordsReach.before;
  const reachWordsCount = wordsReach === undefined ? 0 : wordsReach.count;
  // A page of a cell's words, or of the talk, that could not be read is read again for `m` once the work has changed
  // since: no read of the talk is made again by itself where nothing new was said in it, so the failure would stand.
  const wordsAgain = wordsFailed === null || latestPlace > wordsFailed.at;
  const talkAgain = talkFailed === null || latestPlace > talkFailed.at;
  useEffect(() => {
    if (area === undefined || taken.current.area === area.seq) return;
    if (tab !== 'item') {
      if (chosenTab === undefined) setOwnTab('item');
      return;
    }
    if (!bodyRead || (unreadTalk > 0 && !talkRead)) return;
    const onCard = (unreadOnCard.split(' ').filter((pair) => pair !== '')).map((pair) => {
      const [block, count] = pair.split(':');
      return { drawn: `[data-reply][data-block="${block}"]`, count: Number(count), section: wordsRefOf(block).section };
    });
    const folded = [
      { drawn: '[data-reply]', count: unreadReplies, section: agents },
      { drawn: '[data-talk]', count: unreadTalk, section: talkSection },
      ...onCard,
    ]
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
    // So is a reply of a cell's words the card names.
    if (reachWords !== null && wordsAgain) {
      const at = `${reachWords}/${reachWordsBefore}`;
      if (wordsReached.current !== at) {
        wordsReached.current = at;
        wordsBefore(reachWords, reachWordsCount);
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
    unreadReplies,
    unreadOnCard,
    wordsRefOf,
    unreadTalk,
    redrawn,
    onArea,
    reachBefore,
    reachCount,
    talkAgain,
    talkBefore,
    reachWords,
    reachWordsBefore,
    reachWordsCount,
    wordsAgain,
    wordsBefore,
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
  // The questions put to the owner that stand, once the texts that may point to them are read, or could not be; each
  // not yet answered with the option picked, by the version it answers.
  const [answers, setAnswers] = useState<Record<string, number | null>>({});
  const placed = (c: Choice) => mocksShown() || (c.asks !== undefined && readWith.has(c.asks.question));
  const questions = questionsStanding(read?.questions, work)
    .filter(placed)
    // default: a question with no pick yet has none chosen.
    .map((c) => (c.confirmed === true ? c : { ...c, chosen: answers[pickKey(c)] ?? null }));
  // Those still to answer.
  const toAnswer = questions.filter((q) => q.confirmed !== true);
  // Whether a question has its answer: an option picked.
  const answered = (q: Choice) => q.chosen !== null;
  // Whether the card names the questions of the cell that asked a question: it then stands there and nowhere else, and
  // only while it waits for an answer.
  const onCard = (q: Choice) => data.some((d) => d.kind === 'questions' && d.cell === q.asks?.cell);
  const shownQuestions = questions.filter((q) => q.confirmed !== true || !onCard(q));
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
      ...messages.flatMap((m, i): Pointing[] => (m.who === 'owner' ? [] : [{ key: keys[i], text: m.text }])),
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
      pick={q.confirmed === true ? undefined : (o) => pickQuestion(q, o)}
      discuss={() => discuss(q)}
      discussTitle={discussInto(q)}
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
  // Every question picked is sent, from whichever card: each answer, one after another, as the option picked, counted
  // from one, to the version of the work's question. Those not picked stay as they stand.
  const answering = useSending(send);
  const [sentFrom, setSentFrom] = useState<string | null>(null);
  const picked = toAnswer.filter(answered);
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
  };
  const answersToSend = {
    picked: picked.length,
    all: toAnswer.length,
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
  // The item's talk with the architect, where the card puts it, else under the body.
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
  const answerTalkQuestion = async (what: Extract<Act, { kind: 'answerItemQuestion' }>) => {
    await send(what);
    await refreshTalkQuestion(what.message, what.version);
  };
  const talkPart = (
    <Talk
      key="talk"
      section={talkSection}
      {...folds(WINDOW_SECTIONS.talk, shut.talk)}
      messages={talkShown}
      count={talkCount}
      // default: a talk not read yet has nothing before the oldest held.
      earlier={(talkOldest ?? 1) - 1}
      onEarlier={() => talkBefore(TALK_PAGE)}
      // default: a talk with no messages held has its newest held at none, 0.
      onLatest={talkHere !== null && talkCount > (talkHere.messages.at(-1)?.n ?? 0) ? readLatestTalk : undefined}
      read={talkHere !== null}
      failed={talkFailed === null ? null : talkFailed.why}
      isUnread={(m) => m.from === 'architect' && talkIsUnread(unread, m.n)}
      followed={followed}
      mark={(m, readNow) => mark({ kind: 'talk', n: m.n }, { kind: 'talk', n: m.n }, readNow)}
      question={(m) => {
        if (m.question === undefined) return null;
        const key = waitsOf(work).find((w) => w.ends.kind === 'itemAnswer' && w.ends.message === m.n)?.key;
        return (
          <ItemQuestionCard
            key={`${m.n}-${m.question.version}`}
            message={m.n}
            question={m.question}
            wait={key}
            answer={answerTalkQuestion}
            discuss={() => m.question !== undefined && quoteInto(m.question.ask, { to: 'talk' })}
          />
        );
      }}
    >
      <TalkBox
        item={item.number}
        after={talkAfter}
        say={(said) => sayInTalk(item.number, said)}
        sent={saidInTalk}
        quote={quoteTo?.to === 'talk' ? quote : null}
        unquote={() => takeQuote(quoteHeld)}
        box={talkBox}
      />
    </Talk>
  );
  // Whether a message is of the owner's words to this cell or of the cell's reply.
  const withCell = (m: Message, cell: string) => m.who === cell || (m.who === 'owner' && m.to.includes(cell));
  // The cells whose words stand on the card now: their section draws their messages, and Agents does not.
  // The cells whose words the card names: their messages stand there while they stand, and never in Agents.
  const wordsCells = data.flatMap((d) => (d.kind === 'words' && d.cell !== null ? [d.cell] : []));
  const elsewhere = new Set(messages.flatMap((m, i) => (wordsCells.some((c) => withCell(m, c)) ? [i] : [])));
  // Whether Agents has anything to draw: a message that no section of the card draws, or a line with a cell that takes
  // the owner's words whose words the card does not name. Where the card names the words of every cell that takes
  // them, as the architect's names P1's, nothing is left for it, and it is not drawn; a flow with no cell that takes
  // words keeps it, to say so.
  const outlineRead = read?.outline;
  const speaks = (c: { words: unknown; line: string | null }) => c.words !== null && c.line !== null;
  // Until the work's page is read whether anything is left for it is not known, and nothing is drawn that would go
  // again once it is; where the page could not be read, it says why.
  const agentsDrawn =
    page !== null &&
    (outlineRead === undefined ||
      !outlineRead.cells.some(speaks) ||
      outlineRead.cells.some((c) => speaks(c) && !wordsCells.includes(c.id)) ||
      messages.some((_, i) => !elsewhere.has(i)));
  // Quote and Discuss need to know whether Agents has a box. A quote already held there needs the same check while
  // another tab is shown. Only drawing Agents needs to choose a particular line.
  const targets = agentsDrawn && read !== null && (tab === 'item' || quoteTo?.to === 'agents')
    ? targetsOf(read, wordsCells)
    : [];
  const taking = targets.filter((t) => refusedTo(t.speaking) === null);
  const composeDrawn = taking.length > 0;
  // A passage held for a box that is no longer drawn moves to the talk, once, and stays there when the box comes back:
  // Agents' box, or the words of a card's cell. Nothing moves while the page is not yet read, or failed to read, as the
  // box is not known to be gone then.
  useEffect(() => {
    if (quoteHeld === null || page === null || 'failed' in page) return;
    const to = quoteHeld.to;
    const gone = to.to === 'agents' ? !composeDrawn : to.to === 'words' ? !wordsBoxDrawn(data, read, to.block) : false;
    if (!gone) return;
    movePageQuote(item.number, quoteHeld.pressed);
  }, [item.number, quoteHeld, page, composeDrawn, data, read]);
  // How many messages of a cell's words held a page at a time come before the oldest held; none of words read whole.
  // default: words read whole, or not read yet, hold every message read.
  const wordsEarlier = (block: string): number => words.get(block)?.earlier ?? 0;
  // The cells' words held a page at a time that Agents draws, as their section does not stand: Agents counts their
  // messages not held, and reads the page before the oldest held of each at a press.
  const inAgents = paged.filter((w) => !wordsCells.includes(w.cell));
  const agentsEarlier = inAgents.reduce((n, w) => n + wordsEarlier(w.name), 0);
  const agentsPage = inAgents.reduce((n, w) => n + Math.min(TALK_PAGE, wordsEarlier(w.name)), 0);
  // The button that reads the page before the oldest message held of the cells' words, saying how many it reads; and
  // why the last page asked for could not be read.
  const earlierButton = (reads: number, onPress: () => void) => (
    <>
      {wordsFailed !== null && <p className="failed small">{PART_WORDS.earlierUnreadable(wordsFailed.why)}</p>}
      {reads > 0 && (
        <button type="button" className="link small cw-earlier-above" onClick={onPress}>
          {PART_WORDS.earlier(reads)}
        </button>
      )}
    </>
  );
  // Marks a reply of a cell read or not read.
  const markReply = (m: Message, readNow: boolean) => {
    if (m.reply === undefined) return;
    const { block, at } = m.reply;
    mark({ kind: 'reply', block, at }, { kind: 'reply', ...m.reply }, readNow);
  };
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
  // The section of a cell's words the card names: the owner's words to the cell and its replies, in the look of
  // Agents, then the box to write to the cell, which keeps what is typed under the datum's name (principle
  // typed-words-are-kept); where the engine has no cell to give the words to, why, in its words. In a section of the
  // card, the same with no fold of its own, the box under the title the block's file gives it where it gives one.
  const wordsBody = (d: CardDatum, cell: string, boxTitle?: string) => {
    const said = messages.flatMap((m, i) => (withCell(m, cell) ? [i] : []));
    const earlier = wordsEarlier(d.block);
    const to: SpokenTo = { kind: 'cell', cell };
    const speaking = read?.speaking?.find((x) => sameTo(x.to, to));
    const refused = refusedTo(speaking);
    // default: words the engine does not say it gives to a cell reach none, and `refused` says why.
    const reaches = speaking?.cell ?? null;
    const refs = wordsRefOf(d.block);
    return (
      <>
        {earlierButton(Math.min(TALK_PAGE, earlier), () => wordsBefore(d.block, TALK_PAGE))}
        {said.map((i) => (
          <MessageRow
            key={keys[i]}
            name={keys[i]}
            work={work.number}
            page={read}
            message={messages[i]}
            at={i}
            unread={isUnread(messages[i])}
            followed={followed}
            mark={markReply}
            pointers={pointersOf(messages[i].who === 'owner' ? null : keys[i])}
            held={heldNote(i)}
          />
        ))}
        <div className="write-box cw-compose">
          {boxTitle !== undefined && <p className="muted small cw-box-title">{boxTitle}</p>}
          {refused !== null ? (
            <p className="muted small">{SPEAKING_WORDS.noOne(refused)}</p>
          ) : reaches !== null ? (
            <Compose
              key={draftKey(work.number, d.block)}
              work={work}
              draft={d.block}
              to={to}
              reaches={reaches}
              title={(c) => titleOf(read, c)}
              quote={wordsBlock === d.block ? quote : null}
              unquote={() => takeQuote(quoteHeld)}
              box={refs.box}
              act={send}
              sent={sent}
            />
          ) : null}
        </div>
      </>
    );
  };
  const wordsOf = (d: CardDatum, cell: string) => {
    const refs = wordsRefOf(d.block);
    return (
      <Fold
        key={d.block}
        title={d.block}
        count={messages.filter((m) => withCell(m, cell)).length + wordsEarlier(d.block)}
        section={refs.section}
        isNew={sectionIsNew(news, d.block)}
        {...folds(d.block, shut.section(d.block))}
      >
        {wordsBody(d, cell)}
      </Fold>
    );
  };
  // A datum drawn in a section of the card, with no fold of its own: a text with the questions no text places where it
  // is the last section drawn and stands in view, a cell's questions, or a cell's words. A text new as a whole is told
  // by the word New in its section's head, and the ground lies only under what changed in it.
  const inSection = (d: CardDatum, boxTitle?: string): ReactNode => {
    if (d.kind === 'questions') return questionsOf(d, false);
    if (d.kind === 'words') {
      return d.cell === null ? null : <Fragment key={d.block}>{wordsBody(d, d.cell, boxTitle)}</Fragment>;
    }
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
  // A section of the card: its title as the flow writes it, folded at first where the card says so or where nothing
  // in it is new while something else in the item is, and lighting only what changed in each of its data; the first
  // datum's text under the line of its version, which its block's file may word; each later text that stands in a frame
  // of its own, its head the line of its version, its text lit against the first datum's latest text, with its cell's
  // questions and words, the box under the title its block's file gives; the words of a cell whose text does not
  // stand, while they stand, under the first datum, the box under the title the first datum's file gives; and the
  // earlier versions a press away, last.
  // The element of a section of the card, by which the window opens it and brings it into view: that of the cell's
  // words it draws, where it draws a cell's words, as `m` reaches them by it; else its own, by its title.
  const sectionRefOf = (e: Extract<CardEntry, { kind: 'section' }>): RefObject<HTMLElement | null> => {
    const spoken = data.find((d) => d.kind === 'words' && e.data.includes(d.block));
    return spoken === undefined ? cardSectionRefOf(e.title) : wordsRefOf(spoken.block).section;
  };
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
    const fresh = e.data.some((b) => sectionIsNew(news, b) || unread.some((r) => r.kind === 'reply' && r.block === b));
    return (
      <Fold
        key={at}
        title={e.title}
        isNew={e.data.some((b) => sectionIsNew(news, b))}
        section={sectionRefOf(e)}
        {...folds(e.title, e.folded || (shut.anyFolded && !fresh))}
        note={e.folded ? foldedNote(first.block) : undefined}
      >
        {versionLineOf(first.block, true)}
        {inSection(first)}
        {loose.map((d) => inSection(d, pageOf(first.block).box))}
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
                {later.filter((d) => inFrame(d) && d.cell === f.cell).map((d) => inSection(d, pageOf(f.block).box))}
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
  // A run opened from what the work did is shown on the Step tab, asked for by its number, no round of it named.
  const openRun = (run: number) => {
    setRunAsked({ run, named: null });
    setTab('step');
  };
  // What brings into view the section of the card that draws a datum, opening it where it is folded, with the
  // section's title; none where no section of the card draws it.
  const showOnCard = (block: string): { title: string; go: () => void } | null => {
    const e = entries.find((x) => x.kind === 'section' && x.data.includes(block));
    if (e?.kind !== 'section') return null;
    const go = () => {
      const section = sectionRefOf(e).current;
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
          return d.kind === 'questions' ? questionsOf(d) : wordsOf(d, d.cell);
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
  // A message sent stands under the others, the owner's own, until a read of the work brings it.
  const sent = (message: Message) => {
    setSaid((was) => [...was, message]);
    // The engine follows the item as it takes the owner's words, and reads the replies of the cells they are to.
    if (!followed) {
      setFollowAsked(true);
      onFollow?.(true);
    }
    const stands = unreadNow.current;
    const left = afterWords(stands, messages, { architect: false, cells: message.to });
    if (left.length !== stands.length) onUnread?.(left);
  };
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
        {!ended(work) && (
          <Acts
            key={work.number}
            work={work.number}
            paused={work.paused === 'owner' || work.batch != null}
            resumeFromWait={resumeFrom(work)}
            act={send}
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
                {runAsked !== null && runAsked.named !== null && (
                  <p className="small">
                    <a
                      className="link mono"
                      href={hashOf({ view: 'work', work: work.number, run: runAsked.run, round: runAsked.named.round })}
                    >
                      {roundName(work.number, runAsked.run, runAsked.named.round)}
                    </a>
                  </p>
                )}
                <StepTab page={read} row={stepRow} run={runAsked?.run} reader={reader} shown={open} />
              </ChosenRound.Provider>
            )
          ) : tab === 'usage' ? (
            read === null ? <WorkNotRead page={page} /> : <UsageTab page={read} />
          ) : tab === 'work' ? (
            <WorkFacts w={work} verdicts={mock.verdicts} reader={reader} />
          ) : (
            <>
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
                  title={composeDrawn ? QUOTE_WORDS.intoAgents : QUOTE_WORDS.intoTalk}
                  onClick={() => {
                    quoteInto(offer.text, composeDrawn ? { to: 'agents' } : { to: 'talk' });
                    setOffer(null);
                    window.getSelection()?.removeAllRanges();
                  }}
                >
                  <QuoteSign />
                  {ITEM_WINDOW_WORDS.quote}
                </button>
              ) : null}
              {!talkNamed && talkPart}
              {agentsDrawn && (
                <Agents
                  aim={aimOf(read, targets, taking, messageTo, work)}
                  isUnread={isUnread}
                  followed={followed}
                  mark={markReply}
                  section={agents}
                  {...folds(WINDOW_SECTIONS.agents, shut.agents)}
                  work={work}
                  page={page}
                  messages={messages}
                  keys={keys}
                  elsewhere={elsewhere}
                  earlier={agentsEarlier}
                  above={
                    inAgents.length > 0
                      ? earlierButton(agentsPage, () =>
                          inAgents.forEach((w) => {
                            if (wordsEarlier(w.name) > 0) wordsBefore(w.name, TALK_PAGE);
                          }),
                        )
                      : undefined
                  }
                  pointers={(i) => pointersOf(messages[i]?.who === 'owner' ? null : keys[i])}
                  held={heldNote}
                  setMessageTo={setMessageTo}
                  quote={quoteTo?.to === 'agents' ? quote : null}
                  unquote={() => takeQuote(quoteHeld)}
                  box={box}
                  act={send}
                  sent={sent}
                />
              )}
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

/// Why the work's item was cancelled, as its latest cancel in the work's records says: the reason, or none where whoever
/// cancelled gave none, or the records hold no cancel. Nothing while the work's page is not read, or was read before the
/// cancel, so that no reason is said, nor that none was given, before the page knows.
function cancelOf(page: WorkPage | null): { why: string | null } | null {
  if (page === null || page.summary.now.kind !== 'cancelled') return null;
  const cancel = page.steps.findLast((s) => s.kind === 'cancelled');
  if (cancel === undefined || cancel.kind !== 'cancelled' || cancel.why === null) return { why: null };
  return { why: cancel.why.trim() === '' ? null : cancel.why };
}

/// The work's state line, one line, the same part for every state: its dot and the word of its state, the calls of
/// tools it waits for with a link to where each runs, and how long it has waited for them; the cell it stands at where
/// the engine's state names one, as a cell is shown everywhere; where it waits for the items its item depends on,
/// which, as the engine gives them, those cancelled said so; where its item was cancelled, why, as what it waits for is
/// said, in the text's colour as the reason the engine keeps, or that none was given, muted as the page's own words; the
/// work; its pull request, where it has one, a link to it on the host of its repository; and at its right end, where the
/// work changed lines, those it added and removed, as its card says them.
function WorkLine({ w, page }: { w: Summary; page: WorkPage | null }) {
  const { tone, cell } = stateOf(w);
  const time = useNow(tone === 'calling');
  const now = w.now;
  const items = now.kind === 'waits' ? now.on.filter((x) => x.kind === 'items') : [];
  const cancel = now.kind === 'cancelled' ? cancelOf(page) : null;
  const pauseReason = now.kind === 'paused' && now.by === 'owner'
    && resumeFrom(w) === null
    ? now.why : null;
  const lines = linesOf(w);
  return (
    <Line tone={tone} word={<Parts parts={stateParts(w, time)} />}>
      {tone === 'calling' && <CallsTook work={w} />}
      {cell !== null && <CellName cell={cell} page={page} />}
      {items.map((x, i) => (
        <span key={i} className="muted">
          {waitedWords(x)}
        </span>
      ))}
      {pauseReason !== null && <span><Coded text={pauseReason} /></span>}
      {cancel !== null &&
        (cancel.why === null ? (
          <span className="muted">{CANCELLED_WHY.none}</span>
        ) : (
          <span title={CANCELLED_WHY.title}>
            <Coded text={cancel.why} />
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

/// The state of cancelling a work: whether its confirmation shows, the reason the owner has typed, and where focus
/// goes as it opens and closes. The reason stays with the work until the cancel is sent (principle
/// typed-words-are-kept). `waiting` is whether another act of the work is being sent.
function useCancelling(work: number, act: (what: Act) => Promise<unknown>, waiting: boolean) {
  const draft = useDraft(cancelKey(work));
  const [asking, setAsking] = useState(false);
  const [wasWaiting, setWasWaiting] = useState(draft.waiting);
  if (wasWaiting !== draft.waiting) {
    setWasWaiting(draft.waiting);
    if (!draft.waiting) setAsking(draft.refused !== null);
  }
  const showing = asking || draft.waiting;
  const busy = waiting || draft.waiting;
  const blank = draft.text.trim() === '';
  const trigger = useRef<HTMLButtonElement>(null);
  const reason = useRef<HTMLTextAreaElement>(null);
  const pending = useRef<HTMLSpanElement>(null);
  const confirmation = useRef<HTMLDivElement>(null);
  const focusedOnRemoval = useRef(false);
  const previous = useRef({ showing: false, waiting: false });
  const confirmRow = useCallback((node: HTMLDivElement | null) => {
    const row = confirmation.current;
    // The browser clears focus when the confirmation is removed on acceptance.
    if (node === null && row !== null) focusedOnRemoval.current = row.contains(row.ownerDocument.activeElement);
    confirmation.current = node;
  }, []);
  useLayoutEffect(() => {
    const before = previous.current;
    previous.current = { showing, waiting: draft.waiting };
    const row = confirmation.current;
    const restore = focusedOnRemoval.current;
    focusedOnRemoval.current = false;
    if (draft.waiting) pending.current?.focus();
    else if (row !== null && (!before.showing || row.contains(row.ownerDocument.activeElement))) reason.current?.focus();
    else if (!showing && before.showing && (!before.waiting || restore)) trigger.current?.focus();
  }, [draft.waiting, showing]);
  const title = draft.waiting ? CANCEL_WORK.pending : CANCEL_WORK.question;
  return { act, draft, waiting, asking, setAsking, showing, busy, blank, trigger, reason, pending, confirmRow, title };
}

/// The cancel button of a work, which becomes its reason and confirmation, as [`useCancelling`] says.
function CancelForm({ cancel }: { cancel: ReturnType<typeof useCancelling> }) {
  const { act, draft, waiting, setAsking, showing, busy, blank, trigger, reason, pending, confirmRow } = cancel;
  return (
    <>
      {showing ? (
        <div
          className="cw-cancel"
          ref={confirmRow}
          role="group"
          aria-label={draft.waiting ? CANCEL_WORK.pending : CANCEL_WORK.question}
          onKeyDown={(e) => {
            if (e.key !== 'Escape') return;
            e.preventDefault();
            e.stopPropagation();
            if (!draft.waiting) setAsking(false);
          }}
        >
          <span
            className="small cw-cancel-effect"
            role={draft.waiting ? 'status' : undefined}
            tabIndex={-1}
            ref={pending}
          >
            {draft.waiting ? CANCEL_WORK.pending : <>{CANCEL_WORK.question} {CANCEL_DOES}.</>}
          </span>
          <DraftTextarea
            ref={reason}
            draft={draft}
            rows={2}
            aria-label={CANCEL_WORK.reason}
            placeholder={CANCEL_WHY}
            readOnly={draft.waiting}
          />
          <Button disabled={draft.waiting} title={draft.waiting ? CANCEL_WORK.pending : CANCEL_WORK.dismiss} onClick={() => setAsking(false)}>
            {CANCEL_WORK.dismiss}
          </Button>
          <Button
            disabled={busy || blank}
            title={draft.waiting ? CANCEL_WORK.pending : waiting ? CANCEL_WORK.switching : blank ? CANCEL_WORK.needReason : CANCEL_WORK.title}
            onClick={() => {
              void draft.send((why) => act({ kind: 'cancel', why })).then((done) => {
                if (done !== null) setAsking(false);
              });
            }}
          >
            {CANCEL_WORK.confirm}
          </Button>
        </div>
      ) : (
        <Button ref={trigger} title={waiting ? CANCEL_WORK.switching : CANCEL_WORK.title} disabled={waiting} onClick={() => setAsking(true)}>
          {CANCEL_WORK.trigger}
        </Button>
      )}
      {draft.refused !== null && <span className="failed small" role="status">{draft.refused}</span>}
    </>
  );
}

/// Start or pause the work with one switch. An engine pause is let on from its card. Cancelling requires a reason and
/// confirmation.
function resumeFrom(work: Summary): string | null {
  const waits = waitsOf(work);
  if (waits.some((w) => w.ends.kind === 'itemAnswer' && w.ends.starts === true)) return OWNER_PAUSE_WORDS.resumeFromQuestion;
  return waits.some((w) => w.ends.kind === 'ownerPause') ? OWNER_PAUSE_WORDS.resumeFromWait : null;
}

function Acts({ work, paused, resumeFromWait, act }: {
  work: number;
  paused: boolean;
  resumeFromWait: string | null;
  act: (what: Act) => Promise<unknown>;
}) {
  const { waiting, refused, send } = useSending(act);
  const cancel = useCancelling(work, act, waiting);
  const { showing, busy, title } = cancel;
  return (
    <div className="acts cw-acts">
      {/* Going on and paused exclude each other, so they are one switch that shows which the work is in: pressing the
          other choice starts or pauses it. */}
      <Switch<'on' | 'paused'>
        label={WORK_PAUSE.label}
        choices={[
          {
            value: 'on',
            name: WORK_PAUSE.on.name,
            disabled: showing || resumeFromWait !== null,
            title: showing ? title : resumeFromWait === null ? WORK_PAUSE.on.title : resumeFromWait,
          },
          { value: 'paused', name: WORK_PAUSE.paused.name, disabled: showing, title: showing ? title : WORK_PAUSE.paused.title },
        ]}
        value={paused ? 'paused' : 'on'}
        onChange={(to) => {
          if (busy || (to === 'paused') === paused || (to === 'on' && resumeFromWait !== null)) return;
          void send({ kind: to === 'paused' ? 'pause' : 'resume' });
        }}
      />
      <CancelForm cancel={cancel} />
      {refused !== null && <span className="failed small">{refused}</span>}
    </div>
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
  const identity = (wait: Wait) => wait.ends.kind === 'ownerPause' ? `${wait.key}/${wait.ends.pause}` : wait.key;
  const ownsRelease = resumeFrom(work) !== null;
  const stands = sent !== null && waits.some((w) => identity(w) === sent);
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
        <StopCard key={w.key} wait={w.key} why={w.why} who={waitMakersLine(w.architect, w.ends)}>
          {!(ownsRelease && w.ends.kind === 'resume') && (
            <WaitButton wait={w} waiting={stands} send={(what) => send(identity(w), what)} />
          )}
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
  if (ends.kind === 'ownerPause') {
    const owner = ENDS_WORDS.ownerPause;
    return (
      <>
        <p className="cw-stop-do">{OWNER_PAUSE_WORDS.consequences}</p>
        {ends.canDeliver === true && (
          <p className="cw-stop-do">{ENDS_WORDS.resume.delivery}</p>
        )}
        {ends.overlaidWhy !== undefined && (
          <p className="cw-stop-do">{OWNER_PAUSE_WORDS.overlaidPause}. <Coded text={ends.overlaidWhy} /></p>
        )}
        <div className="cw-stop-acts">
          <Button title={OWNER_PAUSE_WORDS.withdrawTitle} disabled={waiting} onClick={() => send({ kind: 'withdrawOwnerWait', pause: ends.pause })}>
            {OWNER_PAUSE_WORDS.withdraw}
          </Button>
          <Button title={owner.title} disabled={waiting} onClick={() => send({ kind: 'resume', ownerWait: ends.pause })}>
            {owner.label}
          </Button>
          <Button title={OWNER_PAUSE_WORDS.deferTitle} disabled={waiting} onClick={() => send({ kind: 'deferOwnerWait', pause: ends.pause })}>
            {OWNER_PAUSE_WORDS.defer}
          </Button>
          <Button title={OWNER_PAUSE_WORDS.cancelTitle} disabled={waiting} onClick={() => send({ kind: 'cancelOwnerWait', pause: ends.pause })}>
            {OWNER_PAUSE_WORDS.cancel}
          </Button>
        </div>
      </>
    );
  }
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

/// Where a draft of a message is kept, so that it is not lost when the panel shows another item.
export const draftKey = (work: number, block: string) => `wf-agents.console-message.${work}.${block}`;

/// Where why a work is to be cancelled is kept while it is typed.
const cancelKey = (work: number) => `wf-agents.console-cancel.${work}`;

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
                pick={choose === undefined || p.confirmed === true ? undefined : (o) => choose(i, o)}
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

/// Whether the cell the owner's words went to has taken them: a clock until a run of it is told them, at its start or
/// in its round, then the page's tick; what it means said on pointing at it.
function TakenMark({ taken, to }: { taken: boolean; to: string }) {
  return (
    <ReceiptMark taken={taken} words={taken ? ITEM_WINDOW_WORDS.takenBy(to) : ITEM_WINDOW_WORDS.notTakenYet(to)} />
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
function ChoiceBox({ p, by, pick, discuss, discussTitle, messages, jump, links, ownerWait, reason, failed }: {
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
  ownerWait?: string;
  reason?: string;
  failed?: string | null;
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
      {open && p.remark !== undefined ? <Remark remark={p.remark} asks={p.asks} /> : null}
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
          {stopKey !== undefined && p.asks !== undefined ? <SendAnswers at={stopKey} /> : null}
          {discuss !== undefined ? (
            <Button title={discussTitle} onClick={discuss}>
              {ITEM_WINDOW_WORDS.discuss}
            </Button>
          ) : null}
        </div>
      ) : null}
      {stopKey !== undefined && p.asks !== undefined ? <SendRefused at={stopKey} /> : null}
      {failed != null ? <p className="failed small">{failed}</p> : null}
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

/// Agents, what the owner says to the work's cells and their answers: the messages written before, the owner's and the
/// replies, a reply new to the owner on the ground of what is new with the word New after its writer, and a box to
/// write one. The owner picks the line it goes to, of the lines one of whose cells has words of its own, and what they
/// send is said to that line; the engine chooses the cell it reaches (`speaking`). Each button names its line and,
/// where the engine has a cell to give the words to on it, that cell by its id; a line on which it has none is grey,
/// cannot be picked, and says why on pointing at it, in the engine's words. Of the lines that take the words, the one
/// picked at first is the line the work stands at, else the one it reached last; where none takes them, none is picked,
/// no box is drawn, and why is said once, under the lines. The line under the box names the cell the words reach by its
/// title.
function Agents({ work, page, messages, keys, elsewhere, aim, earlier = 0, above, isUnread, followed, mark, section, shut, onTurn, pointers, held, setMessageTo, quote, unquote, box, act, sent }: {
  work: Summary;
  /// Where the owner's words go (`aimOf`), worked out by the window once for every box that takes them.
  aim: Aim;
  page: PageState;
  messages: Message[];
  /// The key of each message, by its place (`messageKeys`).
  keys: string[];
  /// The messages, by their places, that a section of a cell's words on the item's card draws, which Agents does not
  /// draw again.
  elsewhere: ReadonlySet<number>;
  /// How many messages it draws come before those held, of a cell's words read a page at a time, which it counts; and
  /// what stands above its messages: the button that reads the page before them. None of words read whole.
  earlier?: number;
  above?: ReactNode;
  /// Whether a message is a reply the engine says the owner has not read.
  isUnread: (m: Message) => boolean;
  /// Whether the owner follows the item: a reply of an item not followed is unread to none, and cannot be marked.
  followed: boolean;
  /// Marks a reply read or not read.
  mark: (m: Message, read: boolean) => void;
  /// The section's element, for the one that opens it where the owner is taken to a reply in it.
  section: RefObject<HTMLElement | null>;
  /// Whether it is drawn folded at first, and what is told of each press of its head (`Fold`).
  shut: boolean;
  onTurn: (open: boolean) => void;
  /// What a message, by its place, draws at its pointers to the questions.
  pointers: (at: number) => Pointers;
  /// What a message, by its place, says of why the cell has not taken it, where it is the latest the cell has not.
  held: (at: number) => string | null;
  /// The line the owner chose the message goes to; it is set here.
  setMessageTo: (line: string) => void;
  quote: string | null;
  unquote: () => void;
  box: RefObject<HTMLTextAreaElement | null>;
  act: (what: Act) => Promise<unknown>;
  sent: (message: Message) => void;
}) {
  const read = pageIn(page);
  const { targets, target, reaches, none } = aim;
  // Why the words said to a line reach no cell, where they reach none.
  const refusedOn = (t: Target): string | null => refusedTo(t.speaking);
  return (
    <Fold
      title={WINDOW_SECTIONS.agents}
      count={messages.length - elsewhere.size + earlier}
      section={section}
      shut={shut}
      onTurn={onTurn}
    >
      {above}
      {messages.map((n, i) =>
        elsewhere.has(i) ? null : (
          <MessageRow
            key={keys[i]}
            name={keys[i]}
            work={work.number}
            page={read}
            message={n}
            at={i}
            unread={isUnread(n)}
            followed={followed}
            mark={mark}
            pointers={pointers(i)}
            held={held(i)}
          />
        ),
      )}
      {/* Agents is drawn once the work's page is read or could not be (`agentsDrawn`). */}
      {page === null ? null : 'failed' in page ? (
        <p className="failed small">{ITEM_WINDOW_WORDS.couldNotReadWork(page.failed)}</p>
      ) : targets.length === 0 ? (
        <p className="muted">{ITEM_WINDOW_WORDS.noCellTakes}</p>
      ) : (
        <div className="write-box cw-compose">
          <div className="cw-to switch" role="radiogroup" aria-label={ITEM_WINDOW_WORDS.whom}>
            <SwitchTaken value={target?.line} />
            {targets.map((t) => {
              const refused = refusedOn(t);
              const chosen = t.line === target?.line;
              return (
                <button
                  key={t.line}
                  type="button"
                  role="radio"
                  className="switch-choice"
                  aria-checked={chosen}
                  aria-pressed={chosen}
                  disabled={refused !== null}
                  title={refused === null ? undefined : SPEAKING_WORDS.noOne(refused)}
                  onClick={() => setMessageTo(t.line)}
                >
                  {t.speaking?.cell == null ? t.line : `${t.line} · ${t.speaking.cell}`}
                </button>
              );
            })}
          </div>
          {target !== undefined && reaches !== null ? (
            <Compose
              key={draftKey(work.number, `${target.line}_spoken_to`)}
              work={work}
              draft={`${target.line}_spoken_to`}
              to={target.to}
              reaches={reaches}
              title={(cell) => titleOf(read, cell)}
              quote={quote}
              unquote={unquote}
              box={box}
              act={act}
              sent={sent}
            />
          ) : (
            <p className="muted small">{SPEAKING_WORDS.noOne(none)}</p>
          )}
        </div>
      )}
    </Fold>
  );
}

/// Whether two say the words to the same line or to the same cell.
const sameTo = (a: SpokenTo, b: SpokenTo): boolean =>
  a.kind === 'line' ? b.kind === 'line' && a.line === b.line : b.kind === 'cell' && a.cell === b.cell;

/// A message of the owner's words to a cell or of a cell's reply, as Agents and a section of a cell's words draw it: on
/// its first line its writer, the word Unread after a reply the owner has not read, to whom, when, and of the owner's
/// words whether the cell has taken them; the owner's on the accent's tint, a reply not read on the ground of what is
/// unread, a click on a reply turning it read or not read; then the passage it quotes and what it says.
function MessageRow({ name, work, page, message, at, unread, followed, mark, pointers, held }: {
  /// Its key (`messageKeys`), by which the window finds it to keep it where it stands.
  name: string;
  work: number;
  page: WorkPage | null;
  message: Message;
  /// Its place among the window's messages, which names it to bring into view.
  at: number;
  /// Whether it is a reply the engine says the owner has not read.
  unread: boolean;
  /// Whether the owner follows the item: a reply of an item not followed is unread to none, and cannot be marked.
  followed: boolean;
  /// Marks a reply read or not read.
  mark: (m: Message, read: boolean) => void;
  /// What it draws at its pointers to the questions.
  pointers: Pointers;
  /// Why the cell the owner's words went to has not taken them, said under them; none where it has, or took later ones.
  held: string | null;
}) {
  const m = message;
  const to = m.to.map((x) => writerOf(x, page)).join(', ');
  return (
    <div
      id={messageId(work, at)}
      className={
        m.who === 'owner' ? 'cw-message cw-message-owner' : unread ? 'cw-message cw-message-unread' : 'cw-message'
      }
      data-message={name}
      data-block={m.of === undefined ? undefined : m.of.block}
      data-reply={m.reply === undefined ? undefined : replyKey(m.reply)}
      data-unread={unread ? '' : undefined}
      {...(m.reply === undefined ? {} : turnsReadProps(followed, !unread, () => mark(m, unread)))}
    >
      <div className="status-line">
        <span className="status-word">{m.author === undefined ? writerOf(m.who, page) : writerWords(m.author)}</span>
        {unread && <NewMark word={UNREAD_WORD} />}
        <span className="muted">{ITEM_WINDOW_WORDS.to(to)}</span>
        <span className="mono muted">{ITEM_WINDOW_WORDS.ago(ago(m.at))}</span>
        {m.taken !== undefined && <TakenMark taken={m.taken} to={to} />}
      </div>
      {m.quote !== null ? <blockquote className="cw-quote">{m.quote}</blockquote> : null}
      <Markdown text={m.text} pointers={pointers} />
      {held !== null && <p className="muted small cw-held">{held}</p>}
    </div>
  );
}

/// Why the words said to a line or to a cell reach no cell, as the engine says where it would give them; none where
/// they reach one.
const refusedTo = (speaking: Speaking | undefined): string | null =>
  speaking === undefined
    ? SPEAKING_WORDS.unsaid
    : speaking.cell === null
      // default: an engine that gives no reason is said so.
      ? (speaking.refused ?? SPEAKING_WORDS.noReason)
      : null;

/// A line whose cells take the owner's words, with what the engine says of words said to it: the cell it reaches, or why
/// no cell can take them.
interface Target {
  line: string;
  to: SpokenTo;
  speaking: Speaking | undefined;
}

/// Where the owner's words in an item's window go: the lines that take them (`targets`), the line the message goes to
/// (`target`), the cell that line reaches (`reaches`), and why no line takes them where none does (`none`).
interface Aim {
  targets: Target[];
  target: Target | undefined;
  reaches: string | null;
  none: string;
}

/// The lines one of whose cells has words of its own, leaving out the cells whose words the card names (`named`).
function targetsOf(read: WorkPage, named: readonly string[]): Target[] {
  const { cells, lines } = read.outline;
  return lines
    .filter((l) => cells.some((c) => c.line === l.name && c.words !== null && !named.includes(c.id)))
    .map((l) => {
      const to: SpokenTo = { kind: 'line', line: l.name };
      return { line: l.name, to, speaking: read.speaking?.find((s) => sameTo(s.to, to)) };
    });
}

/// Of the lines taking words, choose the line the owner chose, else the line the work stands at, else the one it
/// reached last. If no run reached one of those lines, use the first that takes words.
function aimOf(read: WorkPage | null, targets: Target[], taking: Target[], messageTo: string | null, work: Summary): Aim {
  // default: a cell the outline lacks has no line.
  const lineOf = (cell: string | null) => read?.outline.cells.find((c) => c.id === cell)?.line ?? null;
  let target: Target | undefined = taking[0];
  if (taking.length > 1 && read !== null) {
    // default: without a chosen line that takes words, try the line the work stands at.
    target = taking.find((t) => t.line === messageTo) ?? taking.find((t) => t.line === lineOf(stateOf(work).cell));
    for (let i = read.steps.length - 1; target === undefined && i >= 0; i--) {
      const step = read.steps[i];
      if (step.kind === 'run') {
        const line = lineOf(step.cell);
        target = taking.find((t) => t.line === line);
      }
    }
    // default: with no match from the choice, current cell or history, use the first line that takes words.
    target ??= taking[0];
  }
  // default: no line takes the words, so no cell is reached.
  const reaches = target?.speaking?.cell ?? null;
  // Why no line takes the words, where none does: each reason the engine gives, once.
  // default: a line with no reason says nothing, and the reasons said are those there are.
  const none = [...new Set(targets.map((t) => refusedTo(t.speaking) ?? ''))].filter((why) => why !== '').join('; ');
  return { targets, target, reaches, none };
}

/// Whether the card draws the words of a block: its datum stands, and the engine reaches a cell by the words, so that the
/// box they are quoted into is drawn.
function wordsBoxDrawn(data: readonly CardDatum[], read: WorkPage | null, block: string): boolean {
  return data.some((d) => {
    if (d.kind !== 'words' || d.block !== block || !d.stands || d.cell === null) return false;
    const cell = d.cell;
    // default: the card draws a words box only when the engine says its words reach a cell.
    return read?.speaking?.some((x) => sameTo(x.to, { kind: 'cell', cell }) && x.cell !== null) ?? false;
  });
}

/// Where a passage quoted in an item's window goes: into the Agents box, into the talk's box, or into the box of one
/// cell's words on the card.
type QuoteTo = { to: 'agents' } | { to: 'talk' } | { to: 'words'; block: string };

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
const quoteWatchers = new Map<number, Set<(moved: boolean) => void>>();

/// Calls `tell` each time the quote of an item changes in this page. Returns what stops the calls when the window goes.
function watchQuote(item: number, tell: (moved: boolean) => void): () => void {
  // default: the first window watching this item's quote starts with an empty set of callbacks.
  const watchers = quoteWatchers.get(item) ?? new Set<(moved: boolean) => void>();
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

/// Saves a move to the talk, after the caller confirms the saved record still belongs to this quote.
function saveMovedQuote(item: number, held: Held) {
  if (held.to.to !== held.keptTo?.to && writeQuote(item, held)) held.keptTo = held.to;
}

/// Moves the current press to the talk and updates its saved box only while its old record is still there.
function movePageQuote(item: number, pressed: number) {
  const held = heldInPage.get(item);
  if (held?.pressed !== pressed || held.to.to === 'talk') return;
  const moved: Held = { ...held, to: { to: 'talk' } };
  const previous = keptQuoteOf(held);
  if (previous !== null) {
    const kept = readQuote(item);
    if (kept != null && sameQuote(kept, previous)) saveMovedQuote(item, moved);
  }
  heldInPage.set(item, moved);
  tellWatchers(item, true);
}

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

/// Tells each window to read the current quote and show the talk where the quote was moved there.
function tellWatchers(item: number, moved = false) {
  // default: an item with no watchers has no window to notify.
  for (const tell of quoteWatchers.get(item) ?? []) tell(moved);
}

/// The key the quote held for an item is kept under, as what is typed in a box is kept under its own (`draftKey`).
const quoteKey = (item: number) => `wf-agents.console-quote.${item}`;

/// The box a kept quote names, if it names one of the boxes a quote goes into; none otherwise.
function asQuoteTo(value: unknown): QuoteTo | null {
  if (typeof value !== 'object' || value === null) return null;
  const { to, block } = value as { to?: unknown; block?: unknown };
  if (to === 'agents') return { to: 'agents' };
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
      saveMovedQuote(item, known);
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

/// The box for what the owner says to one cell of one work, its draft kept as it is typed under the name `draft`, with
/// the passage quoted into it over it. The words go to the cell the engine chooses, and no name typed with them reaches
/// anyone.
function Compose({ work, draft, to, reaches, title, quote, unquote, box, act, sent }: {
  work: Summary;
  draft: string;
  /// What the message is said to.
  to: SpokenTo;
  /// The cell it reaches, as the engine chooses it.
  reaches: MessageCell;
  title: (cell: string) => string;
  quote: string | null;
  unquote: () => void;
  box: RefObject<HTMLTextAreaElement | null>;
  act: (what: Act) => Promise<unknown>;
  sent: (message: Message) => void;
}) {
  const message = useDraft(draftKey(work.number, draft));
  const { text, waiting, refused } = message;
  const submit = () => {
    void message.send((words) => act({ kind: 'say', to, words: quote === null ? words : withQuote(quote, words) })).then((done) => {
      if (done === null) return;
      if (quote !== null) unquote();
      // default: an answer that names no cell reached none.
      const reached = (done.answer as Said | null)?.reached ?? null;
      // The cell the engine gave the words to, as it answered the act, has not taken them yet.
      sent({ who: 'owner', at: Date.now(), to: reached === null ? [] : [reached], quote, text: done.words, taken: false });
    });
  };
  return (
    <>
      {quote !== null ? <QuotedBlock quote={quote} unquote={unquote} /> : null}
      <DraftTextarea
        draft={message}
        ref={box}
        rows={3}
        aria-label={ITEM_WINDOW_WORDS.whatToSay(title(reaches))}
        placeholder={MESSAGE_BOX.empty}
        onKeyDown={sendsOnKey(submit)}
      />
      <div className="write-line">
        <span className="muted small write-readers">{ITEM_WINDOW_WORDS.goesTo(title(reaches))}</span>
        <Button disabled={waiting || text.trim() === ''} title={waiting ? MESSAGE_BOX.waiting : SEND_KEYS} keys={MESSAGE_BOX.key} onClick={submit}>
          {MESSAGE_BOX.send}
        </Button>
      </div>
      {refused !== null && <p className="failed small">{refused}</p>}
    </>
  );
}

/// Enter presses Send. Shift+Enter and an input method composing a word handle Enter themselves.
const sendsOnKey = (submit: () => void) => (e: KeyOnBox<HTMLTextAreaElement>) => {
  if (e.key !== 'Enter' || e.shiftKey || e.altKey || e.nativeEvent.isComposing || e.nativeEvent.keyCode === 229) return;
  e.preventDefault();
  submit();
};

/// What a box's Send says on pointing at it: the keys that press it from the box.
const SEND_KEYS = `${MESSAGE_BOX.key}: ${MESSAGE_BOX.keyDoes}`;

/// Where the owner's draft of a message to the architect in an item's talk is kept, by the item, the talk being the
/// item's.
const talkDraftKey = (item: number) => `wf-agents.console-talk.${item}`;

/// The talk between the owner and the architect in the item, which no agent is given, drawn with the parts of Agents:
/// each message a block across the window, its writer and when on its first line, the owner's on the accent's tint
/// with a clock until the architect has answered it, then a tick; the architect's as a cell's reply is, on the ground
/// of what is unread with the word Unread after its writer while the engine says it is unread, with a clock until the
/// owner marks it read, a click on the mark turning it either way, then a tick. The fold counts every message of the
/// talk; above the oldest held, a button reads the page before it. Under them, the box to say something to the architect
/// (`TalkBox`).
function Talk({ section, shut, onTurn, messages, count, earlier, onEarlier, onLatest, read, failed, isUnread, followed, mark, question, children }: {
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
      {messages.map((m) => {
        const unreadNow = isUnread(m);
        return (
          <div
            key={m.n}
            className={
              m.from === 'owner' ? 'cw-message cw-message-owner' : unreadNow ? 'cw-message cw-message-unread' : 'cw-message'
            }
            data-talk={m.n}
            data-unread={unreadNow ? '' : undefined}
            {...(m.from === 'owner' ? {} : turnsReadProps(followed, !unreadNow, () => mark(m, unreadNow)))}
          >
            <div className="status-line">
              <span className="status-word">{actorSaid(m.actor)}</span>
              {unreadNow && <NewMark word={UNREAD_WORD} />}
              <span className="mono muted">{ITEM_WINDOW_WORDS.ago(ago(m.at))}</span>
              {m.from === 'owner' && (
                <ReceiptMark taken={m.answered} words={m.answered ? TALK_WORDS.answered : TALK_WORDS.waiting} />
              )}
            </div>
            {m.question === undefined ? <Markdown text={m.text} /> : question(m)}
          </div>
        );
      })}
      {onLatest !== undefined && <button type="button" className="link small" onClick={onLatest}>{TALK_WORDS.latest}</button>}
      {children}
    </Fold>
  );
}

function ItemQuestionCard({ message, question, wait, answer, discuss }: {
  message: number;
  question: NonNullable<TalkMessage['question']>;
  wait?: string;
  answer: (what: Extract<Act, { kind: 'answerItemQuestion' }>) => Promise<unknown>;
  discuss: () => void;
}) {
  const sending = useSending(answer);
  const confirmed = question.answer !== null;
  const choice: Choice = {
    kind: 'choice',
    question: question.ask,
    options: question.options.map(({ does, follows }) => ({ label: does, detail: follows })),
    recommended: question.recommends - 1,
    chosen: question.answer === null ? null : question.answer - 1,
    confirmed,
    holds: !confirmed && wait !== undefined,
  };
  return (
    <ChoiceBox
      p={choice}
      ownerWait={confirmed ? undefined : wait}
      reason={question.why}
      failed={sending.refused}
      pick={confirmed || sending.waiting || wait === undefined ? undefined : (option) => {
        void sending.send({ kind: 'answerItemQuestion', message, version: question.version, option: option + 1 });
      }}
      discuss={discuss}
      discussTitle={QUOTE_WORDS.intoTalk}
      messages={[]}
    />
  );
}

/// The box for what the owner says to the architect in an item's talk, the box and the button of Agents' own: what is
/// typed is kept as it is typed, by the item, and given up only once the engine has taken it, so that the owner may
/// send and go on to another item at once, and find in the box what was not taken. What it says is said as having read
/// the talk up to `after`, the last message read with no gap in what the window draws.
function TalkBox({ item, after, say, sent, quote, unquote, box }: {
  item: number;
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
  const draft = useDraft(talkDraftKey(item));
  const { text, waiting, refused } = draft;
  const submit = () => {
    // What is sent is the whole message, the quote with the words, and what the talk shows is that same text.
    void draft.send(async (words) => {
      const content = quote === null ? words : withQuote(quote, words);
      return { receipt: await say({ after, text: content }), content };
    }).then((done) => {
      if (done === null) return;
      if (quote !== null) unquote();
      const { receipt, content } = done.answer;
      const n = receipt?.n;
      if (n !== undefined) sent({ n, at: Date.now(), from: 'owner', actor: 'Owner', after, text: content, answered: false });
    });
  };
  return (
    <div className="write-box cw-compose">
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
        <Button disabled={waiting || text.trim() === ''} title={waiting ? MESSAGE_BOX.waiting : SEND_KEYS} keys={MESSAGE_BOX.key} onClick={submit}>
          {MESSAGE_BOX.send}
        </Button>
      </div>
      {refused !== null && <p className="failed small">{refused}</p>}
    </div>
  );
}

/// What the work changed, file by file, as git in its project's repository says: each file's path, and its lines added
/// and removed or that it is binary; a press on a file's path opens its diff, drawn as a diff in a passage is. Read
/// while the tab shows it, and again each time the work's count of what it changed changes, what was read standing
/// meanwhile; nothing where the work has nothing to tell, as before its branch is made, and, where git could not say,
/// the reason, in the look of a refusal.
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
