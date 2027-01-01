import type { CommandBody, CommandOp, EngineConnection } from '../protocol/engineConnection';
import type { Ack, ConsoleMessage, FixtureFileMode, SourceOffer } from '../protocol/wireTypes';
import { connectedStores } from './connectedStores';
import { releaseControlDrafts } from './engineStore';
import { lockKeepsCommand, lockKeepsConsole } from './lock';
import { appendLog, newestLogSeq } from './log';
import { useUiStore } from './uiStore';

let connection: EngineConnection | null = null;

/** All messages use this connection until it closes (`connectToEngine.ts`). */
export function sendOn(opened: EngineConnection) {
  connection = opened;
}

export function stopSendingOn(closed: EngineConnection) {
  if (connection === closed) connection = null;
}

/**
 * Calls `onAck` with a refusal without a reason, so the caller drops its draft. Asynchronous, like an answer
 * of the engine.
 */
function refuseLocked(onAck?: (ack: Ack) => void) {
  if (onAck) queueMicrotask(() => onAck({ requestId: 'locked', ok: false, log: [] }));
}

/**
 * The stores change only when the engine publishes. A rejection goes to the Log. While the lock is on,
 * commands that change the show or the light are not sent (`state/lock.ts`).
 */
export function sendCommand<Op extends CommandOp>(
  op: Op,
  body: CommandBody<Op>,
  onAck?: (ack: Ack) => void,
) {
  if (lockKeepsCommand(op)) {
    refuseLocked(onAck);
    return;
  }
  sendFramePuts();
  if (!connection?.sendCommand(op, body, onAck)) {
    appendLog('engine', 'Not sent: the engine is offline.');
    return;
  }
  // Every command ends the running gesture, so the next show carries its drafts.
  const stores = connectedStores();
  if (stores) releaseControlDrafts(stores.engine);
}

/** Leads to an edit, so the lock stops it too. */
export function readSourceOffers(
  fixtureTypeId: string,
  onOffers: (offers: SourceOffer[], present: boolean) => void,
) {
  if (lockKeepsCommand('fixtureType.readSourceOffers')) {
    refuseLocked();
    return;
  }
  if (!connection?.readSourceOffers({ fixtureTypeId }, onOffers)) {
    appendLog('engine', 'Not sent: the engine is offline.');
  }
}

/** Asks for the DMX modes of a fixture file before `importOp`. The lock stops it like the import itself. */
export function readFileModes(
  path: string,
  importOp: 'fixtureType.importFile' | 'library.importFile',
  onModes: (modes: FixtureFileMode[]) => void,
) {
  if (lockKeepsCommand(importOp)) {
    refuseLocked();
    return;
  }
  const sent = connection?.readFileModes(
    { path },
    (modes) => {
      // Each unusable mode is a line in the Log. If none is left, the Log marks the last line.
      const seq = newestLogSeq();
      if (modes.length === 0 && seq !== null) useUiStore.getState().revealLogLine(seq);
      onModes(modes);
    },
    // The Log marks the reason.
    revealRejection,
  );
  if (!sent) appendLog('engine', 'Not sent: the engine is offline.');
}

/** For open, save and import, which the user has just asked for: the Log marks the reason of a failure. */
export function sendFileCommand<Op extends CommandOp>(
  op: Op,
  body: CommandBody<Op>,
  onAck?: (ack: Ack) => void,
) {
  // The lock leaves no line in the Log.
  if (lockKeepsCommand(op)) {
    refuseLocked(onAck);
    return;
  }
  sendCommand(op, body, (ack) => {
    revealRejection(ack);
    onAck?.(ack);
  });
}

function revealRejection(ack: Ack) {
  // The rejection is logged before the ack handler runs, so it is the newest line.
  const seq = newestLogSeq();
  if (!ack.ok && seq !== null) useUiStore.getState().revealLogLine(seq);
}

/** For an edit during a gesture; `endGesture` makes it one undo step. */
export function sendGestureCommand<Op extends CommandOp>(op: Op, body: CommandBody<Op>) {
  sendFramePuts();
  sendGestureNow(op, body);
}

function sendGestureNow<Op extends CommandOp>(op: Op, body: CommandBody<Op>) {
  if (lockKeepsCommand(op)) return;
  if (!connection?.sendCommand(op, body, undefined, true)) {
    appendLog('engine', 'Not sent: the engine is offline.');
  }
}

/** Waiting for the next screen frame, by `op` and document id. */
const framePuts = new Map<string, () => void>();
let frameRequest: number | null = null;

/**
 * Sends a whole document during a gesture, at most once per screen frame. `document` is called when the frame
 * comes; a later call for the same document replaces the waiting one. Any other message sends the waiting
 * ones first, so the order stays right.
 */
export function streamGesturePut<Op extends CommandOp>(
  op: Op,
  documentId: string,
  document: () => CommandBody<Op> | undefined,
) {
  framePuts.set(`${op} ${documentId}`, () => {
    const body = document();
    if (body !== undefined) sendGestureNow(op, body);
  });
  frameRequest ??= requestAnimationFrame(sendFramePuts);
}

function sendFramePuts() {
  if (frameRequest !== null) cancelAnimationFrame(frameRequest);
  frameRequest = null;
  const waiting = [...framePuts.values()];
  framePuts.clear();
  for (const send of waiting) send();
}

export function sendConsole(body: ConsoleMessage) {
  trySendConsole(body);
}

/** Returns false when the lock has stopped it. */
export function trySendConsole(body: ConsoleMessage): boolean {
  if (lockKeepsConsole(body)) return false;
  sendFramePuts();
  connection?.sendConsole(body);
  return true;
}
