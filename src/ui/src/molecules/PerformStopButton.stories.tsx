import type { Meta, StoryObj } from '@storybook/react-vite';
import { PerformStopButton } from './PerformStopButton';

const meta = {
  title: 'Molecules/Hardware/PerformStopButton',
  component: PerformStopButton,
  parameters: { layout: 'centered' },
  args: { word: 'stop', title: 'Stop Front Dim', waiting: false, onStop: () => {} },
} satisfies Meta<typeof PerformStopButton>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Playing: Story = {};

/** The stop waits for the next beat. */
export const Waiting: Story = { args: { waiting: true } };

/** Nothing to stop. */
export const Idle: Story = { args: { disabled: true } };

/** Stops every track of Perform. */
export const StopPerform: Story = {
  args: { word: 'stop perform', title: 'Stop all perform clips' },
};
