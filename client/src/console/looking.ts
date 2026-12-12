// Whether the owner looks at the page now, as the item's window reads it: the tab is shown and the window is in front.
// The window counts how long the owner has looked at what is new in an item before it clears it (`LOOKED_MS`).

import { useEffect, useState } from 'react';

import { looking } from '../notify';

/// How long the owner looks at an item's window with something new in it, in milliseconds, before the page clears it.
export const LOOKED_MS = 3000;

/// Whether the tab is shown and in front, read again as the tab is shown or hidden and as the window gains or loses
/// focus.
export function useLooking(): boolean {
  const [now, setNow] = useState(looking);
  useEffect(() => {
    const update = () => setNow(looking());
    document.addEventListener('visibilitychange', update);
    window.addEventListener('focus', update);
    window.addEventListener('blur', update);
    update();
    return () => {
      document.removeEventListener('visibilitychange', update);
      window.removeEventListener('focus', update);
      window.removeEventListener('blur', update);
    };
  }, []);
  return now;
}
