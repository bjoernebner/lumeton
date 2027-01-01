import type {
  ArtNetPortView,
  DmxOutput,
  DmxOutputStatus,
  DmxOutputView,
  StageUniverses,
  UniverseNumber,
  UsbConverterModel,
} from '../protocol/wireTypes';

/**
 * The name of a USB interface, or the port name of an Art-Net node with its number. Before the node has
 * answered there is only the number.
 */
export function dmxOutputName({ output, artNet, usbName }: DmxOutputView): string {
  if (output.kind !== 'artNetPort') return usbName ?? '';
  const name = artNet === null ? '' : artNet.portName || artNet.nodeName;
  return name === '' ? `Art-Net port ${output.port}` : `${name} · port ${output.port}`;
}

/**
 * Tells outputs of one kind apart: a serial number, or Port-Address and network interface of an Art-Net port
 * (its MAC address before it has answered). Null for a kind that is always one output.
 */
export function dmxOutputIdentifier({ output, artNet }: DmxOutputView): string | null {
  switch (output.kind) {
    case 'enttecDmxUsbPro':
    case 'enttecDmxis':
    case 'usbConverter':
      return output.serialNumber;
    case 'euroliteUsbDmx512Pro':
    case 'imgStagelineDmx1Usb':
      return null;
    case 'artNetPort':
      return artNet === null
        ? output.macAddress
        : `${artNetPortAddress(artNet.portAddress)} on ${artNet.networkInterface}`;
  }
}

/** Net, Sub-Net and Universe of a 15-bit Port-Address: `0:0:1`. */
function artNetPortAddress(portAddress: number): string {
  return `${portAddress >> 8}:${(portAddress >> 4) & 0x0f}:${portAddress & 0x0f}`;
}

/** For the status bar and the Log. */
export function dmxOutputLabel(item: DmxOutputView): string {
  if (item.output.kind === 'artNetPort') {
    const name = dmxOutputName(item);
    return name.startsWith('Art-Net') ? name : `Art-Net ${name}`;
  }
  const identifier = dmxOutputIdentifier(item);
  return identifier === null ? dmxOutputName(item) : `${dmxOutputName(item)} ${identifier}`;
}

/** The interfaces behind a `usbConverter`, in the order of the list to choose from. */
export const USB_CONVERTER_MODELS: Record<UsbConverterModel, string> = {
  enttecOpenDmxUsb: 'Enttec Open DMX USB',
  euroliteUsbDmx512ProMk2: 'Eurolite USB-DMX512 PRO MK2',
};

/** The user has to say which one it is before it gets a universe. */
export function lacksConverterModel({ output, converterModel }: DmxOutputView): boolean {
  return output.kind === 'usbConverter' && converterModel === null;
}

export function isArtNetPort(output: DmxOutput): boolean {
  return output.kind === 'artNetPort';
}

/** Limitations of the interface, one per line, or null. */
export function dmxOutputQuirks(output: DmxOutput): string | null {
  switch (output.kind) {
    case 'enttecDmxUsbPro':
    case 'enttecDmxis':
    case 'usbConverter':
    case 'artNetPort':
      return null;
    case 'euroliteUsbDmx512Pro':
      return 'Several plugged in get the same universe.';
    case 'imgStagelineDmx1Usb':
      return [
        'Reaches channels 1 to 510; 511 and 512 stay dark.',
        'Up to 57 frames per second, about 29 when channels above 255 change.',
        'Several plugged in get the same universe.',
        'If it stops responding, unplug it and plug it in again.',
      ].join('\n');
  }
}

export function dmxOutputKey(output: DmxOutput): string {
  switch (output.kind) {
    case 'enttecDmxUsbPro':
    case 'enttecDmxis':
    case 'usbConverter':
      return `${output.kind}:${output.serialNumber}`;
    case 'euroliteUsbDmx512Pro':
    case 'imgStagelineDmx1Usb':
      return output.kind;
    case 'artNetPort':
      return `${output.kind}:${output.macAddress}:${output.port}`;
  }
}

function sameOutput(a: DmxOutput, b: DmxOutput): boolean {
  return dmxOutputKey(a) === dmxOutputKey(b);
}

/** Every live message carries a new list, so an unchanged one keeps its reference. */
export function sameDmxOutputs(a: readonly DmxOutputView[], b: readonly DmxOutputView[]): boolean {
  return (
    a.length === b.length &&
    a.every((left, i) => {
      const right = b[i];
      return (
        right !== undefined &&
        sameOutput(left.output, right.output) &&
        left.universe === right.universe &&
        left.usbName === right.usbName &&
        left.converterModel === right.converterModel &&
        left.usbAccessDenied === right.usbAccessDenied &&
        sameArtNetPort(left.artNet, right.artNet) &&
        sameStatus(left.status, right.status)
      );
    })
  );
}

function sameArtNetPort(a: ArtNetPortView | null, b: ArtNetPortView | null): boolean {
  if (a === null || b === null) return a === b;
  return (
    a.portName === b.portName &&
    a.nodeName === b.nodeName &&
    a.ipAddress === b.ipAddress &&
    a.portAddress === b.portAddress &&
    a.networkInterface === b.networkInterface
  );
}

function sameStatus(a: DmxOutputStatus, b: DmxOutputStatus): boolean {
  if (a.state === 'sending' && b.state === 'sending') {
    return a.framesPerSecond === b.framesPerSecond;
  }
  if (a.state === 'error' && b.state === 'error') return a.reason === b.reason;
  return a.state === b.state;
}

type OutputLampTone = 'quiet' | 'live' | 'away' | 'error';

export interface OutputLampReading {
  tone: OutputLampTone;
  word: string;
  /** As the interface reports it while it sends. */
  framesPerSecond?: number;
  /** Each change flashes the lamp once (the `midi` chip). */
  flashCount?: number;
}

/** For the row in Settings. */
export function outputRowLamp(status: DmxOutputStatus): OutputLampReading {
  switch (status.state) {
    case 'off':
      return { tone: 'quiet', word: 'off' };
    case 'notOnThisStage':
      return { tone: 'quiet', word: 'not on this stage' };
    case 'sending':
      return { tone: 'live', word: 'dmx live', framesPerSecond: status.framesPerSecond };
    case 'notConnected':
      return { tone: 'away', word: 'not connected' };
    case 'error':
      return { tone: 'error', word: 'dmx error' };
  }
}

/** Worst first, so a problem is never hidden by an output that works. */
const CHIP_BY_SEVERITY: readonly { state: DmxOutputStatus['state']; lamp: OutputLampReading }[] = [
  { state: 'error', lamp: { tone: 'error', word: 'dmx error' } },
  { state: 'notConnected', lamp: { tone: 'away', word: 'no device' } },
  { state: 'sending', lamp: { tone: 'live', word: 'dmx live' } },
];

/** The worst state of all outputs with a universe. */
export function outputChipLamp(outputs: readonly DmxOutputView[]): OutputLampReading {
  const worst = CHIP_BY_SEVERITY.find(({ state }) =>
    outputs.some((item) => item.status.state === state),
  );
  return worst?.lamp ?? { tone: 'quiet', word: 'dmx off' };
}

function chipWord(status: DmxOutputStatus): string {
  const { word, framesPerSecond } = outputRowLamp(status);
  if (status.state === 'notConnected') return 'no device';
  return framesPerSecond === undefined ? word : `${word} ${framesPerSecond}/s`;
}

/** One line per universe of the active stage with its outputs. Outputs on other universes are left out. */
export function outputChipTooltip(
  outputs: readonly DmxOutputView[],
  universes: StageUniverses,
): string {
  return universes
    .map((universe) => {
      const carried = outputs
        .filter((item) => item.universe === universe)
        .map((item) => `${dmxOutputLabel(item)} · ${chipWord(item.status)}`);
      return `universe ${universe} · ${carried.length > 0 ? carried.join('; ') : 'dmx off'}`;
    })
    .join('\n');
}

/** Why nothing goes out on the universe, or null. */
export function silentUniverseReason(
  outputs: readonly DmxOutputView[],
  universe: UniverseNumber,
): string | null {
  const carrying = outputs.filter((item) => item.universe === universe);
  if (carrying.some((item) => item.status.state === 'sending')) return null;
  const reasons = carrying.map((item) => {
    const { status } = item;
    const why = status.state === 'error' ? status.reason : outputRowLamp(status).word;
    return `${dmxOutputLabel(item)} · ${why}`;
  });
  const reason = reasons.length > 0 ? reasons.join('; ') : 'no output chosen in Settings, dmx';
  return `Universe ${universe} sends nothing: ${reason}`;
}

export interface DmxOutputLogLine {
  message: string;
  kind: 'error' | 'hint';
}

/**
 * The Log lines for the changes between two live messages. `previous` is null for the first one, where
 * outputs that are already there are no news.
 */
export function dmxOutputLogLines(
  previous: readonly DmxOutputView[] | null,
  next: readonly DmxOutputView[],
): DmxOutputLogLine[] {
  const lines: DmxOutputLogLine[] = [];
  for (const item of next) {
    const { output, status } = item;
    const before = previous?.find((earlier) => sameOutput(earlier.output, output))?.status;
    // A new frame rate is no change of the state.
    if (before?.state === 'sending' && status.state === 'sending') continue;
    if (before && sameStatus(before, status)) continue;
    const name = dmxOutputLabel(item);
    switch (status.state) {
      case 'off':
        // An output starts switched off, and switching one off needs no line.
        if (previous && !before) {
          lines.push({
            kind: 'hint',
            message: lacksConverterModel(item)
              ? `${name} found. Choose which one it is in Settings, dmx.`
              : `${name} found. Choose its universe in Settings, dmx.`,
          });
        }
        break;
      case 'sending':
        lines.push({ kind: 'hint', message: `${name} connected.` });
        break;
      case 'notConnected':
        if (!before) {
          lines.push({ kind: 'error', message: `${name} not found. Lumeton keeps looking.` });
        } else if (before.state === 'sending' || before.state === 'error') {
          lines.push({ kind: 'error', message: `${name} disconnected. Lumeton keeps looking.` });
        }
        break;
      case 'error':
        lines.push({ kind: 'error', message: `${name}: ${status.reason}` });
        break;
      case 'notOnThisStage':
        break;
    }
  }
  return lines;
}
