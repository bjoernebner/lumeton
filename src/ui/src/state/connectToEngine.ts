import {
  EngineConnection,
  type AudioMessage,
  type LibraryMessage,
} from '../protocol/engineConnection';
import { HOST_PORT, HOST_WS_URL } from '../protocol/hostAddress';
import { askRemoteAccess, sendRemoteCode } from '../protocol/remoteAccess';
import type { Catalog, LiveMessage, ShowMessage } from '../protocol/wireTypes';
import { programControlLogLine } from '../lib/midiInput';
import { outsideTempoLogLine } from '../lib/outsideTempo';
import { activeStage } from '../show/showLookup';
import { useConnectionStore, type ConnectedStores } from './connectedStores';
import { sendOn, stopSendingOn } from './connection';
import {
  applyAudio,
  applyLibrary,
  applyLibraryEffect,
  applyLibraryFixtureType,
  applyLibraryStage,
  applyShow,
  createEngineStore,
} from './engineStore';
import { opensLibraryEffect } from './libraryEffectOpening';
import { applyLive, createLiveStore } from './liveStore';
import { appendCommonLog, appendLog } from './log';
import { logLiveChanges, logNewLibraryErrors, logNewMissingAudio } from './logEngineChanges';
import { useUiStore } from './uiStore';

/** False in the desktop app and for the page of the development server. */
const servedByHost = window.location.protocol === 'http:' && window.location.port === HOST_PORT;

/** The host that served the page to a browser, else the one on this computer. */
const ENGINE_URL = servedByHost ? `ws://${window.location.host}` : HOST_WS_URL;

const RECONNECT_DELAY_MS = 1000;

/**
 * Connects the page to the engine, feeds the stores and returns a function to disconnect. After a lost
 * connection it tries again every second, and the editor comes back where it was, because the view is in the
 * UI store. Where the host needs the code, it rests until the user has typed it.
 */
export function connectToEngine(): () => void {
  let opened: EngineConnection | null = null;
  let retry: number | undefined;
  let ended = false;
  const openLater = () => {
    retry = window.setTimeout(() => void open(), RECONNECT_DELAY_MS);
  };
  const open = async () => {
    if (ended) return;
    // Every attempt asks first, because a new code also locks out a browser that was in before.
    const access = servedByHost ? await askRemoteAccess() : 'allowed';
    if (ended) return;
    if (access === 'allowed') {
      opened = openConnection(openLater);
    } else if (access === 'codeNeeded') {
      useConnectionStore.setState({ enterCode, attemptFailed: false });
    } else {
      useConnectionStore.setState({ attemptFailed: true });
      openLater();
    }
  };
  const enterCode = async (code: string) => {
    const answer = await sendRemoteCode(code);
    if (!ended && (answer === 'right' || answer === 'unreachable')) {
      useConnectionStore.setState({ enterCode: null });
      void open();
    }
    return answer;
  };
  void engineListens().then(open);
  return () => {
    ended = true;
    window.clearTimeout(retry);
    if (!opened) return;
    opened.close();
    stopSendingOn(opened);
  };
}

/** Until then an attempt would fail and cost the wait for the next one. Only the desktop shell starts an engine. */
function engineListens(): Promise<void> {
  const shell = window.lumetonDesktop;
  if (!shell) return Promise.resolve();
  return new Promise((resolve) => {
    const unsubscribe = shell.onStartLine((startLine) => {
      useConnectionStore.setState({ startLine });
      if (startLine !== null) return;
      unsubscribe();
      resolve();
    });
  });
}

/** `onLost` is called when the connection has closed or failed. */
function openConnection(onLost: () => void): EngineConnection {
  useConnectionStore.setState({ stores: null });
  const greeting: {
    catalog?: Catalog;
    library?: LibraryMessage;
    show?: ShowMessage;
    audio?: AudioMessage;
  } = {};
  let stores: ConnectedStores | null = null;
  let arrivedBefore: LiveMessage | null = null;
  // The lock state in the last live message. Any client and a MIDI controller can switch it, and all of them
  // follow.
  let lockedBefore = false;

  // The engine sends catalog, library and show first; the editor opens with the first live message.
  const openWith = (live: LiveMessage) => {
    const { catalog, library, show, audio } = greeting;
    if (!catalog || !library || !show) return;
    const engine = createEngineStore({ catalog, library, show });
    if (audio) applyAudio(engine, audio);
    stores = { engine, live: createLiveStore(live) };
    lockedBefore = live.locked;
    useUiStore.getState().setLocked(live.locked);
    useConnectionStore.setState({ stores, attemptFailed: false });
    logNewLibraryErrors(null, library);
    logNewMissingAudio([], show);
    logLiveChanges(null, live, show.session.prefs);
  };

  const opened = new EngineConnection(ENGINE_URL, {
    onCatalog: (catalog) => {
      greeting.catalog = catalog;
    },
    onLibrary: (listing) => {
      if (!stores) {
        greeting.library = listing;
        return;
      }
      const { libraryFileErrors, libraryBrokenFiles } = stores.engine.getState();
      logNewLibraryErrors(
        { fileErrors: libraryFileErrors, brokenFiles: libraryBrokenFiles },
        listing,
      );
      applyLibrary(stores.engine, listing);
      useUiStore.getState().followMovedLibraryEntries(listing.moved);
    },
    onLibraryEffect: (message) => {
      if (!stores) return;
      applyLibraryEffect(stores.engine, message);
      if (opensLibraryEffect(message.effect.id)) {
        useUiStore.getState().openLibraryEffect(message.effect.id);
      }
    },
    onLibraryFixtureType: (message) => {
      if (!stores) return;
      applyLibraryFixtureType(stores.engine, message);
      useUiStore.getState().openLibraryFixtureType(message.fixtureType.id);
    },
    onLibraryStage: (message) => {
      if (!stores) return;
      applyLibraryStage(stores.engine, message);
      useUiStore.getState().openLibraryStage(message.stage.id);
    },
    onShow: (publish) => {
      if (!stores) {
        greeting.show = publish;
        return;
      }
      logNewMissingAudio(stores.engine.getState().programsWithoutAudioFile, publish);
      applyShow(stores.engine, publish);
      useUiStore.getState().keepGrabbedOn(activeStage(publish.show, publish.session));
    },
    onAudio: (audio) => {
      if (stores) applyAudio(stores.engine, audio);
      else greeting.audio = audio;
    },
    onLiveArrived: (live) => {
      if (stores) {
        logLiveChanges(arrivedBefore, live, stores.engine.getState().session.prefs);
      } else {
        openWith(live);
      }
      arrivedBefore = live;
    },
    onLive: (live) => {
      if (!stores) return;
      if (live.locked !== lockedBefore) useUiStore.getState().setLocked(live.locked);
      lockedBefore = live.locked;
      applyLive(stores.live, live);
    },
    onProgramControl: (event) => {
      const programs = stores?.engine.getState().show.programs ?? [];
      const line = programControlLogLine(event, (programId) => {
        const index = programs.findIndex((program) => program.id === programId);
        const program = programs[index];
        return program ? { number: index + 1, name: program.name } : null;
      });
      appendCommonLog('midi', line.message, line.kind);
    },
    onOutsideTempo: (event) => {
      // A source only leads after the greeting.
      if (!stores) return;
      const line = outsideTempoLogLine(event, stores.engine.getState().catalog.program);
      const area = event.source.kind === 'link' ? 'link' : 'midi';
      appendCommonLog(area, line.message, line.kind);
    },
    onAckLog: (line) => appendLog('engine', line, 'hint'),
    onRejected: (error) => appendLog('engine', error),
    onEngineError: ({ message, toEveryone }) => {
      if (toEveryone) appendCommonLog('engine', message);
      else appendLog('engine', message);
    },
    onWireError: (message) => appendLog('protocol', message),
    onClose: () => {
      stopSendingOn(opened);
      // If the editor never opened, the attempt has failed.
      useConnectionStore.setState({ stores: null, attemptFailed: stores === null });
      onLost();
    },
  });
  sendOn(opened);
  return opened;
}
