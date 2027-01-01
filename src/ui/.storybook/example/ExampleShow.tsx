import { useState, type ReactNode } from 'react';
import type { LiveMessage, ShowMessage } from '../../src/protocol/wireTypes';
import {
  ConnectedStoresContext,
  useConnectionStore,
  type ConnectedStores,
} from '../../src/state/connectedStores';
import { createEngineStore } from '../../src/state/engineStore';
import { createLiveStore } from '../../src/state/liveStore';
import { useLogStore } from '../../src/state/log';
import { useUiStore, type UiState } from '../../src/state/uiStore';
import { ENGINE_CATALOG } from '../engineCatalog';
import { LIBRARY_MESSAGE } from './library';
import { LIVE_MESSAGE } from './live';
import { SHOW_MESSAGE } from './show';

/** What a story changes in the example show. */
export interface ExampleState {
  /** What the engine publishes. */
  show?: (message: ShowMessage) => ShowMessage;
  /** The live message. */
  live?: Partial<LiveMessage>;
  /** Workspace, selection and open fields. */
  ui?: Partial<UiState>;
}

function openExampleShow({ show = (message) => message, live, ui }: ExampleState) {
  const stores: ConnectedStores = {
    engine: createEngineStore({
      catalog: ENGINE_CATALOG,
      library: LIBRARY_MESSAGE,
      show: show(SHOW_MESSAGE),
    }),
    live: createLiveStore({ ...LIVE_MESSAGE, ...live }),
  };
  useConnectionStore.setState({ stores });
  useLogStore.setState({ entries: [] });
  useUiStore.setState({ ...useUiStore.getInitialState(), ...ui });
  return stores;
}

/** The example show around an organism, which reads its stores as in the app. */
export function ExampleShow({ state, children }: { state: ExampleState; children: ReactNode }) {
  // Once per story, before the first component reads a store.
  const [stores] = useState(() => openExampleShow(state));
  return (
    <ConnectedStoresContext.Provider value={stores}>{children}</ConnectedStoresContext.Provider>
  );
}
