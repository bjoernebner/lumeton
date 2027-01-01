import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { tabFocus } from '../../.storybook/play';
import { SplitHandle } from './SplitHandle';

const meta = {
  title: 'Atoms/Layout/SplitHandle',
  component: SplitHandle,
  parameters: { layout: 'padded' },
  decorators: [
    (Story) => (
      <div style={{ width: 320, display: 'flex', flexDirection: 'column' }}>
        <Story />
      </div>
    ),
  ],
  render: function Render(args) {
    const [value, setValue] = useState(args.value);
    return (
      <>
        <SplitHandle {...args} value={value} onResize={setValue} />
        <div style={{ height: value * 24, background: 'var(--ui-panel-raised)' }} />
      </>
    );
  },
} satisfies Meta<typeof SplitHandle>;
export default meta;
type Story = StoryObj<typeof meta>;

/** A double-click resets it to two rows. */
export const Rows: Story = {
  args: {
    value: 2,
    min: 1,
    max: 8,
    step: 1,
    ariaLabel: 'Rows below',
    onResize: () => {},
    onDrag: () => {},
    onReset: () => {},
  },
};

/** Like the edge of the Browser. */
export const Upright: Story = {
  args: { ...Rows.args, orientation: 'upright', ariaLabel: 'Width of the list' },
  render: function Render(args) {
    const [value, setValue] = useState(args.value);
    return (
      <div style={{ display: 'flex', height: 120 }}>
        <div style={{ width: value * 24, background: 'var(--ui-panel-raised)' }} />
        <SplitHandle {...args} value={value} onResize={setValue} />
      </div>
    );
  },
};

/** The arrow keys move it. */
export const Focused: Story = {
  args: Rows.args,
  play: tabFocus,
};
