import { isTypingTarget, ShortcutLayer, useShortcut } from '../keyboard/shortcuts';
import { EDIT_KEYS, isEditKey } from '../lib/keyCommands';
import { deleteBlockedReason } from '../show/deletability';
import { findMarker, isStartMarker } from '../show/programMarkers';
import { activeProgram } from '../state/commands/context';
import { activeStage, groupGridOf } from '../show/showLookup';
import { typeNodeId } from '../show/typeTree';
import { commands } from '../state/commands';
import { connectedStores } from '../state/connectedStores';
import { type Selection, wholeFixtureIdsOf } from '../state/selection';
import { clearProgramAudio } from '../state/programAudio';
import { stageModeOf, type StageMode } from '../state/uiLayout';
import { selectionNow, useUiStore } from '../state/uiStore';

/**
 * Delete and Backspace remove what is selected, as the Delete entry of its menu does. Clips, curve keys
 * (`useClipboardShortcuts`) and graph nodes (`NodeEditor`) take the key first.
 */
export function useDeleteSelected() {
  useShortcut(ShortcutLayer.app, (e) => {
    if (!isEditKey(e, EDIT_KEYS.delete) || isTypingTarget(e.target)) return false;
    const stores = connectedStores();
    const target = deleteTarget(selectionNow(), stageModeOf(useUiStore.getState()));
    if (!stores || !target) return false;
    const playing = stores.live.getState().playing;
    const engine = stores.engine.getState();
    if (target.ids.some((id) => deleteBlockedReason(engine, playing, id) !== null)) return false;
    target.remove();
    return true;
  });
}

function deleteTarget(
  selection: Selection | null,
  stageMode: StageMode | null,
): { ids: readonly string[]; remove: () => void } | null {
  switch (selection?.kind) {
    case 'zone': {
      // The zone All cannot be removed.
      const { zoneId } = selection;
      if (zoneId === null) return null;
      return { ids: [zoneId], remove: () => commands.removeZone(zoneId) };
    }
    case 'group':
      // `monitor` removes nothing.
      if (stageMode === 'monitor') return null;
      return { ids: [selection.groupId], remove: () => commands.removeGroup(selection.groupId) };
    case 'effect':
      return { ids: [selection.effectId], remove: () => commands.removeEffect(selection.effectId) };
    case 'scene': {
      const { groupId, sceneId } = selection;
      return { ids: [sceneId], remove: () => commands.removeScene(groupId, sceneId) };
    }
    case 'marker': {
      // What the marker has set then comes from the markers before it.
      const { programId, markerId } = selection;
      const program = activeProgram();
      const marker = program && findMarker(program, markerId);
      if (!marker || isStartMarker(marker)) return null;
      return { ids: [], remove: () => commands.removeMarker(programId, markerId) };
    }
    case 'audio': {
      // Possible even while it plays.
      const { programId } = selection;
      return { ids: [], remove: () => clearProgramAudio(programId) };
    }
    case 'cell': {
      // This empties the cell; the group itself only goes from its own row.
      const { groupId, cell } = selection;
      const engine = connectedStores()?.engine.getState();
      const stage = engine && activeStage(engine.show, engine.session);
      const held = stage && groupGridOf(stage, groupId)?.cells[cell];
      if (!held) return null;
      return { ids: [held], remove: () => commands.removeFromGroup(groupId, [held]) };
    }
    case 'fixture':
    case 'lamps': {
      // Fixtures only go in `patch`, and always whole. A capability row cannot be deleted.
      if (stageMode !== 'patch' || (selection.kind === 'fixture' && selection.instanceId)) {
        return null;
      }
      const fixtureIds = wholeFixtureIdsOf(selection);
      if (fixtureIds.length === 0) return null;
      return { ids: fixtureIds, remove: () => commands.removeFixtures(fixtureIds) };
    }
    case 'stage': {
      // The stage selected in the Browser of `patch` is the active one.
      const engine = connectedStores()?.engine.getState();
      const stageId = engine?.session.activeStageId;
      if (stageMode !== 'patch' || !stageId) return null;
      return { ids: [stageId], remove: () => commands.removeStage(stageId) };
    }
    case 'fixtureType': {
      const { fixtureTypeId, inside } = selection;
      const engine = connectedStores()?.engine.getState();
      // A library type is read-only.
      if (!engine || engine.libraryFixtureType?.fixtureType.id === fixtureTypeId) return null;
      return inside
        ? {
            ids: [typeNodeId(inside)],
            remove: () => commands.removeTypeNode(fixtureTypeId, inside),
          }
        : { ids: [fixtureTypeId], remove: () => commands.removeFixtureType(fixtureTypeId) };
    }
    default:
      return null;
  }
}
