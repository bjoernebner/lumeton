import { useEffect } from 'react';
import { useEngineStore } from '../state/connectedStores';

/** Reports remote access and its code to the desktop shell, for the menu `File › Remote Access`. */
export function useDesktopRemoteAccess() {
  const remoteCode = useEngineStore((s) => s.session.remoteCode);
  useEffect(() => {
    window.lumetonDesktop?.setRemoteCode(remoteCode);
  }, [remoteCode]);
}
