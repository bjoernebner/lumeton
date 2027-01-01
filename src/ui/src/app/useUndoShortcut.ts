import { isTypingTarget, ShortcutLayer, useShortcut } from '../keyboard/shortcuts';
import { holdsOnlyCommandKey } from '../lib/commandKey';
import { commands } from '../state/commands';

/**
 * Ctrl+Z and Ctrl+Shift+Z for the show, on a Mac with Cmd. A text field keeps its own undo. The Edit menu
 * only displays the keys, except on a Mac, where it gets those of a text field (`useDesktopMenu`).
 */
export function useUndoShortcut() {
  useShortcut(ShortcutLayer.app, undoOrRedo);
}

function undoOrRedo(e: KeyboardEvent): boolean {
  if (!holdsOnlyCommandKey(e) || e.key.toLowerCase() !== 'z') return false;
  if (isTypingTarget(e.target)) return false;
  if (e.shiftKey) commands.redo();
  else commands.undo();
  return true;
}
