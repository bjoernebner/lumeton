import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { DMX_INTERFACE } from '../../../.storybook/example/live';
import { ownFrame } from '../../../.storybook/ownFrame';
import { appendLog } from '../../state/log';
import { StatusBar } from './StatusBar';

const meta = {
  title: 'Organisms/Status/StatusBar',
  component: StatusBar,
  parameters: { layout: 'fullscreen', ...ownFrame(60) },
} satisfies Meta<typeof StatusBar>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Live: Story = { decorators: [inExampleShow()] };

/** Unsaved changes, no output, and remote access is on. */
export const Unsaved: Story = {
  decorators: [
    inExampleShow({
      show: (message) => ({
        ...message,
        session: {
          ...message.session,
          dirty: true,
          prefs: { ...message.session.prefs, remoteAccess: true },
          remoteCode: '482913',
        },
      }),
      live: { dmxOutputs: [] },
    }),
  ],
};

/** The interface and the MIDI input are missing. */
export const InTrouble: Story = {
  decorators: [
    inExampleShow({
      live: {
        dmxOutputs: [{ ...DMX_INTERFACE, status: { state: 'notConnected' } }],
        programControlInput: { state: 'notFound' },
      },
    }),
  ],
};

/** The light came too late for a second. */
export const EngineBehind: Story = {
  decorators: [
    inExampleShow({
      live: { engineBehind: 'Lumeton does not keep up with the tick rate.' },
    }),
  ],
};

export const ErrorInTheLog: Story = {
  decorators: [inExampleShow()],
  play: () => {
    appendLog('audio', 'Audio file of "Sports Rock" is missing: audio/sports-rock.mp3');
  },
};
