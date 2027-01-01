import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { inMixerPlace } from '../../.storybook/mixer';
import { Knob } from './Knob';

const meta = {
  title: 'Molecules/Hardware/Knob',
  component: Knob,
  parameters: { layout: 'centered' },
  decorators: [inMixerPlace],
  args: {
    value: 0.5,
    defaultValue: 0.5,
    step: 0.005,
    valueText: '100%',
    accent: 'var(--ui-accent-cyan)',
    ariaLabel: 'scale',
    onChange: () => {},
  },
  render: function Render(args) {
    const [value, setValue] = useState(args.value);
    return (
      <Knob {...args} value={value} valueText={`${Math.round(value * 200)}%`} onChange={setValue} />
    );
  },
} satisfies Meta<typeof Knob>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Neutral: Story = {};

/** The band runs from the middle to the left. */
export const TurnedDown: Story = { args: { value: 0.3 } };

/** The master belongs to no track. */
export const Master: Story = { args: { accent: 'var(--ui-ink)', value: 0.7 } };

export const FullyUp: Story = { args: { value: 1 } };
