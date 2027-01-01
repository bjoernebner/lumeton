import { useState } from 'react';
import { isLocked } from './lock';

/**
 * Holds the value of a gesture until the engine publishes the new show. Returns the value to show and the
 * setter of the draft. While locked nothing is sent, so nothing would take a draft back, and it is not set.
 */
export function useValueDraft<V>(stored: V): [V, (draft: V) => void] {
  const storedKey = JSON.stringify(stored);
  const [draft, setDraft] = useState<V | null>(null);
  const [draftOver, setDraftOver] = useState(storedKey);
  if (draftOver !== storedKey) {
    setDraftOver(storedKey);
    setDraft(null);
  }
  const setUnlessLocked = (next: V) => {
    if (!isLocked()) setDraft(next);
  };
  return [draft ?? stored, setUnlessLocked];
}
