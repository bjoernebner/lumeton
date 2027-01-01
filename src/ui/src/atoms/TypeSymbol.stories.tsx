import type { Meta, StoryObj } from '@storybook/react-vite';
import { TypeSymbol } from './TypeSymbol';

const meta = {
  title: 'Atoms/Glyphs/TypeSymbol',
  component: TypeSymbol,
  parameters: { layout: 'centered' },
} satisfies Meta<typeof TypeSymbol>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Dim: Story = {
  args: { type: 'dim' },
};

export const Color: Story = {
  args: { type: 'color' },
};

export const Motion: Story = {
  args: { type: 'motion' },
};

export const Scene: Story = {
  args: { type: 'scene' },
};

export const Generic: Story = {
  args: { type: 'generic' },
};

/** A capability outside of Dim, Color and Motion, e.g. a strobe. */
export const FixtureCapability: Story = {
  args: { type: 'fixture' },
};
