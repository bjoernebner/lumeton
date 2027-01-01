import { useAllGroups } from '../../state/useShowViews';
import { ListRow } from '../../atoms/ListRow';
import { NameWithSuffix } from '../../atoms/NameWithSuffix';
import { siblingNumbers } from '../../lib/siblingNames';
import { byGroupType } from '../../show/groupTypes';
import { SettingSection } from '../../molecules/SettingSection';
import type { Group } from '../../protocol/wireTypes';
import { useUiStore } from '../../state/uiStore';
import { accentColorCss } from '../../theme/colorPalette';

/** The groups that hold a capability. A click opens one. */
export function InGroupsBlock({ groups }: { groups: readonly Group[] }) {
  const openGroup = useUiStore((s) => s.openGroup);
  const numbers = siblingNumbers(useAllGroups(), byGroupType);
  if (groups.length === 0) return null;
  return (
    <SettingSection head="in groups">
      <ul className="list-rows" aria-label="Groups that hold the capability">
        {groups.map((group) => (
          <ListRow
            key={group.id}
            name={<NameWithSuffix name={group.name} number={numbers.get(group.id)} />}
            accent={accentColorCss(group.color)}
            title={`Open ${group.name} in assign`}
            onClick={() => openGroup(group.id)}
          />
        ))}
      </ul>
    </SettingSection>
  );
}
