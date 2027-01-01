import { CommitField } from '../../atoms/CommitField';
import { SettingRow } from '../../atoms/SettingRow';
import { SettingText } from '../../atoms/SettingText';
import type { Capability, FixtureType, MotionAxis } from '../../protocol/wireTypes';
import { travelOf, withTravel } from '../../show/capabilityEdits';
import { PieceSection } from './ChannelRows';

const DEGREES_CHECK = {
  field: 'Degrees',
  refusal: (text: string) =>
    text.trim() === '' || Number.isFinite(Number(text.trim().replace('°', '')))
      ? null
      : 'write degrees, like 540.',
};

/** How far an axis turns. Without a value the head stays at home. */
function TravelRow({
  name,
  axis,
  readOnly,
  onChange,
}: {
  name: 'pan' | 'tilt';
  axis: MotionAxis;
  readOnly: boolean;
  onChange: (axis: MotionAxis) => void;
}) {
  const travel = travelOf(axis);
  const text = travel === null ? '' : `${Math.round(travel * 100) / 100}°`;
  return (
    <SettingRow
      label="travel"
      title="How far the head turns from one DMX end to the other"
      value={
        readOnly ? (
          <SettingText figure>{text}</SettingText>
        ) : (
          <CommitField
            className="value-field"
            value={text}
            ariaLabel={`Travel of ${name} in degrees`}
            title="How far the head turns from one DMX end to the other; empty keeps it home"
            check={DEGREES_CHECK}
            onCommit={(entry) => {
              const typed = entry.trim().replace('°', '');
              onChange(withTravel(axis, typed === '' ? null : Number(typed)));
            }}
          />
        )
      }
    />
  );
}

export function MotionFields({
  fixtureType,
  capability,
  readOnly,
  onChange,
}: {
  fixtureType: FixtureType;
  capability: Extract<Capability, { kind: 'motion' }>;
  readOnly: boolean;
  onChange: (next: Capability) => void;
}) {
  const axes = (['pan', 'tilt'] as const).flatMap((name) => {
    const axis = capability[name];
    return axis ? [{ name, axis }] : [];
  });
  return axes.map(({ name, axis }) => (
    <PieceSection
      key={name}
      fixtureType={fixtureType}
      capabilityId={capability.id}
      head={name}
      range={axis.range}
      readOnly={readOnly}
      onChange={(range) => onChange({ ...capability, [name]: { ...axis, range } })}
      remove={{
        title: `Remove ${name}`,
        limit: axes.length <= 1 ? 'A motion keeps at least one axis.' : null,
        onRemove: () => {
          const { [name]: _gone, ...kept } = capability;
          onChange(kept);
        },
      }}
    >
      <TravelRow
        name={name}
        axis={axis}
        readOnly={readOnly}
        onChange={(next) => onChange({ ...capability, [name]: next })}
      />
    </PieceSection>
  ));
}
