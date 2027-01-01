import type { Meta, StoryObj } from '@storybook/react-vite';
import { MissingMark } from './MissingMark';

const meta = {
  title: 'Atoms/Glyphs/MissingMark',
  component: MissingMark,
  parameters: { layout: 'centered' },
} satisfies Meta<typeof MissingMark>;
export default meta;
type Story = StoryObj<typeof meta>;

/** On a node, in the Browser and in the Inspector. */
export const Default: Story = {};
