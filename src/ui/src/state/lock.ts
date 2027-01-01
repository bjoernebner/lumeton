import type { CommandOp } from '../protocol/engineConnection';
import type { ConsoleMessage } from '../protocol/wireTypes';
import { useUiStore } from './uiStore';

/**
 * The lock against slips. While it is on, the UI sends nothing that changes the show or the light, except
 * Blackout and the program audio. The engine only remembers its state.
 */
export const isLocked = () => useUiStore.getState().locked;

/**
 * Commands that change neither the show nor the light. Reading the DMX modes of a fixture file goes by the
 * import it leads to (`readFileModes`).
 */
const COMMANDS_PAST_LOCK: ReadonlySet<CommandOp> = new Set<CommandOp>([
  'show.save',
  'show.saveAs',
  'effect.exportToFile',
  'fixtureType.exportToFile',
  'stage.exportToFile',
  'library.list',
  'library.read',
  'library.exportEffect',
  'library.exportFixtureType',
  'library.exportStage',
  'library.rename',
  'library.delete',
  'library.deleteBrokenFile',
  'library.createFolder',
  'library.renameFolder',
  'library.unpackFolder',
  'library.deleteFolder',
  'library.moveEntries',
  'library.importFile',
  'library.exportToFile',
  'dmxOutput.lookForArtNet',
]);

/**
 * Blackout, the program audio, the lock itself, view settings, taps, nudges, and everything that ends a
 * gesture, hold or flash from before the lock.
 */
function consolePassesLock(body: ConsoleMessage): boolean {
  switch (body.kind) {
    case 'blackout':
    case 'audioVolume':
    case 'audioMute':
    case 'lock':
    case 'fxChainFocus':
    case 'effectPreview':
    case 'blind':
    case 'bank':
    case 'tapTempo':
    case 'nudge':
    case 'gestureEnd':
    case 'performRelease':
    case 'performCueRelease':
      return true;
    case 'channelTest':
      return body.tested === null;
    case 'headAim':
      return body.angles === null;
    case 'highlight':
      return body.fixtureIds.length === 0;
    default:
      return false;
  }
}

/** Makes the lock key blink. True means: send nothing. */
function swallowed(passes: boolean): boolean {
  if (!isLocked() || passes) return false;
  useUiStore.getState().noteLockedPress();
  return true;
}

/** For drags that the UI draws itself: they must not even start, or things would jump back. */
export const lockStopsDrag = () => swallowed(false);

/** Closing the last window would end the light. */
export const lockKeepsClosing = () => swallowed(false);

export const lockKeepsCommand = (op: CommandOp) => swallowed(COMMANDS_PAST_LOCK.has(op));

export const lockKeepsConsole = (body: ConsoleMessage) => swallowed(consolePassesLock(body));
