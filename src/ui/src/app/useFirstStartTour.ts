import { useEffect } from 'react';
import { isDesktopApp } from '../lib/desktopApp';
import { engineState } from '../state/commands/context';
import { isLocked } from '../state/lock';
import { useUiStore } from '../state/uiStore';

/** A new connection to the engine mounts the app again, which is no new start. */
let looked = false;

/**
 * Offers the tour in the first window of the desktop app. Not over a show the app was opened with,
 * and not while the lock is on, which would keep the tour from making its show.
 */
export function useFirstStartTour() {
  useEffect(() => {
    if (looked) return;
    looked = true;
    const session = engineState()?.session;
    const furtherWindow = new URLSearchParams(window.location.search).has('workspace');
    if (!session || !isDesktopApp || furtherWindow || isLocked()) return;
    if (session.prefs.tourSeen || session.path !== null || session.dirty) return;
    useUiStore.getState().offerTour();
  }, []);
}
