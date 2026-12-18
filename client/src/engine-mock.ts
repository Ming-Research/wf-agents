// MOCK. What the bar shows of the engine that the engine does not give or do yet: every project stopped, keeping
// waiting sessions warm, the architects answering for the owner, and how many slots the installation has. Each is kept
// in this browser only and changes nothing in the engine. When the engine has them, this file is replaced by what it gives, and the bar's part
// (Engine.tsx) reads that instead.

import { useCallback, useState } from 'react';

const KEY = 'wf-agents.mock.engine';

export interface MockEngine {
  /// No item is open in the running scope: the owner pressed Stop.
  stopped: boolean;
  /// Waiting sessions are kept warm.
  keepWarm: boolean;
  /// The architects answer the questions put to the owner.
  architectAnswers: boolean;
  /// The slots of the installation.
  slots: number;
}

const FIRST: MockEngine = { stopped: false, keepWarm: true, architectAnswers: false, slots: 2 };

function stored(): MockEngine {
  try {
    // default: a mock, made-up state kept in this browser only, that is not kept starts at its first state.
    const kept = JSON.parse(localStorage.getItem(KEY) ?? 'null') as Partial<MockEngine> | null;
    return { ...FIRST, ...kept };
  } catch { // default: a mock that cannot be read starts at its first state
    return FIRST;
  }
}

/// The mocked state, and the way to change a part of it.
export function useMockEngine(): [MockEngine, (change: Partial<MockEngine>) => void] {
  const [state, setState] = useState<MockEngine>(stored);
  const change = useCallback((part: Partial<MockEngine>) => {
    setState((was) => {
      const now = { ...was, ...part };
      try {
        localStorage.setItem(KEY, JSON.stringify(now));
      } catch { // default: a browser that refuses the setting keeps it only where it lets it be
        // Kept only where the browser lets it be.
      }
      return now;
    });
  }, []);
  return [state, change];
}
