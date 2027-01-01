import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { ChannelFader } from './ChannelFader';

const meta = {
  title: 'Molecules/Hardware/ChannelFader',
  component: ChannelFader,
  parameters: { layout: 'centered' },
  args: {
    value: 0.5,
    color: 'var(--ui-accent-amber)',
    ariaLabel: 'Blend of Front Dim',
    onChange: () => {},
    onChangeEnd: () => {},
    onReset: () => {},
  },
  render: function Render(args) {
    const [value, setValue] = useState(args.value);
    return <ChannelFader {...args} value={value} onChange={setValue} onReset={() => setValue(1)} />;
  },
} satisfies Meta<typeof ChannelFader>;
export default meta;
type Story = StoryObj<typeof meta>;

/** In the color of the track. */
export const Blend: Story = {};

export const MasterDim: Story = {
  args: { value: 0.8, color: 'var(--ui-ink)', ariaLabel: 'Master Dim' },
};

export const AtZero: Story = { args: { value: 0 } };
