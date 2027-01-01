import type { Meta, StoryObj } from '@storybook/react-vite';
import { PerformPad } from './PerformPad';

const meta = {
  title: 'Molecules/Hardware/PerformPad',
  component: PerformPad,
  parameters: { layout: 'centered' },
  decorators: [
    (Story) => (
      <div
        style={{
          width: 136,
          padding: 4,
          background: 'var(--ui-panel-ground)',
          ['--track-color' as string]: 'var(--ui-accent-teal)',
        }}
      >
        <Story />
      </div>
    ),
  ],
  args: {
    name: 'Circle',
    play: 'loop',
    onLaunch: () => {},
    onPick: () => {},
    onAdd: () => {},
  },
} satisfies Meta<typeof PerformPad>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Only the start cell on the left launches it. */
export const Filled: Story = {};

export const Playing: Story = {
  args: {
    playing: true,
    progress: (
      <span className="perform-pad-progress-track">
        <span className="perform-pad-progress" style={{ transform: 'translateX(-60%)' }} />
      </span>
    ),
  },
};

/** Half way to the beat. */
export const Waiting: Story = {
  args: {
    waiting: true,
    countIn: <span className="perform-pad-count-in" style={{ transform: 'scaleY(0.5)' }} />,
  },
};

export const Once: Story = {
  args: { play: 'once' },
};

/** Goes on to the clip below. */
export const Next: Story = {
  args: { play: 'next' },
};

/** Goes on to the clip above. */
export const Previous: Story = {
  args: { play: 'previous' },
};

export const Picked: Story = {
  args: { picked: true },
};

/** A double-click adds a clip. */
export const Empty: Story = {
  args: { name: null },
};

/** The target for Ctrl+V. */
export const EmptyPicked: Story = {
  args: { name: null, picked: true },
};

/** Where it would land. */
export const Dragged: Story = {
  args: { dragged: true },
};

/** The dragged effect would replace the content of the clip. */
export const DropTarget: Story = { args: { dropTarget: true } };

/** The dragged effect would make a new clip. */
export const EmptyDropTarget: Story = { args: { name: null, dropTarget: true } };

export const LongName: Story = { args: { name: 'Pan Sweep over the crowd' } };
