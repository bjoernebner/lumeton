import type { Meta, StoryObj } from '@storybook/react-vite';
import { NameField } from './NameField';

const meta = {
  title: 'Molecules/Controls/NameField',
  component: NameField,
  decorators: [
    (Story) => (
      <div style={{ width: 240, padding: 8, background: 'var(--ui-panel)' }}>
        <Story />
      </div>
    ),
  ],
  args: {
    value: 'Club Stage',
    className: 'value-field value-field--wide',
    ariaLabel: 'Name',
    onCommit: () => {},
  },
} satisfies Meta<typeof NameField>;
export default meta;
type Story = StoryObj<typeof meta>;

/** An empty name is refused, and the Log says why. */
export const Default: Story = {};
