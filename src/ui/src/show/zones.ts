import type {
  Group,
  GroupsOnStage,
  Stage,
  StageBox,
  Zone,
  ZoneBoxItem,
  ZoneGroupAssignment,
} from '../protocol/wireTypes';
import { normalizedPicks, pickTreeOf, type Picked } from './lampPick';

/** The whole stage, which is always there. It has no id, so its `zoneId` is null. */
export const ALL_ZONE_NAME = 'All';

export const NEW_ZONE_NAME = 'Zone';

/** `All` for null, empty for an unknown id. */
export function zoneName(zones: readonly Zone[], zoneId: string | null): string {
  if (zoneId === null) return ALL_ZONE_NAME;
  return zones.find((zone) => zone.id === zoneId)?.name ?? '';
}

export function groupsOnStageOf(
  groupsOnStages: readonly GroupsOnStage[],
  stageId: string,
): GroupsOnStage | undefined {
  return groupsOnStages.find((item) => item.stageId === stageId);
}

/** The whole stage for `All` (null) and for a zone without a box. */
export function zoneBoxOnStage(
  groupsOnStages: readonly GroupsOnStage[],
  stage: Stage,
  zoneId: string | null,
): StageBox | undefined {
  const drawn =
    zoneId === null ? undefined : stage.showSetup.zoneBoxes.find((item) => item.zoneId === zoneId);
  return drawn
    ? { from: drawn.from, to: drawn.to }
    : groupsOnStageOf(groupsOnStages, stage.id)?.allBox;
}

/** What the box of a zone goes around: a fixture picked whole, otherwise the capabilities in the picks. */
export function zoneBoxItems(stage: Stage, picks: readonly Picked[]): ZoneBoxItem[] {
  const tree = pickTreeOf(stage);
  const itemsIn = (picked: Picked): ZoneBoxItem[] => {
    switch (picked.kind) {
      case 'fixture':
        return [{ kind: 'fixture', fixtureId: picked.fixtureId }];
      case 'part':
        return tree.contentOf(picked).flatMap(itemsIn);
      case 'capability':
        return [{ kind: 'capability', instanceId: picked.instanceId }];
    }
  };
  return normalizedPicks(tree, picks).flatMap(itemsIn);
}

/** In track order. */
export function groupsInZone(groups: readonly Group[], zoneId: string | null): Group[] {
  return groups.filter((group) => group.holds.kind === 'zone' && group.holds.zoneId === zoneId);
}

/** Undefined when the stage sets nothing. */
export function zoneAssignmentOf(stage: Stage, groupId: string): ZoneGroupAssignment | undefined {
  const assignment = stage.showSetup.groupAssignments.find((item) => item.groupId === groupId);
  return assignment?.holds === 'zone' ? assignment : undefined;
}

/** The groups with an empty grid that the stage does not leave out, in group order. */
export function warningGroupIds(
  groupsOnStages: readonly GroupsOnStage[],
  stage: Stage,
): readonly string[] {
  const notSetUp = groupsOnStageOf(groupsOnStages, stage.id)?.notSetUp ?? [];
  const leftOut = stage.showSetup.groupsLeftOut;
  return notSetUp.filter((groupId) => !leftOut.includes(groupId));
}

/** True also for a group that the stage leaves out. */
export function notSetUpOn(
  groupsOnStages: readonly GroupsOnStage[],
  stage: Stage,
  groupId: string,
): boolean {
  return groupsOnStageOf(groupsOnStages, stage.id)?.notSetUp.includes(groupId) ?? false;
}

export const notSetUpTitle = (stageName: string) => `Not set up on ${stageName}`;
