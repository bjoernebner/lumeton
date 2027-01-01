import type { Meta, StoryObj } from '@storybook/react-vite';
import { OutputLamp } from './OutputLamp';

const meta = {
  title: 'Atoms/Hardware/OutputLamp',
  component: OutputLamp,
  parameters: { layout: 'centered' },
  args: { tone: 'quiet', word: 'dmx off' },
} satisfies Meta<typeof OutputLamp>;
export default meta;
type Story = StoryObj<typeof meta>;

/** No output carries the show. */
export const Preview: Story = {};

export const Live: Story = {
  args: { tone: 'live', word: 'dmx live' },
};

/** In the Settings. */
export const LiveWithRate: Story = {
  args: { tone: 'live', word: 'dmx live', framesPerSecond: 40 },
};

/** The interface was unplugged. */
export const Away: Story = {
  args: { tone: 'away', word: 'not connected' },
};

export const Error: Story = {
  args: { tone: 'error', word: 'dmx error' },
};

/** Flashes once for each change of the count. */
export const MidiFlash: Story = {
  args: { tone: 'quiet', word: 'midi', flashCount: 1 },
};

export const MidiNotFound: Story = {
  args: { tone: 'away', word: 'midi' },
};

export const RemoteOn: Story = {
  args: { tone: 'live', word: 'remote' },
};
