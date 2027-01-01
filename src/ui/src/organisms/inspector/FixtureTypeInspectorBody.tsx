import { CommitField } from '../../atoms/CommitField';
import { ListRow } from '../../atoms/ListRow';
import { SettingRow } from '../../atoms/SettingRow';
import { SettingText } from '../../atoms/SettingText';
import { patchAddressText } from '../../show/fixturePatch';
import { oneLine } from '../../lib/textFields';
import { NumberField } from '../../molecules/NumberField';
import { NumberFieldGroup } from '../../molecules/NumberFieldGroup';
import { SettingSection } from '../../molecules/SettingSection';
import type { AxisLengths, FixturePart, FixtureType } from '../../protocol/wireTypes';
import { channelCountOf } from '../../show/fixtureParts';
import { findTypeNode, type TypeNode } from '../../show/typeTree';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage, useSourceFile } from '../../state/useShowViews';
import { CapabilityFields } from './CapabilityFields';
import { DefaultsTable } from './DefaultsTable';
import { LibraryFixtureTypeRows } from './LibraryFixtureTypeRows';

const AXIS_TITLES: Record<keyof AxisLengths, string> = {
  x: '+ to the right',
  y: '+ upstage',
  z: '+ up',
};

/** Per 4px of a drag. */
const LENGTH_STEP_M = 0.01;

/** Along the fixture's own axes. */
function AxisLengthRows({
  label,
  title,
  what,
  lengths,
  onChange,
}: {
  label: string;
  title: string;
  what: string;
  lengths: AxisLengths;
  onChange: (lengths: AxisLengths) => void;
}) {
  return (
    <SettingRow label={label} title={title} stacked>
      <NumberFieldGroup ariaLabel={what}>
        {(['x', 'y', 'z'] as const).map((axis) => (
          <NumberField
            key={axis}
            form="part"
            partName={axis}
            value={lengths[axis]}
            decimals={2}
            step={LENGTH_STEP_M}
            ariaLabel={`${what} ${axis}`}
            title={`${axis}: ${AXIS_TITLES[axis]} (m)`}
            onChange={(value) => onChange({ ...lengths, [axis]: value })}
          />
        ))}
      </NumberFieldGroup>
    </SettingRow>
  );
}

function TypeFields({ fixtureType }: { fixtureType: FixtureType }) {
  const maxChannels = useEngineStore((s) => s.catalog.fixtureType.maxChannels);
  const filePresent = useSourceFile(fixtureType)?.present ?? false;
  return (
    <>
      <SettingSection>
        <SettingRow label="manufacturer">
          <CommitField
            value={fixtureType.manufacturer}
            className="value-field value-field--wide"
            placeholder="Manufacturer"
            ariaLabel="Fixture type manufacturer"
            sanitize={oneLine}
            onCommit={(manufacturer) =>
              commands.setFixtureTypeManufacturer(fixtureType.id, manufacturer)
            }
          />
        </SettingRow>
        <SourceRows fixtureType={fixtureType} filePresent={filePresent} />
        <SettingRow
          label="channels"
          title="The DMX addresses a fixture of this type listens on"
          value={
            <NumberField
              value={channelCountOf(fixtureType)}
              min={0}
              max={maxChannels}
              ariaLabel="Channels of the type"
              onChange={(count) => commands.setChannelCount(fixtureType.id, count)}
            />
          }
        />
      </SettingSection>
      <DefaultsTable key={fixtureType.id} fixtureType={fixtureType} />
    </>
  );
}

/** The file of an imported type. Says so if the file is not on this computer. */
export function SourceRows({
  fixtureType,
  filePresent,
}: {
  fixtureType: FixtureType;
  filePresent: boolean;
}) {
  const { source } = fixtureType;
  if (!source) return null;
  return (
    <>
      <SettingRow label="file" title={source.fileName}>
        <SettingText title={source.fileName}>{source.fileName}</SettingText>
      </SettingRow>
      {filePresent ? null : (
        <SettingRow label="" title={`Lumeton reads it from Sources/${source.fileHash}`}>
          <SettingText>not on this computer</SettingText>
        </SettingRow>
      )}
    </>
  );
}

function PartFields({ fixtureType, part }: { fixtureType: FixtureType; part: FixturePart }) {
  const set = (fields: Parameters<typeof commands.setFixtureTypePartFields>[2]) =>
    commands.setFixtureTypePartFields(fixtureType.id, part.id, fields);
  return (
    <>
      <SettingSection>
        <AxisLengthRows
          label="offset"
          title="From the center of its parent to its own center (m)"
          what="Offset"
          lengths={part.offset}
          onChange={(offset) => set({ offset })}
        />
        <SettingRow
          label="rotation"
          title="Against its parent, at rest, in degrees around the fixture's own axes"
          stacked
        >
          <NumberFieldGroup ariaLabel="Rotation in degrees">
            {(['x', 'y', 'z'] as const).map((axis) => (
              <NumberField
                key={axis}
                form="part"
                partName={axis}
                value={part.rotation[axis]}
                unit="°"
                ariaLabel={`Rotation ${axis}`}
                title={axis}
                onChange={(degrees) => set({ rotation: { ...part.rotation, [axis]: degrees } })}
              />
            ))}
          </NumberFieldGroup>
        </SettingRow>
      </SettingSection>
    </>
  );
}

/**
 * The type itself, or the part or capability selected inside it. `readOnly` is for library types
 * (`LibraryFixtureTypeRows`).
 */
export function FixtureTypeInspectorBody({
  fixtureType,
  inside,
  readOnly = false,
}: {
  fixtureType: FixtureType;
  inside: TypeNode | null;
  readOnly?: boolean;
}) {
  return (
    <div className="setting-form">
      {readOnly ? (
        <LibraryFixtureTypeRows fixtureType={fixtureType} inside={inside} />
      ) : inside ? (
        <TypeNodeFields fixtureType={fixtureType} node={inside} />
      ) : (
        <>
          <TypeFields fixtureType={fixtureType} />
          <UsedByBlock fixtureType={fixtureType} />
        </>
      )}
    </div>
  );
}

/** The fixtures of this type. A click selects one in `patch`. */
function UsedByBlock({ fixtureType }: { fixtureType: FixtureType }) {
  const { fixtures } = useActiveStage();
  const selectFixture = useUiStore((s) => s.selectFixture);
  const users = fixtures
    .filter((fixture) => fixture.fixtureTypeId === fixtureType.id)
    .toSorted((a, b) => a.number - b.number);
  if (users.length === 0) return null;
  return (
    <SettingSection head="used by">
      <ul className="list-rows" aria-label={`Fixtures of ${fixtureType.name}`}>
        {users.map((fixture) => (
          <ListRow
            key={fixture.id}
            name={fixture.number}
            value={patchAddressText(fixture.startAddress)}
            title={`Open fixture ${fixture.number} in patch`}
            onClick={() => selectFixture(fixture.id)}
          />
        ))}
      </ul>
    </SettingSection>
  );
}

function TypeNodeFields({ fixtureType, node }: { fixtureType: FixtureType; node: TypeNode }) {
  const found = findTypeNode(fixtureType, node);
  switch (found?.kind) {
    case undefined:
      return null;
    case 'part':
      return <PartFields fixtureType={fixtureType} part={found.part} />;
    case 'capability':
      return (
        <CapabilityFields
          key={found.capability.id}
          fixtureType={fixtureType}
          capability={found.capability}
        />
      );
  }
}
