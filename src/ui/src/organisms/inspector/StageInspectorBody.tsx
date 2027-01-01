import { SettingRow } from '../../atoms/SettingRow';
import { SettingText } from '../../atoms/SettingText';
import { NumberField } from '../../molecules/NumberField';
import { NumberFieldGroup } from '../../molecules/NumberFieldGroup';
import { SettingSection } from '../../molecules/SettingSection';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage, useOpenLibraryStage } from '../../state/useShowViews';
import { stageMinimum } from '../../show/stageBounds';

const SIDES = ['width', 'depth', 'height'] as const;

type Side = (typeof SIDES)[number];

function formatMeters(meters: number): string {
  return String(Number(meters.toFixed(2)));
}

/** "Fixture 3", "Fixture 3 and 6", "Fixture 1, 2 and 3". */
function fixtureList(numbers: readonly number[]): string {
  const listed =
    numbers.length === 1
      ? String(numbers[0])
      : `${numbers.slice(0, -1).join(', ')} and ${numbers[numbers.length - 1]}`;
  return `Fixture ${listed}`;
}

/** Names the minimum and the fixtures that limit it. */
function sideTitle(side: Side, minimum: { meters: number; fixtureNumbers: readonly number[] }) {
  const what = `${side} of the stage (m)`;
  if (minimum.fixtureNumbers.length === 0) return what;
  return `${what}, at least ${formatMeters(minimum.meters)} m for ${fixtureList(minimum.fixtureNumbers)}`;
}

/** Per 4px of a drag. */
const SIDE_STEP_M = 0.5;

/**
 * The size of the stage, which is only edited in `patch`. A side cannot shrink past a fixture. `fromLibrary`
 * shows it read-only.
 */
export function StageInspectorBody({ fromLibrary }: { fromLibrary: boolean }) {
  const active = useActiveStage();
  const read = useOpenLibraryStage();
  const stage = fromLibrary && read ? read : active;
  const inUse = useUiStore((s) => s.workspace !== 'patch');

  const minStageSize = useEngineStore((s) => s.catalog.show.minStageSize);
  const minimum = stageMinimum(stage, minStageSize);

  if (inUse) return null;
  if (fromLibrary) {
    return (
      <div className="setting-form">
        <SettingSection>
          <SettingRow label="size" stacked>
            <SettingText figure>
              {SIDES.map((side) => `${side.charAt(0)} ${stage[side].toFixed(2)}`).join(' · ')}
            </SettingText>
          </SettingRow>
        </SettingSection>
      </div>
    );
  }
  return (
    <div className="setting-form">
      <SettingSection>
        <SettingRow label="size" stacked>
          <NumberFieldGroup ariaLabel="Stage size in meters">
            {SIDES.map((side) => (
              <NumberField
                key={side}
                form="part"
                partName={side.charAt(0)}
                value={stage[side]}
                min={minimum[side].meters}
                decimals={2}
                step={SIDE_STEP_M}
                ariaLabel={`Stage ${side}`}
                title={sideTitle(side, minimum[side])}
                onChange={(meters) => commands.setStageSize({ [side]: meters })}
              />
            ))}
          </NumberFieldGroup>
        </SettingRow>
      </SettingSection>
    </div>
  );
}
