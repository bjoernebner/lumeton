import type { Meta, StoryObj } from '@storybook/react-vite';
import { DisclosureChevron } from './DisclosureChevron';

const meta = {
  title: 'Atoms/Hardware/DisclosureChevron',
  component: DisclosureChevron,
  parameters: { layout: 'centered' },
  args: { open: true },
  decorators: [
    (Story) => (
      <span style={{ color: 'var(--ui-ink)' }}>
        <Story />
      </span>
    ),
  ],
} satisfies Meta<typeof DisclosureChevron>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Open: Story = {};

export const Closed: Story = {
  args: { open: false },
};
