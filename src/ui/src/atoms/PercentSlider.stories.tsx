import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { tabFocus } from '../../.storybook/play';
import { PercentSlider } from './PercentSlider';

const meta = {
  title: 'Atoms/Controls/PercentSlider',
  component: PercentSlider,
  parameters: { layout: 'centered' },
  args: { value: 1, onChange: () => {} },
  decorators: [
    (Story) => (
      <div style={{ width: 180 }}>
        <Story />
      </div>
    ),
  ],
  render: function Render(args) {
    const [value, setValue] = useState(args.value);
    return <PercentSlider {...args} value={value} onChange={setValue} />;
  },
} satisfies Meta<typeof PercentSlider>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Full: Story = {};

export const Half: Story = {
  args: { value: 0.5 },
};

export const Zero: Story = {
  args: { value: 0 },
};

/** In a row that belongs to a track. */
export const TrackColor: Story = {
  args: { value: 0.4, fill: 'var(--ui-accent-violet)' },
};

/** Over all hues. */
export const Hue: Story = {
  args: {
    value: 0.62,
    track: 'linear-gradient(90deg, #f00, #ff0 17%, #0f0 33%, #0ff 50%, #00f 67%, #f0f 83%, #f00)',
  },
};

/** The value follows a curve. */
export const Locked: Story = {
  args: { value: 0.5, locked: true },
};

/** A painted track keeps a mark at the value. */
export const LockedHue: Story = {
  args: {
    value: 0.62,
    locked: true,
    track: 'linear-gradient(90deg, #f00, #ff0 17%, #0f0 33%, #0ff 50%, #00f 67%, #f0f 83%, #f00)',
  },
};

/** Keyboard focus (Tab) shows the focus ring. */
export const Focused: Story = {
  play: tabFocus,
};

/** A motion fills from the middle. */
export const Centered: Story = {
  args: { value: 0.7, centered: true },
};
