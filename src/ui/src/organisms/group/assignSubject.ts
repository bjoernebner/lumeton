import type { Group } from '../../protocol/wireTypes';
import { isSceneGroup } from '../../show/groupTypes';
import { useOpenGroup, useSelection } from '../../state/useShowViews';

/** The selected zone, otherwise the open group. The word is also the name in the status bar. */
export type AssignSubject =
  | { readonly holds: 'grid' | 'scenes'; readonly group: Group }
  | { readonly holds: 'zone'; readonly group: Group | null; readonly zoneId: string | null };

export function useAssignSubject(): AssignSubject | null {
  const selection = useSelection();
  const group = useOpenGroup();
  if (selection?.kind === 'zone') {
    return {
      holds: 'zone',
      group: null,
      zoneId: selection?.kind === 'zone' ? selection.zoneId : null,
    };
  }
  if (!group) return null;
  if (isSceneGroup(group)) return { holds: 'scenes', group };
  return group.holds.kind === 'zone'
    ? { holds: 'zone', group, zoneId: group.holds.zoneId }
    : { holds: 'grid', group };
}

export function useAssignFieldName(): string {
  return useAssignSubject()?.holds ?? 'grid';
}
