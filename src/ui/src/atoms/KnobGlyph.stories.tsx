import type { Meta, StoryObj } from '@storybook/react-vite';
import { KnobGlyph } from './KnobGlyph';

const meta = {
  title: 'Atoms/Glyphs/KnobGlyph',
  component: KnobGlyph,
  parameters: { layout: 'centered' },
  decorators: [
    (Story) => (
      <span style={{ color: 'var(--ui-ink)' }}>
        <Story />
      </span>
    ),
  ],
} satisfies Meta<typeof KnobGlyph>;
export default meta;
type Story = StoryObj<typeof meta>;

export const OnPanel: Story = {};
