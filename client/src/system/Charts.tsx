// Keep the selected window and the two cursors when the owner opens a report.
// The first page covers a day. Fill the comparison strip in a separate read.
// Extending the window reads only the missing pages, latest first.
import { useEffect, useRef, useState } from 'react';
import type { Diffstat } from '../works-api';
import { useChanges, useItems } from '../works/source';
import { SYSTEM_TIMELINE as words } from '../works/words';
import { SPAN_EVERY_MS, usePaced } from './paced';
import { seriesFor, type ChartPage, type ChartReader } from './series';
import { mountTimeline, type Changes, type Interval, type Timeline } from './timeline';

const day = 86_400_000;

export function Charts({
  read,
  active,
  hidden,
  openDetails,
}: {
  read: ChartReader;
  active: boolean;
  hidden: boolean;
  openDetails: () => void;
}) {
  // The bar and the console already share the engine's per-work Git summaries.
  // Their read may finish after the chart read. A failed or missing look is a gap.
  const { value } = useItems();
  const changes = useRef<Changes>(new Map());
  const [mounted, setMounted] = useState<Timeline | null>(null);
  useEffect(() => {
    if (!value) return;
    const seen = new Map<number, Diffstat>();
    for (const { work } of value.items) {
      if (work.changed && !work.lookFailed) seen.set(work.number, work.changed);
    }
    changes.current = seen;
    mounted?.updateChanges(seen);
  }, [value, mounted]);
  const host = useRef<HTMLDivElement>(null);
  const refresh = useRef<() => void>(() => {});
  const [failure, setFailure] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const paced = usePaced(() => refresh.current(), SPAN_EVERY_MS, active);
  // A builder can have new minutes even when no work changed. Share the same
  // pace and incremental page read as the other changes.
  useEffect(() => {
    if (!active || !mounted) return;
    const timer = window.setInterval(() => {
      if (mounted.following) paced.ask();
    }, SPAN_EVERY_MS);
    return () => window.clearInterval(timer);
  }, [active, mounted, paced]);
  useChanges(
    (change) => {
      if (change.items || change.works.length > 0) paced.ask();
    },
    () => paced.runNow(),
  );

  useEffect(() => {
    const element = host.current;
    if (!element) return;
    const container = element;
    let closed = false;
    let busy = false;
    let chart: Timeline | undefined;
    let pages: ChartPage[] = [];
    let asked: Interval | undefined;
    let retry: Interval | undefined;

    function extend(start: number, end: number) {
      asked = [start, end];
      void load();
    }

    // A second gesture may arrive during the read. Keep the data, apply the
    // newest selection, and leave a gesture back into the loaded area alone.
    async function load(renew = false) {
      if (busy || closed || (chart?.dragging && renew)) return;
      busy = true;
      setFailure(null);
      let target: Interval | undefined;
      try {
        const prev = pages[0];
        if (!prev || renew) {
          const page = await read(prev?.until);
          if (closed) return;
          if (!prev || page.from !== prev.until) pages = [page];
          else if (page.until > page.from) pages.unshift(page);
        }
        if (!chart) {
          chart = mountTimeline(container, seriesFor(pages), extend, openDetails, changes.current);
          setMounted(chart);
          setLoading(false);
        }
        const cut = pages[0].until;
        do {
          target = asked;
          asked = undefined;
          const position = chart.current;
          const [start, end] = target || position;
          const comparison = end - start <= day ? 7 * day : 28 * day;
          const earliest = Math.floor(pages[0].first / 60000) * 60000;
          const first = Math.min(earliest, cut - day);
          const want = Math.max(0, first, Math.min(start, end - comparison));
          if (target) chart.notice(words.loading);
          while (!closed && !asked) {
            const before = pages[pages.length - 1].from;
            if (before <= want) break;
            const page = await read(want, before);
            if (page.until !== before || page.from >= before) throw new Error(words.invalid);
            pages.push(page);
          }
          if (closed) return;
          if (asked) continue;
          const [left, right] = chart.current;
          if (left !== position[0] || right !== position[1]) target = undefined;
          // Keep a week near the live edge and all pages that the current view needs.
          const keep = Math.min(want, left, cut - 7 * day);
          while (pages.length > 1 && pages[pages.length - 1].until <= keep) pages.pop();
          if (!chart.dragging || target) chart.update(seriesFor(pages), target);
          retry = undefined;
        } while (asked);
      } catch (error) { // default: report the read failure and keep the last complete charts.
        if (!closed) {
          retry = target;
          setFailure(String(error));
          setLoading(false);
        }
      } finally {
        busy = false;
        if (!closed) chart?.notice('');
      }
    }
    refresh.current = () => {
      if (retry) asked = retry;
      void load(!retry);
    };
    void load();
    return () => {
      closed = true;
      setMounted(null);
      chart?.dispose();
    };
  }, [read, openDetails]);

  return (
    <>
      {!hidden && loading && (
        <p className="message" role="status">
          {words.loading}
        </p>
      )}
      {!hidden && failure !== null && (
        <div role="alert" className="view-line">
          <span>
            {words.error} · {failure}
          </span>
          <button title={words.retry} onClick={() => refresh.current()}>
            {words.retry}
          </button>
          <button title={words.details} onClick={openDetails}>
            {words.details}
          </button>
        </div>
      )}
      <div hidden={hidden} ref={host} />
    </>
  );
}
