// What the owner turned of an item's unread messages from its window, kept until the engine says it too: the hook the
// console's page and a work's page both read the items through, so that a card's count and the window's marks change at
// once, before the items are read again (`withUnread`).

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import type { Items, Region } from '../works-api';
import { type UnreadAsked, sameUnread, withUnread } from './items';

/// `feed` with what the owner turned in the windows over it, and the way to tell a window's turn: `ask(item, now)` says
/// the item's unread messages are now `now`, and `ask(item, null)` takes it back where the engine refused it.
export function useUnreadAsked(feed: Items | null): {
  data: Items | null;
  ask: (item: number, now: Region[] | null) => void;
} {
  const [asked, setAsked] = useState<ReadonlyMap<number, UnreadAsked>>(new Map());
  const latest = useRef(feed);
  useEffect(() => {
    latest.current = feed;
  });
  const ask = useCallback((item: number, now: Region[] | null) => {
    setAsked((was) => {
      const next = new Map(was);
      if (now === null) next.delete(item);
      // default: an item the feed does not hold had no unread messages when it was turned.
      else next.set(item, { base: latest.current?.items.find((i) => i.number === item)?.work.unreadMessages ?? [], now });
      return next;
    });
  }, []);
  const data = useMemo(() => (feed === null ? null : withUnread(feed, asked)), [feed, asked]);
  // An ask the engine has moved past, by saying anything else of the item, is let go.
  useEffect(() => {
    if (feed === null || asked.size === 0) return;
    const past = [...asked].filter(([n, a]) => {
      const i = feed.items.find((x) => x.number === n);
      return i === undefined || !sameUnread(i.work.unreadMessages, a.base);
    });
    if (past.length > 0) setAsked((was) => new Map([...was].filter(([n]) => !past.some(([m]) => m === n))));
  }, [feed, asked]);
  return { data, ask };
}
