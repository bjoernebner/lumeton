import { byGroupType } from '../../show/groupTypes';
import { ListRow } from '../../atoms/ListRow';
import { NameWithSuffix } from '../../atoms/NameWithSuffix';
import { SettingRow } from '../../atoms/SettingRow';
import { SettingText } from '../../atoms/SettingText';
import { stageReach } from '../../show/stageBounds';
import { siblingNumbers } from '../../lib/siblingNames';
import { NumberField } from '../../molecules/NumberField';
import { NumberFieldGroup, NumberFieldPartText } from '../../molecules/NumberFieldGroup';
import { SettingSection } from '../../molecules/SettingSection';
import type { StageBox, StagePoint } from '../../protocol/wireTypes';
import { groupsInZone, zoneBoxOnStage } from '../../show/zones';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage, useAllGroups } from '../../state/useShowViews';
import { accentColorCss } from '../../theme/colorPalette';

/** Per 4px of a drag. */
const CORNER_STEP_M = 0.1;

const CORNER_AXES = [
  {
    axis: 'x',
    title: 'across the stage, + to the right as the audience sees it (m)',
  },
  { axis: 'y', title: 'into the stage, + upstage (m)' },
  { axis: 'z', title: 'height above the stage floor (m)' },
] as const;

/**
 * The box of a zone on the active stage, and its groups. Without a box the corners are those of the stage,
 * and a change draws one. `All` is read-only.
 */
export function ZoneInspectorBody({ zoneId }: { zoneId: string | null }) {
  const stage = useActiveStage();
  const groupsOnStages = useEngineStore((s) => s.groupsOnStages);
  const box = zoneBoxOnStage(groupsOnStages, stage, zoneId);
  return (
    <div className="setting-form">
      <SettingSection>
        <CornerRows zoneId={zoneId} box={box ?? null} />
      </SettingSection>
      <UsedBySection zoneId={zoneId} />
    </div>
  );
}

/** A corner stops at the other one, so the box can get flat but never inverted. */
function CornerRows({ zoneId, box }: { zoneId: string | null; box: StageBox | null }) {
  const stage = useActiveStage();
  const reach = stageReach(stage);
  const row = (corner: 'from' | 'to') => {
    const label = corner === 'from' ? 'left, front, bottom corner' : 'right, back, top corner';
    if (!box) {
      return (
        <SettingRow label={corner} title={`The ${label} of the box`}>
          <SettingText>none</SettingText>
        </SettingRow>
      );
    }
    const point = box[corner];
    return (
      <SettingRow label={corner} title={`The ${label} of the box`} stacked>
        <NumberFieldGroup ariaLabel={`Box ${corner} in meters`}>
          {CORNER_AXES.map(({ axis, title }) =>
            zoneId === null ? (
              <NumberFieldPartText key={axis} partName={axis} title={title}>
                {point[axis].toFixed(2)}
              </NumberFieldPartText>
            ) : (
              <NumberField
                key={axis}
                form="part"
                partName={axis}
                value={point[axis]}
                min={corner === 'from' ? reach[axis].min : box.from[axis]}
                max={corner === 'from' ? box.to[axis] : reach[axis].max}
                decimals={2}
                step={CORNER_STEP_M}
                ariaLabel={`Box ${corner} ${axis}`}
                title={title}
                onChange={(meters) =>
                  commands.setZoneBox(zoneId, {
                    ...box,
                    [corner]: { ...point, [axis]: meters } satisfies StagePoint,
                  })
                }
              />
            ),
          )}
        </NumberFieldGroup>
      </SettingRow>
    );
  };
  return (
    <>
      {row('from')}
      {row('to')}
    </>
  );
}

function UsedBySection({ zoneId }: { zoneId: string | null }) {
  const groups = useAllGroups();
  const openGroup = useUiStore((s) => s.openGroup);
  const numbers = siblingNumbers(groups, byGroupType);
  const users = groupsInZone(groups, zoneId);
  if (users.length === 0) return null;
  return (
    <SettingSection head="used by">
      <ul className="list-rows" aria-label="Groups that hold the zone">
        {users.map((group) => (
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
