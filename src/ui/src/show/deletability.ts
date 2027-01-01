import type { Group, RemovalReason, RemovalBlock } from '../protocol/wireTypes';
import { countOf } from '../lib/labels';

/** The part of `EngineState` that decides whether an object can be deleted. */
export type DeleteContext = {
  readonly removalBlocks: readonly RemovalBlock[];
  readonly session: { readonly activeProgramId: string; readonly activeStageId: string };
  /** For the names of the groups that hold a zone. */
  readonly show: { readonly groups: readonly Group[] };
};

/**
 * Null when the object can be deleted. Menu, Delete key and Inspector all ask here. The reasons come from the
 * engine (`removalBlocks`), except for the program and stage that play.
 */
export function deleteBlockedReason(
  context: DeleteContext,
  playing: boolean,
  id: string,
): string | null {
  if (playing && id === context.session.activeProgramId) {
    return 'Stop playback to delete the playing program';
  }
  if (playing && id === context.session.activeStageId) {
    return 'Stop playback to delete the playing stage';
  }
  const block = context.removalBlocks.find((item) => item.id === id);
  return block ? blockerText(block.reason, context.show.groups) : null;
}

function blockerText(blocker: RemovalReason, groups: readonly Group[]): string {
  switch (blocker.kind) {
    case 'lastProgram':
      return 'A show keeps at least one program';
    case 'lastStage':
      return 'A show keeps at least one stage';
    case 'playedInClips':
      return `Played in ${countOf(blocker.clipIds.length, 'clip')}`;
    case 'usedInFixtures':
      return `Used by ${countOf(blocker.fixtureIds.length, 'fixture')}`;
    case 'heldByGroups': {
      const names = blocker.groupIds.map(
        (groupId) => groups.find((group) => group.id === groupId)?.name ?? '',
      );
      return `Used by ${names.join(', ')}`;
    }
  }
}
