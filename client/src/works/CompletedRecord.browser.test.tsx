// The item window reads the version responses the engine saved for the same completed work as the CLI test.
import '../styles/tokens.css';
import '../styles/parts.css';
import '../styles/chart.css';
import '../styles/graph.css';
import '../styles/works.css';

import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import completedRecord from './completed-record.json';
import { fixtureItems, fixtureWork } from './fixtures';
import { runPageOf } from './pages';
import { FIXTURES, type Source, SourceContext } from './source';
import { STEP_WORDS } from './words';
import { WorkScreen } from './WorkView';

let unmount: (() => void) | undefined;
afterEach(() => {
  unmount?.();
  unmount = undefined;
  document.body.innerHTML = '';
  localStorage.clear();
});

describe('an accepted work completed without changes', () => {
  it('shows the completion status and opens the saved conclusion, evidence and Git proof', async () => {
    const page = structuredClone(fixtureWork(41));
    const state = completedRecord.state;
    if (state !== 'completed') throw new Error('the recorded work did not complete');
    page.summary.state = state;
    page.summary.now = { kind: state, time: null };
    const [implementation, completion] = page.steps.filter((step) => step.kind === 'run' && step.end?.kind === 'finished').slice(-2);
    const saved = completedRecord.versions;
    page.blocks = page.blocks.filter((block) => saved.every((v) => v.block !== block.name));
    const put = (step: typeof implementation, versions: typeof saved) => {
      if (step?.kind !== 'run' || step.end?.kind !== 'finished') throw new Error('the step did not finish');
      const { at, time } = step.end;
      step.end.writes = versions.map((version) => ({ block: version.block, value: null, matters: true, chars: version.content.length }));
      for (const { block, number, content } of versions) {
        page.blocks.push({
          name: block,
          versions: [{
            number, at, time, by: { kind: 'run', run: step.run, cell: step.cell }, meaning: number,
            value: null, saidTo: null, chars: content.length, empty: false,
          }],
        });
      }
      return step.run;
    };
    const implemented = put(implementation, saved.slice(0, 2));
    const completed = put(completion, saved.slice(2));
    const items = structuredClone(fixtureItems());
    items.items = items.items.map((item) => (item.work.number === page.summary.number ? { ...item, work: page.summary } : item));
    const recorded: Source = {
      ...FIXTURES,
      loadItems: async () => items,
      loadRun: async (_work, run) => runPageOf(page, run),
      loadVersion: async (work, block, number) => {
        const version = saved.find((v) => v.block === block && v.number === number);
        return version ?? FIXTURES.loadVersion(work, block, number);
      },
    };
    const host = document.createElement('div');
    document.body.append(host);
    const root = createRoot(host);
    unmount = () => flushSync(() => root.unmount());
    const show = (run: number) => flushSync(() => root.render(
      <div className="page">
        <div className="view">
          <SourceContext.Provider value={recorded}>
            <WorkScreen key={run} page={page} run={run} onActed={() => undefined} />
          </SourceContext.Provider>
        </div>
      </div>,
    ));
    const read = async (versions: typeof saved) => {
      const handedIn = () => [...host.querySelectorAll('aside .cw-fold')].find(
        (section) => section.querySelector('.cw-fold-head')?.textContent?.trim() === STEP_WORDS.handedInTitle,
      );
      for (const { block, content } of versions) {
        const row = () => [...(handedIn()?.querySelectorAll('li.list-row') ?? [])]
          .find((li) => li.querySelector('.mono')?.textContent === block);
        const opener = () => row()
          ?.querySelector<HTMLButtonElement>('button');
        await expect.poll(opener).toBeDefined();
        flushSync(() => opener()?.click());
        await expect.poll(() => row()?.textContent ?? '', { timeout: 1500 }).toContain(content);
      }
    };
    show(implemented);
    const status = () => host.querySelectorAll('.cw-item > .status-line > .status-word')[1]?.textContent;
    await expect.poll(status).toContain('Completed without changes');
    await read(saved.slice(0, 2));
    show(completed);
    await read(saved.slice(2));
  });
});
