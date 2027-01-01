import { useEffect } from 'react';
import { isTypingTarget } from '../keyboard/shortcuts';
import { isMac } from '../lib/commandKey';
import { openShowWithDialog, saveShowAsWithDialog, saveShowWithDialog } from '../state/fileDialogs';
import { commands } from '../state/commands';
import { engineState } from '../state/commands/context';
import { lockKeepsClosing } from '../state/lock';
import { openDemoShow } from '../state/tour';
import { useUiStore } from '../state/uiStore';
import { askBeforeLeaving } from '../state/unsavedChanges';

/**
 * Connects the application menu of the desktop app. New and Quit ask first about unsaved changes, and the
 * lock keeps the app open.
 */
export function useDesktopMenu() {
  useEffect(() => {
    const api = window.lumetonDesktop;
    if (!api) return;
    return api.onMenuAction((action) => {
      switch (action) {
        case 'new':
          askBeforeLeaving('new', () => commands.newShow());
          break;
        case 'open':
          void openShowWithDialog();
          break;
        case 'openDemo':
          openDemoShow();
          break;
        case 'save':
          void saveShowWithDialog();
          break;
        case 'saveAs':
          void saveShowAsWithDialog();
          break;
        case 'settings':
          useUiStore.getState().openSettings();
          break;
        case 'remoteAccess':
          commands.setRemoteAccess(!engineState()?.session.prefs.remoteAccess);
          break;
        case 'undo':
          if (!changedInTextField('undo')) commands.undo();
          break;
        case 'redo':
          if (!changedInTextField('redo')) commands.redo();
          break;
        case 'close':
          if (!lockKeepsClosing()) askBeforeLeaving('close', api.quit);
          break;
        case 'tour':
          useUiStore.getState().offerTour();
          break;
        case 'keyboardShortcuts':
        case 'about':
          useUiStore.getState().showHelp(action);
          break;
      }
    });
  }, []);
}

/** On a Mac the keys of a text field go through the menu, so there the entry works for the field in use. */
function changedInTextField(change: 'undo' | 'redo'): boolean {
  if (!isMac || !isTypingTarget(document.activeElement)) return false;
  document.execCommand(change);
  return true;
}
