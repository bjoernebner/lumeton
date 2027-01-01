import {
  activeProgram as activeProgramOf,
  activeStage as activeStageOf,
  stageOfFixtureType,
} from '../../show/showLookup';
import { tempoMapOf, type TempoMap } from '../../show/tempoMap';
import { sendCommand, sendConsole, streamGesturePut } from '../connection';
import { connectedStores } from '../connectedStores';
import {
  releaseControlDrafts,
  setControlDraft,
  setMixerDraft,
  type EngineState,
} from '../engineStore';
import {
  copyWithControlDrafts,
  type ControlTarget,
  type ControlValue,
  type MixerTarget,
} from '../../show/liveControls';
import type {
  Ack,
  ConsoleMessage,
  Effect,
  FixtureType,
  Show,
  Program,
  Stage,
  Track,
} from '../../protocol/wireTypes';
import { isLocked } from '../lock';
import { useUiStore } from '../uiStore';

/** Helpers for all commands: read the show, edit a document, stream a gesture. */

/** Undefined while not connected. */
export function engineState(): EngineState | undefined {
  return connectedStores()?.engine.getState();
}

export function show(): Show | undefined {
  return engineState()?.show;
}

export function activeProgram(): Program | undefined {
  const state = engineState();
  return state && activeProgramOf(state.show, state.session);
}

export function activeStage(): Stage | undefined {
  const state = engineState();
  return state && activeStageOf(state.show, state.session);
}

/** Edits a copy of the active stage and sends the whole stage. */
export function withActiveStage(edit: (stage: Stage) => void) {
  editDocument(activeStage(), edit, (stage) => sendCommand('stage.put', stage));
}

/** Undefined when the document is gone. */
function editedCopy<T>(stored: T | undefined, edit: (copy: T) => void): T | undefined {
  if (stored === undefined) return undefined;
  const copy = structuredClone(stored);
  edit(copy);
  return copy;
}

export function activeTempoMap(): TempoMap | undefined {
  const state = engineState();
  const program = activeProgram();
  return state && program && tempoMapOf(state.tempoMaps, program);
}

export function activeTrack(trackId: string): Track | undefined {
  return activeProgram()?.tracks.find((track) => track.id === trackId);
}

export function startInlineRename(id: string) {
  useUiStore.getState().startInlineRename(id);
}

export function commitProgram(program: Program, onAck?: (ack: Ack) => void) {
  sendCommand('program.put', program, onAck);
}

export function commitEffect(effect: Effect, onAck?: (ack: Ack) => void) {
  sendCommand('effect.put', effect, onAck);
}

/** Edits a copy and sends it only if something changed. */
export function editDocument<T>(
  stored: T | undefined,
  edit: (copy: T) => void,
  send: (copy: T) => void,
) {
  if (stored !== undefined) editCopy(structuredClone(stored), edit, send);
}

/** Edits `copy` itself. The engine makes every put an undo step, so an unchanged one must not be sent. */
function editCopy<T>(copy: T, edit: (copy: T) => void, send: (copy: T) => void) {
  // The same document before and after, so comparing the JSON is enough.
  const before = JSON.stringify(copy);
  edit(copy);
  if (JSON.stringify(copy) !== before) send(copy);
}

/**
 * Includes the control values of a gesture that the engine has not published, so the put does not revert
 * them. `onAck` is only called if something was sent.
 */
export function withProgram(
  programId: string,
  edit: (program: Program) => void,
  onAck?: (ack: Ack) => void,
) {
  const state = engineState();
  const stored = state?.show.programs.find((item) => item.id === programId);
  if (!state || !stored) return;
  editCopy(copyWithControlDrafts(stored, state.controlDrafts), edit, (program) =>
    commitProgram(program, onAck),
  );
}

export function withActiveProgram(edit: (program: Program) => void, onAck?: (ack: Ack) => void) {
  const program = activeProgram();
  if (program) withProgram(program.id, edit, onAck);
}

export function withTrack(
  trackId: string,
  edit: (track: Track, program: Program) => void,
  onAck?: (ack: Ack) => void,
) {
  withActiveProgram((program) => {
    const track = program.tracks.find((item) => item.id === trackId);
    if (track) edit(track, program);
  }, onAck);
}

/** `onAck` is only called if something was sent. */
export function withEffect(
  effectId: string,
  edit: (effect: Effect) => void,
  onAck?: (ack: Ack) => void,
) {
  const effect = show()?.effects.find((item) => item.id === effectId);
  editDocument(effect, edit, (edited) => commitEffect(edited, onAck));
}

/**
 * For edits during a gesture, at most one per screen frame. Sends unchanged documents too, because an earlier
 * step of the gesture may have changed them.
 */
export function streamEffect(effectId: string, edit: (effect: Effect) => void) {
  const stored = () => show()?.effects.find((item) => item.id === effectId);
  if (!stored()) return;
  streamGesturePut('effect.put', effectId, () => editedCopy(stored(), edit));
}

/** `onAck` is only called if something was sent. */
export function editFixtureType(
  fixtureTypeId: string,
  edit: (type: FixtureType) => void,
  onAck?: (ack: Ack) => void,
) {
  const stored = show();
  const stage = stored && stageOfFixtureType(stored, fixtureTypeId);
  const type = stage?.fixtureTypes.find((item) => item.id === fixtureTypeId);
  if (!stage) return;
  editDocument(type, edit, (fixtureType) =>
    sendCommand('fixtureType.put', { stageId: stage.id, fixtureType }, onAck),
  );
}

/** The store shows the value until the engine publishes the show. */
export function streamControl(target: ControlTarget, value: ControlValue, body: ConsoleMessage) {
  // While locked there must be no draft; `sendConsole` then only makes the lock blink.
  if (isLocked()) {
    sendConsole(body);
    return;
  }
  const stores = connectedStores();
  if (stores) setControlDraft(stores.engine, target, value);
  sendConsole(body);
}

/** `streamControl` for the mixer. */
export function streamMixer(target: MixerTarget, value: number, body: ConsoleMessage) {
  const stores = connectedStores();
  if (stores && !isLocked()) setMixerDraft(stores.engine, target, value);
  sendConsole(body);
}

/** Makes the gesture one undo step. The drafts stay until the engine publishes the show. */
export function endGesture() {
  sendConsole({ kind: 'gestureEnd' });
  const stores = connectedStores();
  if (stores) releaseControlDrafts(stores.engine);
}
