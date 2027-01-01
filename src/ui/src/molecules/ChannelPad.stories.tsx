import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { ChannelPad } from './ChannelPad';

const meta = {
  title: 'Molecules/Hardware/ChannelPad',
  component: ChannelPad,
  parameters: { layout: 'centered' },
  args: { pressed: false, label: 'Mute', onToggle: () => {}, children: 'M' },
  render: function Render(args) {
    const [on, setOn] = useState(args.pressed);
    return <ChannelPad {...args} pressed={on} onToggle={() => setOn((v) => !v)} />;
  },
} satisfies Meta<typeof ChannelPad>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Mute: Story = {};

export const MuteOn: Story = {
  args: { pressed: true },
};

export const SoloOn: Story = {
  args: { pressed: true, label: 'Solo', children: 'S' },
};

/** The group plays only in the blind mix, on the stage view. */
export const BlindOn: Story = {
  args: { pressed: true, label: 'Blind', children: 'B' },
};
