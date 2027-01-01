import type { ReactNode } from 'react';
import { Button } from '../../atoms/Button';
import { CommitField } from '../../atoms/CommitField';
import { ReverseGlyph } from '../../atoms/ReverseGlyph';
import { SettingRow } from '../../atoms/SettingRow';
import { SettingText } from '../../atoms/SettingText';
import { WarningMark } from '../../atoms/WarningMark';
import { cx } from '../../lib/cx';
import { NumberField } from '../../molecules/NumberField';
import { NumberFieldGroup } from '../../molecules/NumberFieldGroup';
import { SettingSection } from '../../molecules/SettingSection';
import type { ChannelRange, Channels, FixtureType } from '../../protocol/wireTypes';
import { chWith, rangeOnCh } from '../../show/capabilityEdits';
import { chBytes, chFull } from '../../show/fixtureParts';
import { warnedCapabilityId, warnedChannel, warningLines } from '../../show/fixtureWarnings';
import { useEngineStore } from '../../state/connectedStores';
import { LimitedKey } from './LimitedKey';

const BYTE_CHECK = {
  field: 'Channel',
  refusal: (text: string) =>
    text.trim() === '' || /^\d+$/.test(text.trim()) ? null : 'write a whole number, like 12.',
};

/** The fine or the micro byte; empty removes it. With `needs` it cannot be typed. */
function BytePart({
  name,
  channel,
  needs,
  onCommit,
}: {
  name: 'fine' | 'micro';
  channel: number | undefined;
  /** Why the byte cannot be typed now, as a tooltip. */
  needs?: string | undefined;
  onCommit: (channel: number | null) => void;
}) {
  return (
    <label
      className={cx(
        'number-field number-field--part is-text-part',
        needs !== undefined && 'is-inactive',
      )}
      title={needs ?? `${name} byte`}
    >
      <CommitField
        className="number-field-input"
        value={channel === undefined ? '' : String(channel)}
        placeholder="none"
        disabled={needs !== undefined}
        ariaLabel={`Channel ${name} byte`}
        check={BYTE_CHECK}
        onCommit={(text) => onCommit(text === '' ? null : Number(text))}
      />
    </label>
  );
}

/**
 * The channels of an address, from 1: coarse, fine and micro. A warning about one of them is shown at the
 * label.
 */
export function ChRow({
  fixtureType,
  capabilityId,
  ch,
  readOnly,
  onChange,
}: {
  fixtureType: FixtureType;
  capabilityId: string;
  ch: Channels;
  readOnly: boolean;
  onChange: (ch: Channels) => void;
}) {
  const warnings = useEngineStore((s) => s.fixtureTypeWarnings);
  const bytes = chBytes(ch);
  const warning = warningLines(fixtureType, warnings, (problem) => {
    const channel = warnedChannel(problem);
    return (
      warnedCapabilityId(problem) === capabilityId && channel !== null && bytes.includes(channel)
    );
  });
  const maxChannels = useEngineStore((s) => s.catalog.fixtureType.maxChannels);
  const glyph = warning ? <WarningMark title={warning} /> : undefined;
  const title =
    'The channels it writes, counted from 1: coarse, and for 16 or 24 bit fine and micro';
  if (readOnly) {
    return (
      <SettingRow
        label="ch"
        glyph={glyph}
        title={title}
        value={<SettingText figure>{bytes.join('+')}</SettingText>}
      />
    );
  }
  return (
    <SettingRow label="ch" glyph={glyph} title={title}>
      <NumberFieldGroup ariaLabel="Channel">
        <NumberField
          form="part"
          value={ch.coarse}
          min={1}
          max={maxChannels}
          ariaLabel="Channel coarse byte"
          title="coarse byte"
          onChange={(channel) => onChange(chWith(ch, 'coarse', channel))}
        />
        <BytePart
          name="fine"
          channel={ch.fine}
          onCommit={(channel) => onChange(chWith(ch, 'fine', channel))}
        />
        <BytePart
          name="micro"
          channel={ch.micro}
          needs={ch.fine === undefined ? 'A micro byte needs a fine byte' : undefined}
          onCommit={(channel) => onChange(chWith(ch, 'micro', channel))}
        />
      </NumberFieldGroup>
    </SettingRow>
  );
}

/**
 * The DMX values in the full resolution of the address. The key swaps the two ends, so the capability runs
 * backward.
 */
export function RangeRow({
  range,
  readOnly,
  onChange,
}: {
  range: ChannelRange;
  readOnly: boolean;
  onChange: (range: ChannelRange) => void;
}) {
  const title = 'The DMX values it runs over, from 0 % to 100 %';
  if (readOnly) {
    return (
      <SettingRow label="range" title={title}>
        <SettingText figure>{`${range.dmxFrom} to ${range.dmxTo}`}</SettingText>
      </SettingRow>
    );
  }
  const full = chFull(range.ch);
  const end = (key: 'dmxFrom' | 'dmxTo', partName: string) => (
    <NumberField
      form="part"
      partName={partName}
      value={range[key]}
      min={0}
      max={full}
      ariaLabel={`Range ${partName}`}
      title={`${partName}: the DMX value, 0 to ${full}`}
      onChange={(value) => onChange({ ...range, [key]: value })}
    />
  );
  return (
    <SettingRow
      label="range"
      title={title}
      fieldKey={
        <Button
          look="field"
          title="Reverse: swaps the two ends"
          onClick={() => onChange({ ...range, dmxFrom: range.dmxTo, dmxTo: range.dmxFrom })}
        >
          <ReverseGlyph />
        </Button>
      }
    >
      <NumberFieldGroup ariaLabel="Range" fromTo>
        {end('dmxFrom', 'from')}
        {end('dmxTo', 'to')}
      </NumberFieldGroup>
    </SettingRow>
  );
}

/** The head, channels and range of an axis or a mixer color. */
export function PieceSection({
  fixtureType,
  capabilityId,
  head,
  range,
  readOnly,
  onChange,
  remove,
  children,
}: {
  fixtureType: FixtureType;
  capabilityId: string;
  head: ReactNode;
  range: ChannelRange;
  readOnly: boolean;
  onChange: (range: ChannelRange) => void;
  /** `limit` is the reason why it cannot be removed. */
  remove?: { title: string; limit: string | null; onRemove: () => void };
  children?: ReactNode;
}) {
  const keys =
    remove && !readOnly ? (
      <LimitedKey title={remove.title} limit={remove.limit} onClick={remove.onRemove}>
        -
      </LimitedKey>
    ) : undefined;
  return (
    <SettingSection head={head} keys={keys}>
      <ChRow
        fixtureType={fixtureType}
        capabilityId={capabilityId}
        ch={range.ch}
        readOnly={readOnly}
        onChange={(ch) => onChange(rangeOnCh(range, ch))}
      />
      <RangeRow range={range} readOnly={readOnly} onChange={onChange} />
      {children}
    </SettingSection>
  );
}
