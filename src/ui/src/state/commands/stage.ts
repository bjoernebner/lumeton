import { sendCommand, sendFileCommand } from '../connection';
import { blankStage, uuid } from '../../show/blank';
import { newUniverseFieldId, withUniverse } from '../../show/fixturePatch';
import type { Stage, UniverseNumber } from '../../protocol/wireTypes';
import { useUiStore } from '../uiStore';
import { activeStage, editDocument, show, startInlineRename, withActiveStage } from './context';

/** Selects the new stage in `patch` and closes an open type. */
function showInPatch() {
  const ui = useUiStore.getState();
  if (ui.workspace !== 'patch') return;
  ui.setPatchMode('patch');
  ui.select({ kind: 'stage' });
}

export const stageCommands = {
  /** The engine refuses while the show plays. */
  openStage: (stageId: string) => {
    // Only `patch` edits the stage, so only there it is selected.
    const select = () => {
      const ui = useUiStore.getState();
      if (ui.workspace === 'patch') ui.select({ kind: 'stage' });
    };
    if (activeStage()?.id === stageId) select();
    else {
      sendCommand('session.setActiveStage', { stageId }, (ack) => {
        if (ack.ok) select();
      });
    }
  },
  /** Refused while the show plays. The new stage plays at once, and its name field opens in the Browser. */
  addStage: () => {
    const stage = blankStage(uuid());
    sendCommand('stage.add', stage);
    showInPatch();
    startInlineRename(stage.id);
  },
  /** The copy plays at once. */
  duplicateStage: (stageId: string) =>
    sendCommand('stage.duplicate', { id: stageId, copyId: uuid() }),
  /** With new ids and empty groups. It plays at once, so this is refused while the show plays. */
  importStageFile: (path: string) =>
    sendFileCommand('stage.importFile', { path, copyId: uuid() }, (ack) => {
      if (ack.ok) showInPatch();
    }),
  /** Without the show setup. */
  exportStageToFile: (stageId: string, path: string) =>
    sendFileCommand('stage.exportToFile', { id: stageId, path }),
  /** If the stage was active, its neighbour plays. */
  removeStage: (stageId: string) => sendCommand('stage.remove', { id: stageId }),
  renameStage: (stageId: string, name: string) =>
    editDocument(
      show()?.stages.find((item) => item.id === stageId),
      (stage) => {
        stage.name = name;
      },
      (stage) => sendCommand('stage.put', stage),
    ),
  setStageSize: (patch: Partial<Pick<Stage, 'width' | 'depth' | 'height'>>) =>
    withActiveStage((stage) => Object.assign(stage, patch)),
  /**
   * Opens the number field of a new universe, which is only added when the field is confirmed
   * (`addUniverse`).
   */
  proposeUniverse: () => {
    const stage = activeStage();
    if (stage) startInlineRename(newUniverseFieldId(stage.id));
  },
  /** The engine refuses a number that exists or lies outside 1 to 65535. */
  addUniverse: (universe: UniverseNumber) =>
    withActiveStage((stage) => {
      stage.universes = withUniverse(stage.universes, universe);
    }),
  /** The engine refuses a universe with fixtures in it. */
  removeUniverse: (universe: UniverseNumber) =>
    withActiveStage((stage) => {
      stage.universes = stage.universes.filter((item) => item !== universe);
    }),
};
