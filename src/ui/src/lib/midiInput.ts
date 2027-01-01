import type {
  BankFrame,
  ControllerInputView,
  MidiChannels,
  MidiInput,
  MidiInputStatus,
  ProgramControl,
  ProgramControlEvent,
} from '../protocol/wireTypes';
import type { OutputLampReading } from './dmxOutput';

export function midiInputName(input: MidiInput): string {
  return input.kind === 'lumeton' ? 'Lumeton' : input.name;
}

/** `omni` or the number. */
export function midiChannelsText(channels: MidiChannels): string {
  return channels.kind === 'omni' ? 'omni' : String(channels.channel);
}

/** A string for option values and comparisons. */
export function midiInputKey(input: MidiInput): string {
  return input.kind === 'lumeton' ? 'lumeton' : `port:${input.name}`;
}

export function sameMidiInput(a: MidiInput | null, b: MidiInput | null): boolean {
  return a !== null && b !== null ? midiInputKey(a) === midiInputKey(b) : a === b;
}

/** Every live message carries a new list, so an unchanged one keeps its reference. */
export function sameMidiInputs(a: readonly MidiInput[], b: readonly MidiInput[]): boolean {
  return a.length === b.length && a.every((input, i) => sameMidiInput(input, b[i] ?? null));
}

export function sameMidiInputStatus(a: MidiInputStatus, b: MidiInputStatus): boolean {
  if (a.state === 'listening' && b.state === 'listening') return a.received === b.received;
  if (a.state === 'error' && b.state === 'error') return a.reason === b.reason;
  return a.state === b.state;
}

export function sameControllerInputs(
  a: readonly ControllerInputView[],
  b: readonly ControllerInputView[],
): boolean {
  return (
    a.length === b.length &&
    a.every((view, i) => {
      const other = b[i];
      return (
        other !== undefined &&
        sameMidiInput(view.input, other.input) &&
        sameMidiInputStatus(view.status, other.status)
      );
    })
  );
}

export function sameBankFrame(a: BankFrame | null, b: BankFrame | null): boolean {
  if (a === null || b === null) return a === b;
  return a.column === b.column && a.row === b.row && a.columns === b.columns && a.rows === b.rows;
}

/**
 * The messages of all inputs in use, each input once, for the `midi` chip. Clock and time code do not count.
 */
export function midiMessagesReceived(
  roles: readonly { input: MidiInput | null; status: MidiInputStatus }[],
): number {
  const reading = roles.filter(
    (item, i, all) =>
      item.input !== null && all.findIndex((other) => sameMidiInput(other.input, item.input)) === i,
  );
  return reading.reduce(
    (sum, item) => sum + (item.status.state === 'listening' ? item.status.received : 0),
    0,
  );
}

/** The state is that of the program control; `received` makes the lamp flash. */
export function midiChipLamp(status: MidiInputStatus, received: number): OutputLampReading {
  switch (status.state) {
    case 'off':
    case 'listening':
      return { tone: 'quiet', word: 'midi', flashCount: received };
    case 'notFound':
      return { tone: 'away', word: 'midi', flashCount: received };
    case 'error':
      return { tone: 'error', word: 'midi', flashCount: received };
  }
}

export function midiChipTooltip(control: ProgramControl, status: MidiInputStatus): string {
  if (control.input === null) return 'No device for programs';
  const name = midiInputName(control.input);
  switch (status.state) {
    case 'notFound':
      return `${name} not found`;
    case 'error':
      return `${name}: ${status.reason}`;
    case 'off':
    case 'listening':
      return control.channels.kind === 'omni'
        ? `${name} · omni`
        : `${name} · channel ${control.channels.channel}`;
  }
}

export interface MidiLogLine {
  message: string;
  kind: 'error' | 'hint';
}

/**
 * The Log line for a change of state, or null. `previous` is null for the first live message, where an open
 * input is no news.
 */
export function midiInputLogLine(
  input: MidiInput | null,
  previous: MidiInputStatus | null,
  next: MidiInputStatus,
): MidiLogLine | null {
  if (input === null) return null;
  // A new count is no change of the state.
  if (previous?.state === 'listening' && next.state === 'listening') return null;
  if (previous && sameMidiInputStatus(previous, next)) return null;
  const name = midiInputName(input);
  switch (next.state) {
    case 'off':
      return null;
    case 'listening':
      return previous === null ? null : { kind: 'hint', message: `${name} connected.` };
    case 'notFound':
      return previous?.state === 'listening'
        ? { kind: 'error', message: `${name} disconnected. Lumeton keeps looking.` }
        : { kind: 'error', message: `${name} not found. Lumeton keeps looking.` };
    case 'error':
      return { kind: 'error', message: `${name}: ${next.reason}` };
  }
}

/** `number` is the place in the list. */
export interface NamedProgram {
  number: number;
  name: string;
}

/**
 * The input and channel, what came in and what Lumeton did. A program change past the end of the list is an
 * error.
 */
export function programControlLogLine(
  event: ProgramControlEvent,
  programOf: (programId: string) => NamedProgram | null,
): MidiLogLine {
  const name = midiInputName(event.input);
  const from = event.channel === null ? name : `${name} ch ${event.channel}`;
  const started = (programId: string, bar = 1) => {
    const program = programOf(programId);
    // The Log replaces a known id with its name.
    return program
      ? `Program ${program.number} "${program.name}" from bar ${bar}`
      : `Program ${programId} from bar ${bar}`;
  };
  const { action } = event;
  switch (action.kind) {
    case 'programChange':
      return {
        kind: 'hint',
        message: `${from}  Program change ${action.midiProgram} → ${started(action.programId)}`,
      };
    case 'noProgramForMidiProgram':
      return {
        kind: 'error',
        message: `${from}  Program change ${action.midiProgram}: no program ${action.midiProgram}, the show has ${action.programCount} ${action.programCount === 1 ? 'program' : 'programs'}`,
      };
    case 'programNotStarted':
      return {
        kind: 'error',
        message: `${from}  Program change ${action.midiProgram}: ${action.reason}`,
      };
    case 'start':
      return { kind: 'hint', message: `${from}  Start → ${started(action.programId)}` };
    case 'continue':
      return {
        kind: 'hint',
        message: `${from}  Continue → ${started(action.programId, action.bar)}`,
      };
    case 'stop':
      return { kind: 'hint', message: `${from}  Stop` };
  }
}
