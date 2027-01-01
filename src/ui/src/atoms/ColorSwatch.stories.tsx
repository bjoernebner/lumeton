import type { Meta, StoryObj } from '@storybook/react-vite';
import { ColorSwatch } from './ColorSwatch';

const meta = {
  title: 'Atoms/Pickers/ColorSwatch',
  component: ColorSwatch,
  parameters: { layout: 'centered' },
  args: { color: 'var(--ui-accent-amber)' },
} satisfies Meta<typeof ColorSwatch>;
export default meta;
type Story = StoryObj<typeof meta>;

/** The color of a group in a list. */
export const Default: Story = {};
