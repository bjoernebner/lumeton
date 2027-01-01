import type { Meta, StoryObj } from '@storybook/react-vite';
import { PlayModeGlyph } from './PlayModeGlyph';

const meta = {
  title: 'Atoms/Glyphs/PlayModeGlyph',
  component: PlayModeGlyph,
  parameters: { layout: 'centered' },
  decorators: [
    (Story) => (
      <span style={{ color: 'var(--ui-ink)' }}>
        <Story />
      </span>
    ),
  ],
  args: { play: 'loop' },
} satisfies Meta<typeof PlayModeGlyph>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Once: Story = { args: { play: 'once' } };

export const Loop: Story = {};

/** Goes on to the clip below. */
export const Next: Story = { args: { play: 'next' } };

/** Goes on to the clip above. */
export const Previous: Story = { args: { play: 'previous' } };
