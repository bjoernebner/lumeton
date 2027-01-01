import type { FixtureType } from '../../protocol/wireTypes';
import type { TypeNode } from '../../show/typeTree';
import { useSelection } from '../../state/useShowViews';

/** Null while the type itself is shown. */
export function useSelectedInType(fixtureType: FixtureType): TypeNode | null {
  const selection = useSelection();
  return selection?.kind === 'fixtureType' && selection.fixtureTypeId === fixtureType.id
    ? selection.inside
    : null;
}
