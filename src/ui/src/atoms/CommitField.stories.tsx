import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { tabFocus } from '../../.storybook/play';
import { CommitField } from './CommitField';

const meta = {
  title: 'Atoms/Controls/CommitField',
  component: CommitField,
  parameters: { layout: 'centered' },
  args: { value: 'Club Stage', onCommit: () => {}, className: 'value-field', ariaLabel: 'Name' },
  decorators: [
    (Story) => (
      <div style={{ width: 200, padding: 12 }}>
        <Story />
      </div>
    ),
  ],
  render: function Render(args) {
    const [value, setValue] = useState(args.value);
    return <CommitField {...args} value={value} onCommit={setValue} />;
  },
} satisfies Meta<typeof CommitField>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Enter or a click away commits, Escape resets. */
export const Default: Story = {};

/** A refused text jumps back, and the Log says why. */
export const Checked: Story = {
  args: {
    value: '4/4',
    ariaLabel: 'Meter',
    check: {
      field: 'Meter',
      refusal: (text) =>
        /^\d+\/\d+$/.test(text) ? null : 'write numerator/denominator, like 7/8.',
    },
  },
};

/** With its placeholder. */
export const Empty: Story = {
  args: { value: '', placeholder: 'Manufacturer', ariaLabel: 'Fixture type manufacturer' },
};

export const LongText: Story = {
  args: { value: 'Musikzentrum Hannover, the big hall upstairs' },
};

export const Disabled: Story = {
  args: { value: '3', disabled: true, ariaLabel: 'Channel' },
};

/** With a line at its foot. */
export const Focused: Story = {
  play: tabFocus,
};
