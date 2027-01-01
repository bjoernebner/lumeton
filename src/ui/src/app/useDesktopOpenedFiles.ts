import { useEffect } from 'react';
import { commands } from '../state/commands';
import { reportDesktop } from '../state/reportDesktop';
import { useUiStore } from '../state/uiStore';
import { askBeforeLeaving } from '../state/unsavedChanges';

/**
 * What happens to a double-clicked file, by its ending: a show opens, a stage comes into the show, everything
 * else goes into the user library.
 */
const OPENS: Record<string, (path: string) => void> = {
  lum: (path) => askBeforeLeaving('open', () => commands.openShow(path)),
  lumctrl: commands.importControllerProfileFileToLibrary,
  lumfx: commands.importEffectFileToLibrary,
  lumstage: commands.importStageFile,
  lumtype: commands.importFixtureTypeFileToLibrary,
};

/** Only does something in the desktop app. */
export function useDesktopOpenedFiles() {
  useEffect(() => {
    const api = window.lumetonDesktop;
    if (!api) return;
    return api.onOpenedFile((path) => {
      const ending = path.split('.').pop()?.toLowerCase() ?? '';
      const open = Object.hasOwn(OPENS, ending) ? OPENS[ending] : undefined;
      if (open) open(path);
      else useUiStore.getState().revealLogLine(reportDesktop(`Lumeton does not open ${path}`));
    });
  }, []);
}
