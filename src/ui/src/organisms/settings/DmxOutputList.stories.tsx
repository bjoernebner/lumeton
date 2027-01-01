import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { DMX_INTERFACE } from '../../../.storybook/example/live';
import { ownFrame } from '../../../.storybook/ownFrame';
import type { DmxOutputView } from '../../protocol/wireTypes';
import { DmxOutputList } from './DmxOutputList';

const DMX_1USB: DmxOutputView = {
  output: { kind: 'imgStagelineDmx1Usb' },
  usbName: 'IMG Stageline DMX-1USB',
  converterModel: null,
  universe: null,
  status: { state: 'off' },
  usbAccessDenied: false,
  artNet: null,
};

const ART_NET_PORT: DmxOutputView = {
  output: { kind: 'artNetPort', macAddress: '02:00:00:00:00:01', port: 1 },
  usbName: null,
  converterModel: null,
  universe: 1,
  status: { state: 'sending', framesPerSecond: 40 },
  usbAccessDenied: false,
  artNet: {
    portName: 'Stage left',
    nodeName: 'Enttec ODE Mk3',
    ipAddress: '192.168.1.40',
    portAddress: 1,
    networkInterface: 'enp3s0',
  },
};

const NEW_CONVERTER: DmxOutputView = {
  output: { kind: 'usbConverter', serialNumber: 'AK069R3T' },
  usbName: 'USB interface',
  converterModel: null,
  universe: null,
  status: { state: 'off' },
  usbAccessDenied: false,
  artNet: null,
};

const EUROLITE_MK2: DmxOutputView = {
  ...NEW_CONVERTER,
  output: { kind: 'usbConverter', serialNumber: 'AK07PQ2X' },
  usbName: 'Eurolite USB-DMX512 PRO MK2',
  converterModel: 'euroliteUsbDmx512ProMk2',
  universe: 1,
  status: { state: 'sending', framesPerSecond: 40 },
};

const meta = {
  title: 'Organisms/Settings/DmxOutputList',
  component: DmxOutputList,
  parameters: { layout: 'padded', ...ownFrame(260) },
  render: () => (
    <div style={{ width: 860 }}>
      <DmxOutputList />
    </div>
  ),
} satisfies Meta<typeof DmxOutputList>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Outputs: Story = {
  decorators: [
    inExampleShow({
      live: { dmxOutputs: [DMX_INTERFACE, EUROLITE_MK2, NEW_CONVERTER, DMX_1USB, ART_NET_PORT] },
    }),
  ],
};

/** One interface is unplugged and another reports an error. */
export const InTrouble: Story = {
  decorators: [
    inExampleShow({
      live: {
        dmxOutputs: [
          { ...DMX_INTERFACE, status: { state: 'notConnected' } },
          {
            ...DMX_1USB,
            universe: 1,
            status: { state: 'error', reason: 'The interface stopped answering.' },
          },
        ],
      },
    }),
  ],
};

/** The system does not let Lumeton use the interface yet. */
export const AccessDenied: Story = {
  decorators: [
    inExampleShow({
      live: {
        dmxOutputs: [
          { ...DMX_INTERFACE, universe: null, status: { state: 'off' }, usbAccessDenied: true },
        ],
      },
    }),
  ],
};

export const NothingFound: Story = {
  decorators: [inExampleShow({ live: { dmxOutputs: [] } })],
};
