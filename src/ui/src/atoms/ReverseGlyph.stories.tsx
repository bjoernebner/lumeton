import type { Meta, StoryObj } from '@storybook/react-vite';
import { ReverseGlyph } from './ReverseGlyph';

const meta = {
  title: 'Atoms/Glyphs/ReverseGlyph',
  component: ReverseGlyph,
  parameters: { layout: 'centered' },
} satisfies Meta<typeof ReverseGlyph>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
