import { useEffect } from 'react';
import { INSTANCE_MIME } from '../lib/dragTypes';
import { lockStopsDrag } from '../state/lock';

/**
 * While the lock is on, no drag starts that would end in an edit. A drag into the FX Chain is allowed. The
 * listener runs after the source has set its data.
 */
export function useLockedDrags() {
  useEffect(() => {
    const stop = (e: DragEvent) => {
      if (e.dataTransfer?.types.includes(INSTANCE_MIME)) return;
      if (lockStopsDrag()) e.preventDefault();
    };
    window.addEventListener('dragstart', stop);
    return () => window.removeEventListener('dragstart', stop);
  }, []);
}
