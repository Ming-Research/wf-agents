// The Observations view reads one newest-first result page and one page of tag names separately.
// The engine applies the filters across all observations before paging. The browser keeps the filter choices.

import { type RefObject, useCallback, useId, useMemo, useRef, useState } from 'react';

import { ItemLink, linkItemNumbers, useItemTitles } from '../itemNumbers';
import { CHOICE_KEYS, read, useKeptFoldedGroups, useKeptProjectOrder, write } from '../kept';
import { projectsAsked, usesFixtures } from '../mock-data';
import {
  type Observation, type ObservationSelection, type ObservationsPage, type ObservationTags,
  loadObservations, loadObservationTags, OBSERVATION_TAG_PAGE_SIZE,
} from '../observations-api';
import { Attr, Button, HoverPanel, ProjectGroup, ReadFailed, RoundLink, StateButtons } from '../parts';
import { groupByProject } from '../projects';
import { WorkLink } from '../system/parts';
import { useChanges, useProjects, useReading } from '../works/source';
import { clock, fullTime, itemName, OBSERVATION_WORDS as WORDS, projectsUnreadable, readAgainWords } from '../works/words';

export interface ObservationsSource {
  load(selection: ObservationSelection): Promise<ObservationsPage>;
  loadTags(after: string | null): Promise<ObservationTags>;
}

const INTERFACE: ObservationsSource = { load: loadObservations, loadTags: loadObservationTags };

export const fixturesOf = (projects: number | null): ObservationsSource => ({
  // default: the fixture set uses its own project count when the address leaves it out.
  load: async (selection) => (await import('./fixtures')).fixtureObservations(projects ?? undefined, selection),
  loadTags: async (after) => {
    const { fixtureObservations } = await import('./fixtures');
    // default: the fixture set uses its own project count when the address leaves it out.
    const names = new Set(fixtureObservations(projects ?? undefined).observations.flatMap((o) => o.tags));
    const page = [...names].sort().filter((tag) => after === null || tag > after).slice(0, OBSERVATION_TAG_PAGE_SIZE + 1);
    const hasMore = page.length > OBSERVATION_TAG_PAGE_SIZE;
    if (hasMore) page.pop();
    return { tags: page.map((tag) => ({ tag })), next: hasMore ? page[page.length - 1] : null };
  },
});

function sourceOfPage(): ObservationsSource {
  return typeof window !== 'undefined' && usesFixtures(window.location.search)
    ? fixturesOf(projectsAsked(window.location.search))
    : INTERFACE;
}

const STATUS = {
  open: { dot: 'dot-running', word: WORDS.open, title: WORDS.openWhy },
  handled: { dot: 'dot-added', word: WORDS.handled, title: WORDS.handledWhy },
} as const;
const STATES = ['open', 'handled'] as const;
type Status = typeof STATES[number];

interface Filters {
  tags: string[];
  // Null means no selection. An empty list of hidden statuses means all statuses were explicitly selected.
  hidden: string[] | null;
}

const CLEAR: Filters = { tags: [], hidden: null };
const names = (value: unknown): value is string[] => Array.isArray(value) && value.every((name) => typeof name === 'string');

function keptFilters(): Filters {
  const saved = read(CHOICE_KEYS.observationsFilters);
  if (saved === null) return CLEAR;
  try {
    const data: unknown = JSON.parse(saved);
    if (typeof data !== 'object' || data === null || !('tags' in data) || !('hidden' in data)) return CLEAR;
    if (!names(data.tags) || (data.hidden !== null && !names(data.hidden))) return CLEAR;
    return { tags: data.tags, hidden: data.hidden };
  } catch { // default: an invalid browser choice is treated as a fresh view.
    return CLEAR;
  }
}

// Hand focus back before a focused button leaves the DOM, including during a background refresh.
function useFocusOnRemoval(fallback: RefObject<HTMLElement | null>) {
  return useCallback((control: HTMLButtonElement | null) => {
    if (control === null) return;
    return () => {
      if (control === control.ownerDocument.activeElement) fallback.current?.focus({ preventScroll: true });
    };
  }, [fallback]);
}

export function ObservationsView({ source: given }: { source?: ObservationsSource }) {
  // default: use the page's selected source when no source is supplied.
  const source = useMemo(() => given ?? sourceOfPage(), [given]);
  const [filters, setFilters] = useState(keptFilters);
  const [cursors, setCursors] = useState<number[]>([]);
  const heading = useRef<HTMLSpanElement>(null);
  const keepListFocus = useFocusOnRemoval(heading);
  const from = cursors.length === 0 ? null : cursors[cursors.length - 1];
  const { tags, hidden } = filters;
  const chosen = hidden === null ? [] : STATES.filter((status) => !hidden.includes(status));
  const handled = chosen.length === 1 ? chosen[0] === 'handled' : null;
  const load = useCallback(() => source.load({ tags, handled, from }), [source, tags, handled, from]);
  const { value: page, failed, read: readPage } = useReading(load, false);
  const [tagCursors, setTagCursors] = useState<string[]>([]);
  const after = tagCursors.length === 0 ? null : tagCursors[tagCursors.length - 1];
  const loadTags = useCallback(() => source.loadTags(after), [source, after]);
  const catalogue = useReading(loadTags, false);
  const nextTag = catalogue.value === null ? null : catalogue.value.next;
  const readBoth = () => {
    readPage();
    catalogue.read();
  };
  useChanges((changed) => {
    if (changed.observations || changed.items || changed.works.length > 0) readPage();
    if (changed.observations) catalogue.read();
  }, readBoth);
  const { names: projects, failed: projectsFailed } = useProjects();
  const next = page === null ? null : page.next;

  function choose(nextFilters: Filters) {
    setFilters(nextFilters);
    setCursors([]);
    write(CHOICE_KEYS.observationsFilters, JSON.stringify(nextFilters));
  }

  function turnStatus(status: Status, pressed: boolean) {
    const selection = pressed ? [...chosen, status] : chosen.filter((current) => current !== status);
    choose({ tags, hidden: selection.length === 0 ? null : STATES.filter((current) => !selection.includes(current)) });
  }

  function turnTag(tag: string) {
    choose({ hidden, tags: tags.includes(tag) ? tags.filter((name) => name !== tag) : [...tags, tag] });
  }

  return (
    <>
      <div className="view-line observations-line">
        <span className="view-name" ref={heading} tabIndex={-1}>{WORDS.name}</span>
        {page !== null && <span className="view-facts">{WORDS.count(page.kept, page.matching)}</span>}
        <div className="view-end observation-controls">
          <TagPicker
            catalogue={catalogue.value}
            failed={catalogue.failed !== null}
            tags={tags}
            onTurn={turnTag}
            previous={after === null ? null : () => setTagCursors(tagCursors.slice(0, -1))}
            next={nextTag === null ? null : () => setTagCursors([...tagCursors, nextTag])}
          />
          {(tags.length > 0 || hidden !== null) && (
            <Button ref={keepListFocus} onClick={() => choose(CLEAR)}>{WORDS.clear}</Button>
          )}
          {from !== null && (
            <Button ref={keepListFocus} title={WORDS.newerTitle} onClick={() => setCursors(cursors.slice(0, -1))}>
              {WORDS.newer}
            </Button>
          )}
          {next !== null && (
            <Button ref={keepListFocus} title={WORDS.olderTitle} onClick={() => setCursors([...cursors, next])}>
              {WORDS.older}
            </Button>
          )}
          <HoverPanel className="observation-status-filter" label={WORDS.statusFilter} mark={WORDS.statuses(chosen.length)}>
            <StateButtons
              label={WORDS.status}
              states={STATES.map((value) => ({
                value,
                name: STATUS[value].word,
                says: WORDS.chooseFilter(STATUS[value].word, chosen.includes(value)),
                pressed: chosen.includes(value),
                sign: <span className={`dot ${STATUS[value].dot}`} aria-hidden="true" />,
              }))}
              selected={WORDS.statusSelected}
              unselected={WORDS.statusUnselected}
              onTurn={turnStatus}
            />
          </HoverPanel>
        </div>
      </div>
      {projectsFailed !== null && <ReadFailed>{projectsUnreadable(projectsFailed)}</ReadFailed>}
      {catalogue.failed !== null && <ReadFailed>{WORDS.tagsFailed(catalogue.failed, catalogue.value !== null)}</ReadFailed>}
      {failed !== null && <ReadFailed>{page === null ? WORDS.failed(failed) : readAgainWords('observations', failed)}</ReadFailed>}
      {page !== null
        ? <ObservationsList page={page} projects={projects} partial={from !== null || next !== null} />
        : failed === null && <p className="message muted">{WORDS.reading}</p>}
    </>
  );
}

function TagPicker({ catalogue, failed, tags, onTurn, previous, next }: {
  catalogue: ObservationTags | null;
  failed: boolean;
  tags: string[];
  onTurn: (tag: string) => void;
  previous: (() => void) | null;
  next: (() => void) | null;
}) {
  const [open, setOpen] = useState(false);
  const [selected, setSelected] = useState(false);
  const [selectedPage, setSelectedPage] = useState(0);
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const keepPickerFocus = useFocusOnRemoval(button);
  const lastSelectedPage = Math.max(0, Math.ceil(tags.length / OBSERVATION_TAG_PAGE_SIZE) - 1);
  const page = Math.min(selectedPage, lastSelectedPage);
  const start = page * OBSERVATION_TAG_PAGE_SIZE;
  const offered = selected ? tags.slice(start, start + OBSERVATION_TAG_PAGE_SIZE)
    : catalogue === null ? [] : catalogue.tags.map(({ tag }) => tag);
  const previousPage = selected ? page > 0 ? () => setSelectedPage(page - 1) : null : previous;
  const nextPage = selected ? page < lastSelectedPage ? () => setSelectedPage(page + 1) : null : next;
  const catalogueMessage = catalogue === null ? WORDS.readingTags : previous === null ? WORDS.noTags : WORDS.noTagsHere;

  return (
    <div
      className="observation-tag-picker"
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) setOpen(false);
      }}
      onKeyDown={(event) => {
        if (event.key === 'Escape' && open) {
          event.stopPropagation();
          setOpen(false);
          button.current?.focus();
        }
      }}
    >
      <button
        type="button"
        className="button"
        ref={button}
        aria-label={WORDS.filterByTag}
        title={WORDS.filterByTag}
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={() => setOpen(!open)}
      >
        {WORDS.tags(tags.length)}
      </button>
      {open && (
        <div className="observation-tag-options" id={id}>
          {(tags.length > 0 || selected || previousPage !== null || nextPage !== null) && (
            <div className="observation-tag-navigation">
              {(selected || tags.length > 0) && (
                <Button
                  ref={keepPickerFocus}
                  title={selected ? WORDS.allTagsTitle : WORDS.selectedTagsTitle}
                  onClick={() => {
                    setSelected(!selected);
                    setSelectedPage(0);
                  }}
                >{selected ? WORDS.allTags : WORDS.selectedTags}</Button>
              )}
              {previousPage !== null && (
                <Button ref={keepPickerFocus} title={WORDS.previousTagsTitle} onClick={previousPage}>
                  {WORDS.previousTags}
                </Button>
              )}
              {nextPage !== null && (
                <Button ref={keepPickerFocus} title={WORDS.nextTagsTitle} onClick={nextPage}>{WORDS.nextTags}</Button>
              )}
            </div>
          )}
          {offered.map((tag) => {
            const pressed = tags.includes(tag);
            return (
              <button
                type="button"
                key={tag}
                ref={keepPickerFocus}
                className={pressed ? 'button button-taken' : 'button'}
                aria-pressed={pressed}
                title={WORDS.chooseFilter(tag, pressed)}
                onClick={(event) => {
                  const option = event.currentTarget;
                  if (selected && option === document.activeElement) {
                    // default: on the last option, try the preceding option on the same page.
                    const neighbor = option.nextElementSibling ?? option.previousElementSibling;
                    if (neighbor instanceof HTMLButtonElement) neighbor.focus();
                  }
                  onTurn(tag);
                }}
              >
                {tag}
              </button>
            );
          })}
          {offered.length === 0 && (
            selected ? <p className="muted">{WORDS.noSelectedTags}</p>
              : (!failed || catalogue !== null) && <p className="muted">{catalogueMessage}</p>
          )}
        </div>
      )}
    </div>
  );
}

export function ObservationsList({ page, projects, partial = false }: {
  page: ObservationsPage;
  projects: string[];
  partial?: boolean;
}) {
  const { kept, matching, observations } = page;
  const order = useKeptProjectOrder();
  const groups = useMemo(
    () => groupByProject(projects, observations, (o) => o.project, order),
    [projects, observations, order],
  );
  const [folded, turn] = useKeptFoldedGroups(CHOICE_KEYS.observationsFolded);
  return (
    <main className="list-view">
      {kept > 0 && matching === 0 ? (
        <p className="message muted">{WORDS.noMatch}</p>
      ) : groups.length === 0 ? (
        <p className="message muted">{kept === 0 ? WORDS.none : WORDS.noneHere}</p>
      ) : (
        groups.map(({ project, rows }) => {
          const open = rows.filter((o) => !o.handled).length;
          return (
            <ProjectGroup
              key={JSON.stringify(project)}
              project={project}
              what={WORDS.list}
              count={rows.length}
              countTitle={WORDS.groupCount(rows.length, partial)}
              note={open > 0 ? WORDS.groupOpen(open) : undefined}
              noteTitle={WORDS.groupOpenTitle(open, partial)}
              open={!folded.has(project)}
              onToggle={() => turn(project)}
            >
              {rows.length === 0 ? (
                <p className="message muted">{partial || matching !== kept ? WORDS.noneHere : WORDS.noneOf(project)}</p>
              ) : (
                <ul className="observations">
                  {rows.map((o) => <Row key={o.number} o={o} />)}
                </ul>
              )}
            </ProjectGroup>
          );
        })
      )}
    </main>
  );
}

/// One observation: its title where recorded, its text, its source and its handling status. Where it came from leaves
/// out the project it is of, which its group's head says, and names the project that reported it only where that is
/// another. The item that took it in leads to it; one whose work was cancelled, which leaves the observation open, has
/// its title grey and struck through, as a cancelled item's title is on the console's cards.
function Row({ o }: { o: Observation }) {
  const titles = useItemTitles();
  const standing = o.handled ? STATUS.handled : STATUS.open;
  return (
    <li className="observation" data-observation={o.number}>
      <div className="observation-body">
        {o.title !== null && <p className="observation-title">{o.title}</p>}
        <p className="observation-text" title={o.text}>
          {linkItemNumbers(o.text, titles)}
        </p>
        <p className="observation-facts">
          <span className="mono">{WORDS.number(o.number)}</span>
          {o.round !== null && (
            <>
              <RoundLink work={o.round.work} run={o.round.run} round={o.round.round} />
              <Attr name={WORDS.cell} value={o.round.cell} />
              <span className="observation-item" title={o.round.itemTitle}>
                <span className="mono">{itemName(o.round.item)}</span> {o.round.itemTitle}
              </span>
            </>
          )}
          {o.engineWork !== null && (
            <>
              <Attr name={WORDS.addedBy} value={WORDS.engine} />
              <span title={WORDS.engineWork}>
                <WorkLink work={o.engineWork} />
              </span>
            </>
          )}
          {o.reportedBy !== null && o.reportedBy !== o.project && <Attr name={WORDS.reportedBy} value={o.reportedBy} />}
          {o.takenInBy !== null && (
            <span className="observation-item">
              <span className="muted mono">{WORDS.takenInBy}</span> <ItemLink item={o.takenInBy} title={titles.get(o.takenInBy)} />
              {titles.has(o.takenInBy) && (
                <>
                  {' '}
                  <span
                    className={o.handled ? 'observation-taken-title' : 'observation-taken-title title-cancelled'}
                    title={o.handled ? undefined : WORDS.cancelled}
                  >
                    {titles.get(o.takenInBy)}
                  </span>
                </>
              )}
            </span>
          )}
          <span title={fullTime(o.kept)}>
            <Attr name={WORDS.kept} value={clock(o.kept)} />
          </span>
        </p>
      </div>
      <span className="observation-end" title={standing.title}>
        <span className={`dot ${standing.dot}`} aria-hidden="true" />
        {standing.word}
      </span>
    </li>
  );
}
