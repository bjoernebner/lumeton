import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { tabFocus } from '../../.storybook/play';
import { SearchInput } from './SearchInput';

const meta = {
  title: 'Atoms/Controls/SearchInput',
  component: SearchInput,
  parameters: { layout: 'centered' },
  args: { value: '', placeholder: 'Search', ariaLabel: 'Search', onChange: () => {} },
  decorators: [
    (Story) => (
      <div style={{ width: 220 }}>
        <Story />
      </div>
    ),
  ],
  render: function Render(args) {
    const [value, setValue] = useState(args.value);
    return <SearchInput {...args} value={value} onChange={setValue} />;
  },
} satisfies Meta<typeof SearchInput>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Empty: Story = {};

/** Escape or the cross empties it. */
export const Filled: Story = {
  args: { value: 'pulse' },
};

/** Keyboard focus (Tab) shows the focus ring. */
export const Focused: Story = {
  play: tabFocus,
};
