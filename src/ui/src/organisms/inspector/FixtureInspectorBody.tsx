import { SettingHint } from '../../atoms/SettingHint';
import { SettingRow } from '../../atoms/SettingRow';
import { fixtureTypeOf } from '../../show/fixtureDisplay';
import {
  patchAddressAtPlace,
  patchAddressPlace,
  patchAddressText,
  patchOf,
  patchProblemText,
  typedPatchAddress,
} from '../../show/fixturePatch';
import { stageReach } from '../../show/stageBounds';
import { siblingNumbers } from '../../lib/siblingNames';
import { NumberField } from '../../molecules/NumberField';
import { NumberFieldGroup, NumberFieldPartText } from '../../molecules/NumberFieldGroup';
import { SettingSection } from '../../molecules/SettingSection';
import { SelectInput } from '../../molecules/SelectInput';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage, useStageFixtures } from '../../state/useShowViews';
import type { Fixture } from '../../protocol/wireTypes';

/**
 * Another DMX mode is another type. The capabilities then leave their groups. The check passes its own
 * `onChange`.
 */
export function FixtureTypeRow({
  fixture,
  link,
  onChange = commands.setFixtureType,
}: {
  fixture: Fixture;
  link?: { title: string; onOpen: () => void } | undefined;
  onChange?: (fixtureId: string, fixtureTypeId: string) => void;
}) {
  const fixtureTypes = useActiveStage().fixtureTypes;
  const typeNumbers = siblingNumbers(fixtureTypes);
  const options = [
    ...(fixture.fixtureTypeId === null ? [{ value: '', label: 'none' }] : []),
    ...fixtureTypes.map((type) => ({
      value: type.id,
      label: type.name,
      number: typeNumbers.get(type.id),
    })),
  ];
  return (
    <SettingRow label="type">
      <SelectInput
        value={fixture.fixtureTypeId ?? ''}
        ariaLabel="Fixture type"
        options={options}
        link={link}
        onChange={(id) => {
          if (id && id !== fixture.fixtureTypeId) onChange(fixture.id, id);
        }}
      />
    </SettingRow>
  );
}

/** Per 4px of a drag. */
const POSITION_STEP_M = 0.1;

const POSITION_AXES = [
  { axis: 'x', title: 'x: across the stage, + to the right as the audience sees it (m)' },
  { axis: 'y', title: 'y: into the stage, + upstage (m)' },
  { axis: 'z', title: 'z: height above the stage floor (m)' },
] as const;

/** About the stage axes, as in MVR. Unrotated, the fixture hangs and beams down. */
const ROTATION_AXES = [
  {
    axis: 'rotationXDeg',
    name: 'x',
    title: 'x: tilts the beam toward upstage; 180° stands the fixture up',
  },
  {
    axis: 'rotationYDeg',
    name: 'y',
    title: "y: tilts the beam toward the audience's left, after x",
  },
  {
    axis: 'rotationZDeg',
    name: 'z',
    title: 'z: turns the body counterclockwise seen from above, after x and y; which way it faces',
  },
] as const;

/**
 * A fixture has no name; lists call it by its number and type. Its parts and channels belong to the fixture
 * type.
 */
export function FixtureInspectorBody({ fixture }: { fixture: Fixture }) {
  const patch = useEngineStore((s) => patchOf(s.fixturePatches, fixture.id));
  const rules = useEngineStore((s) => s.catalog.show);
  const stage = useActiveStage();
  const fixtureTypes = stage.fixtureTypes;
  const rig = useStageFixtures();
  const reach = stageReach(stage);
  const openFixtureType = useUiStore((s) => s.openFixtureType);
  const typed = fixture.fixtureTypeId !== null;
  const fixtureType = fixtureTypeOf(fixtureTypes, fixture);
  const problem = patch?.problem;
  const update = (change: Parameters<typeof commands.updateFixture>[1]) =>
    commands.updateFixture(fixture.id, change);

  return (
    <div className="setting-form">
      <SettingSection>
        <SettingRow
          label="number"
          title="What the fixture is called by, unique in the show"
          value={
            <NumberField
              value={fixture.number}
              min={rules.firstFixtureNumber}
              max={rules.lastFixtureNumber}
              ariaLabel="Fixture number"
              title={`Fixture number (${rules.firstFixtureNumber}…${rules.lastFixtureNumber}), unique in the show`}
              onChange={(number) => update({ number })}
            />
          }
        />
        <FixtureTypeRow
          fixture={fixture}
          link={
            fixtureType
              ? {
                  title: `Open ${fixtureType.name} in type`,
                  onOpen: () => openFixtureType(fixtureType.id),
                }
              : undefined
          }
        />
        {typed ? (
          <SettingRow label="address" title="The universe addresses the fixture takes">
            <NumberFieldGroup ariaLabel="Addresses" fromTo>
              <NumberField
                form="part"
                partName="from"
                value={patchAddressPlace(fixture.startAddress, stage.universes, rules.lastAddress)}
                min={rules.firstAddress}
                max={stage.universes.length * rules.lastAddress}
                format={(place) =>
                  patchAddressText(patchAddressAtPlace(place, stage.universes, rules.lastAddress))
                }
                parse={(text) => {
                  const typed = typedPatchAddress(text, rules.lastAddress);
                  return typed && stage.universes.includes(typed.universe)
                    ? patchAddressPlace(typed, stage.universes, rules.lastAddress)
                    : null;
                }}
                onUnparsedText={(text) => {
                  const typed = typedPatchAddress(text, rules.lastAddress);
                  if (typed && !stage.universes.includes(typed.universe)) {
                    commands.patchFixtureInNewUniverse(fixture.id, typed);
                  }
                }}
                ariaLabel="Start address"
                title={`DMX start address as universe.address (${stage.universes[0]}.${rules.firstAddress}…${stage.universes[stage.universes.length - 1]}.${rules.lastAddress})`}
                onChange={(place) =>
                  update({
                    startAddress: patchAddressAtPlace(place, stage.universes, rules.lastAddress),
                  })
                }
              />
              {patch?.addresses ? (
                <NumberFieldPartText
                  partName="to"
                  title="The last address; it follows from the type"
                >
                  {patchAddressText({
                    universe: patch.addresses.universe,
                    address: patch.addresses.last,
                  })}
                </NumberFieldPartText>
              ) : null}
            </NumberFieldGroup>
          </SettingRow>
        ) : null}
        {problem && problem.kind !== 'noFixtureType' ? (
          <SettingHint>{patchProblemText(problem, rig)}.</SettingHint>
        ) : null}
      </SettingSection>
      <SettingSection>
        <SettingRow label="position" stacked>
          <NumberFieldGroup ariaLabel="Position in meters">
            {POSITION_AXES.map(({ axis, title }) => (
              <NumberField
                key={axis}
                form="part"
                partName={axis}
                value={fixture[axis]}
                min={reach[axis].min}
                max={reach[axis].max}
                decimals={2}
                step={POSITION_STEP_M}
                ariaLabel={`Fixture position ${axis}`}
                title={title}
                onChange={(meters) => update({ [axis]: meters })}
              />
            ))}
          </NumberFieldGroup>
        </SettingRow>
        <SettingRow stacked label="rotation">
          <NumberFieldGroup ariaLabel="Rotation in degrees">
            {ROTATION_AXES.map(({ axis, name, title }) => (
              <NumberField
                key={axis}
                form="part"
                partName={name}
                value={fixture[axis]}
                unit="°"
                ariaLabel={`Fixture ${axis}`}
                title={title}
                onChange={(degrees) => update({ [axis]: degrees })}
              />
            ))}
          </NumberFieldGroup>
        </SettingRow>
      </SettingSection>
    </div>
  );
}
