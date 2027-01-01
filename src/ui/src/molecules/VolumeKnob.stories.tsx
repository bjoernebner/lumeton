import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { VolumeKnob } from './VolumeKnob';

const meta = {
  title: 'Molecules/Hardware/VolumeKnob',
  component: VolumeKnob,
  parameters: { layout: 'centered' },
  args: {
    legend: 'volume',
    mute: { muted: false, mutedLegend: 'muted', title: 'Mute audio', onToggle: () => {} },
    value: 0.8,
    ariaLabel: 'Audio volume',
    onChange: () => {},
  },
  render: function Render(args) {
    const [value, setValue] = useState(args.value);
    const [muted, setMuted] = useState(args.mute.muted);
    return (
      <VolumeKnob
        {...args}
        value={muted ? 0 : value}
        onChange={(next) => {
          setMuted(false);
          setValue(next);
        }}
        mute={{
          ...args.mute,
          muted,
          title: muted ? 'Unmute audio' : 'Mute audio',
          onToggle: () => setMuted(!muted),
        }}
      />
    );
  },
} satisfies Meta<typeof VolumeKnob>;
export default meta;
type Story = StoryObj<typeof meta>;

/** The word is the mute key. */
export const Volume: Story = {};

/** The knob stands at 0, but the volume stays stored. */
export const Muted: Story = { args: { mute: { ...meta.args.mute, muted: true } } };

/** The tempo comes from outside, so the audio of the program is silent. */
export const Resting: Story = {
  args: { rest: 'The audio rests while Lumeton follows MIDI clock' },
};
