// The observations as the Observations view reads them, as `crates/web/src/observations.rs` gives them: the types here
// follow those, field for field. Every time is in milliseconds since the start of 1970.
//
// A page of newest-first observations and a page of tag names across all observations.

import { read } from './api';

/// What an agent came across beyond its work, as a return of its run said it and the run kept it as it finished, or
/// what an architect added, or what the engine added for a work that has no pause to say what happened to it:
/// its number, written On; what it says; its title and tags, where it has them; the project it is of and the project
/// that reported it (none where a run kept it for an item kept before items had projects); where a run kept it, none for
/// one an architect or the engine added; the work the engine added it for, none for one a run kept or an architect
/// added; when it was kept; the item that took it in; and whether it is handled, which is where an item whose work is
/// not cancelled took it in.
export interface Observation {
  number: number;
  text: string;
  title: string | null;
  tags: string[];
  project: string | null;
  reportedBy: string | null;
  round: Round | null;
  engineWork: number | null;
  kept: number;
  takenInBy: number | null;
  handled: boolean;
}

/// Where a run kept an observation: the work whose run's return carried it, the work's item with its title as it
/// stands, and the cell, the run and the round whose return carried it.
export interface Round {
  work: number;
  item: number;
  itemTitle: string;
  cell: string;
  run: number;
  round: number;
}

export interface ObservationsPage {
  observations: Observation[];
  kept: number;
  matching: number;
  next: number | null;
}

export interface ObservationSelection {
  tags: readonly string[];
  handled: boolean | null;
  from: number | null;
}

export interface ObservationTags {
  tags: { tag: string }[];
  next: string | null;
}

export const OBSERVATION_PAGE_SIZE = 50;
export const OBSERVATION_TAG_PAGE_SIZE = 24;

export function loadObservations({ tags, handled, from }: ObservationSelection): Promise<ObservationsPage> {
  const query = new URLSearchParams({ limit: String(OBSERVATION_PAGE_SIZE) });
  if (tags.length > 0) query.set('tags', tags.join(','));
  if (handled !== null) query.set('handled', String(handled));
  if (from !== null) query.set('from', String(from));
  return read<ObservationsPage>(`/api/v1/observations?${query}`);
}

export function loadObservationTags(after: string | null): Promise<ObservationTags> {
  const query = new URLSearchParams({ limit: String(OBSERVATION_TAG_PAGE_SIZE) });
  if (after !== null) query.set('after', after);
  return read<ObservationTags>(`/api/v1/observations/tags?${query}`);
}
