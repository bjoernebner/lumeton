import { useEffect } from 'react';
import { useEngineStore, useLiveStore } from '../state/connectedStores';
import { useUiStore } from '../state/uiStore';

/**
 * Reports the session to the desktop shell: the show file for a restart, unsaved changes and the lock for
 * closing, and whether the computer must stay awake, which is while the show plays or an output has a
 * universe.
 */
export function useDesktopSession() {
  const path = useEngineStore((s) => s.session.path);
  const dirty = useEngineStore((s) => s.session.dirty);
  const locked = useUiStore((s) => s.locked);
  const outputOn = useEngineStore((s) => s.session.prefs.dmxOutputs.length > 0);
  const playing = useLiveStore((s) => s.playing);
  const awake = playing || outputOn;
  useEffect(() => {
    window.lumetonDesktop?.setShowPath(path);
  }, [path]);
  useEffect(() => {
    window.lumetonDesktop?.setShowUnsaved(dirty);
  }, [dirty]);
  useEffect(() => {
    window.lumetonDesktop?.setLocked(locked);
  }, [locked]);
  useEffect(() => {
    window.lumetonDesktop?.setKeepAwake(awake);
  }, [awake]);
}
