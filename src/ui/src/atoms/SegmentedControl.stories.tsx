import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { tabFocus } from '../../.storybook/play';
import { SegmentedControl } from './SegmentedControl';

const meta = {
  title: 'Atoms/Controls/SegmentedControl',
  component: SegmentedControl,
  parameters: { layout: 'centered' },
  args: {
    options: [
      { value: 'factory', label: 'factory' },
      { value: 'user', label: 'user' },
      { value: 'show', label: 'show' },
    ],
    selected: 'show',
    ariaLabel: 'Source',
    onSelect: () => {},
  },
  decorators: [
    (Story) => (
      <div style={{ width: 220 }}>
        <Story />
      </div>
    ),
  ],
  render: function Render(args) {
    const [selected, setSelected] = useState(args.selected);
    return <SegmentedControl {...args} selected={selected} onSelect={setSelected} />;
  },
} satisfies Meta<typeof SegmentedControl>;
export default meta;
type Story = StoryObj<typeof meta>;

export const ThreeOptions: Story = {};

export const TwoOptions: Story = {
  args: {
    options: [
      { value: 'keep', label: 'keep' },
      { value: 'stretch', label: 'stretch' },
    ],
    selected: 'keep',
    ariaLabel: 'Aspect of x and y',
  },
};

/** `midi` before an input is chosen. */
export const OneInactive: Story = {
  args: {
    options: [
      { value: 'markers', label: 'markers' },
      { value: 'tap', label: 'tap' },
      { value: 'midiClock', label: 'midi', inactive: 'Choose a device first' },
      { value: 'link', label: 'link' },
    ],
    selected: 'markers',
    ariaLabel: 'Where the tempo comes from',
  },
};

/** Long names shorten, equal names get a number. */
export const LongNames: Story = {
  args: {
    options: [
      { value: 'blend', label: 'Blend' },
      { value: 'brightness', label: 'Brightness of the wave' },
      { value: 'level', label: 'Level' },
      { value: 'level2', label: 'Level', number: 2 },
    ],
    selected: 'brightness',
    ariaLabel: 'Curve',
  },
};

/** Keyboard focus (Tab) shows the focus ring. */
export const Focused: Story = {
  play: tabFocus,
};
