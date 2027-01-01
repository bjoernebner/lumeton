import type { DmxOutputView, LiveMessage } from '../../src/protocol/wireTypes';

/** The interface the show plays out on. */
export const DMX_INTERFACE: DmxOutputView = {
  output: { kind: 'enttecDmxUsbPro', serialNumber: '02191437' },
  usbName: 'Enttec DMX USB Pro or DMXking',
  converterModel: null,
  universe: 1,
  status: { state: 'sending', framesPerSecond: 40 },
  usbAccessDenied: false,
  artNet: null,
};

/** Stopped at bar 1, with DMX going out. */
export const LIVE_MESSAGE: LiveMessage = {
  beat: 0,
  tempoBeat: 0,
  seconds: 0,
  playing: false,
  audioRests: false,
  jumpBeat: null,
  bpm: 112,
  meterNumerator: 4,
  meterDenominator: 4,
  beatInBar: 0,
  blackout: false,
  audioVolume: 0.8,
  audioMuted: false,
  locked: false,
  parameters: [],
  performs: [],
  previews: [],
  showPreviews: null,
  tickHz: 40,
  dmxOutputs: [DMX_INTERFACE],
  unusableDmxDevices: [],
  midiInputs: [{ kind: 'port', name: 'nanoKONTROL2' }],
  programControlInput: { state: 'listening', received: 0 },
  dawInput: { state: 'off' },
  controllerInputs: [],
  bank: null,
  mixer: { master: { masterDim: 1, speed: 1, hue: 0 }, groups: [] },
  audioError: null,
  engineBehind: null,
  fxChain: null,
  blindGroupIds: [],
  blind: null,
  effectPreview: null,
};
