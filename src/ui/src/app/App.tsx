import { useEffect } from 'react';
import { RefusedTextContext } from '../hooks/refusedText';
import { HelpDialogs } from '../organisms/help/HelpDialogs';
import { UnsavedChangesDialog } from '../organisms/show-file/UnsavedChangesDialog';
import { TourStart } from '../organisms/tour/TourStart';
import { ConnectionPage } from '../pages/ConnectionPage';
import { EditorPage } from '../pages/EditorPage';
import { appendLog } from '../state/log';
import { connectToEngine } from '../state/connectToEngine';
import { ConnectedStoresContext, useConnectionStore } from '../state/connectedStores';
import { useClipboardShortcuts } from './useClipboardShortcuts';
import { useDeleteSelected } from './useDeleteSelected';
import { useDesktopMenu } from './useDesktopMenu';
import { useDesktopOpenedFiles } from './useDesktopOpenedFiles';
import { useDesktopRemoteAccess } from './useDesktopRemoteAccess';
import { useDesktopSession } from './useDesktopSession';
import { useFixtureCheck } from './useFixtureCheck';
import { useLeaveMissingType } from './useLeaveMissingType';
import { useEscapeDeselect } from './useEscapeDeselect';
import { useFirstStartTour } from './useFirstStartTour';
import { useKeyCommands } from './useKeyCommands';
import { useLockedDrags } from './useLockedDrags';
import { useMacRightClick } from './useMacRightClick';
import { useUndoShortcut } from './useUndoShortcut';

/** The Log also shows what the engine refuses. */
const logRefusedText = (line: string) => {
  appendLog('edit', line);
};

/** Without an engine there is no show to edit, so the connection page shows instead. */
export default function App() {
  useEffect(() => connectToEngine(), []);
  const stores = useConnectionStore((s) => s.stores);
  if (!stores) return <ConnectionPage />;
  return (
    <ConnectedStoresContext.Provider value={stores}>
      <RefusedTextContext.Provider value={logRefusedText}>
        <ConnectedApp />
      </RefusedTextContext.Provider>
    </ConnectedStoresContext.Provider>
  );
}

function ConnectedApp() {
  useEscapeDeselect();
  useFixtureCheck();
  useLeaveMissingType();
  useUndoShortcut();
  useKeyCommands();
  useClipboardShortcuts();
  useDeleteSelected();
  useDesktopMenu();
  useDesktopOpenedFiles();
  useDesktopSession();
  useDesktopRemoteAccess();
  useLockedDrags();
  useMacRightClick();
  useFirstStartTour();
  return (
    <>
      <EditorPage />
      <HelpDialogs />
      <TourStart />
      <UnsavedChangesDialog />
    </>
  );
}
