import { useEffect } from 'react';
import { isMacRightClick } from '../lib/commandKey';

/**
 * Without this, opening the menu of a pad with Ctrl and a click would also launch it. The listener comes
 * after those on the window, which close an open menu.
 */
export function useMacRightClick() {
  useEffect(() => {
    const stop = (e: MouseEvent) => {
      if (isMacRightClick(e)) e.stopPropagation();
    };
    document.addEventListener('pointerdown', stop, { capture: true });
    document.addEventListener('click', stop, { capture: true });
    return () => {
      document.removeEventListener('pointerdown', stop, { capture: true });
      document.removeEventListener('click', stop, { capture: true });
    };
  }, []);
}
