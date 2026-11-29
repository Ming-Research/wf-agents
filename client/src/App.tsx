// The page: the bar with its tabs, and under it the view the address's hash names (route.ts): the console, the works
// (works/), the flows, the observations, the system or the settings. The flow view is the list of the flows the engine
// runs (FlowsList.tsx), which opens one flow: the view's line (the flow's name, its limits, its tools, the switch between
// the matrix and the flowchart, the legend of the one shown), the matrix or the flowchart under it (graph/), and over its
// right the console's window (`Drawer`) with what the owner chose, the same from either, coming and going as the
// console's does.

import { Fragment, type ReactNode, Suspense, useCallback, useEffect, useMemo, useRef, useState } from 'react';

import { type Definition, type Flow, type Given, type Listed, load, loadFlows } from './api';
import { Chart, type Chosen, MATRIX_OWN } from './Chart';
import { LazyConsolePage } from './console/lazy';
import { type BarItems, Engine, useBarItems } from './Engine';
import { type Everything, EverythingProvider } from './everything';
import { FlowsList, InstalledVersion } from './FlowsList';
import { ItemTitlesProvider } from './itemNumbers';
import { aheadCount, installationWaits, areasNewCount, waitingCount } from './works/waiting';
import { aheadCount as aheadWords, unreadCount, waitCount } from './works/words';
import { LazyFlowChart } from './graph/lazy';
import { FLOWCHART_OWN, chartOf } from './graph/model';
import { Legend, type MarkKey } from './marks';
import { FLOW_SHARED_MARKS, matrix } from './matrix';
import { usesFixtures } from './mock-data';
import { useNotifications } from './notify';
import { ObservationsView } from './observations/ObservationsView';
import { Bar, Drawer, Panel, Switch } from './parts';
import { CHOICE_KEYS, read, useKept, write } from './kept';
import { type Route, goBack, hashOf, periodOf, replaceHash, tabOf, useRoute } from './route';
import { type Serves, opensOnFlow, useServes } from './serves';
import { WIDTH_KEYS } from './sizes';
import { BlockPanel, CellPanel, EveryAgentPanel, Faults, GroupPanel, LinePanel, TestPanel, ToolPanel } from './Side';
import { SettingsView } from './system/SettingsView';
import { SystemView } from './system/SystemView';
import { type Theme, useTheme } from './theme';
import { WorkView } from './works/WorkView';
import { WorksList } from './works/WorksList';
import { limitsKeys } from './words';

export function App() {
  const named = useRoute();
  const serves = useServes();
  // A server that gives the flow alone opens on the flow where the address names no view: the flow is shown at once,
  // and the address is brought to say so.
  const onFlow = opensOnFlow(serves, window.location.hash);
  useEffect(() => {
    if (onFlow) replaceHash('#/flow');
  }, [onFlow]);
  const route: Route = onFlow ? { view: 'flow' } : named;
  return (
    <Shell route={route} serves={serves}>
      <Views route={route} serves={serves} />
    </Shell>
  );
}

type Loaded = { definition: Definition; given?: Given };

/// The view a route names. The flow, once shown, stays as the owner left it (what is chosen, the panel) while another
/// tab is shown, and is not read again on coming back.
export function Views({
  route,
  loadFlow = load,
  loadList = loadFlows,
  serves = 'all',
}: {
  route: Route;
  /// The definition of the flow of this name, and what an agent is sent as each of its cells is entered.
  loadFlow?: (name: string) => Promise<Loaded>;
  /// The flows the engine runs.
  loadList?: () => Promise<Listed>;
  /// What the server gives (serves.ts); nothing while it is being asked.
  serves?: Serves | null;
}) {
  // Every view, once shown, is kept while another is shown, as a tab is: what it shows, where it is scrolled, what is
  // chosen and its window stand as the owner left them. Of the works' pages, the last one shown is kept; the system's
  // view keeps the span it was last shown over.
  const [seen, setSeen] = useState<ReadonlySet<Route['view']>>(() => new Set([route.view]));
  if (!seen.has(route.view)) setSeen(new Set([...seen, route.view]));
  const [lastWork, setLastWork] = useState(route.view === 'work' ? route : null);
  if (
    route.view === 'work' &&
    (lastWork?.work !== route.work || lastWork.run !== route.run || lastWork.round !== route.round)
  ) {
    setLastWork(route);
  }
  // Of the flows, the last one opened is kept as the owner left it, as the last work is, while the list or another view
  // is shown.
  const [lastFlow, setLastFlow] = useState<string | null>('name' in route ? route.name : null);
  if ('name' in route && route.view === 'flow' && lastFlow !== route.name) setLastFlow(route.name);
  const onList = route.view === 'flow' && !('name' in route);
  const onFlow = route.view === 'flow' && 'name' in route;
  const [period, setPeriod] = useState(periodOf(route));
  if (route.view === 'system' && periodOf(route) !== period) setPeriod(periodOf(route));
  const kept = (view: Route['view']) => serves === 'all' && seen.has(view);
  return (
    <>
      {route.view !== 'flow' && serves !== 'all' && (
        <div className="view">
          {serves === null ? <p className="message muted">Reading</p> : <FlowAlone route={route} />}
        </div>
      )}
      {kept('console') && (
        <div className="view" hidden={route.view !== 'console'}>
          {/* The console's drawing library is large: it is read only once the console is first shown. */}
          <Suspense fallback={<p className="message muted">Reading the console</p>}>
            <LazyConsolePage
              active={route.view === 'console'}
              named={'item' in route ? route.item : undefined}
              wait={'item' in route ? route.wait : undefined}
            />
          </Suspense>
        </div>
      )}
      {kept('works') && (
        <div className="view" hidden={route.view !== 'works'}>
          <WorksList />
        </div>
      )}
      {serves === 'all' && lastWork !== null && (
        <div className="view" hidden={route.view !== 'work'}>
          <WorkView
            key={lastWork.work}
            work={lastWork.work}
            run={lastWork.run}
            round={lastWork.round}
            active={route.view === 'work'}
          />
        </div>
      )}
      {kept('observations') && (
        <div className="view" hidden={route.view !== 'observations'}>
          <ObservationsView />
        </div>
      )}
      {kept('system') && (
        <div className="view" hidden={route.view !== 'system'}>
          <SystemView period={period} active={route.view === 'system'} />
        </div>
      )}
      {kept('settings') && (
        <div className="view" hidden={route.view !== 'settings'}>
          <SettingsView />
        </div>
      )}
      {seen.has('flow') && (
        <div className="view" hidden={!onList}>
          <FlowsList loadFlows={loadList} />
        </div>
      )}
      {lastFlow !== null && (
        <div className="view" hidden={!onFlow}>
          <OneFlow key={lastFlow} name={lastFlow} active={onFlow} loadFlow={loadFlow} />
        </div>
      )}
    </>
  );
}

/// Said in place of the console and the works on a server that gives the flow alone.
function FlowAlone({ route }: { route: Route }) {
  return (
    <p className="message">
      This server gives the flow alone: it has no items and no works to show.{' '}
      <a className="link" href="#/flow">
        Open the flow
      </a>
      , or{' '}
      <a className="link" href={`?fixtures${hashOf(route)}`}>
        look at this view with sample data
      </a>
      .
    </p>
  );
}

/// A way back to the list of the flows, where the owner came from.
function Back() {
  return (
    <a
      className="link"
      href="#/flow"
      onClick={(e) => {
        e.preventDefault();
        goBack('#/flow');
      }}
    >
      ← Back
    </a>
  );
}

/// One flow of the list: its definition and what an agent is sent, read from the interface by its name, then drawn; or
/// why they could not be read, with the way back.
function OneFlow({ name, active, loadFlow }: {
  name: string;
  active: boolean;
  loadFlow: (name: string) => Promise<Loaded>;
}) {
  const [loaded, setLoaded] = useState<Loaded | { failed: string } | null>(null);
  useEffect(() => {
    loadFlow(name).then(setLoaded, (e: unknown) => setLoaded({ failed: e instanceof Error ? e.message : String(e) }));
  }, [name, loadFlow]);
  if (!loaded) return <p className="message muted">Reading the flow</p>;
  if ('failed' in loaded) {
    return (
      <>
        <div className="view-line">
          <span className="view-title">
            <Back />
            <span className="view-name mono">{name}</span>
          </span>
        </div>
        <p className="message">The page could not read the flow: {loaded.failed}</p>
      </>
    );
  }
  return <FlowPage definition={loaded.definition} given={loaded.given} active={active} back />;
}

/// The views, as the bar's tabs: the console first, which the page is centred on.
export const TABS = [
  { name: 'Console', href: '#/console' },
  { name: 'Works', href: '#/works' },
  { name: 'Flow', href: '#/flow' },
  { name: 'Observations', href: '#/observations' },
  { name: 'System', href: '#/system' },
  { name: 'Settings', href: '#/settings' },
];

/// The page round a view: the bar with the views as tabs, the one shown marked and the console saying how many things
/// wait for the owner and how many questions he may answer ahead, as the cards count them; at its right the engine's
/// part and the switch of light and dark. The engine's part, and the items read for the counts, are there only where
/// the server gives everything: `wf-agents flow page` gives the flow alone, and has no engine to show.
export function Shell({ route, serves = 'all', children }: {
  route: Route;
  /// What the server gives (serves.ts); nothing while it is being asked.
  serves?: Serves | null;
  children: ReactNode;
}) {
  const [theme, setTheme] = useTheme();
  const [bar, setBar] = useState<BarItems>({ items: null, failed: null });
  // The pause of everything and the works let through it, as the bar reads them from the engine.
  const [everything, setEverything] = useState<Everything>({ paused: false, letThrough: [] });
  // What waits on the owner, told of by the browser as it comes, on the engine's own page only.
  useNotifications(bar.items, serves === 'all' && !usesFixtures(window.location.search));
  const works = bar.items?.items.map((i) => i.work) ?? [];
  // The red count is what each work waits on the owner for and what the installation does, which no work does: the
  // engine's pause of every work, which the engine says in the items it gives.
  const waiting = waitingCount(works) + installationWaits(bar.items).length;
  const ahead = aheadCount(works);
  const unread = areasNewCount(works);
  // Each tab leads back to where it was last, kept in this browser, as a work open in the works or an item selected in
  // the console; the tab shown leads to its own first view, as the list of works from a work.
  const here = tabOf(route);
  const address = hashOf(route);
  useEffect(() => write(`${CHOICE_KEYS.tabAddress}${here}`, address), [here, address]);
  const views = TABS.map((t) => {
    const href = t.href === here ? t.href : (read(`${CHOICE_KEYS.tabAddress}${t.href}`) ?? t.href);
    return t.href === '#/console'
      ? {
          ...t,
          href,
          count: waiting,
          countTitle: waitCount(waiting),
          ahead,
          aheadTitle: aheadWords(ahead),
          unread,
          unreadTitle: unreadCount(unread),
        }
      : { ...t, href };
  });
  return (
    <div className="page">
      <Bar
        name="wf-agents"
        views={views}
        current={here}
        end={
          <>
            {serves === 'all' && <BarEngine onRead={setBar} onEverything={setEverything} />}
            <Switch<Theme>
            label="Light or dark"
            value={theme}
            onChange={setTheme}
            choices={[
              { value: 'auto', name: 'Auto', title: "The system's light or dark" },
              { value: 'light', name: 'Light' },
              { value: 'dark', name: 'Dark' },
            ]}
            />
          </>
        }
      />
      {/* The items the bar reads give every view the titles for the numbers of items in its texts, and what it reads of
          the engine the works let through the pause of everything. */}
      <EverythingProvider value={everything}>
        <ItemTitlesProvider items={bar.items}>{children}</ItemTitlesProvider>
      </EverythingProvider>
    </div>
  );
}

/// The engine's part of the bar, with the items it reads, which it tells the bar for the console's count.
function BarEngine({
  onRead,
  onEverything,
}: {
  onRead: (bar: BarItems) => void;
  onEverything: (everything: Everything) => void;
}) {
  const { items, failed } = useBarItems();
  useEffect(() => onRead({ items, failed }), [items, failed, onRead]);
  return <Engine items={items} failed={failed} onEverything={onEverything} />;
}

/// What `[every_agent]` names, after its key, as `flow.toml` writes it: ` reads {each}_questions, {each}_words`.
function everyAgentWords(flow: Flow): string {
  return ` reads ${flow.everyAgent.reads.map((n) => n.name).join(', ')}`;
}

/// The limits of the flow as a whole, by their keys as `flow.toml` writes them.
function limitsWords(flow: Flow): string {
  return `limits ${limitsKeys(flow.limits)}`;
}

/// How the flow view draws the flow: the matrix of its blocks against its cells, or the flowchart of how a work moves
/// through its cells.
export type ChartView = 'matrix' | 'flowchart';

export function FlowPage({ definition, given, active = true, back = false }: {
  definition: Definition;
  /// What an agent is sent as each cell of the definition shown is entered; none where the page was not given it.
  given?: Given;
  /// Whether the flow is the view shown: a flow kept while another tab is shown takes no keys.
  active?: boolean;
  /// Whether the flow was opened from the list of the flows, which the view's line then leads back to.
  back?: boolean;
}) {
  const [chosen, setChosen] = useState<Chosen>(null);
  // The flowchart, until the owner picks the matrix, kept in this browser; each, once shown, is kept as the owner left
  // it while the other is shown.
  const [chartView, setChartView] = useKept<ChartView>(CHOICE_KEYS.flowView, 'flowchart', ['matrix', 'flowchart']);
  const [graphShown, setGraphShown] = useState(false);
  // Whether the flowchart draws every arrow a write runs; else only the chosen cell's, as what it is given. Kept too.
  const [arrows, setArrows] = useKept(CHOICE_KEYS.flowDataArrows, 'off', ['on', 'off']);
  const dataArrows = arrows === 'on';
  const setDataArrows = (on: boolean) => setArrows(on ? 'on' : 'off');
  if (chartView === 'flowchart' && !graphShown) setGraphShown(true);
  // The window with what is chosen, the console's: whether it is out, and whether its tab brought it out, which keeps
  // it out once what is chosen is let go.
  const [win, setWin] = useState({ open: false, byHand: false });
  const panel = useRef<HTMLElement>(null);
  // How wide the window is, for the room the chart leaves under it.
  const [windowWidth, setWindowWidth] = useState(0);

  const flow = definition.state === 'compiled' ? definition.flow : undefined;
  const drawn = useMemo(() => (flow ? matrix(flow) : undefined), [flow]);
  const graphWaysBack = useMemo(() => (flow ? chartOf(flow).waysBack : 0), [flow]);

  // Choosing slides the window out; letting go slides it back, unless its tab brought it out, in which case it stays
  // until the tab takes it back. The tab takes it back without letting go, and the next choice brings it out again.
  const choose = useCallback((c: Chosen) => {
    setChosen(c);
    setWin((w) => {
      if (c !== null) return w.open ? w : { open: true, byHand: false };
      return w.byHand ? w : { open: false, byHand: false };
    });
  }, []);
  const fold = useCallback(
    () => setWin((w) => (w.open ? { open: false, byHand: false } : { open: true, byHand: true })),
    [],
  );
  // Escape slides the window in while it has the keys, and else lets go of what is chosen; a question the page asks
  // answers it alone.
  useEffect(() => {
    if (!active) return;
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || document.querySelector('dialog[open]') !== null) return;
      const inside = panel.current?.contains(document.activeElement) === true;
      if (win.open && inside) {
        (document.activeElement as HTMLElement | null)?.blur();
        setWin({ open: false, byHand: false });
      } else choose(null);
    };
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, [active, win.open, choose]);
  const compiled = flow !== undefined;
  // The mark of files that differ from the engine's is listed in the legend only while it is drawn.
  const changed: MarkKey[] = definition.installed?.same === false ? ['filesChanged'] : [];
  useEffect(() => {
    const el = panel.current;
    if (el === null) return;
    setWindowWidth(el.offsetWidth);
    if (typeof ResizeObserver === 'undefined') return;
    const watch = new ResizeObserver(() => setWindowWidth(el.offsetWidth));
    watch.observe(el);
    return () => watch.disconnect();
  }, [compiled]);
  // What the window covers of the chart's right while it is out: what is chosen is brought into the rest.
  const covered = win.open ? windowWidth : 0;

  if (!flow || !drawn) {
    return (
      <>
        <div className="view-line">
          <span className="view-title">
            {back && <Back />}
            <span className="view-name">The flow does not compile</span>
          </span>
          {definition.installed && <InstalledVersion installed={definition.installed} />}
        </div>
        <main className="faults-view">
          {definition.state === 'faults' && (
            <>
              <p className="muted">Every fault the compiler found, each where it is; the chart shows once it compiles</p>
              <Faults faults={definition.faults} />
            </>
          )}
          {definition.state === 'unreadable' && <p>The flow's directory cannot be read: {definition.reason}</p>}
        </main>
      </>
    );
  }

  const cell = chosen && 'cell' in chosen ? drawn.cells.find((c) => c.id === chosen.cell) : undefined;
  // A block chosen by its name, whether it has a row of the data or `[every_agent]`'s band stands for it.
  const block = chosen && 'block' in chosen ? flow.blocks.find((b) => b.name === chosen.block) : undefined;
  const lineRow = chosen && 'line' in chosen ? drawn.lines.find((l) => l.name === chosen.line) : undefined;
  const testRow =
    chosen && 'test' in chosen ? drawn.conditions.find((c) => c.test && c.name === chosen.test) : undefined;
  const tool = chosen && 'tool' in chosen ? chosen.tool : undefined;
  const group = chosen && 'group' in chosen ? chosen.group : undefined;
  const everyAgent = chosen !== null && 'everyAgent' in chosen;

  let shown = (
    <Panel label="Nothing chosen">
      <p className="muted">Choose a cell's head or a row's name to see everything about it</p>
    </Panel>
  );
  if (cell) {
    shown = (
      <CellPanel
        cell={cell}
        matrix={drawn}
        flow={flow}
        sent={given?.state === 'compiled' ? given.cells[cell.id] : undefined}
        act={given?.state === 'compiled' ? given.acts[cell.id] : undefined}
        unknown={given?.state === 'compiled' ? given.unknown : undefined}
        unchecked={given?.state === 'compiled' ? given.unchecked : null}
        onChoose={choose}
      />
    );
  } else if (block) {
    shown = <BlockPanel block={block} matrix={drawn} flow={flow} onChoose={choose} />;
  } else if (lineRow) {
    shown = <LinePanel row={lineRow} flow={flow} onChoose={choose} />;
  } else if (testRow) {
    shown = <TestPanel row={testRow} flow={flow} onChoose={choose} />;
  } else if (tool !== undefined) {
    shown = (
      <ToolPanel
        name={tool}
        words={given?.state === 'compiled' ? given.toolFiles[tool] : undefined}
        unread={given?.state === 'unread' ? given.why : undefined}
      />
    );
  } else if (group !== undefined) {
    shown = <GroupPanel name={group} flow={flow} onChoose={choose} />;
  } else if (everyAgent) {
    shown = <EveryAgentPanel flow={flow} onChoose={choose} />;
  }

  return (
    <>
      {/* Two rows, neither wrapping into the other: the flow's name, its facts and the switches; then the legend of the
          chart shown, alone. */}
      <div className="view-line view-lines">
        <div className="view-row">
          <span className="view-title">
            {back && <Back />}
            <span className="view-name">{flow.name}</span>
          </span>
          {definition.installed && <InstalledVersion installed={definition.installed} />}
          <span className="view-facts" title="flow.toml">
            {limitsWords(flow)}
            {/* The same on both charts: the tools and what every agent's cell is given alike are named here as
                `flow.toml` writes them, each opening its panel; the matrix also draws them as bands of rows
                (principle say-a-thing-once). */}
            {flow.tools.length > 0 && (
              <>
                {' · tools '}
                {flow.tools.map((t, i) => (
                  <Fragment key={t}>
                    {i > 0 && ', '}
                    <button
                      type="button"
                      className="link mono"
                      aria-pressed={tool === t}
                      onClick={() => choose(tool === t ? null : { tool: t })}
                    >
                      {t}
                    </button>
                  </Fragment>
                ))}
              </>
            )}
            {flow.everyAgent.reads.length > 0 && (
              <>
                {' · '}
                <button
                  type="button"
                  className="link mono"
                  aria-pressed={everyAgent}
                  onClick={() => choose(everyAgent ? null : { everyAgent: true })}
                >
                  every_agent
                </button>
                {everyAgentWords(flow)}
              </>
            )}
          </span>
          <span className="view-end">
            {/* Always drawn, in one place, so that the switch at the right end never moves as the chart changes. */}
            <label
              className={`view-toggle ${chartView === 'matrix' ? 'off' : ''}`}
              title={
                chartView === 'matrix'
                  ? 'Arrows a write runs are drawn on the flowchart only'
                  : 'Every arrow a write runs; else only those into and out of the cell chosen'
              }
            >
              <input
                type="checkbox"
                checked={dataArrows}
                disabled={chartView === 'matrix'}
                onChange={(e) => setDataArrows(e.target.checked)}
              />
              Data arrows
            </label>
            <Switch<ChartView>
              label="Matrix or flowchart"
              value={chartView}
              onChange={setChartView}
              choices={[
                { value: 'matrix', name: 'Matrix' },
                { value: 'flowchart', name: 'Flowchart' },
              ]}
            />
          </span>
        </div>
        <div className="view-row">
          {chartView === 'matrix' ? (
            <Legend marks={[...FLOW_SHARED_MARKS, ...changed]} own={MATRIX_OWN} counts={{ wayBack: drawn.waysBack }} />
          ) : (
            <Legend marks={[...FLOW_SHARED_MARKS, ...changed]} own={FLOWCHART_OWN} counts={{ wayBack: graphWaysBack }} />
          )}
        </div>
      </div>
      {given?.state === 'unread' && (
        <p className="read-failed" role="alert">
          What an agent is sent could not be read, and the flow is shown without it: {given.why}
        </p>
      )}
      <main className="view-body with-window">
        <Chart
          matrix={drawn}
          chosen={chosen}
          onChoose={choose}
          covered={chartView === 'matrix' ? covered : 0}
          hidden={chartView !== 'matrix'}
        />
        {graphShown && (
          <div className="graph-place" hidden={chartView !== 'flowchart'}>
            <Suspense fallback={<p className="message muted">Reading the flowchart</p>}>
              <LazyFlowChart
                flow={flow}
                dataArrows={dataArrows}
                chosen={chosen}
                onChoose={choose}
                covered={chartView === 'flowchart' ? covered : 0}
              />
            </Suspense>
          </div>
        )}
        <Drawer
          open={win.open}
          onToggle={fold}
          panel={panel}
          label="What is chosen"
          hide="Put the panel away"
          show="Show what is chosen"
          widthKey={WIDTH_KEYS.flowWindow}
        >
          {shown}
        </Drawer>
      </main>
    </>
  );
}
