import { ListRow } from '../../atoms/ListRow';
import { NameWithSuffix } from '../../atoms/NameWithSuffix';
import { SettingRow } from '../../atoms/SettingRow';
import { SettingText } from '../../atoms/SettingText';
import { siblingNumbers } from '../../lib/siblingNames';
import { SettingSection } from '../../molecules/SettingSection';
import type { Fixture, Stage } from '../../protocol/wireTypes';
import { pickedText, pickTreeOf, type Picked } from '../../show/lampPick';
import { numberSpan } from '../../show/typeTree';
import { useUiStore } from '../../state/uiStore';

/** For several selected fixtures or lamps: how many, and their types. They have no common value to edit. */
export function LampsInspectorBody({ picks, stage }: { picks: readonly Picked[]; stage: Stage }) {
  const fixtureIds = new Set(picks.map((picked) => picked.fixtureId));
  const fixtures = stage.fixtures
    .filter((fixture) => fixtureIds.has(fixture.id))
    .toSorted((a, b) => a.number - b.number);
  return (
    <div className="setting-form">
      <SettingSection>
        <SettingRow label="selected">
          <SettingText>{pickedText(pickTreeOf(stage), picks)}</SettingText>
        </SettingRow>
      </SettingSection>
      <PickedTypes fixtures={fixtures} stage={stage} />
    </div>
  );
}

/** In the order of the stage. */
function PickedTypes({ fixtures, stage }: { fixtures: readonly Fixture[]; stage: Stage }) {
  const openFixtureType = useUiStore((s) => s.openFixtureType);
  const numbers = siblingNumbers(stage.fixtureTypes);
  const typed = stage.fixtureTypes.flatMap((fixtureType) => {
    const ofType = fixtures.filter((fixture) => fixture.fixtureTypeId === fixtureType.id);
    return ofType.length > 0 ? [{ fixtureType, ofType }] : [];
  });
  const untyped = fixtures.filter((fixture) => fixture.fixtureTypeId === null);
  const fixtureNumbers = (some: readonly Fixture[]) =>
    numberSpan(some.map((fixture) => fixture.number));
  return (
    <SettingSection head="types">
      <ul className="list-rows" aria-label="Types of the selected fixtures">
        {typed.map(({ fixtureType, ofType }) => (
          <ListRow
            key={fixtureType.id}
            name={<NameWithSuffix name={fixtureType.name} number={numbers.get(fixtureType.id)} />}
            value={fixtureNumbers(ofType)}
            title={`Open ${fixtureType.name} in type`}
            onClick={() => openFixtureType(fixtureType.id)}
          />
        ))}
        {untyped.length > 0 ? <ListRow name="none" value={fixtureNumbers(untyped)} /> : null}
      </ul>
    </SettingSection>
  );
}
