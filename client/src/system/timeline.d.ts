import type { ChartData } from './series';

export type Interval = [start: number, end: number];

export interface Timeline {
  readonly current: Interval;
  readonly following: boolean;
  readonly dragging: boolean;
  notice(message: string): void;
  update(next: ChartData, windowMs?: Interval): void;
  dispose(): void;
}

export function mountTimeline(
  host: HTMLElement,
  data: ChartData,
  request: (start: number, end: number) => void,
  openDetails: () => void,
): Timeline;
