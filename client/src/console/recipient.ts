// An item has one active draft, sent to the recipient whose Send button the owner
// presses. The recipient chosen last, by a press, Discuss or Reply, is kept so
// that Enter sends to it. Retain the original storage key of a recovered draft so
// accepting it clears only that revision. A different old draft stays available
// in the same composer until its own send.
import { useLayoutEffect, useState } from 'react';

import type { WorkPage } from '../works-api';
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
  } catch { // default: a damaged address identifies no safe destination. Wait for a press.
    return { key: talkKey(item), role: '', blocked: TALK_WORDS.unaddressed };
  }
  return { key: talkKey(item), role: '', blocked: TALK_WORDS.unaddressed };
}

export function useRecipient(item: number, work: number, page: WorkPage | null, roles: string[] | undefined, old?: OldBox) {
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
  // default: without a previous destination none is chosen, including for an ambiguous old quote.
  const role = saved?.role ?? (legacy || (!old && previous.length > 0) ? roleOf(key) : '');
  const enabled = roles?.includes(role) === true;
  const missing = roles !== undefined && role !== '' && !enabled;
  const reason = page?.speaking?.find((s) => s.to.kind === 'line' && s.to.line === role)?.refused;
  // default: an address saved with no reason is blocked only where its role cannot receive now.
  const blocked = saved?.blocked ?? (missing ? TALK_WORDS.gone(role, reason) : undefined);
  // Enter sends to the recipient chosen last where it can receive, else to the only recipient. A recipient that went
  // or refused stops it until a press, so that words meant for one line never go to another unasked.
  const target = blocked !== undefined ? undefined : enabled ? role : roles?.length === 1 ? roles[0] : undefined;
  const save = (value: Address) => address.type(JSON.stringify(value));
  useLayoutEffect(() => {
    if (roles === undefined || page === null) return;
    if ((saved === null && (role || old)) || (missing && !saved?.blocked)) save({ key, role, blocked });
  });
  const field = useDraft(key);
  const draft = {
    ...field,
    saved: field.saved && address.saved,
    type: (text: string) => {
      // Record an explicit empty selection before saving text. Otherwise an
      // unaddressed draft would look like an old draft for the architect.
      if (saved === null) save({ key, role, blocked });
      field.type(text);
    },
  };
  const [used, setUsed] = useState<string[]>([]);
  return {
    draft,
    target,
    blocked,
    /// Makes `next` the recipient chosen, clearing why the last one could not receive; written only where it changes.
    choose: (next: string) => {
      if (saved === null || next !== role || blocked !== undefined) save({ key, role: next });
    },
    refused: (to: string, why: string) => save({ key, role: to, blocked: TALK_WORDS.refused(to, why) }),
    accepted: () => setUsed((was) => [...was, key]),
    others: previous.filter((k) => k !== key && !used.includes(k)).map((other) => ({
      label: roleOf(other), key: other, open: () => save({ key: other, role: roleOf(other) }),
    })),
  };
}
