import type { Meta, StoryObj } from '@storybook/react-vite';
import { FoldAllGlyph } from './FoldAllGlyph';

const meta = {
  title: 'Atoms/Glyphs/FoldAllGlyph',
  component: FoldAllGlyph,
  parameters: { layout: 'centered' },
  args: { fold: false },
} satisfies Meta<typeof FoldAllGlyph>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Unfold: Story = {};
export const Fold: Story = { args: { fold: true } };
