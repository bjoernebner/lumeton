import { PercentSlider } from '../../atoms/PercentSlider';
import { SettingRow } from '../../atoms/SettingRow';
import { NumberField } from '../../molecules/NumberField';
import { readOfShare, shareOfRead } from '../../lib/readUnits';
import { commands } from '../../state/commands';
import { useShownMixerValue } from '../../state/connectedStores';
import type { EffectGroup } from '../../show/groupTypes';
import { accentColorCss } from '../../theme/colorPalette';

/** The same value as the fader in the mixer. */
export function GroupBlendRow({ group }: { group: EffectGroup }) {
  const blend = useShownMixerValue({ knob: 'blend', groupId: group.id }, group.content.mix.blend);
  const set = (share: number) => commands.setBlend(group.id, share);
  return (
    <SettingRow
      label="blend"
      title="How strongly the track covers the tracks above it, in every program"
      value={
        <NumberField
          value={readOfShare('level', blend)}
          min={0}
          max={100}
          unit="%"
          live
          ariaLabel={`Blend of ${group.name}`}
          onChange={(percent) => set(shareOfRead('level', percent))}
          onChangeEnd={commands.endGesture}
        />
      }
    >
      <PercentSlider
        value={blend}
        fill={accentColorCss(group.color)}
        ariaLabel={`Blend of ${group.name}`}
        onChange={set}
        onChangeEnd={commands.endGesture}
      />
    </SettingRow>
  );
}
