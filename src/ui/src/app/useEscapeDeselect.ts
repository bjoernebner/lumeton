import { isTypingTarget, ShortcutLayer, useShortcut } from '../keyboard/shortcuts';
import { stageModeOf } from '../state/uiLayout';
import { selectionNow, useUiStore } from '../state/uiStore';

/**
 * Escape clears what is grabbed in `assign`, otherwise the selection. It does not stop a
 * running check.
 */
export function useEscapeDeselect() {
  useShortcut(ShortcutLayer.app, (e) => {
    if (e.code !== 'Escape' || isTypingTarget(e.target)) return false;
    const ui = useUiStore.getState();
    const { grabbed, grab, select } = ui;
    if (stageModeOf(ui) === 'assign' && grabbed.length > 0) {
      grab([]);
      return true;
    }
    if (!selectionNow()) return false;
    select(null);
    return true;
  });
}
