import type { Meta, StoryObj } from '@storybook/react-vite';
import { PerformCueButton } from './PerformCueButton';

const meta = {
  title: 'Molecules/Hardware/PerformCueButton',
  component: PerformCueButton,
  parameters: { layout: 'centered' },
  decorators: [
    (Story) => (
      <div style={{ width: 63, padding: 4, background: 'var(--ui-panel)' }}>
        <Story />
      </div>
    ),
  ],
  args: {
    row: 0,
    onPress: () => {},
    onRelease: () => {},
  },
} satisfies Meta<typeof PerformCueButton>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Without a name it shows the number of its row. */
export const Idle: Story = {};

/** A track waits for the beat. */
export const Waiting: Story = {
  args: { row: 11, waiting: true },
};

/** No track has a clip in this row. */
export const Quiet: Story = {
  args: { row: 6, quiet: true },
};

export const Named: Story = {
  args: { row: 2, name: 'Drop' },
};

/** The tooltip has the whole name. */
export const LongName: Story = {
  args: { row: 4, name: 'Breakdown before the drop' },
};
