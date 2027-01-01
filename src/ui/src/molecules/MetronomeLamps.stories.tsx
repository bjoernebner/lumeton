import type { Meta, StoryObj } from '@storybook/react-vite';
import { MetronomeLamps } from './MetronomeLamps';

const meta = {
  title: 'Molecules/Hardware/MetronomeLamps',
  component: MetronomeLamps,
  parameters: { layout: 'centered' },
  args: {
    beatInBar: 0,
    playing: true,
  },
} satisfies Meta<typeof MetronomeLamps>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Both lamps. */
export const BarFlash: Story = {
  args: { beatInBar: 0.05, playing: true },
};

/** Only the second lamp. */
export const BeatFlash: Story = {
  args: { beatInBar: 1.05, playing: true },
};

/** Between two beats, or stopped. */
export const Idle: Story = {
  args: { beatInBar: 0, playing: false },
};
