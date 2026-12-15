import type { ComponentProps } from 'react';

import { DRAFT_WORDS } from '../works/words';
import type { useDraft } from './drafts';

type Draft = ReturnType<typeof useDraft>;

function DraftStatus({ draft }: { draft: Draft }) {
  if (draft.saved) return null;
  return <span className="failed small" role="status">{DRAFT_WORDS.storageFailed}</span>;
}

export function DraftInput({ draft, ...props }: { draft: Draft } & Omit<ComponentProps<'input'>, 'type' | 'value' | 'defaultValue' | 'onChange'>) {
  return (
    <>
      <input {...props} type="text" value={draft.text} onChange={(e) => draft.type(e.target.value)} />
      <DraftStatus draft={draft} />
    </>
  );
}

export function DraftTextarea({ draft, ...props }: { draft: Draft } & Omit<ComponentProps<'textarea'>, 'value' | 'defaultValue' | 'onChange'>) {
  return (
    <>
      <textarea {...props} value={draft.text} onChange={(e) => draft.type(e.target.value)} />
      <DraftStatus draft={draft} />
    </>
  );
}
