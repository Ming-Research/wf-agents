// The item's record of changes, the last section of the item's window's Item tab: how many entries the record holds, on
// its head; opened, its latest page, newest first, each entry with when, who made it, what it did and why, and the
// earlier entries a press away, each page read from the engine as it is drawn (`changesRead.ts`). Nothing is read while the
// section is folded, and the latest entries are read again as the record grows while it is open. A change the architect
// made names the architect's run, which opens it.

import { useEffect, useRef, useState } from 'react';

import { ItemLink, linkItemNumbers, useItemTitles } from '../itemNumbers';
import { Fold } from '../parts';
import { RECORD_PAGE, type RecordAsked, type RecordPart } from '../works-api';
import { useSource } from '../works/source';
import { type ChangePiece, PART_WORDS, RECORD_WORDS, WINDOW_SECTIONS } from '../works/words';
import type { ChangeDone } from './card';
import { Who } from './CardParts';
import { type ChangesHeld, nextChangesRead, tookChanges } from './changesRead';
import { age } from './items';

const ago = (at: number) => PART_WORDS.ago(age(Date.now() - at).label);

/// Why a read was refused, in its own words.
const why = (e: unknown): string => (e instanceof Error ? e.message : String(e));

/// A piece of a change's words: words, a name or a value in the monospace, or an item as a link to it.
function Piece({ piece }: { piece: ChangePiece }) {
  const titles = useItemTitles();
  if (typeof piece === 'string') return <>{piece}</>;
  if ('item' in piece) return <ItemLink item={piece.item} title={titles.get(piece.item)} />;
  return <span className="mono">{piece.name}</span>;
}

/// An entry of the record: when, who made it, what it did and why.
function ChangeRow({ change }: { change: ChangeDone }) {
  const titles = useItemTitles();
  return (
    <div className="cw-message cw-change">
      <div className="status-line">
        <Who by={change.by} />
        <span className="mono muted">{ago(change.time)}</span>
      </div>
      <p className="cw-round-line">
        {change.what.map((p, i) => (
          <Piece key={i} piece={p} />
        ))}
      </p>
      {change.why !== null && (
        <p className="small cw-round-line">
          <span className="muted">{PART_WORDS.why}</span> {linkItemNumbers(change.why, titles)}
        </p>
      )}
    </div>
  );
}

/// The section of the item's record of the work of this number, which holds `entries` as the work's page says, or does
/// not say yet.
export function ChangesPart({ work, entries, shut, onTurn }: {
  work: number;
  entries: number | null;
  shut: boolean;
  onTurn: (open: boolean) => void;
}) {
  return (
    <Fold
      title={WINDOW_SECTIONS.changes}
      // default: a record whose count the work's page does not say yet is drawn with no count.
      count={entries ?? undefined}
      shut={shut}
      onTurn={onTurn}
    >
      <ChangesRead work={work} entries={entries} />
    </Fold>
  );
}

/// The entries of the record, read a page at a time while the section is open: the latest as it opens, again as the
/// record grows, and the page before the oldest held at a press; a read that failed is made again as the record
/// changes.
function ChangesRead({ work, entries }: { work: number; entries: number | null }) {
  const source = useSource();
  const [held, setHeld] = useState<ChangesHeld | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const heldNow = useRef(held);
  useEffect(() => {
    heldNow.current = held;
  });
  // Reads the page asked for and takes it into what is held.
  const read = (asked: RecordAsked, alive: () => boolean) => {
    const reading: Promise<RecordPart> =
      source.loadRecord === undefined
        ? Promise.reject(new Error(RECORD_WORDS.unsourced))
        : source.loadRecord(work, asked);
    // default: the failure of the read is said under the section's head, and what is held stays as it was.
    return reading.then(
      (page) => {
        if (!alive()) return;
        setHeld((was) => tookChanges(was, work, page, asked));
        setFailed(null);
      },
      (e: unknown) => alive() && setFailed(why(e)),
    );
  };
  const readNow = useRef(read);
  useEffect(() => {
    readNow.current = read;
  });
  useEffect(() => {
    const asked = nextChangesRead(heldNow.current, work, entries);
    if (asked === null) return;
    let alive = true;
    void readNow.current(asked, () => alive);
    return () => {
      alive = false;
    };
  }, [work, entries]);
  const earlier = held?.earlier;
  return (
    <>
      {failed !== null && <p className="failed small">{RECORD_WORDS.unreadable(failed)}</p>}
      {held === null
        ? failed === null && <p className="muted small">{RECORD_WORDS.reading}</p>
        : held.rows.map((c) => <ChangeRow key={c.key} change={c} />)}
      {earlier !== undefined && earlier !== null && (
        <button
          type="button"
          className="link small cw-earlier-rows"
          onClick={() => void read({ before: earlier.before, count: RECORD_PAGE }, () => true)}
        >
          {PART_WORDS.earlier(Math.min(RECORD_PAGE, earlier.entries))}
        </button>
      )}
    </>
  );
}
