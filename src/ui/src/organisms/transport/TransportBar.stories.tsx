import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { ownFrame } from '../../../.storybook/ownFrame';
import type { ShowMessage, TempoSource } from '../../protocol/wireTypes';
import { TransportBar } from './TransportBar';

const withTempoFrom =
  (tempo: TempoSource) =>
  (message: ShowMessage): ShowMessage => ({
    ...message,
    session: { ...message.session, prefs: { ...message.session.prefs, tempo } },
  });

const meta = {
  title: 'Organisms/Transport/TransportBar',
  component: TransportBar,
  parameters: { layout: 'fullscreen', ...ownFrame(80) },
  render: () => (
    <div style={{ minWidth: 1366 }}>
      <TransportBar />
    </div>
  ),
} satisfies Meta<typeof TransportBar>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Standing: Story = { decorators: [inExampleShow()] };

export const Playing: Story = {
  decorators: [
    inExampleShow({ live: { playing: true, beat: 44.1, tempoBeat: 44.1, beatInBar: 0.1 } }),
  ],
};

export const BlackoutAndLock: Story = {
  decorators: [inExampleShow({ live: { blackout: true, audioMuted: true }, ui: { locked: true } })],
};

export const TappedTempo: Story = {
  decorators: [inExampleShow({ show: withTempoFrom('tap'), live: { bpm: 124 } })],
};
