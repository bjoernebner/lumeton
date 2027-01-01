import type { Meta, StoryObj } from '@storybook/react-vite';
import { InlineEdit } from './InlineEdit';

const meta = {
  title: 'Molecules/Controls/InlineEdit',
  component: InlineEdit,
  decorators: [
    (Story) => (
      <div style={{ width: 240, padding: 8, background: 'var(--ui-panel-raised)' }}>
        <Story />
      </div>
    ),
  ],
  args: {
    label: 'Front Dim',
    onRename: () => {},
    onDone: () => {},
  },
} satisfies Meta<typeof InlineEdit>;
export default meta;
type Story = StoryObj<typeof meta>;

/** The name is selected, so typing replaces it. */
export const Rename: Story = {};
