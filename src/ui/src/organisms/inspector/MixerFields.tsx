import { useState } from 'react';
import { SegmentedControl, type SegmentedOption } from '../../atoms/SegmentedControl';
import { SettingMark } from '../../atoms/SettingMark';
import { SettingRow } from '../../atoms/SettingRow';
import { SettingText } from '../../atoms/SettingText';
import { hsCss } from '../../lib/hsCss';
import { menuWords } from '../../lib/labels';
import { ContextMenu } from '../../molecules/ContextMenu';
import { SettingSection } from '../../molecules/SettingSection';
import type { Capability, ColorSpace, FixtureType, MixerColor } from '../../protocol/wireTypes';
import { mixerColorHs, mixerColorWord } from '../../show/settingColors';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { PieceSection } from './ChannelRows';

const colorMark = (mixerColor: MixerColor) => (
  <SettingMark look={{ kind: 'color', css: hsCss(mixerColorHs(mixerColor)) }} />
);

const COLOR_SPACES: readonly SegmentedOption<ColorSpace>[] = [
  { value: 'rgb', label: 'rgb' },
  { value: 'cmy', label: 'cmy' },
];

/** The colors of a color mixer. `+ color` adds one on the first free channel. */
export function MixerFields({
  fixtureType,
  capability,
  readOnly,
  onChange,
}: {
  fixtureType: FixtureType;
  capability: Extract<Capability, { kind: 'colorMixer' }>;
  readOnly: boolean;
  onChange: (next: Capability) => void;
}) {
  const known = useEngineStore((s) => s.catalog.fixtureType.mixerColors);
  const [menuAt, setMenuAt] = useState<{ x: number; y: number } | null>(null);
  const present = known.filter((mixerColor) => capability.ranges[mixerColor] !== undefined);
  const missing = known.filter((mixerColor) => capability.ranges[mixerColor] === undefined);
  return (
    <>
      <SettingSection>
        <SettingRow
          label="space"
          title="Red, green and blue add light; cyan, magenta and yellow take it away"
        >
          {readOnly ? (
            <SettingText>{capability.colorSpace}</SettingText>
          ) : (
            <SegmentedControl
              options={COLOR_SPACES}
              selected={capability.colorSpace}
              ariaLabel="Color space"
              onSelect={(colorSpace) => onChange({ ...capability, colorSpace })}
            />
          )}
        </SettingRow>
      </SettingSection>
      {present.map((mixerColor) => {
        const range = capability.ranges[mixerColor];
        return range ? (
          <PieceSection
            key={mixerColor}
            fixtureType={fixtureType}
            capabilityId={capability.id}
            head={
              <span className="mixer-color-head">
                {colorMark(mixerColor)}
                {mixerColorWord(mixerColor)}
              </span>
            }
            range={range}
            readOnly={readOnly}
            onChange={(next) =>
              onChange({ ...capability, ranges: { ...capability.ranges, [mixerColor]: next } })
            }
            remove={{
              title: `Remove ${mixerColorWord(mixerColor)}`,
              limit: present.length <= 1 ? 'A color mixer keeps at least one color.' : null,
              onRemove: () => {
                const { [mixerColor]: _gone, ...ranges } = capability.ranges;
                onChange({ ...capability, ranges });
              },
            }}
          />
        ) : null;
      })}
      {missing.length > 0 && !readOnly ? (
        <SettingSection>
          <button
            type="button"
            className="mixer-add"
            title="Another color on the first free channel"
            onClick={(e) => {
              const { left, bottom } = e.currentTarget.getBoundingClientRect();
              setMenuAt({ x: left, y: bottom + 2 });
            }}
          >
            + color
          </button>
        </SettingSection>
      ) : null}
      {menuAt ? (
        <ContextMenu
          x={menuAt.x}
          y={menuAt.y}
          items={missing.map((mixerColor) => ({
            label: menuWords(mixerColorWord(mixerColor)),
            icon: colorMark(mixerColor),
            onSelect: () => commands.addMixerColor(fixtureType.id, capability.id, mixerColor),
          }))}
          onClose={() => setMenuAt(null)}
        />
      ) : null}
    </>
  );
}
