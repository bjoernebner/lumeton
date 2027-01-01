import { sendCommand, sendConsole } from '../connection';
import { uuid } from '../../show/blank';
import type {
  AccentColor,
  Ack,
  Group,
  GroupGrid,
  HoldsKind,
  MotionInvert,
  MotionMapping,
} from '../../protocol/wireTypes';
import {
  groupTypeLabel,
  isSceneGroup,
  newGroup,
  newGroupHolds,
  type GroupType,
} from '../../show/groupTypes';
import { turnsRound } from '../../show/motionInvert';
import { groupById, groupGridOf } from '../../show/showLookup';
import { showStatusNote } from '../statusNote';
import { useUiStore } from '../uiStore';
import { connectedStores } from '../connectedStores';
import { copyWithMixerDrafts } from '../../show/liveControls';
import { activeStage, editDocument, show, startInlineRename, withActiveStage } from './context';

/** Includes the knob values of a gesture that the engine has not published, so a put does not revert them. */
function storedGroup(groupId: string): Group | undefined {
  const current = show();
  const group = current && groupById(current, groupId);
  const drafts = connectedStores()?.engine.getState().mixerDrafts;
  return group && drafts ? copyWithMixerDrafts(group, drafts) : group;
}

/** See `storedGroup`. */
export function editGroup(
  groupId: string,
  edit: (group: Group) => void,
  onAck?: (ack: Ack) => void,
) {
  editDocument(storedGroup(groupId), edit, (group) => sendCommand('group.put', group, onAck));
}

/** On the active stage. An empty grid is removed. */
function editGrid(groupId: string, edit: (grid: GroupGrid) => void) {
  withActiveStage((stage) => {
    const grid = stage.showSetup.groupAssignments.find((item) => item.groupId === groupId);
    if (grid?.holds !== 'grid') return;
    edit(grid);
    if (grid.cells.every((cell) => cell === null)) {
      stage.showSetup.groupAssignments = stage.showSetup.groupAssignments.filter(
        (item) => item !== grid,
      );
    }
  });
}

/** A group is a track in every program, so its name, color, Mute and Solo are those of the track. */
export const groupsCommands = {
  /**
   * The type cannot be changed later. The engine adds the group at the end of its list. `assign` opens it,
   * other workspaces select its track.
   */
  addGroup: (type: GroupType, holds: HoldsKind) => {
    const group = newGroup(uuid(), `${groupTypeLabel(type)} Group`, type, holds);
    sendCommand('group.put', group);
    const { workspace, openGroup, showTrack } = useUiStore.getState();
    if (workspace === 'assign') openGroup(group.id);
    else showTrack(group.id);
    startInlineRename(group.id);
  },
  /**
   * A grid, or the zone `All` (`zoneId` null). The clips turn to the matching axes, and what the stages have
   * set for the group is dropped.
   */
  setGroupHolds: (groupId: string, holds: HoldsKind) =>
    editGroup(groupId, (group) => {
      if (group.holds.kind !== holds) group.holds = newGroupHolds(holds);
    }),
  /** Null is the zone `All`. */
  setGroupZone: (groupId: string, zoneId: string | null) =>
    editGroup(groupId, (group) => {
      if (group.holds.kind === 'zone') group.holds.zoneId = zoneId;
    }),
  /** At the end of the scenes, with its name field open. */
  addScene: (groupId: string) => {
    const id = uuid();
    editGroup(groupId, (group) => {
      if (isSceneGroup(group)) group.content.scenes.push({ id, name: 'Scene' });
    });
    startInlineRename(id);
  },
  renameScene: (groupId: string, sceneId: string, name: string) =>
    editGroup(groupId, (group) => {
      if (!isSceneGroup(group)) return;
      const found = group.content.scenes.find((item) => item.id === sceneId);
      if (found) found.name = name;
    }),
  /** The engine refuses while clips pick the scene. */
  removeScene: (groupId: string, sceneId: string) =>
    editGroup(groupId, (group) => {
      if (!isSceneGroup(group)) return;
      group.content.scenes = group.content.scenes.filter((item) => item.id !== sceneId);
    }),
  renameGroup: (groupId: string, name: string) =>
    editGroup(groupId, (group) => {
      group.name = name;
    }),
  /** The engine drops the inverts when the mapping changes. */
  setGroupMotionMapping: (groupId: string, motionMapping: MotionMapping) =>
    editGroup(groupId, (group) => {
      if (group.content.type === 'motion') group.content.motionMapping = motionMapping;
    }),
  /** For a group with a grid, on the active stage. */
  setGroupInvert: (groupId: string, invert: MotionInvert) =>
    editGrid(groupId, (grid) => {
      grid.invert = turnsRound(invert) ? invert : undefined;
    }),
  setGroupColor: (groupId: string, color: AccentColor) =>
    editGroup(groupId, (group) => {
      group.color = color;
    }),
  toggleGroupMute: (groupId: string) => {
    const group = storedGroup(groupId);
    if (group) sendConsole({ kind: 'mute', groupId, on: !group.muted });
  },
  toggleGroupSolo: (groupId: string) => {
    const group = storedGroup(groupId);
    if (group) sendConsole({ kind: 'solo', groupId, on: !group.soloed });
  },
  /** `index` counts within the group's own list. The track moves with it in every program. */
  moveGroup: (groupId: string, index: number) => sendCommand('group.move', { id: groupId, index }),
  /** Its tracks and clips go too; the status bar says how many. */
  removeGroup: (groupId: string) =>
    sendCommand('group.remove', { id: groupId }, (ack) => {
      if (ack.ok && ack.message) showStatusNote(ack.message);
    }),
  /** The engine refuses a size that would cut off a held cell. */
  resizeGroup: (groupId: string, columns: number, rows: number) => {
    const stage = activeStage();
    if (stage) sendCommand('group.resize', { stageId: stage.id, groupId, columns, rows });
  },
  /**
   * The engine fills the empty cells from `cell` on and adds more if needed. An empty group takes the shape of
   * a single fixture and sorts its lamps by their place; with `inOrder` it gets one row in the given order.
   */
  placeInGroup: (groupId: string, cell: number, instanceIds: string[], inOrder: boolean) => {
    const stage = activeStage();
    if (!stage || instanceIds.length === 0) return;
    if (inOrder && !groupGridOf(stage, groupId)) {
      withActiveStage(({ showSetup }) => {
        const row = { groupId, columns: instanceIds.length, rows: 1, cells: instanceIds };
        showSetup.groupAssignments.push({ holds: 'grid', ...row });
      });
      return;
    }
    sendCommand('group.place', { stageId: stage.id, groupId, cell, instanceIds });
  },
  /** Swaps the two cells. */
  moveGroupCell: (groupId: string, from: number, to: number) =>
    editGrid(groupId, (grid) => {
      const moved = grid.cells[from] ?? null;
      grid.cells[from] = grid.cells[to] ?? null;
      grid.cells[to] = moved;
    }),
  /** Their cells become empty. */
  removeFromGroup: (groupId: string, instanceIds: readonly string[]) =>
    editGrid(groupId, (grid) => {
      grid.cells = grid.cells.map((id) => (id && instanceIds.includes(id) ? null : id));
      for (const id of instanceIds) delete grid.sceneAssignments?.[id];
    }),
  /** 0 to 255; null sends nothing. */
  setSceneValue: (
    groupId: string,
    channelIds: readonly string[],
    sceneId: string,
    value: number | null,
  ) =>
    editGrid(groupId, (grid) => {
      const assignments = { ...grid.sceneAssignments };
      for (const id of channelIds) {
        const byScene = { ...assignments[id] };
        if (value === null) delete byScene[sceneId];
        else byScene[sceneId] = value;
        if (Object.keys(byScene).length > 0) assignments[id] = byScene;
        else delete assignments[id];
      }
      if (Object.keys(assignments).length > 0) grid.sceneAssignments = assignments;
      else delete grid.sceneAssignments;
    }),
  /** On the active stage. */
  clearGroup: (groupId: string) =>
    editGrid(groupId, (grid) => {
      grid.cells = grid.cells.map(() => null);
    }),
  /**
   * Swaps columns and rows on the active stage. The clips stay, so a chase along the columns then runs along
   * the rows.
   */
  flipGroup: (groupId: string) =>
    editGrid(groupId, (grid) => {
      const { columns, rows, cells } = grid;
      grid.cells = Array.from({ length: columns * rows }, (_, index) => {
        const column = Math.floor(index / rows);
        const row = index % rows;
        return cells[row * columns + column] ?? null;
      });
      grid.columns = rows;
      grid.rows = columns;
    }),
};
