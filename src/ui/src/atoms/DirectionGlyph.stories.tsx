import type { Meta, StoryObj } from '@storybook/react-vite';
import { DirectionGlyph } from './DirectionGlyph';

const meta = {
  title: 'Atoms/Glyphs/DirectionGlyph',
  component: DirectionGlyph,
  parameters: { layout: 'centered' },
  decorators: [
    (Story) => (
      <span style={{ color: 'var(--ui-ink)' }}>
        <Story />
      </span>
    ),
  ],
  args: { direction: 'forward' },
} satisfies Meta<typeof DirectionGlyph>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Forward: Story = {};

export const Reverse: Story = { args: { direction: 'reverse' } };

export const CenterOut: Story = { args: { direction: 'centerOut' } };

export const EdgesIn: Story = { args: { direction: 'edgesIn' } };
