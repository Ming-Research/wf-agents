// One work: the view's line, with the way back where the owner came from, the item's number and its title, and at its
// right the legend of the history's marks; the work's history as a chart; and over its right the console's window
// (`Drawer`) with the console's item window for the work's item (`ItemPanel`), its tabs the console's, whose Step
// shows the row of the history chosen.
// What the window shows (the item's state, the work's cost and time, the owner's buttons) is not said again in the
// view's line. Choosing a row slides the window out on Step; letting the row go slides it back, unless its tab brought
// it out, in which case it stays until the tab takes it back: as the console's and the flow's window. The window is out
// as the page opens, as if its tab had brought it out, on Item, or on Step where the address names a run, whose row is
// then chosen, and the round it names, where it does, opened and lit in the Step. The address says what is chosen: choosing
// a row replaces it with the row's, and the page follows it as it changes, so that a link to a round chooses it however
// the owner chose before. Escape slides the window in while it has the keys, and else lets the row go. The work, and the items its
// item is read from, are read again each time the interface says they changed and whenever the stream of changes opens
// again, keeping what the owner chose and opened; a read that fails keeps what is shown and says so. The work is read
// with the latest part of its history, and each part before it at the owner's press on the chart's row of earlier runs
// (`useWorkParts`); a row is chosen by its step's place, which a part read above does not move. A link to a run in a
// part not read opens its Step, and chooses no row.

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import { ItemPanel, WINDOW_TABS, type WindowTab } from '../console/ItemWindow';
import { useUnreadAsked } from '../console/unread-asked';
import { Legend } from '../marks';
import { Drawer, ReadFailed } from '../parts';
import { CHOICE_KEYS, keptChoice, useKept, write } from '../kept';
import { goBack, hashOf, replaceHash } from '../route';
import { WIDTH_KEYS } from '../sizes';
import type { Act, WorkPage } from '../works-api';
import { ChosenRound } from './chosen-round';
import { HISTORY_MARKS, HistoryChart } from './History';
import { placeSteps } from './placing';
import { type EarlierRuns, useChanges, useItems, useSource, useWorkParts } from './source';
import { BACK, WORK_VIEW_WORDS, itemName, readAgainWords, workName } from './words';

export function WorkView({ work, run, round, active = true }: {
  work: number;
  /// The run the address names, chosen as the address names it, as by a link to it.
  run?: number;
  /// The round of that run the address names, opened and lit in the Step.
  round?: number;
  /// Whether the work's page is the view shown: kept while another is, it takes no keys.
  active?: boolean;
}) {
  const { value: page, failed, read, more } = useWorkParts(work);
  useChanges((c) => {
    if (c.works.includes(work)) read();
  }, read);
  if (!page) {
    return failed ? (
      <p className="message">{WORK_VIEW_WORDS.couldNotRead(workName(work), failed)}</p>
    ) : (
      <p className="message muted">{WORK_VIEW_WORDS.reading(workName(work))}</p>
    );
  }
  return (
    <WorkScreen page={page} failed={failed} onActed={read} run={run} round={round} active={active} more={more} />
  );
}

/// The run the step of the work's history at the place `at` is, none for a step that is no run or that the parts read
/// do not hold.
const runOf = (page: WorkPage, at: number | null): number | undefined => {
  const s = at === null ? undefined : page.steps.find((step) => step.at === at);
  return s?.kind === 'run' ? s.run : undefined;
};

/// The place of the run `run` in the order of what happened to the work, or none where the parts read do not hold it.
const stepOfRun = (page: WorkPage, run: number | undefined): number | null => {
  const s = run === undefined ? undefined : page.steps.find((step) => step.kind === 'run' && step.run === run);
  return s === undefined ? null : s.at;
};

export function WorkScreen({ page, failed = null, onActed, run, round, active = true, more = null }: {
  page: WorkPage;
  /// The runs before the parts of the history read, and the read of the part before them; none where none came before.
  more?: EarlierRuns | null;
  /// Whether the work's page is the view shown: kept while another is, it takes no keys.
  active?: boolean;
  /// Why the last read of the work failed, where it did: what is shown is from before.
  failed?: string | null;
  onActed: () => void;
  /// The run the address names, chosen as the work is first shown and each time the address names another; none
  /// chooses nothing.
  run?: number;
  /// The round of that run the address names; none names none.
  round?: number;
}) {
  const source = useSource();
  const { summary } = page;
  const work = summary.number;
  const rows = useMemo(() => placeSteps(page), [page]);
  const items = useItems();
  // What the owner marks read or unread in the window stands at once, before the items are read again.
  const { data: itemsShown, ask: askUnread } = useUnreadAsked(items.value);
  const item = itemsShown?.items.find((i) => i.work.number === work);
  // The row chosen, by its step's place in the order of what happened to the work; and the choice of the window's
  // switch.
  const [chosen, setChosen] = useState<number | null>(() => stepOfRun(page, run));
  // The window's tab and whether the window is out, as the owner last left them, kept in this browser; a run the address
  // names opens on its Step.
  const [keptTab, keepTab] = useKept(CHOICE_KEYS.workTab, 'item', WINDOW_TABS);
  const [tab, setTabNow] = useState<WindowTab>(() => (chosen === null ? keptTab : 'step'));
  const setTab = useCallback(
    (to: WindowTab) => {
      setTabNow(to);
      keepTab(to);
    },
    [keepTab],
  );
  // The window: whether it is out, and whether its tab brought it out, which keeps it out once the row is let go; a row
  // the address names brings it out.
  const [win, setWin] = useState(() =>
    keptChoice(CHOICE_KEYS.workWindow, 'out', ['out', 'in']) === 'out'
      ? { open: true, byHand: true }
      : { open: chosen !== null, byHand: false },
  );
  const putWindow = useCallback((open: boolean) => {
    write(CHOICE_KEYS.workWindow, open ? 'out' : 'in');
    setWin(open ? { open: true, byHand: true } : { open: false, byHand: false });
  }, []);
  const panel = useRef<HTMLElement>(null);
  // How wide the window is, for the room the chart leaves under it.
  const [windowWidth, setWindowWidth] = useState(0);

  // Chooses the row at `step`, or lets the row go, as the address says or the owner does.
  const select = useCallback(
    (step: number | null) => {
      setChosen(step);
      if (step !== null) setTab('step');
      setWin((w) => {
        if (step !== null) return w.open ? w : { open: true, byHand: false };
        return w.byHand ? w : { open: false, byHand: false };
      });
    },
    [setTab],
  );
  // What the owner chooses is written to the address, replacing it, so that it says what is chosen: the Works tab
  // leads back to it, and a link to another row, or to a round, is a change of address the page follows.
  const choose = useCallback(
    (step: number | null) => {
      select(step);
      if (active) replaceHash(hashOf({ view: 'work', work, run: runOf(page, step) }));
    },
    [select, active, work, page],
  );
  // The address, followed as it changes: the run it names is chosen, none being let go, and the window comes out on its
  // Step. A row the owner chose is written to the address first, so that following it chooses that row again.
  const latest = useRef({ page, select });
  useEffect(() => {
    latest.current = { page, select };
  });
  const followed = useRef({ run, round });
  useEffect(() => {
    if (followed.current.run === run && followed.current.round === round) return;
    followed.current = { run, round };
    const now = latest.current;
    now.select(stepOfRun(now.page, run));
  }, [run, round]);
  // The round the address names, while the run it names is the one chosen.
  const chosenRun = runOf(page, chosen);
  const named = useMemo(
    () =>
      round !== undefined && run !== undefined && chosenRun === run
        ? { run, round, scrolled: { current: false } }
        : null,
    [run, round, chosenRun],
  );
  const fold = useCallback(() => putWindow(!win.open), [putWindow, win.open]);
  // Escape slides the window in while it has the keys, and else lets the row go; a question the page asks answers it
  // alone.
  useEffect(() => {
    if (!active) return;
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || document.querySelector('dialog[open]') !== null) return;
      const inside = panel.current?.contains(document.activeElement) === true;
      if (win.open && inside) {
        (document.activeElement as HTMLElement | null)?.blur();
        putWindow(false);
      } else choose(null);
    };
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, [win.open, choose, putWindow, active]);
  useEffect(() => {
    const el = panel.current;
    if (el === null) return;
    setWindowWidth(el.offsetWidth);
    if (typeof ResizeObserver === 'undefined') return;
    const watch = new ResizeObserver(() => setWindowWidth(el.offsetWidth));
    watch.observe(el);
    return () => watch.disconnect();
  }, []);

  // What the owner does in the window, the work read again once it is taken.
  const act = useCallback(
    async (to: number, what: Act) => {
      const done = await source.act(to, what);
      onActed();
      return done;
    },
    [source, onActed],
  );
  const row = chosen === null ? undefined : rows.find((r) => r.at === chosen);
  return (
    <>
      <div className="view-line">
        <span className="view-title">
          <a
            className="link"
            href="#/works"
            onClick={(e) => {
              e.preventDefault();
              goBack('#/works');
            }}
          >
            {BACK}
          </a>
          <span className="mono muted">
            {workName(summary.number)} {itemName(summary.item)}
          </span>
          <span className="view-name">{page.title}</span>
        </span>
        <span className="view-end">
          <Legend marks={HISTORY_MARKS} />
        </span>
      </div>
      {failed !== null && (
        <ReadFailed>{readAgainWords('work', failed)}</ReadFailed>
      )}
      <main className="view-body with-window">
        <HistoryChart
          page={page}
          rows={rows}
          chosen={chosen}
          onChoose={choose}
          covered={win.open ? windowWidth : 0}
          more={more}
        />
        <Drawer
          open={win.open}
          onToggle={fold}
          panel={panel}
          label={WORK_VIEW_WORDS.item}
          hide={WORK_VIEW_WORDS.putAway}
          show={WORK_VIEW_WORDS.showItem}
          widthKey={WIDTH_KEYS.itemWindow}
        >
          {item === undefined ? (
            <p className="cw-empty">
              {items.failed !== null
                ? WORK_VIEW_WORDS.itemUnreadable(items.failed)
                : items.value === null
                  ? WORK_VIEW_WORDS.readingItem
                  : WORK_VIEW_WORDS.noItem(workName(work))}
            </p>
          ) : (
            <ChosenRound.Provider value={named}>
              <ItemPanel
                item={item}
                page={{ page }}
                act={act}
                loadVersion={source.loadVersion}
                loadTalk={source.loadTalk}
                sayInTalk={source.sayInTalk}
                open={win.open && active}
                watchBar={items.watchBar}
                onUnread={(unread) => askUnread(item.number, unread)}
                titleHref={hashOf({ view: 'console', item: item.number })}
                row={row}
                tab={tab}
                onTab={setTab}
              />
            </ChosenRound.Provider>
          )}
        </Drawer>
      </main>
    </>
  );
}
