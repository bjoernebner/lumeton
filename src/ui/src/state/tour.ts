import { factoryEntryId } from '../lib/libraryTrees';
import { commands } from './commands';
import { engineState } from './commands/context';
import { appendLog } from './log';
import { useUiStore } from './uiStore';
import { askBeforeLeaving } from './unsavedChanges';

/** Every answer to the start picture counts, `Skip` too. */
function noteTourSeen() {
  if (!engineState()?.session.prefs.tourSeen) commands.setTourSeen();
}

export function leaveTour() {
  noteTourSeen();
  useUiStore.getState().endTour();
}

/** `stageName` names a stage of the factory library. */
export function startTourOn(stageName: string) {
  noteTourSeen();
  const engine = engineState();
  const stageId = engine && factoryEntryId(engine, 'stage', null, stageName);
  if (!stageId) {
    appendLog('library', `The stage "${stageName}" of the tour is not in the library.`);
    return;
  }
  askBeforeLeaving('new', () =>
    commands.newShow((made) => {
      if (!made.ok) return;
      commands.importLibraryStageToShow(stageId, (imported) => {
        const showId = engineState()?.show.id;
        if (imported.ok && showId) useUiStore.getState().runTour(showId);
      });
    }),
  );
}

export function openDemoShow() {
  askBeforeLeaving('open', () =>
    commands.openDemoShow((ack) => {
      if (ack.ok) leaveTour();
    }),
  );
}
