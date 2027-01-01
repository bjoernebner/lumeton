import type { Meta, StoryObj } from '@storybook/react-vite';
import { CycleGlyph } from './CycleGlyph';

const meta = {
  title: 'Atoms/Glyphs/CycleGlyph',
  component: CycleGlyph,
  parameters: { layout: 'centered' },
  decorators: [
    (Story) => (
      <span style={{ color: 'var(--ui-ink)' }}>
        <Story />
      </span>
    ),
  ],
} satisfies Meta<typeof CycleGlyph>;
export default meta;
type Story = StoryObj<typeof meta>;

export const OnPanel: Story = {};
