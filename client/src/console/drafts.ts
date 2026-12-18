import { createContext, useCallback, useContext, useSyncExternalStore } from 'react';

const REVISION_BASE = 'wf-agents.draft.revision.';
// Quoting the whole field key keeps keys with a shared prefix in separate groups.
const revisionPrefix = (key: string) => `${REVISION_BASE}${JSON.stringify(key)}.`;

// A marker of an emptied field is kept this long: a revision below it can only be another tab's write that was already in
// flight when the field was emptied, which reaches storage within milliseconds.
const EMPTY_KEPT_MS = 24 * 60 * 60 * 1000;

// A revision's value is `t` and the draft's text, or `a` and the time the field was emptied, in milliseconds: by the
// acceptance of its send or by the owner deleting its text.
const textValue = (text: string) => `t${text}`;
const emptyValue = (at: number) => `a${at}`;

/// The text a stored value holds, or null where the value is in no form this page writes.
function textOf(value: string): string | null {
  if (value.startsWith('t')) return value.slice(1);
  return /^a\d+$/.test(value) ? '' : null;
}

function emptiedAt(value: string): number | null {
  return /^a\d+$/.test(value) ? Number(value.slice(1)) : null;
}

function precedes(a: string, b: string) {
  // In one field the suffix has a fixed width, so length orders decimal generations of different widths.
  return a.length === b.length ? a < b : a.length < b.length;
}

function publishedRevisions(storage: Storage, prefix: string) {
  let latest: string | undefined;
  const records: string[] = [];
  for (const key of Reflect.ownKeys(storage)) {
    if (typeof key !== 'string' || !key.startsWith(prefix)) continue;
    records.push(key);
    if (latest === undefined || precedes(latest, key)) latest = key;
  }
  return { latest, records };
}

function retire(storage: Storage, records: string[]) {
  for (const record of records) {
    try {
      storage.removeItem(record);
    } catch { // default: the current revision is already safe, and another opening can retry the cleanup.
      continue;
    }
  }
}

/// Removes every field that was emptied longer ago than `EMPTY_KEPT_MS`, with its older revisions and
/// any plaintext an older page left under the field's key. Unsent drafts and recent markers stay.
function sweepEmptied(storage: Storage, now: number) {
  const fields = new Map<string, { latest: string; records: string[] }>();
  for (const name of Reflect.ownKeys(storage)) {
    if (typeof name !== 'string' || !name.startsWith(REVISION_BASE)) continue;
    const field = name.slice(REVISION_BASE.length, name.lastIndexOf('.', name.lastIndexOf('.') - 1));
    const group = fields.get(field);
    if (group === undefined) fields.set(field, { latest: name, records: [name] });
    else {
      group.records.push(name);
      if (precedes(group.latest, name)) group.latest = name;
    }
  }
  for (const [field, { latest, records }] of fields) {
    try {
      const value = storage.getItem(latest);
      const at = value === null ? null : emptiedAt(value);
      if (at === null || now - at <= EMPTY_KEPT_MS) continue;
      retire(storage, [JSON.parse(field) as string, ...records]);
    } catch { // default: a name that is not a field's, or storage that refuses, leaves its records for a later page.
      continue;
    }
  }
}

interface Revision {
  record: string;
  text: string;
  saved: boolean;
}

interface View {
  revision: Revision;
  waiting: boolean;
  refused: string | null;
}

interface Field {
  view: View;
  listeners: Set<() => void>;
  superseded: string[];
}

/// Reads the latest revision. An accepted revision has no text. Older pages wrote plain text under `key`.
export function storedDraft(storage: Storage, key: string): Revision & { superseded: string[] } {
  const prefix = revisionPrefix(key);
  for (;;) {
    const { latest, records } = publishedRevisions(storage, prefix);
    if (latest === undefined) {
      // default: no text under the legacy key means the field has no saved draft.
      return { record: key, text: storage.getItem(key) ?? '', saved: true, superseded: [] };
    }
    const value = storage.getItem(latest);
    // Another tab can retire this revision between the snapshot and the read.
    if (value !== null) {
      const text = textOf(value);
      // A value written by something else is not shown as a draft; the next edit replaces it.
      if (text === null) return { record: key, text: '', saved: false, superseded: [] };
      return { record: latest, text, saved: true, superseded: [key, ...records.filter((record) => record !== latest)] };
    }
  }
}

/// The drafts and sends in one page, shared by every mount of a field. Browser storage carries drafts to a new page.
export class Drafts {
  private readonly fields = new Map<string, Field>();
  private swept = false;

  constructor(private readonly page: Window | undefined = typeof window === 'undefined' ? undefined : window) {}

  private storage() {
    return (this.page === undefined ? globalThis : this.page).localStorage;
  }

  private field(key: string): Field {
    const found = this.fields.get(key);
    if (found !== undefined) return found;
    let stored: ReturnType<typeof storedDraft>;
    try {
      stored = storedDraft(this.storage(), key);
    } catch { // default: a browser that refuses storage lets the owner start typing in the page.
      stored = { record: key, text: '', saved: false, superseded: [] };
    }
    const { superseded, ...revision } = stored;
    const field = { view: { revision, waiting: false, refused: null }, listeners: new Set<() => void>(), superseded };
    this.fields.set(key, field);
    return field;
  }

  private release(key: string, field: Field) {
    if (field.listeners.size === 0 && !field.view.waiting && field.view.revision.saved) this.fields.delete(key);
  }

  private update(field: Field, view: View) {
    field.view = view;
    for (const notify of field.listeners) notify();
  }

  view(key: string): View {
    return this.field(key).view;
  }

  watch(key: string, notify: () => void): () => void {
    const field = this.field(key);
    field.listeners.add(notify);
    if (!this.swept) {
      this.swept = true;
      try {
        sweepEmptied(this.storage(), Date.now());
      } catch { // default: storage may no longer be available when the field mounts. A later page sweeps.
        // The field can still show the draft that was read.
      }
    }
    if (field.superseded.length > 0) {
      try {
        retire(this.storage(), field.superseded);
        field.superseded = [];
      } catch { // default: storage may no longer be available when the field mounts. Leave the records for a later opening.
        // The field can still show the draft that was read.
      }
    }
    return () => {
      field.listeners.delete(notify);
      this.release(key, field);
    };
  }

  type(key: string, text: string) {
    const field = this.field(key);
    // A refused write leaves the revision this page last saw as the stored one.
    let record = field.view.revision.record;
    let saved = false;
    try {
      const storage = this.storage();
      const prefix = revisionPrefix(key);
      const { latest, records } = publishedRevisions(storage, prefix);
      const generation = latest === undefined ? 1n : BigInt(latest.slice(prefix.length, latest.lastIndexOf('.'))) + 1n;
      const suffix = Array.from(crypto.getRandomValues(new Uint32Array(4)), (word) => word.toString(16).padStart(8, '0')).join('');
      const published = `${prefix}${generation}.${suffix}`;
      storage.setItem(published, text === '' ? emptyValue(Date.now()) : textValue(text));
      record = published;
      saved = true;
      // The snapshot holds only complete publications, all older than the revision just written.
      if (latest === undefined) records.push(key);
      retire(storage, records);
    } catch { // default: an edit the browser refuses stays in the page, and the earlier saved edit can still be read.
      // A failed publication leaves the earlier records alone.
    }
    this.update(field, { ...field.view, revision: { record, text, saved } });
  }

  private clear(key: string, record: string) {
    try {
      const storage = this.storage();
      if (record === key) storage.removeItem(record);
      else if (storage.getItem(record) !== null) {
        try {
          // Keep the revision's place so a lower revision cannot reappear, even if it is published later.
          storage.setItem(record, emptyValue(Date.now()));
        } catch { // default: storage that refuses a write can still delete, and the sent words must not come back.
          storage.removeItem(record);
        }
      }
      return true;
    } catch { // default: the engine accepted the send, and the field reports that browser storage could not be updated.
      return false;
    }
  }

  async send<T>(key: string, request: (words: string) => Promise<T>): Promise<{ answer: T; words: string } | null> {
    const field = this.field(key);
    const { revision, waiting } = field.view;
    const words = revision.text.trim();
    if (waiting || words === '') return null;
    this.update(field, { ...field.view, waiting: true, refused: null });
    try {
      const answer = await request(words);
      // A text the browser refused to save leaves the older revision this page saw, which also holds words already sent.
      const cleared = this.clear(key, revision.record);
      if (field.view.revision === revision) {
        this.update(field, { revision: { ...revision, text: '', saved: cleared }, waiting: false, refused: null });
      } else {
        this.update(field, { ...field.view, waiting: false });
      }
      return { answer, words };
    } catch (error) { // default: a refused request has no answer, and its error is shown beside the draft.
      this.update(field, { ...field.view, waiting: false, refused: error instanceof Error ? error.message : String(error) });
      return null;
    } finally {
      this.release(key, field);
    }
  }
}

const pageDrafts = new Drafts();
export const DraftScope = createContext(pageDrafts);

export function useDraft(key: string) {
  const drafts = useContext(DraftScope);
  const subscribe = useCallback((notify: () => void) => drafts.watch(key, notify), [drafts, key]);
  const read = useCallback(() => drafts.view(key), [drafts, key]);
  const { revision, waiting, refused } = useSyncExternalStore(subscribe, read);
  return {
    text: revision.text,
    saved: revision.saved,
    waiting,
    refused,
    type: (text: string) => drafts.type(key, text),
    send: <T,>(request: (words: string) => Promise<T>) => drafts.send(key, request),
  };
}

/// Discover the old fields even when their lines or cells have disappeared.
/// A field can still be plain text or only have revision records.
export function previousDrafts(prefix: string): string[] {
  const keys = new Set<string>();
  try {
    for (const name of Object.keys(localStorage)) {
      if (name.startsWith(prefix)) keys.add(name);
      else if (name.startsWith(REVISION_BASE + '"' + prefix)) {
        const field = name.slice(REVISION_BASE.length, name.lastIndexOf('.', name.lastIndexOf('.') - 1));
        try {
          const key: unknown = JSON.parse(field);
          if (typeof key === 'string' && key.startsWith(prefix)) keys.add(key);
        } catch { // default: a malformed name cannot identify a previous field. Leave it alone.
          continue;
        }
      }
    }
    return [...keys].filter((key) => storedDraft(localStorage, key).text !== '');
  } catch { // default: the in-page draft is still usable when the browser denies access to old fields.
    return [];
  }
}
