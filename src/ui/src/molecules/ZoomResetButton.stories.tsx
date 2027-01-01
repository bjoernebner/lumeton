import type { Meta, StoryObj } from '@storybook/react-vite';
import { ZoomResetButton } from './ZoomResetButton';

const meta = {
  title: 'Molecules/Controls/ZoomResetButton',
  component: ZoomResetButton,
  parameters: { layout: 'centered' },
  args: { pct: 100, onReset: () => {} },
} satisfies Meta<typeof ZoomResetButton>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

export const ZoomedIn: Story = {
  args: { pct: 150 },
};
