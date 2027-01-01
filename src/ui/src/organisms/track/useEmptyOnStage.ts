import type { Group } from '../../protocol/wireTypes';
import { activeStage, heldOnStage } from '../../show/showLookup';
import { notSetUpTitle, warningGroupIds } from '../../show/zones';
import { useEngineStore } from '../../state/connectedStores';

/**
 * The name of the active stage if the group has no capability there, otherwise null. A group with a zone is
 * empty if the zone has no box or nothing of its kind in it.
 */
export function useEmptyOnStage(group: Group): string | null {
  return useEngineStore((s) => {
    const stage = activeStage(s.show, s.session);
    return heldOnStage(s.groupsOnStages, stage, group).length === 0 ? stage.name : null;
  });
}

export const emptyOnStageTitle = (stageName: string) => `No fixtures on ${stageName}`;

/** Null if the group is set up on the active stage or was left out there on purpose. */
export function useNotSetUpWarning(group: Pick<Group, 'id'>): string | null {
  return useEngineStore((s) => {
    const stage = activeStage(s.show, s.session);
    return warningGroupIds(s.groupsOnStages, stage).includes(group.id)
      ? notSetUpTitle(stage.name)
      : null;
  });
}
