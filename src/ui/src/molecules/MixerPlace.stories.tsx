import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { ChannelFader } from './ChannelFader';
import { ChannelPad } from './ChannelPad';
import { Knob } from './Knob';
import { MixerPlace } from './MixerPlace';

const meta = {
  title: 'Molecules/Hardware/MixerPlace',
  component: MixerPlace,
  parameters: { layout: 'centered' },
  decorators: [(Story) => <div style={{ width: 148 }}>{Story()}</div>],
} satisfies Meta<typeof MixerPlace>;
export default meta;
type Story = StoryObj<typeof meta>;

/** In the full strip. The value is inverted because the knob is turned. */
export const Scale: Story = {
  render: function Render() {
    const [share, setShare] = useState(0.5);
    const value = `${Math.round(share * 200)}%`;
    return (
      <MixerPlace legend={{ name: 'scale', value, neutral: share === 0.5 }}>
        <Knob
          value={share}
          defaultValue={0.5}
          step={0.005}
          valueText={value}
          accent="var(--ui-accent-cyan)"
          ariaLabel="scale"
          onChange={setShare}
        />
      </MixerPlace>
    );
  },
};

/** In the compact strip. */
export const Compact: Story = {
  decorators: [(Story) => <div style={{ width: 68 }}>{Story()}</div>],
  args: {
    compact: true,
    legend: { name: 'scale', value: '80%', neutral: false },
    children: (
      <Knob
        small
        value={0.4}
        defaultValue={0.5}
        step={0.005}
        valueText="80%"
        accent="var(--ui-accent-cyan)"
        ariaLabel="Scale"
        onChange={() => {}}
      />
    ),
  },
};

const KEYS = (
  <>
    <ChannelPad pressed={false} label="Mute" title="Mute off" onToggle={() => {}}>
      M
    </ChannelPad>
    <ChannelPad pressed label="Solo" title="Solo on" onToggle={() => {}}>
      S
    </ChannelPad>
    <ChannelPad pressed={false} label="Blind" title="Blind off" onToggle={() => {}}>
      B
    </ChannelPad>
  </>
);

/** The line of Blend in the compact strip. */
export const CompactWithKeys: Story = {
  decorators: [(Story) => <div style={{ width: 136, display: 'grid' }}>{Story()}</div>],
  args: {
    compact: true,
    fader: true,
    legend: { name: 'blend', value: '100%', neutral: true },
    keys: KEYS,
    children: (
      <Knob
        level
        small
        value={1}
        defaultValue={1}
        step={0.01}
        valueText="100%"
        accent="var(--ui-accent-cyan)"
        ariaLabel="blend"
        onChange={() => {}}
      />
    ),
  },
};

/** As high as the fader place needs. */
const inFaderPlace: NonNullable<Story['decorators']> = (Story) => (
  <div style={{ display: 'flex', height: 190 }}>{Story()}</div>
);

/** With `M S B` at the foot of the field. */
export const Blend: Story = {
  decorators: [inFaderPlace],
  render: function Render() {
    const [share, setShare] = useState(0.8);
    const value = `${Math.round(share * 100)}%`;
    return (
      <MixerPlace fader legend={{ name: 'blend', value, neutral: share === 1 }} keys={KEYS}>
        <ChannelFader
          value={share}
          color="var(--ui-accent-cyan)"
          ariaLabel="Blend"
          onChange={setShare}
          onChangeEnd={() => {}}
          onReset={() => setShare(1)}
        />
      </MixerPlace>
    );
  },
};

/** A Scene track has no Blend, only the keys. */
export const SceneKeys: Story = {
  decorators: [inFaderPlace],
  args: { fader: true, keys: KEYS },
};
