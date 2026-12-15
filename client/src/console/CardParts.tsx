// The parts the item's window draws of every work where its card names them, each as a section of the Item tab, in the
// look of the window's other sections, and who did a thing to the item, as the item's record of changes says it
// (`Changes.tsx`):
// - What it did (`@did`): the work's runs that did something, newest first, a block each, read from the engine a page
//   at a time: when the run did its latest thing, which opens it on the Step tab, and whether it is under way; what
//   woke it, the owner's words in a talk after the item, an entry as the engine wrote it, a datum in its block's words;
//   every batch of acts it asked for, the latest first, each act's verb in the page's words with the item it reaches as
//   a link and its title, and what it set beside the item, the big ones semibold, the batch's reason, and the engine's
//   answer only where the batch was not made; and each version it wrote, in the words its block's file gives, a link to
//   the section of the card that draws it. The runs new to the owner stand on the ground
//   of what is new, the line of what the owner read under them, and the ten before the oldest are a press away. A text
//   an agent wrote is cut at the engine's bound, and says so.
// - Under a section of a datum, who wrote the version shown and when, and its earlier versions a press away, each with
//   what changed from the one before it lit; in a section of the card, the version's line over the text
//   (`VersionLine`) and the earlier versions after it, each in the words the block's file gives the page where it
//   gives them (`[page]`).

import { Fragment, useEffect, useState } from 'react';

import { ItemLink, linkItemNumbers, useItemTitles } from '../itemNumbers';
import { Coded, Fold, NewMark } from '../parts';
import { hashOf } from '../route';
import type {
  BlockPage,
  Cut,
  DidAct,
  DidBatch,
  DidBlock,
  DidSet,
  DidWoke,
  DidWrite,
  Version,
  VersionsPart,
} from '../works-api';
import { VERSIONS } from '../works/pages';
import type { Reader } from '../works/source';
import {
  ACT_BIG,
  ACT_PROSE,
  ACTOR_WORDS,
  DID_WORDS,
  actorSaid,
  OVERSEER,
  PART_WORDS,
  VERSION_WORDS,
  WINDOW_SECTIONS,
  actVerb,
  pageWords,
  writerWords,
  workName,
} from '../works/words';
import type { ChangeDone } from './card';
import { DID_PAGE, type DidHeld, readLineAt } from './did';
import { age } from './items';
import { changedSince, Markdown } from './markdown';

const ago = (at: number) => PART_WORDS.ago(age(Date.now() - at).label);

/// What the work did, as the card's part `@did` draws it: the runs that did something, newest first, as the window holds
/// them (`did.ts`), the runs new to the owner on the ground of what is new, the line of what the owner read under them,
/// and the button that reads the ten before the oldest held while any come before it.
export function DidPart({ held, failed, isNew, open, show, more, shut, onTurn }: {
  /// What the window holds of what the work did; none until the first page is read.
  held: DidHeld | null;
  /// Why the last read could not be made, where it could not.
  failed: string | null;
  /// Whether the engine counts the part new to the owner.
  isNew: boolean;
  /// Shows the run of this number on the Step tab.
  open: (run: number) => void;
  /// What brings into view the section of the card that draws this datum, with the section's title; none where the
  /// card draws the datum in no section.
  show: (block: string) => { title: string; go: () => void } | null;
  /// Reads the page before the oldest run held.
  more: () => void;
  /// Whether it is drawn folded at first, and what is told of each press of its head (`Fold`).
  shut: boolean;
  onTurn: (open: boolean) => void;
}) {
  const titles = useItemTitles();
  const line = held === null ? null : readLineAt(held);
  const read = held === null ? null : held.read;
  const blocks = held === null ? [] : held.blocks;
  return (
    <Fold
      title={WINDOW_SECTIONS.did}
      isNew={isNew}
      note={held !== null && held.fresh > 0 ? DID_WORDS.fresh(held.fresh) : undefined}
      shut={shut}
      onTurn={onTurn}
    >
      {failed !== null && <p className="failed small">{DID_WORDS.unreadable(failed)}</p>}
      {held === null
        ? failed === null && <p className="muted small">{DID_WORDS.reading}</p>
        : held.blocks.length === 0 && <p className="muted">{DID_WORDS.nothing}</p>}
      {blocks.map((b, i) => (
        <Fragment key={b.run}>
          {i === line && read !== null && (
            <div className="cw-did-read small">{DID_WORDS.readUpTo(age(Date.now() - read).label)}</div>
          )}
          <DidRun block={b} titles={titles} open={open} show={show} />
        </Fragment>
      ))}
      {held !== null && held.earlier > 0 && (
        <button type="button" className="link small cw-earlier-rows" onClick={more}>
          {PART_WORDS.earlier(Math.min(DID_PAGE, held.earlier))}
        </button>
      )}
    </Fold>
  );
}

/// Where a text an agent or the owner wrote was cut at the engine's bound, a muted mark that says so on pointing at it.
function CutMark({ cut }: { cut: Cut }) {
  return cut.cut ? (
    <span className="muted" title={DID_WORDS.cutTitle}>
      {DID_WORDS.cut}
    </span>
  ) : null;
}

/// A text an agent or the owner wrote, cut at its bound, each item's number in it a link.
function CutText({ cut, titles }: { cut: Cut; titles: ReadonlyMap<number, string> }) {
  return (
    <>
      {linkItemNumbers(cut.text, titles)}
      <CutMark cut={cut} />
    </>
  );
}

/// A run that did something: when it did its latest thing, which opens it on the Step tab, and whether it is under way;
/// what woke it; its batches of acts, the latest first; and what it wrote.
function DidRun({ block, titles, open, show }: {
  block: DidBlock;
  titles: ReadonlyMap<number, string>;
  open: (run: number) => void;
  show: (block: string) => { title: string; go: () => void } | null;
}) {
  return (
    <div
      className={block.new ? 'cw-message cw-did-run cw-did-new' : 'cw-message cw-did-run'}
      data-did-run={block.run}
      title={block.new ? DID_WORDS.newTitle : undefined}
    >
      <div className="status-line">
        <button type="button" className="link mono" title={PART_WORDS.open} onClick={() => open(block.run)}>
          {ago(block.time)}
        </button>
        {block.open && <span className="muted">{PART_WORDS.underWay}</span>}
      </div>
      {block.woke.map((w) => (
        <p key={`${w.block}/${w.version}`} className="small cw-round-line cw-did-woke">
          <Woke woke={w} titles={titles} />
        </p>
      ))}
      {block.wokeMore > 0 && <p className="muted small cw-round-line">{DID_WORDS.more(block.wokeMore)}</p>}
      {block.batches.map((b) => (
        <Batch key={b.halt} batch={b} titles={titles} />
      ))}
      {block.batchesMore > 0 && (
        <p className="muted small cw-round-line">{DID_WORDS.earlierBatches(block.batchesMore)}</p>
      )}
      {block.wrote.map((w) => (
        <p key={`${w.block}/${w.version}`} className="cw-round-line cw-did-wrote">
          <Wrote write={w} show={show(w.block)} />
        </p>
      ))}
    </div>
  );
}

/// A version that woke a run: the owner's words in an item's talk, after the item; an entry as the engine wrote it; or a
/// new version of a datum, in the words its block's file gives the page, else by its name.
function Woke({ woke, titles }: { woke: DidWoke; titles: ReadonlyMap<number, string> }) {
  const said = woke.said;
  switch (said.kind) {
    case 'talk':
      return (
        <>
          <span className="muted">{DID_WORDS.youSaid}</span> <ItemLink item={said.item} title={titles.get(said.item)} />
          {said.text !== null && (
            <>
              : <CutText cut={said.text} titles={titles} />
            </>
          )}
        </>
      );
    case 'entry':
      return <CutText cut={said.text} titles={titles} />;
    case 'datum':
      return said.words !== null ? (
        <>{said.words}</>
      ) : (
        <>
          <span className="muted">{DID_WORDS.versionOf}</span> <span className="mono">{woke.block}</span>
        </>
      );
  }
}

/// A batch of acts a run asked for: each act on a line, its verb in the page's words, semibold where it is a big thing,
/// with the item it reaches as a link; the batch's reason; and the engine's answer where the batch was not made, as a
/// refusal where the engine kept that it refused it.
function Batch({ batch, titles }: { batch: DidBatch; titles: ReadonlyMap<number, string> }) {
  return (
    <div className="cw-batch">
      <ul className="cw-did">
        {batch.acts.map((a, i) => (
          <li key={i}>
            <Act act={a} made={batch.made} titles={titles} />
          </li>
        ))}
        {batch.actsMore > 0 && <li className="muted small">{DID_WORDS.more(batch.actsMore)}</li>}
      </ul>
      <p className="small cw-round-line">
        <span className="muted">{PART_WORDS.why}</span> <CutText cut={batch.why} titles={titles} />
      </p>
      {batch.made !== true && batch.answer !== null && (
        <div className={batch.made === false ? 'failed small cw-round-line' : 'muted small cw-round-line'}>
          {batch.answer.text
            .split('\n')
            .filter((l) => l.trim() !== '')
            .map((l, i) => (
              <div key={i}>
                <Coded text={l} />
              </div>
            ))}
          <CutMark cut={batch.answer} />
        </div>
      )}
    </div>
  );
}

/// An act of a batch: its verb, or its name where the page does not know it; the item it reaches as a link, with its
/// title as the page holds it today, which pointing at it says, else an add's with the title the add gave it, but where
/// the act set the title, which follows; what it names as written where it reaches none, in the page's font where that
/// is words (`ACT_PROSE`), another project as its architect, the overseer as itself, and of an add of a batch made
/// whose item's number was not kept, that it was not; what it set beside the item; and its own words, what a pause
/// waits for after `until`, any other after a colon.
function Act({ act, made, titles }: { act: DidAct; made: boolean | null; titles: ReadonlyMap<number, string> }) {
  const name = act.act.text;
  const verb = actVerb(name);
  const add = name === 'add';
  const titled = act.sets.some((set) => set.key === 'title');
  // The item's title as the page holds it today, else the title an add gave it; none where the act set the title,
  // which follows, or the page holds none.
  const today = act.item === null || titled ? undefined : titles.get(act.item);
  const given = act.item === null || titled || today !== undefined || !add ? undefined : act.names.text;
  return (
    <>
      {verb === undefined ? (
        <span className="mono">
          {name}
          <CutMark cut={act.act} />
        </span>
      ) : (
        <span className={ACT_BIG.has(name) ? 'cw-did-big' : undefined}>{verb}</span>
      )}{' '}
      {act.item !== null ? (
        <>
          <ItemLink item={act.item} title={today} />
          {today !== undefined && (
            <>
              {' '}
              <span title={DID_WORDS.titleToday}>{today}</span>
            </>
          )}
          {given !== undefined && (
            <>
              {' '}
              <span title={DID_WORDS.titleGiven}>{given}</span>
              <CutMark cut={act.names} />
            </>
          )}
        </>
      ) : name === 'tell' ? (
        <>
          {act.names.text === OVERSEER ? DID_WORDS.overseer : DID_WORDS.architectOf(act.names.text)}
          <CutMark cut={act.names} />
        </>
      ) : (
        <>
          <span className={ACT_PROSE.has(name) ? undefined : 'mono'}>{act.names.text}</span>
          <CutMark cut={act.names} />
          {add && made === true && <span className="muted"> · {DID_WORDS.notKept}</span>}
        </>
      )}
      {act.sets.map((set) => (
        <Fragment key={set.key}>
          , <ActSet set={set} titles={titles} />
        </Fragment>
      ))}
      {act.own !== null &&
        (act.own.key === 'until' ? (
          <>
            , <span className="muted">{DID_WORDS.until}</span> <CutText cut={act.own.text} titles={titles} />
          </>
        ) : (
          <>
            : <CutText cut={act.own.text} titles={titles} />
          </>
        ))}
    </>
  );
}

/// What an act set beside its item: in the page's words for its key, the items it names as links, and how many more; or
/// the value it set.
function ActSet({ set, titles }: { set: DidSet; titles: ReadonlyMap<number, string> }) {
  if (set.key === 'account' && set.text === null) {
    return <span className="muted">{DID_WORDS.unpinned}</span>;
  }
  if (set.key === 'hold_before_merge') {
    const words = set.text?.text === 'true' ? DID_WORDS.mergeHoldSet : DID_WORDS.mergeHoldCleared;
    return <span className="muted">{words}</span>;
  }
  // default: a key the page has no words for is said by its name.
  const words = DID_WORDS.sets.get(set.key) ?? set.key;
  if ((set.key === 'account' || set.key === 'line') && set.text !== null) {
    return (
      <>
        <span className="muted">{words}</span> <span className="mono">{set.text.text}</span>
        <CutMark cut={set.text} />
      </>
    );
  }
  return (
    <>
      <span className="muted">{words}</span>{' '}
      {set.text !== null ? (
        <CutText cut={set.text} titles={titles} />
      ) : (
        set.items.map((item, i) => (
          <Fragment key={item}>
            {i > 0 && ', '}
            <ItemLink item={item} title={titles.get(item)} />
          </Fragment>
        ))
      )}
      {set.more > 0 && <span className="muted"> {DID_WORDS.more(set.more)}</span>}
    </>
  );
}

/// A version a run wrote: in the words its block's file gives, all semibold where the write is big, or else as a write of
/// the block by its name; a link to the section of the card that draws it, where one does.
function Wrote({ write, show }: { write: DidWrite; show: { title: string; go: () => void } | null }) {
  const words =
    write.words === null ? (
      <>
        {DID_WORDS.wrote} <span className="mono">{write.block}</span>
      </>
    ) : (
      <span className={write.big ? 'cw-did-big' : undefined}>{write.words}</span>
    );
  return show === null ? (
    words
  ) : (
    <button type="button" className="link" title={DID_WORDS.showSection(show.title)} onClick={show.go}>
      {words}
    </button>
  );
}

/// Who did a thing to the item, in the words `actorSaid` gives: the owner, a session by its name (in monospace), the
/// architect of the project, the run that made it opened by its link, or someone who was not kept.
export function Who({ by }: { by: ChangeDone['by'] }) {
  if (by === null) return <span className="muted">{actorSaid(by)}</span>;
  if (by === 'Owner') return <span className="status-word">{actorSaid(by)}</span>;
  if ('Session' in by) {
    return (
      <span className="status-word">
        {ACTOR_WORDS.session}<span className="mono">{by.Session}</span>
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
      {actorSaid(by)}
    </a>
  );
}

/// The line of the version of a datum a section of the card shows, over its text: who wrote it and when, or the words
/// its block's file gives in their place (`[page] version`), `{age}` how long ago it was written; muted over the first
/// datum, as every line of who wrote what is, and over a later one the head of its frame. `isNew` says that the engine
/// counts the version new to the owner: the word New stands after the line, as it does after the name of a new section.
export function VersionLine({ version, words, muted, isNew = false }: {
  version: Version;
  words: BlockPage;
  muted: boolean;
  isNew?: boolean;
}) {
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
      {isNew && <NewMark />}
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
