// The parts the item's window draws of every work where its card names them, each as a section of the Item tab, in the
// look of the window's other sections, and who did a thing to the item, as the item's record of changes says it
// (`Changes.tsx`):
// - Now (`@now`): the round under way, its cell, how long it has run and what woke its run; or, between rounds, when
//   the last ended; and how many things wait on the owner, which the work's stops say one by one.
// - Rounds (`@rounds`): the work's runs, newest first, one row each: when it began, its cell, which opens the run on
//   the Step tab, what woke it, each batch of acts it asked for, each act with the item it reaches as a link, the
//   batch's reason and the engine's answer, then the blocks it wrote and the other tools it asked for; the latest ten
//   first, the earlier a press away.
// - Under a section of a datum, who wrote the version shown and when, and its earlier versions a press away, each with
//   what changed from the one before it lit; in a section of the card, the version's line over the text
//   (`VersionLine`) and the earlier versions after it, each in the words the block's file gives the page where it
//   gives them (`[page]`).

import { type ReactNode, useEffect, useState } from 'react';

import { ItemLink, linkItemNumbers, useItemTitles } from '../itemNumbers';
import { Coded, Fold } from '../parts';
import { hashOf } from '../route';
import type { BlockPage, Version, VersionsPart } from '../works-api';
import { VERSIONS } from '../works/pages';
import type { HistoryRow } from '../works/placing';
import type { Reader } from '../works/source';
import {
  ACTOR_WORDS,
  PART_WORDS,
  VERSION_WORDS,
  WINDOW_SECTIONS,
  pageWords,
  writerWords,
  workName,
} from '../works/words';
import { type AskedBatch, type ChangeDone, type NowDoing, type RunDone, SHOWN_FIRST } from './card';
import { age } from './items';
import { changedSince, Markdown } from './markdown';

const ago = (at: number) => PART_WORDS.ago(age(Date.now() - at).label);

/// A cell by its id, muted in the monospace, and its title semibold, as the window names a cell everywhere.
function Cell({ id, title }: { id: string; title: string | null }) {
  return (
    <>
      <span className="cell-id">{id}</span>
      {title !== null && (
        <>
          {' '}
          <span className="cell-title">{title}</span>
        </>
      )}
    </>
  );
}

/// What woke a run, as its row of the work's history names it: each name in the monospace, and the row's words on
/// pointing at them.
function Woken({ names, says }: { names: { name: string }[]; says: string }) {
  if (names.length === 0) return null;
  return (
    <span className="cw-woken" title={says}>
      {names.map((n, i) => (
        <span key={i} className="mono">
          {n.name}
        </span>
      ))}
    </span>
  );
}

/// What the work does now, as the card's part `@now` draws it.
export function NowPart({ doing, title, waiting, words, shut, onTurn }: {
  doing: NowDoing;
  /// Whether it is drawn folded at first, and what is told of each press of its head (`Fold`).
  shut: boolean;
  onTurn: (open: boolean) => void;
  /// A cell's title, or none where the version of the flow the work runs on does not name it.
  title: (cell: string) => string | null;
  /// How many things the work waits on the owner for, as the engine's one list says.
  waiting: number;
  /// What a history row says, for the names of what woke the run.
  words: (row: HistoryRow) => string;
}) {
  return (
    <Fold title={WINDOW_SECTIONS.now} shut={shut} onTurn={onTurn}>
      <div className="status-line cw-now">
        {doing.kind === 'round' ? (
          <>
            <span className="dot dot-running" aria-hidden="true" />
            <span>
              <Cell id={doing.cell} title={title(doing.cell)} />
            </span>
            <span className="muted">{PART_WORDS.round(doing.round)}</span>
            <span className="mono muted">{PART_WORDS.forAge(age(Date.now() - doing.since).label)}</span>
            {doing.row !== undefined && <Woken names={doing.row.names} says={words(doing.row)} />}
          </>
        ) : (
          <>
            <span className="dot" aria-hidden="true" />
            <span className="muted">
              {doing.ended === null ? PART_WORDS.noRound : PART_WORDS.between(age(Date.now() - doing.ended).label)}
            </span>
          </>
        )}
        {waiting > 0 && (
          <span className="cw-now-waits">
            <span className="dot dot-removed" aria-hidden="true" />
            {PART_WORDS.waitsOnYou(waiting)}
          </span>
        )}
      </div>
    </Fold>
  );
}

/// The rows of a list that grows for as long as the work runs: the first `SHOWN_FIRST` of them, the rest a press away.
function Grows<T>({ rows, row }: { rows: T[]; row: (r: T) => ReactNode }) {
  const [all, setAll] = useState(false);
  const shown = all ? rows : rows.slice(0, SHOWN_FIRST);
  return (
    <>
      {shown.map(row)}
      {!all && rows.length > SHOWN_FIRST && (
        <button type="button" className="link small cw-earlier-rows" onClick={() => setAll(true)}>
          {PART_WORDS.earlier(rows.length - SHOWN_FIRST)}
        </button>
      )}
    </>
  );
}

/// The runs of the work, as the card's part `@rounds` draws them.
export function RoundsPart({ runs, title, words, reader, open, shut, onTurn }: {
  runs: RunDone[];
  /// Whether it is drawn folded at first, and what is told of each press of its head (`Fold`).
  shut: boolean;
  onTurn: (open: boolean) => void;
  title: (cell: string) => string | null;
  words: (row: HistoryRow) => string;
  reader: Reader;
  /// Shows the run on the Step tab.
  open: (run: RunDone) => void;
}) {
  return (
    <Fold title={WINDOW_SECTIONS.rounds} count={runs.length} shut={shut} onTurn={onTurn}>
      {runs.length === 0 && <p className="muted">{PART_WORDS.noRound}</p>}
      <Grows
        rows={runs}
        row={(r) => <RunRow key={r.key} done={r} title={title} words={words} reader={reader} open={open} />}
      />
    </Fold>
  );
}

/// A run's row: when it began, or that it is under way; its cell, which opens it on the Step tab; what woke it; then
/// what it did.
function RunRow({ done, title, words, reader, open }: {
  done: RunDone;
  title: (cell: string) => string | null;
  words: (row: HistoryRow) => string;
  reader: Reader;
  open: (run: RunDone) => void;
}) {
  const cell = done.run.cell;
  return (
    <div className="cw-message cw-round" data-run={done.run.run}>
      <div className="status-line">
        <span className="mono muted">{done.ended === null ? PART_WORDS.underWay : ago(done.began)}</span>
        <button type="button" className="link" title={PART_WORDS.open} onClick={() => open(done)}>
          <Cell id={cell} title={title(cell)} />
        </button>
        {done.row !== undefined && <Woken names={done.row.names} says={words(done.row)} />}
      </div>
      {done.batches.map((b) => (
        <Batch key={b.halt} batch={b} reader={reader} />
      ))}
      {done.wrote.length > 0 && <Names label={PART_WORDS.wrote} names={done.wrote} />}
      {done.asked.length > 0 && <Names label={PART_WORDS.asked} names={done.asked} />}
      {done.failed !== null && (
        <p className="failed small">
          {PART_WORDS.failed}: <Coded text={done.failed} />
        </p>
      )}
    </div>
  );
}

/// A line of names after what they are: the blocks a run wrote, or the tools it asked for.
function Names({ label, names }: { label: string; names: string[] }) {
  return (
    <p className="small cw-round-line">
      <span className="muted">{label}</span>{' '}
      {names.map((n, i) => (
        <span key={n}>
          {i > 0 && ', '}
          <span className="mono">{n}</span>
        </span>
      ))}
    </p>
  );
}

/// A batch of acts a round asked for: each act, the item it reaches a link where it names one by its number; the
/// batch's reason; and the engine's answer, as it gave it, which says whether every act was made or none.
function Batch({ batch, reader }: { batch: AskedBatch; reader: Reader }) {
  const titles = useItemTitles();
  const [answer, setAnswer] = useState<{ text: string | null } | { failed: string } | null>(null);
  useEffect(() => {
    let alive = true;
    // default: an answer that could not be read is said so, and nothing is drawn in its place.
    reader.halt(batch.halt).then(
      (text) => alive && setAnswer({ text }),
      (e: unknown) => alive && setAnswer({ failed: e instanceof Error ? e.message : String(e) }),
    );
    return () => {
      alive = false;
    };
  }, [reader, batch.halt]);
  return (
    <div className="cw-batch">
      <ul className="cw-did">
        {batch.acts.map((a, i) => (
          <li key={i}>
            <span className="mono">{a.act}</span>{' '}
            {a.item !== null ? (
              <ItemLink item={a.item} title={titles.get(a.item)} />
            ) : (
              <span className="mono">{a.names}</span>
            )}
            {a.keys.length > 0 && <span className="mono muted"> {a.keys.join(' ')}</span>}
            {a.own !== null && <span> · {linkItemNumbers(a.own, titles)}</span>}
          </li>
        ))}
      </ul>
      <p className="small cw-round-line">
        <span className="muted">{PART_WORDS.why}</span> {linkItemNumbers(batch.why, titles)}
      </p>
      {answer === null ? (
        <p className="muted small">{PART_WORDS.answerUnread}</p>
      ) : 'failed' in answer ? (
        <p className="failed small">{answer.failed}</p>
      ) : answer.text !== null ? (
        <div className="small cw-round-line">
          <span className="muted">{PART_WORDS.answer}</span>
          {answer.text
            .split('\n')
            .filter((line) => line.trim() !== '')
            .map((line, i) => (
              <div key={i}>
                <Coded text={line} />
              </div>
            ))}
        </div>
      ) : null}
    </div>
  );
}

/// Who did a thing to the item: the owner, a session by its name, or the architect, the name opening the run of the
/// architect's work that did it; and that it was not kept, where it was not.
export function Who({ by }: { by: ChangeDone['by'] }) {
  if (by === null) return <span className="muted">{ACTOR_WORDS.unknown}</span>;
  if (by === 'Owner') return <span className="status-word">{ACTOR_WORDS.owner}</span>;
  if ('Session' in by) {
    return (
      <span className="status-word">
        {ACTOR_WORDS.session} <span className="mono">{by.Session}</span>
      </span>
    );
  }
  // What is neither the owner nor a session is the architect, whose run the engine keeps with it.
  const run = by.Architect;
  return (
    <a
      className="link status-word"
      href={hashOf({ view: 'work', work: run.work, run: run.run })}
      title={ACTOR_WORDS.run(workName(run.work), run.run)}
    >
      {ACTOR_WORDS.projectArchitect}
    </a>
  );
}

/// The line of the version of a datum a section of the card shows, over its text: who wrote it and when, or the words
/// its block's file gives in their place (`[page] version`), `{age}` how long ago it was written; muted over the first
/// datum, as every line of who wrote what is, and over a later one the head of its frame.
export function VersionLine({ version, words, muted }: { version: Version; words: BlockPage; muted: boolean }) {
  return (
    <div className="status-line cw-version-line">
      {words.version !== undefined ? (
        <span className={muted ? 'muted' : undefined}>{pageWords(words.version, { age: ago(version.time) })}</span>
      ) : (
        <>
          <span className="mono muted">{VERSION_WORDS.version(version.number)}</span>
          <span className="muted">
            {VERSION_WORDS.by} {writerWords(version.by)}
          </span>
          <span className="mono muted">{ago(version.time)}</span>
        </>
      )}
    </div>
  );
}

/// Under a section of a datum: who wrote the version shown and when, and the button that shows its earlier versions,
/// newest first, each with who wrote it and when, what changed from the one before it lit; read from the engine a page
/// at a time, the first page as they are first shown, and each next under them at a press. In a section of the card,
/// whose version line stands over the text (`VersionLine`), the button alone (`apart`), in the words the block's file
/// gives where it gives them (`[page] earlier`, `{n}` how many).
export function EarlierVersions({ block, versions, held, reader, words = {}, apart = false }: {
  block: string;
  /// The datum's versions that hold something that the page was given, in the order they were written; the last is the
  /// one the section shows.
  versions: Version[];
  /// How many of its versions hold something, those the page was not given among them.
  held: number;
  /// Reads a page of the versions, and the content of a version, the content of each once.
  reader: Reader;
  words?: BlockPage;
  apart?: boolean;
}) {
  const [open, setOpen] = useState(false);
  const shown = versions.at(-1);
  if (shown === undefined) return null;
  const earlier = held - 1;
  const button = (n: number) => (words.earlier === undefined ? VERSION_WORDS.earlier(n) : pageWords(words.earlier, { n }));
  return (
    <div className="cw-earlier">
      <div className="status-line">
        {!apart && (
          <>
            <span className="mono muted">{VERSION_WORDS.version(shown.number)}</span>
            <span className="muted">
              {VERSION_WORDS.by} {writerWords(shown.by)}
            </span>
            <span className="mono muted">{ago(shown.time)}</span>
          </>
        )}
        {earlier > 0 && (
          <button type="button" className="link small" aria-expanded={open} onClick={() => setOpen(!open)}>
            {open ? VERSION_WORDS.hide : button(earlier)}
          </button>
        )}
      </div>
      {open && <Earlier key={shown.number} block={block} below={shown.number} reader={reader} />}
    </div>
  );
}

/// A page of a datum's earlier versions read, oldest first, with what each holds; and what the version before its
/// oldest holds, which that one is lit against, where one comes before it.
type PageRead = { part: VersionsPart; texts: string[]; prior: string | null };

/// The earlier versions of a datum, those numbered below `below`, newest first, each against the one before it: a page
/// drawn at first and one more at each press, each read as it is drawn, with the one version before its oldest, so
/// that the oldest drawn is lit against it. That version is the newest of the page before, whose content a press then
/// does not read again (`Reader`).
function Earlier({ block, below, reader }: { block: string; below: number; reader: Reader }) {
  const [pages, setPages] = useState<PageRead[]>([]);
  const [failed, setFailed] = useState<string | null>(null);
  const [drawn, setDrawn] = useState(1);
  const last = pages.at(-1);
  // The number below which the next page is read: the version shown, then the oldest drawn; none once as many pages
  // as the owner asked for are read, or none comes before the oldest drawn.
  const next =
    pages.length >= drawn
      ? null
      : last === undefined
        ? below
        : last.part.earlier === 0
          ? null
          : last.part.versions[0].number;
  useEffect(() => {
    if (next === null) return;
    let alive = true;
    const read = async (): Promise<PageRead> => {
      const part = await reader.versions(block, next);
      const texts = await Promise.all(part.versions.map((v) => reader.version(block, v.number)));
      const oldest = part.versions[0];
      if (oldest === undefined || part.earlier === 0) return { part, texts, prior: null };
      const [prior] = (await reader.versions(block, oldest.number, 1)).versions;
      return { part, texts, prior: prior === undefined ? null : await reader.version(block, prior.number) };
    };
    // default: a page that could not be read is said so, and nothing is drawn in its place.
    read().then(
      (page) => alive && setPages((was) => [...was, page]),
      (e: unknown) => alive && setFailed(e instanceof Error ? e.message : String(e)),
    );
    return () => {
      alive = false;
    };
  }, [next, reader, block]);
  if (failed !== null) return <p className="failed small">{VERSION_WORDS.unreadable(failed)}</p>;
  if (last === undefined) return <p className="muted small">{VERSION_WORDS.reading}</p>;
  // Every version drawn, oldest first, each with the text of the one before it: of the oldest, the version before it,
  // where one comes before it.
  const all = pages
    .flatMap((p) => p.part.versions.map((v, i) => ({ v, text: p.texts[i] })))
    .sort((a, b) => a.v.number - b.v.number);
  const rows = all.map((r, i) => ({ ...r, before: i > 0 ? all[i - 1].text : last.prior }));
  const left = last.part.earlier;
  return (
    <>
      {rows.reverse().map(({ v, text, before }) => (
        <div key={v.number} className="cw-message cw-version">
          <div className="status-line">
            <span className="mono muted">{VERSION_WORDS.version(v.number)}</span>
            <span className="muted">
              {VERSION_WORDS.by} {writerWords(v.by)}
            </span>
            <span className="mono muted">{ago(v.time)}</span>
          </div>
          {/* default: the first version has nothing before it, so nothing in it is lit as changed. */}
          <Markdown text={text} lit={before === null ? undefined : (changedSince(before, text) ?? undefined)} />
        </div>
      ))}
      {left > 0 && (
        <button type="button" className="link small cw-earlier-rows" onClick={() => setDrawn(pages.length + 1)}>
          {PART_WORDS.earlier(Math.min(VERSIONS, left))}
        </button>
      )}
    </>
  );
}
