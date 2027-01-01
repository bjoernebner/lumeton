import {
  BLACKOUT_KEY,
  isCommandKey,
  isKeyCommand,
  KEY_COMMANDS,
  SETTINGS_KEY,
  PROGRAM_KEYS,
  WORKSPACE_KEYS,
} from '../lib/keyCommands';
import {
  isTypingTarget,
  ShortcutLayer,
  useKeyEverywhere,
  useShortcut,
} from '../keyboard/shortcuts';
import { commands } from '../state/commands';
import { activeProgram, show } from '../state/commands/context';
import { isLocked } from '../state/lock';
import { trackOfSelection } from '../state/selection';
import { selectionNow, useUiStore } from '../state/uiStore';

/**
 * The single keys outside of text fields. A focused button does not get Space; pads and cues launch with
 * Enter. The graph handles Space first, for panning. Ctrl+B switches Blackout even while typing. A browser
 * may keep Ctrl+1 to Ctrl+6 for its own tabs. On a Mac the keys with Ctrl go with Cmd.
 */
export function useKeyCommands() {
  useShortcut(ShortcutLayer.app, playOrSwitch);
  useKeyEverywhere(switchBlackoutByKey);
}

function playOrSwitch(e: KeyboardEvent): boolean {
  if (e.repeat || isTypingTarget(e.target)) return false;
  if (isKeyCommand(e, KEY_COMMANDS.playPause)) commands.togglePlay();
  else if (isKeyCommand(e, KEY_COMMANDS.stopToStart)) commands.stop();
  else if (isKeyCommand(e, KEY_COMMANDS.muteTrack)) return switchChosenTrack('mute');
  else if (isKeyCommand(e, KEY_COMMANDS.soloTrack)) return switchChosenTrack('solo');
  else if (isCommandKey(e, PROGRAM_KEYS.next)) return goToProgram(1);
  else if (isCommandKey(e, PROGRAM_KEYS.previous)) return goToProgram(-1);
  else if (isCommandKey(e, SETTINGS_KEY)) useUiStore.getState().openSettings();
  else return showTabByKey(e);
  return true;
}

/** The lock stops this key, but not the button on the screen. */
function switchBlackoutByKey(e: KeyboardEvent): boolean {
  if (!isCommandKey(e, BLACKOUT_KEY)) return false;
  if (e.repeat) return true;
  if (isLocked()) useUiStore.getState().noteLockedPress();
  else commands.toggleBlackout();
  return true;
}

function showTabByKey(e: KeyboardEvent): boolean {
  const tab = (Object.keys(WORKSPACE_KEYS) as (keyof typeof WORKSPACE_KEYS)[]).find((workspace) =>
    isCommandKey(e, WORKSPACE_KEYS[workspace]),
  );
  if (!tab) return false;
  useUiStore.getState().setWorkspace(tab);
  return true;
}

/** Wraps around at the ends. While playing, the engine starts the program from bar 1. */
function goToProgram(step: 1 | -1): boolean {
  const programs = show()?.programs ?? [];
  const at = programs.findIndex((program) => program.id === activeProgram()?.id);
  if (at < 0) return false;
  const next = programs[(at + step + programs.length) % programs.length];
  if (next) commands.setActiveProgram(next.id);
  return true;
}

function switchChosenTrack(which: 'mute' | 'solo'): boolean {
  const program = activeProgram();
  // Mute and Solo belong to the group of the track.
  const groupId = program && trackOfSelection(selectionNow(), program)?.groupId;
  if (!groupId) return false;
  if (which === 'mute') commands.toggleGroupMute(groupId);
  else commands.toggleGroupSolo(groupId);
  return true;
}
