import { sendCommand } from '../connection';
import { inspectorNameId } from '../../lib/inspectorNameId';
import { uuid } from '../../show/blank';
import { turnsRound } from '../../show/motionInvert';
import type { Picked } from '../../show/lampPick';
import { NEW_ZONE_NAME, zoneBoxItems } from '../../show/zones';
import type {
  Mask,
  MotionInvert,
  Stage,
  StageBox,
  ZoneGroupAssignment,
} from '../../protocol/wireTypes';
import { useUiStore } from '../uiStore';
import { editGroup } from './groups';
import { activeStage, editDocument, startInlineRename, withActiveStage } from './context';

/** On the active stage. An assignment that sets nothing is removed. */
function editZoneAssignment(groupId: string, edit: (assignment: ZoneGroupAssignment) => void) {
  withActiveStage((stage) => {
    const assignments = stage.showSetup.groupAssignments;
    const found = assignments.find((item) => item.groupId === groupId);
    if (found && found.holds !== 'zone') return;
    const assignment: { holds: 'zone' } & ZoneGroupAssignment = found ?? { holds: 'zone', groupId };
    edit(assignment);
    if (assignment.excluded?.length === 0) delete assignment.excluded;
    const says = assignment.excluded !== undefined || assignment.invert !== undefined;
    stage.showSetup.groupAssignments = says
      ? found
        ? assignments
        : [...assignments, assignment]
      : assignments.filter((item) => item !== found);
  });
}

/**
 * Creates a zone with a box around what is grabbed in `assign`, or the whole stage. With a `groupId` the
 * group holds it. Returns the id, or null without a stage.
 */
function newZoneOnStage(groupId: string | null): string | null {
  const stage = activeStage();
  if (!stage) return null;
  const { workspace, grabbed } = useUiStore.getState();
  const id = uuid();
  sendCommand('zone.add', {
    zone: { id, name: NEW_ZONE_NAME },
    groupId,
    stageId: stage.id,
    around: workspace === 'assign' ? zoneBoxItems(stage, grabbed) : [],
  });
  return id;
}

/** Null removes the box. */
function editedZoneBoxes(stage: Stage, zoneId: string, box: StageBox | null) {
  const others = stage.showSetup.zoneBoxes.filter((item) => item.zoneId !== zoneId);
  stage.showSetup.zoneBoxes = box ? [...others, { zoneId, ...box }] : others;
}

/** Zones and their boxes. `All` has no id and cannot be edited. */
export const zonesCommands = {
  /** Selects the new zone and opens its name field, whose id `renameId` gives. */
  addZone: (renameId: (zoneId: string) => string) => {
    const id = newZoneOnStage(null);
    if (!id) return;
    useUiStore.getState().select({ kind: 'zone', zoneId: id });
    startInlineRename(renameId(id));
  },
  /** As one undo step. Selects the new zone and opens its name field. */
  addZoneForGroup: (groupId: string) => {
    const id = newZoneOnStage(groupId);
    if (!id) return;
    useUiStore.getState().select({ kind: 'zone', zoneId: id });
    startInlineRename(inspectorNameId(id));
  },
  renameZone: (zoneId: string, name: string) => sendCommand('zone.put', { id: zoneId, name }),
  /** The engine refuses while a group holds the zone. */
  removeZone: (zoneId: string) => sendCommand('zone.remove', { id: zoneId }),
  /** Grows the box on the active stage around these picks. */
  growZone: (zoneId: string, picks: readonly Picked[]) => {
    const stage = activeStage();
    const around = stage ? zoneBoxItems(stage, picks) : [];
    if (stage && around.length > 0) sendCommand('zone.grow', { zoneId, stageId: stage.id, around });
  },
  /** On the active stage. Without a box the zone is the whole stage. */
  setZoneBox: (zoneId: string, box: StageBox | null) =>
    withActiveStage((stage) => editedZoneBoxes(stage, zoneId, box)),
  /** For a drag on the stage. `refused` is called when the engine refuses, to drop the drawing. */
  placeZoneBox: (zoneId: string, box: StageBox, refused: () => void) =>
    editDocument(
      activeStage(),
      (stage) => editedZoneBoxes(stage, zoneId, box),
      (stage) =>
        sendCommand('stage.put', stage, (ack) => {
          if (!ack.ok) refused();
        }),
    ),
  /** Undefined removes the mask. */
  setGroupMask: (groupId: string, mask: Mask | undefined) =>
    editGroup(groupId, (group) => {
      if (group.holds.kind !== 'zone') return;
      if (mask) group.holds.mask = mask;
      else delete group.holds.mask;
    }),
  /** On the active stage only. */
  setExcludedFromGroup: (groupId: string, instanceIds: readonly string[], excluded: boolean) =>
    editZoneAssignment(groupId, (assignment) => {
      const others = (assignment.excluded ?? []).filter((id) => !instanceIds.includes(id));
      assignment.excluded = excluded ? [...others, ...instanceIds] : others;
    }),
  /** For a stage that has nothing for this group, so it does not warn there. */
  setGroupLeftOut: (groupId: string, leftOut: boolean) =>
    withActiveStage((stage) => {
      const others = stage.showSetup.groupsLeftOut.filter((id) => id !== groupId);
      stage.showSetup.groupsLeftOut = leftOut ? [...others, groupId] : others;
    }),
  /** For a group with a zone, on the active stage. */
  setZoneGroupInvert: (groupId: string, invert: MotionInvert) =>
    editZoneAssignment(groupId, (assignment) => {
      if (turnsRound(invert)) assignment.invert = invert;
      else delete assignment.invert;
    }),
};
