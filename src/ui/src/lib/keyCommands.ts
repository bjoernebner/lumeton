import { commandCap, DELETE_CAP, holdsOnlyCommandKey, shiftCap } from './commandKey';

/** The single keys. Handlers, tooltips and `Help › Keyboard Shortcuts` all read this table. */
export const KEY_COMMANDS = {
  playPause: { code: 'Space', cap: 'Space', does: 'Play or pause' },
  stopToStart: { code: 'Home', cap: 'Home', does: 'Stop and go to the start' },
  muteTrack: { code: 'KeyM', cap: 'M', does: 'Mute the selected track' },
  soloTrack: { code: 'KeyS', cap: 'S', does: 'Solo the selected track' },
  fitGraph: { code: 'KeyF', cap: 'F', does: 'Fit the graph into view (effect)' },
  frameSelection: {
    code: 'KeyF',
    cap: 'F',
    does: 'Show the selected clip (arrange) or what is selected on the stage',
  },
  showWholeStage: { code: 'Home', cap: 'Home', does: 'Show the whole stage (under the pointer)' },
  renameInInspector: { code: 'F2', cap: 'F2', does: 'Rename what the Inspector shows' },
} as const;

/** The zoom keys of Arrange. They match by character, so `+` and Z work on every keyboard layout. */
export const ZOOM_KEYS = {
  zoomIn: { key: '+', shift: null, cap: '+', does: 'Zoom in (arrange)' },
  zoomOut: { key: '-', shift: null, cap: '-', does: 'Zoom out (arrange)' },
  showWhole: {
    key: 'z',
    shift: true,
    cap: shiftCap('Z'),
    does: 'Show the whole program (arrange)',
  },
} as const;

/** With `shift: null` Shift does not matter, because some layouts need it for `+`. */
export function isZoomKey(
  e: KeyboardEvent,
  zoomKey: { readonly key: string; readonly shift: boolean | null },
): boolean {
  if (e.ctrlKey || e.altKey || e.metaKey) return false;
  if (zoomKey.shift !== null && e.shiftKey !== zoomKey.shift) return false;
  return e.key.toLowerCase() === zoomKey.key;
}

/** `cap` is the printed key, `does` its description. */
export interface KeyCommand {
  readonly code: string;
  readonly cap: string;
  readonly does: string;
}

/** Without modifiers, so Ctrl+S stays Save. */
export function isKeyCommand(e: KeyboardEvent, command: KeyCommand): boolean {
  return e.code === command.code && !e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey;
}

/** The next or previous program, wrapping around. */
export const PROGRAM_KEYS = {
  next: { code: 'PageDown', cap: commandCap('PageDown'), does: 'Next program' },
  previous: { code: 'PageUp', cap: commandCap('PageUp'), does: 'Previous program' },
} as const;

/** With Ctrl, on a Mac with Cmd. No other modifier may be held. */
export function isCommandKey(e: KeyboardEvent, key: KeyCommand) {
  return e.code === key.code && holdsOnlyCommandKey(e) && !e.shiftKey;
}

/** The tabs in their order. */
export const WORKSPACE_KEYS = {
  arrange: { code: 'Digit1', cap: commandCap('1'), does: 'Show arrange' },
  perform: { code: 'Digit2', cap: commandCap('2'), does: 'Show perform' },
  monitor: { code: 'Digit3', cap: commandCap('3'), does: 'Show monitor' },
  effect: { code: 'Digit4', cap: commandCap('4'), does: 'Show effect' },
  patch: { code: 'Digit5', cap: commandCap('5'), does: 'Show patch' },
  assign: { code: 'Digit6', cap: commandCap('6'), does: 'Show assign' },
} as const;

export const SETTINGS_KEY: KeyCommand = {
  code: 'Comma',
  cap: commandCap(','),
  does: 'Open the Settings',
};

/** Not `B` alone, which beside M and S would look like Blind. */
export const BLACKOUT_KEY: KeyCommand = {
  code: 'KeyB',
  cap: commandCap('B'),
  does: 'Switch Blackout on or off',
};

/** The edit keys of the selection. Menus print the same keys. */
export const EDIT_KEYS = {
  copy: { code: 'KeyC', cap: commandCap('C'), does: 'Copy the selection' },
  cut: { code: 'KeyX', cap: commandCap('X'), does: 'Cut the selection' },
  paste: { code: 'KeyV', cap: commandCap('V'), does: 'Paste' },
  duplicate: { code: 'KeyD', cap: commandCap('D'), does: 'Duplicate the selection' },
  delete: { code: 'Delete', cap: DELETE_CAP, does: 'Delete the selection' },
} as const;

export type EditKey = (typeof EDIT_KEYS)[keyof typeof EDIT_KEYS];

/** Every key of the tables above, for `Help › Keyboard Shortcuts`. */
export function everyKeyCommand(): readonly { cap: string; does: string }[] {
  return [
    ...Object.values(KEY_COMMANDS),
    ...Object.values(PROGRAM_KEYS),
    ...Object.values(WORKSPACE_KEYS),
    SETTINGS_KEY,
    BLACKOUT_KEY,
    ...Object.values(EDIT_KEYS),
    ...Object.values(ZOOM_KEYS),
  ];
}

/** Backspace counts as Delete, for laptops. */
export function isEditKey(e: KeyboardEvent, key: EditKey): boolean {
  if (key === EDIT_KEYS.delete) return e.key === 'Delete' || e.key === 'Backspace';
  return isCommandKey(e, key);
}
