import type { Meta, StoryObj } from '@storybook/react-vite';
import { Lamp } from './Lamp';

const meta = {
  title: 'Atoms/Hardware/Lamp',
  component: Lamp,
  parameters: { layout: 'centered' },
  args: { on: true },
} satisfies Meta<typeof Lamp>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Lit: Story = {};

export const Unlit: Story = {
  args: { on: false },
};
