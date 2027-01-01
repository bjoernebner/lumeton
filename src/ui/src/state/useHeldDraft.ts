import { useState } from 'react';
import { connectedStores, useEngineStore } from './connectedStores';

/**
 * The draft of a drag. On release `hold` keeps it until the engine publishes the show, because the place
 * before the drag would flash up in between. `hold` returns what drops the draft when the engine refuses.
 */
export function useHeldDraft<T>() {
  const [draft, set] = useState<T | null>(null);
  const publishCount = useEngineStore((s) => s.showPublishCount);
  const [heldAt, setHeldAt] = useState<number | null>(null);
  if (heldAt !== null && heldAt !== publishCount) {
    setHeldAt(null);
    set(null);
  }
  const setDraft = (next: T | null) => {
    setHeldAt(null);
    set(next);
  };
  const hold = (released: T) => {
    setHeldAt(connectedStores()?.engine.getState().showPublishCount ?? null);
    set(released);
    return () => setDraft(null);
  };
  /** A held draft follows the pointer no longer. */
  return { draft, held: heldAt !== null, setDraft, hold };
}
