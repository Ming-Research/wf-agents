// The Load part of the system's view: how the engine itself ran over the span, from what it measured of itself each
// minute. It sums up first, in numbers that stand alone: the requests the pages made and how they went, how long an
// answer took, the processor the engine used and how long its loop was busy; the routes asked of unfold under them. Each
// day of the span has a row, with the slots held and the works under way beside what the samples say, and says that no
// sample was kept where none was, never as nothing.

import { useState } from 'react';

import { PanelPart } from '../parts';
import {
  busiestWords,
  clock,
  failedCellWords,
  fullTime,
  LOAD_WORDS,
  loadFailuresWords,
  longestMillisWords,
  longestThingWords,
  moreDaysWords,
  SYSTEM_CHARTS,
  SYSTEM_SHARED_WORDS,
  SYSTEM_WORDS,
} from '../works/words';
import type { System } from './api';
import { dayCrowds, LOAD_DAYS_SHOWN, loopWords, meanWords, millis, percent, processorWords, slowestFirst, summed } from './load';
import { ShareBar, Tile, Tiles, ViewTable } from './parts';
import { takingTitle } from './waited';

export function LoadPart({ s }: { s: System }) {
  const [open, setOpen] = useState(false);
  const load = s.load;
  if (load === undefined) return null;
  const sum = summed(load.days);
  const routes = slowestFirst(load.routes);
  const longest = routes.reduce((top, r) => Math.max(top, r.maxMs), 0);
  const days = load.days.slice(0, LOAD_DAYS_SHOWN);
  return (
    <PanelPart label={SYSTEM_WORDS.partLoad}>
      {load.unreadable !== null && (
        <p className="small warn-text">
          {LOAD_WORDS.unreadable}: {load.unreadable}.
        </p>
      )}
      <Tiles>
        <Tile
          value={sum === null ? SYSTEM_SHARED_WORDS.notKept : sum.requests}
          more={sum === null ? undefined : loadFailuresWords(sum.failures, sum.aborted)}
          label={LOAD_WORDS.requests}
          title={LOAD_WORDS.requestsTitle}
        />
        <Tile
          value={sum === null ? SYSTEM_SHARED_WORDS.notKept : meanWords(sum.totalMs, sum.requests)}
          more={routes.length === 0 ? undefined : longestMillisWords(millis(longest))}
          label={LOAD_WORDS.answer}
          title={LOAD_WORDS.answerTitle}
        />
        <Tile
          value={sum === null ? SYSTEM_SHARED_WORDS.notKept : percent(sum.cpuMs, sum.spanMs)}
          more={sum === null ? undefined : busiestWords(`${Math.round(sum.busiestCpuMilli / 10)}%`)}
          label={LOAD_WORDS.processor}
          title={LOAD_WORDS.processorTitle}
        />
        <Tile
          value={sum === null ? SYSTEM_SHARED_WORDS.notKept : percent(sum.loopBusyMs, sum.spanMs)}
          more={sum === null ? undefined : longestThingWords(millis(sum.loopLongestMs))}
          label={LOAD_WORDS.loop}
          title={LOAD_WORDS.loopTitle}
        />
        <Tile
          value={routes.length}
          label={LOAD_WORDS.routes}
          title={LOAD_WORDS.routesTitle}
          open={open}
          onOpen={() => setOpen(!open)}
        />
      </Tiles>
      {open &&
        (routes.length === 0 ? (
          <p className="small muted">{LOAD_WORDS.noRoutes}</p>
        ) : (
          <ViewTable
            heads={[LOAD_WORDS.method, LOAD_WORDS.route, LOAD_WORDS.requests, LOAD_WORDS.failedHead, LOAD_WORDS.answer, LOAD_WORDS.longestHead]}
            numbers={[2, 3, 4, 5]}
            label={LOAD_WORDS.routesLabel}
          >
            {routes.map((r) => (
              <tr key={`${r.method} ${r.route}`}>
                <td className="mono">{r.method}</td>
                <td className="mono" title={r.route}>
                  {r.route}
                </td>
                <td className="num" title={LOAD_WORDS.requestsTitle}>
                  {r.requests}
                </td>
                <td className="num" title={LOAD_WORDS.failedTitle}>
                  {failedCellWords(r.failures, r.aborted)}
                </td>
                <td className="num" title={LOAD_WORDS.answerTitle}>
                  {meanWords(r.totalMs, r.requests)}
                </td>
                <td className="num" title={LOAD_WORDS.longestTitle}>
                  {r.requests === 0 ? LOAD_WORDS.none : millis(r.maxMs)}
                </td>
              </tr>
            ))}
          </ViewTable>
        ))}
      {days.length > 0 && (
        <>
          <h4 className="view-sub label">{LOAD_WORDS.daysHead}</h4>
          <ViewTable
            heads={[
              LOAD_WORDS.day,
              LOAD_WORDS.minutes,
              LOAD_WORDS.requests,
              LOAD_WORDS.failedHead,
              LOAD_WORDS.answer,
              LOAD_WORDS.processor,
              LOAD_WORDS.loop,
              SYSTEM_SHARED_WORDS.slotsTaken,
              SYSTEM_SHARED_WORDS.worksRunning,
            ]}
            numbers={[1, 2, 3, 4, 5, 6, 7, 8]}
          >
            {days.map((day) => {
              const r = day.recorded;
              const crowds = dayCrowds(day);
              return (
                <tr key={day.day}>
                  <td title={fullTime(day.day)}>{clock(day.day).slice(0, 5)}</td>
                  <td className="num" title={LOAD_WORDS.minutesTitle}>
                    {r === null ? SYSTEM_SHARED_WORDS.notKept : r.minutes}
                  </td>
                  <td className="num" title={r === null ? undefined : LOAD_WORDS.requestsTitle}>
                    {r === null ? '' : r.requests}
                  </td>
                  <td className="num" title={r === null ? undefined : LOAD_WORDS.failedTitle}>
                    {r === null ? '' : failedCellWords(r.failures, r.aborted)}
                  </td>
                  <td className="num" title={r === null ? undefined : LOAD_WORDS.answerTitle}>
                    {r === null ? '' : meanWords(r.totalMs, r.requests)}
                  </td>
                  <td className="num system-comparison" title={LOAD_WORDS.processorTitle}>
                    {r !== null && (
                      <>
                        <ShareBar value={Math.min(r.cpuMs, r.spanMs)} total={r.spanMs} title={SYSTEM_CHARTS.processorShare} />
                        {processorWords(r)}
                      </>
                    )}
                  </td>
                  <td className="num system-comparison" title={LOAD_WORDS.loopTitle}>
                    {r !== null && (
                      <>
                        <ShareBar value={Math.min(r.loopBusyMs, r.spanMs)} total={r.spanMs} title={SYSTEM_CHARTS.loopShare} />
                        {loopWords(r)}
                      </>
                    )}
                  </td>
                  <td className="num" title={takingTitle(day.occupancy)}>
                    {crowds.slots}
                  </td>
                  <td className="num" title={LOAD_WORDS.runningTitle}>
                    {crowds.running}
                  </td>
                </tr>
              );
            })}
          </ViewTable>
          {load.days.length > days.length && (
            <p className="small muted">
              {moreDaysWords(load.days.length - days.length)}
            </p>
          )}
        </>
      )}
      <p className="small muted">{LOAD_WORDS.partial}</p>
    </PanelPart>
  );
}
