import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { CommitTextArea } from './CommitTextArea';

const meta = {
  title: 'Atoms/Controls/CommitTextArea',
  component: CommitTextArea,
  parameters: { layout: 'centered' },
  args: {
    value: 'Soft breathing on the beat; with Spread one light after the other.',
    onCommit: () => {},
    className: 'value-field value-field--wide value-field--text-area',
    ariaLabel: 'Effect description',
  },
  decorators: [
    (Story) => (
      <div style={{ width: 260, padding: 12 }}>
        <Story />
      </div>
    ),
  ],
  render: function Render(args) {
    const [value, setValue] = useState(args.value);
    return <CommitTextArea {...args} value={value} onCommit={setValue} />;
  },
} satisfies Meta<typeof CommitTextArea>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Enter breaks the line, a click away commits. */
export const Default: Story = {};

export const Empty: Story = { args: { value: '' } };
