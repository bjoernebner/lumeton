import type { Meta, StoryObj } from '@storybook/react-vite';
import { PinGlyph } from './PinGlyph';

const meta = {
  title: 'Atoms/Glyphs/PinGlyph',
  component: PinGlyph,
  parameters: { layout: 'centered' },
  args: { kind: 'percent' },
} satisfies Meta<typeof PinGlyph>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Percent: Story = {};

/** A whole number, e.g. the width of a chase. */
export const Step: Story = { args: { kind: 'step' } };

/** Given by the Place, taken by a chase. */
export const LightIndex: Story = { args: { kind: 'lightIndex' } };

export const Plugged: Story = { args: { plugged: true } };

export const NeedsWire: Story = { args: { kind: 'lightIndex', needsWire: true } };
