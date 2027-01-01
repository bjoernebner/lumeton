import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { tabFocus } from '../../.storybook/play';
import { OnOffSwitch } from './OnOffSwitch';

const meta = {
  title: 'Atoms/Controls/OnOffSwitch',
  component: OnOffSwitch,
  parameters: { layout: 'centered' },
  args: { on: false, ariaLabel: 'Invert pan', onChange: () => {} },
  render: function Render(args) {
    const [on, setOn] = useState(args.on);
    return <OnOffSwitch {...args} on={on} onChange={setOn} />;
  },
} satisfies Meta<typeof OnOffSwitch>;
export default meta;
type Story = StoryObj<typeof meta>;

/** The label of its row says what it switches. */
export const Off: Story = {};

export const On: Story = {
  args: { on: true },
};

/** Keyboard focus (Tab) shows the focus ring. */
export const Focused: Story = {
  play: tabFocus,
};
