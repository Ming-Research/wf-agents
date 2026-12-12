// The lots a work is checked and merged in, as the item's window draws them under its Agents: the works of a project
// that take the turn to check and merge together, each work's commit made on the one before it. The lot the work is in
// now stands first, in a line of its own, while no verdict is taken on it; under it each verdict the check took on a lot
// the work was in, the latest first, in a table: when, the works in the order their commits are made, each with a word
// for what the verdict says of it, and how many commits were judged to find the first that fails. The engine works the
// shares out (`LotVerdict.works`), and the page says them in the words of its catalogue. Nothing is drawn for a work
// with no lot.

import { useState } from 'react';

import { ViewTable, WorkLink } from '../system/parts';
import type { LotNow, LotVerdict, WorkPage } from '../works-api';
import { LOT_WORDS, PART_WORDS, SHARE_NAMES, SHARE_WORDS, WINDOW_SECTIONS } from '../works/words';
import { Fold } from '../parts';
import { age } from './items';

/// How many verdicts the part draws before a press draws the rest it holds.
export const LOTS_SHOWN = 5;

const ago = (at: number) => age(Date.now() - at).label;

/// The works of a lot in the order their commits are made, each a link to the work with the word of what the verdict says
/// of it beside it, and the whole of what that is on pointing at it.
function Works({ lot }: { lot: LotVerdict }) {
  return (
    <>
      {lot.works.map((w, i) => (
        <span key={w.work} title={SHARE_WORDS[w.share]}>
          {i > 0 && '; '}
          <WorkLink work={w.work} /> <span className="muted">{SHARE_NAMES[w.share]}</span>
        </span>
      ))}
    </>
  );
}

/// One verdict as a row of the table.
function VerdictRow({ lot }: { lot: LotVerdict }) {
  return (
    <tr data-lot-run={lot.run}>
      <td className="mono">{ago(lot.time)}</td>
      <td>
        <Works lot={lot} />
      </td>
      <td className="num mono">{lot.steps}</td>
    </tr>
  );
}

/// The lot the work is in now, which no verdict is taken on yet.
function NowLine({ lot }: { lot: LotNow }) {
  return (
    <p className="small" data-lot-now>
      {LOT_WORDS.now(lot.works, ago(lot.since))}
    </p>
  );
}

/// The part of the window for the lots of the work whose page this is: none where the work has been in no lot. Its head
/// counts the verdicts held.
export function LotsPart({ page, shut, onTurn }: { page: WorkPage | null; shut: boolean; onTurn: (open: boolean) => void }) {
  const [all, setAll] = useState(false);
  // default: a page from an engine that does not give lots says the work was in none.
  const lots = page?.lots ?? [];
  // default: a page that does not give the lot the work is in now says it is in none.
  const now = page?.lotNow ?? null;
  if (lots.length === 0 && now === null) return null;
  const shown = all ? lots : lots.slice(0, LOTS_SHOWN);
  return (
    <Fold title={WINDOW_SECTIONS.lots} count={lots.length} shut={shut} onTurn={onTurn}>
      {now !== null && <NowLine lot={now} />}
      {lots.length > 0 && (
        <ViewTable heads={[LOT_WORDS.heads[0], LOT_WORDS.heads[1], { head: LOT_WORDS.heads[2], title: LOT_WORDS.stepsTitle }]} numbers={[2]} shares={[2, 9, 1]} label={WINDOW_SECTIONS.lots}>
          {shown.map((lot) => (
            <VerdictRow key={lot.at} lot={lot} />
          ))}
        </ViewTable>
      )}
      {lots.length > shown.length && (
        <button type="button" className="link small cw-earlier-rows" onClick={() => setAll(true)}>
          {PART_WORDS.earlier(lots.length - shown.length)}
        </button>
      )}
    </Fold>
  );
}
