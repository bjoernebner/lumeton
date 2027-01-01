import type { Meta, StoryObj } from '@storybook/react-vite';
import { CurveGlyph } from './CurveGlyph';

const meta = {
  title: 'Atoms/Glyphs/CurveGlyph',
  component: CurveGlyph,
  parameters: { layout: 'centered' },
} satisfies Meta<typeof CurveGlyph>;
export default meta;
type Story = StoryObj<typeof meta>;

/** After the name of a clip with a curve. */
export const Default: Story = {};
