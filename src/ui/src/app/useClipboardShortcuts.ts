import { EDIT_KEYS, isEditKey } from '../lib/keyCommands';
import { isTypingTarget, ShortcutLayer, useShortcut } from '../keyboard/shortcuts';
import { commands } from '../state/commands';
import { stageModeOf } from '../state/uiLayout';
import { useUiStore } from '../state/uiStore';

/**
 * Copy, cut, paste, duplicate and Delete for curve keys, clips and pads, duplicate for fixtures and type
 * parts, and Escape. They come before the other keys, so Delete takes the selected curve keys before the
 * clip. A text field keeps its own clipboard.
 */
export function useClipboardShortcuts() {
  useShortcut(ShortcutLayer.transient, clipboardKey);
}

function clipboardKey(e: KeyboardEvent): boolean {
  const ui = useUiStore.getState();
  if (isTypingTarget(e.target)) return false;
  const stageMode = stageModeOf(ui);
  if (stageMode === 'type') {
    return isEditKey(e, EDIT_KEYS.duplicate) && commands.duplicateSelectedPart();
  }
  if (stageMode === 'patch') {
    return isEditKey(e, EDIT_KEYS.duplicate) && commands.duplicateSelectedFixtures();
  }
  if (ui.workspace !== 'arrange' && ui.workspace !== 'perform') return false;
  if (e.key === 'Escape') {
    if (!ui.selectedKeys && !ui.pasteMark) return false;
    ui.selectKeys(null);
    ui.setPasteMark(null);
    return true;
  }
  if (isEditKey(e, EDIT_KEYS.delete)) return commands.deleteSelection();
  if (isEditKey(e, EDIT_KEYS.copy)) return commands.copySelection();
  if (isEditKey(e, EDIT_KEYS.cut)) return commands.cutSelection();
  if (isEditKey(e, EDIT_KEYS.paste)) return commands.pasteHere();
  if (isEditKey(e, EDIT_KEYS.duplicate)) return commands.duplicateSelection();
  return false;
}
