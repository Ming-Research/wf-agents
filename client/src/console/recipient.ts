// An item has one active draft, sent to the recipient chosen among its buttons. A
// fresh draft goes to the architect, who can take a message on every item. Retain
// the original storage key of a recovered draft so accepting it clears only that
// revision. A different old draft stays available in the same composer until its
// own send.
import { useLayoutEffect, useState } from 'react';

import type { Recipient, WorkPage } from '../works-api';
import { TALK_WORDS } from '../works/words';
import { previousDrafts, useDraft } from './drafts';

export const draftKey = (work: number, block: string) => `wf-agents.console-message.${work}.${block}`;
const talkKey = (item: number) => `wf-agents.console-talk.${item}`;
type OldBox = { to: 'item' } | { to: 'agents' } | { to: 'words'; block: string } | { to: 'talk' };
type Address = { key: string; role: string; blocked?: string };

function savedAddress(text: string, item: number, prefix: string): Address | null {
  if (text === '') return null;
  try {
    const address = JSON.parse(text) as Partial<Address> | null;
    if (typeof address?.key === 'string' && (address.key === talkKey(item) || address.key.startsWith(prefix))
      && typeof address.role === 'string' && (address.blocked === undefined || typeof address.blocked === 'string')) {
      return { key: address.key, role: address.role, blocked: address.blocked };
    }
  } catch { // default: a damaged address identifies no safe destination. Require a new choice.
    return { key: talkKey(item), role: '', blocked: TALK_WORDS.choose };
  }
  return { key: talkKey(item), role: '', blocked: TALK_WORDS.choose };
}

/// The item draft's recipient among `offered`, the roles the owner may write to, each with why it cannot take a message
/// now where it cannot.
export function useRecipient(item: number, work: number, page: WorkPage | null, offered: Recipient[] | undefined, held?: OldBox) {
  // A quote held for a box the window no longer draws; one held for the item's draft is no old one.
  const old = held?.to === 'item' ? undefined : held;
  const prefix = draftKey(work, '');
  const [previous] = useState(() => [...previousDrafts(prefix), ...previousDrafts(talkKey(item)).filter((k) => k === talkKey(item))]);
  const address = useDraft(`wf-agents.console-recipient.${item}`);
  const saved = savedAddress(address.text, item, prefix);
  const roleOf = (key: string) => {
    if (key === talkKey(item)) return 'architect';
    const block = key.slice(prefix.length);
    if (block.endsWith('_spoken_to')) return block.slice(0, -'_spoken_to'.length);
    // default: an old block without a known line must remain unavailable by its original name.
    return page?.outline.cells.find((cell) => cell.words?.block === block)?.line ?? block;
  };
  const legacy = old?.to === 'words' ? prefix + old.block
    : old?.to === 'talk' ? talkKey(item) : previous.find((key) => key.startsWith(prefix));
  // default: a fresh draft uses the item's original talk key.
  const key = saved?.key ?? legacy ?? previous[0] ?? talkKey(item);
  // The recipient an old draft was written for, where one says it.
  const kept = legacy || (!old && previous.length > 0) ? roleOf(key) : undefined;
  // default: a fresh draft goes to the architect; an ambiguous old quote waits for the owner's choice.
  const role = saved?.role ?? kept ?? (old ? '' : 'architect');
  const roles = offered?.filter((r) => r.refused === null).map((r) => r.role);
  const enabled = roles?.includes(role) === true;
  const missing = roles !== undefined && role !== '' && !enabled;
  // A role no longer offered has no reason of its own, and is said as unavailable.
  const reason = offered?.find((r) => r.role === role)?.refused;
  // default: an address saved with no reason is blocked only where its role cannot receive now.
  const blocked = saved?.blocked ?? (missing ? TALK_WORDS.gone(role, reason) : undefined);
  const save = (value: Address) => address.type(JSON.stringify(value));
  useLayoutEffect(() => {
    if (roles === undefined || page === null) return;
    if ((saved === null && (kept !== undefined || old)) || (missing && !saved?.blocked)) save({ key, role, blocked });
  });
  const field = useDraft(key);
  const draft = { ...field, saved: field.saved && address.saved };
  const [used, setUsed] = useState<string[]>([]);
  return {
    draft,
    /// The recipient chosen, or '' where none is: a recipient that went or refused leaves none until the owner chooses.
    chosen: blocked === undefined ? role : '',
    blocked,
    ready: enabled && !blocked,
    /// Makes `next` the recipient chosen, clearing why the last one could not receive; written only where it changes.
    choose: (next: string) => {
      if (saved === null || next !== role || blocked !== undefined) save({ key, role: next });
    },
    refused: (why: string) => save({ key, role, blocked: TALK_WORDS.refused(role, why) }),
    accepted: () => setUsed((was) => [...was, key]),
    others: previous.filter((k) => k !== key && !used.includes(k)).map((other) => ({
      label: roleOf(other), key: other, open: () => save({ key: other, role: roleOf(other) }),
    })),
  };
}
