import type { Meta, StoryObj } from '@storybook/react-vite';
import { ClipFace } from './ClipFace';

const meta = {
  title: 'Molecules/Hardware/ClipFace',
  component: ClipFace,
  parameters: { layout: 'centered' },
  args: {
    clip: { length: 32, fadeIn: 2, fadeOut: 4 },
    name: 'Color Chase',
    color: 'var(--ui-accent-red)',
    beatPx: 9,
    height: 28,
    silent: false,
    overridden: false,
  },
  render: (args) => (
    <div
      style={{
        position: 'relative',
        width: args.clip.length * args.beatPx,
        height: args.height,
      }}
    >
      <ClipFace {...args} />
    </div>
  ),
} satisfies Meta<typeof ClipFace>;
export default meta;
type Story = StoryObj<typeof meta>;

/** The name starts after the fade-in. */
export const WithFades: Story = {};

/** On a muted track, or with another one on Solo. */
export const Silent: Story = { args: { silent: true } };

/** A perform clip plays on the track instead. */
export const Overridden: Story = { args: { overridden: true } };

export const OverriddenSilent: Story = { args: { overridden: true, silent: true } };

/** The name is cut short. */
export const Short: Story = {
  args: { clip: { length: 6, fadeIn: 1, fadeOut: 1 }, name: 'Color Gradient' },
};

export const WithoutFades: Story = {
  args: {
    clip: { length: 16, fadeIn: 0, fadeOut: 0 },
    name: 'Pulse',
    color: 'var(--ui-accent-amber)',
  },
};
