import type { StoreApi } from 'zustand';
import { pickFields } from '../lib/pickFields';
import type { PatchMode, SelectingWorkspace, Workspace } from './uiLayout';
import type { UiState } from './uiStore';
import { NO_KEYS } from './uiSlices/curvesSlice';
import { openGroupChange } from './uiSlices/stageSlice';

/** What all windows of the desktop app share. Tab, view, folds and scroll belong to each window. */
const SHARED_FIELDS = [
  'selections',
  'openGroupId',
  'openEffectId',
  'openLibraryEffectId',
  'openFixtureTypeId',
  'openLibraryFixtureTypeId',
  'openLibraryStageId',
  'liveInstance',
  'revealedClipId',
] as const satisfies readonly (keyof UiState)[];
type SharedSelection = Pick<UiState, (typeof SHARED_FIELDS)[number]>;

interface WindowPlace {
  workspace: Workspace;
  patchMode: PatchMode;
}

/**
 * A window sends each new selection to the others and asks for the current one when it opens. It also tells
 * them its place, so they know what is visible where.
 */
type WindowMessage =
  | { kind: 'selection'; shared: SharedSelection }
  | { kind: 'ask' }
  | { kind: 'answer'; shared: SharedSelection }
  | { kind: 'place'; windowId: string; place: WindowPlace }
  | { kind: 'gone'; windowId: string };

/** By a window id of this session. */
const otherWindowPlaces = new Map<string, WindowPlace>();

export function shownInAnotherWindow(workspace: Workspace, patchMode?: PatchMode): boolean {
  return [...otherWindowPlaces.values()].some(
    (place) =>
      place.workspace === workspace && (patchMode === undefined || place.patchMode === patchMode),
  );
}

export function landing(workspace: SelectingWorkspace, patchMode?: PatchMode): Partial<UiState> {
  if (shownInAnotherWindow(workspace, patchMode)) return {};
  return patchMode ? { workspace, patchMode } : { workspace };
}

/**
 * Shares the selection between the windows of the desktop app. A received selection is not sent on. Browsers
 * with remote access share nothing.
 */
export function shareSelectionAcrossWindows(
  store: Pick<StoreApi<UiState>, 'getState' | 'setState' | 'subscribe'>,
) {
  const channel = new BroadcastChannel('lumeton.selection');
  const windowId = crypto.randomUUID();
  let takingOver = false;
  // A new window takes the first answer, unless it already has a selection.
  let waitingForAnswer = true;
  const send = (message: WindowMessage) => channel.postMessage(message);
  const sendPlace = ({ workspace, patchMode }: UiState) =>
    send({ kind: 'place', windowId, place: { workspace, patchMode } });

  const takeOver = (shared: SharedSelection) => {
    waitingForAnswer = false;
    takingOver = true;
    store.setState((s) => ({
      ...shared,
      ...openGroupChange(s, shared.openGroupId),
      ...NO_KEYS,
    }));
    takingOver = false;
  };

  channel.onmessage = ({ data }: MessageEvent<WindowMessage>) => {
    switch (data.kind) {
      case 'ask':
        send({ kind: 'answer', shared: pickFields(store.getState(), SHARED_FIELDS) });
        sendPlace(store.getState());
        return;
      case 'place':
        otherWindowPlaces.set(data.windowId, data.place);
        return;
      case 'gone':
        otherWindowPlaces.delete(data.windowId);
        return;
      case 'answer':
        if (waitingForAnswer) takeOver(data.shared);
        return;
      case 'selection':
        takeOver(data.shared);
    }
  };

  store.subscribe((state, before) => {
    if (state.workspace !== before.workspace || state.patchMode !== before.patchMode)
      sendPlace(state);
    if (takingOver || SHARED_FIELDS.every((field) => state[field] === before[field])) return;
    waitingForAnswer = false;
    send({ kind: 'selection', shared: pickFields(state, SHARED_FIELDS) });
  });
  window.addEventListener('pagehide', () => send({ kind: 'gone', windowId }));
  send({ kind: 'ask' });
  sendPlace(store.getState());
}
