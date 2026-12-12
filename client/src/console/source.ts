// Where the console reads the items and the works, and sends what the owner does: the interface (`works-api.ts`), or,
// when the page's address has `?fixtures`, the made-up items of `fixtures.ts`, so that the console can be looked at
// with no server behind it. The items of the interface are read from the feed the bar and the list of works read them
// from, once for the whole page (works/source.ts).

import { type Heard, listenShared } from '../changes';
import { projectsAsked, usesFixtures } from '../mock-data';
import {
  type Act,
  type NewTalkMessage,
  type TalkAdded,
  type TalkAsked,
  type TalkPage,
  type VersionPage,
  type WorkPage,
  act,
  loadProjects,
  loadTalk,
  loadVersion,
  loadWork,
  sayInTalk,
} from '../works-api';
import { INTERFACE, type ItemsFeed } from '../works/source';
import { fixtureSource } from './fixtures';

export type { Heard };

export interface Source {
  /// What the items are read from: every part of the page that reads them from one feed shares one read of them
  /// (works/source.ts, `useItemsOf`).
  items: ItemsFeed;
  loadWork: (work: number) => Promise<WorkPage>;
  /// The content of a version of a block of a work, by its number among the block's versions.
  loadVersion: (work: number, block: string, number: number) => Promise<VersionPage>;
  /// `keepalive` lets the request finish after the page is gone.
  act: (work: number, what: Act, keepalive?: boolean) => Promise<unknown>;
  /// A page of the item's talk between the owner and the architect; and what is said in it, which answers with the
  /// number it was given there.
  loadTalk: (item: number, asked?: TalkAsked) => Promise<TalkPage>;
  sayInTalk: (item: number, said: NewTalkMessage) => Promise<TalkAdded | null>;
  /// Calls `on` each time something happened; gives what stops it.
  changes: (on: (heard: Heard) => void) => () => void;
  /// The projects the installation names, those with no item yet among them; none read where it is not given.
  projects?: () => Promise<string[]>;
}

/// The interface: `GET /api/v1/changes` says, as server-sent events, each time something happened, on the stream the
/// whole page shares (`changes.ts`); the items are read from the interface as the bar and the list of works read them.
export const interfaceSource: Source = {
  items: INTERFACE,
  loadWork,
  loadVersion,
  act,
  loadTalk,
  sayInTalk,
  changes: listenShared,
  projects: () => loadProjects().then((p) => p.names),
};

/// The source the page's address asks for: with `?fixtures`, the made-up items, of as many projects as `projects=`
/// asks, and with `states` as well, the made-up project of every state a work can stand in.
export function pageSource(): Source {
  const search = window.location.search;
  const states = new URLSearchParams(search).has('states');
  // default: `projects=` not asked in the address is one made-up project, as the comment says, and only for the made-up
  // source.
  return usesFixtures(search) ? fixtureSource(Date.now(), projectsAsked(search) ?? 1, states) : interfaceSource;
}

/// Reads of one kind of thing, of which an answer is taken only when it is newer than the one shown: an answer to a read
/// begun before the read whose answer is shown is dropped, so that an older answer arriving late never replaces a newer
/// one. A failure counts as an answer.
export function inOrder() {
  let begun = 0;
  let shown = 0;
  return <T>(read: Promise<T>, then: (value: T) => void, failed: (why: string) => void) => {
    begun += 1;
    const n = begun;
    // default: a failure counts as an answer and is told by `failed`, as the comment above says.
    read.then(
      (value) => {
        if (n <= shown) return;
        shown = n;
        then(value);
      },
      (e: unknown) => {
        if (n <= shown) return;
        shown = n;
        failed(e instanceof Error ? e.message : String(e));
      },
    );
  };
}
