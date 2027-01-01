import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { ownFrame } from '../../../.storybook/ownFrame';
import type { ControllerAssignment, ShowMessage } from '../../protocol/wireTypes';
import { MidiControllerList } from './MidiControllerList';

const withControllers =
  (controllers: ControllerAssignment[]) =>
  (message: ShowMessage): ShowMessage => ({
    ...message,
    session: {
      ...message.session,
      prefs: { ...message.session.prefs, controllers },
    },
  });

const NANO_KONTROL: ControllerAssignment = {
  input: { kind: 'port', name: 'nanoKONTROL2' },
  profileId: 'nanokontrol',
};

const meta = {
  title: 'Organisms/Settings/MidiControllerList',
  component: MidiControllerList,
  parameters: { layout: 'padded', ...ownFrame(200) },
  render: () => (
    <div style={{ width: 860 }}>
      <MidiControllerList />
    </div>
  ),
} satisfies Meta<typeof MidiControllerList>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Devices: Story = {
  decorators: [
    inExampleShow({
      show: withControllers([NANO_KONTROL]),
      live: {
        midiInputs: [
          { kind: 'port', name: 'nanoKONTROL2' },
          { kind: 'port', name: 'USB MIDI Interface' },
        ],
      },
    }),
  ],
};

/** A controller that is not connected. */
export const NotFound: Story = {
  decorators: [inExampleShow({ show: withControllers([NANO_KONTROL]), live: { midiInputs: [] } })],
};

export const NothingFound: Story = {
  decorators: [inExampleShow({ live: { midiInputs: [] } })],
};
