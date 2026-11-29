import { describe, expect, it } from 'vitest';

import type { Region } from '../works-api';
import { replyIsNew, sectionIsNew } from './window';

describe('what the window draws as new to the owner', () => {
  const news: Region[] = [
    { kind: 'section', block: 'plan' },
    { kind: 'reply', block: 'research_words', at: 12 },
  ];

  it('is a section of the card the engine names among the areas new, by its block, and no other', () => {
    expect(sectionIsNew(news, 'plan')).toBe(true);
    expect(sectionIsNew(news, 'background')).toBe(false);
    // A reply in a block of the same name is no section.
    expect(sectionIsNew([{ kind: 'reply', block: 'plan', at: 3 }], 'plan')).toBe(false);
    expect(sectionIsNew([], 'plan')).toBe(false);
  });

  it('is a reply the engine names among the areas new, by its block and the place that wrote it, and no other', () => {
    expect(replyIsNew(news, { block: 'research_words', at: 12 })).toBe(true);
    // Another reply of the same block, written at another place, is not new.
    expect(replyIsNew(news, { block: 'research_words', at: 15 })).toBe(false);
    expect(replyIsNew(news, { block: 'implement_words', at: 12 })).toBe(false);
    // A section of the same name is no reply.
    expect(replyIsNew([{ kind: 'section', block: 'research_words' }], { block: 'research_words', at: 12 })).toBe(false);
  });
});
