import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { NumberField } from './NumberField';

const meta = {
  title: 'Molecules/Controls/NumberField',
  component: NumberField,
  parameters: { layout: 'centered' },
  args: { value: 65, min: 0, max: 100, ariaLabel: 'Value', onChange: () => {} },
  decorators: [
    (Story) => (
      <div style={{ width: 68 }}>
        <Story />
      </div>
    ),
  ],
  render: function Render(args) {
    const [value, setValue] = useState(args.value);
    return <NumberField {...args} value={value} onChange={setValue} />;
  },
} satisfies Meta<typeof NumberField>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Drag it, use the wheel or the arrow keys, or double-click to type. */
export const Plain: Story = {};

/** A typed `140` becomes `100 %`. */
export const Percent: Story = { args: { value: 40, unit: '%' } };

export const Milliseconds: Story = { args: { value: 220, min: 1, max: 60000, unit: 'ms' } };

export const Degrees: Story = { args: { value: 190, min: -360, max: 360, unit: '°' } };

/** With a swatch, wrapping around past 360. */
export const Hue: Story = {
  args: {
    value: 225,
    min: 0,
    max: 360,
    step: 2,
    unit: '°',
    wrap: true,
    swatch: (hue: number) => `hsl(${hue} 100% 50%)`,
  },
};

/** A step is 0.1, with Shift 0.01. */
export const Meters: Story = {
  args: { value: 2.5, min: -10, max: 10, step: 0.1, decimals: 2, unit: 'm' },
};

/** The value follows a curve. */
export const Locked: Story = { args: { value: 180, unit: 'ms', locked: true } };

/** On graph cards and in the rail. */
export const Small: Story = { args: { value: 40, unit: '%', form: 'small' } };

/** It cannot go any further. */
export const AtTheLimit: Story = { args: { value: 100, unit: '%' } };
