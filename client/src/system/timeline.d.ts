import type { Diffstat } from '../works-api';
import type { ChartData } from './series';

export type Changes = ReadonlyMap<number, Diffstat>;
export type Interval = [start: number, end: number];

export interface Timeline {
  machines(connect: () => EventSource): () => void;
  readonly current: Interval;
  readonly following: boolean;
  readonly dragging: boolean;
  updateChanges(changes: Changes): void;
  notice(message: string): void;
  update(next: ChartData, windowMs?: Interval): void;
  dispose(): void;
}

export function mountTimeline(
  host: HTMLElement,
  data: ChartData,
  request: (start: number, end: number) => void,
  openDetails: () => void,
  changes: Changes,
): Timeline;
