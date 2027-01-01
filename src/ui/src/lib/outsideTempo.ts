import type { OutsideTempoEvent, ProgramRules } from '../protocol/wireTypes';
import { midiInputName, type MidiLogLine } from './midiInput';

function bpmText(bpm: number): string {
  return `${bpm.toFixed(1)} bpm`;
}

/** A hint when the source arrives, an error when it stops or its tempo is not possible. */
export function outsideTempoLogLine(
  { source, change }: OutsideTempoEvent,
  rules: Pick<ProgramRules, 'minBpm' | 'maxBpm'>,
): MidiLogLine {
  const from =
    source.kind === 'midiClock' ? `${midiInputName(source.input)}  MIDI clock` : 'Ableton Link';
  switch (change.kind) {
    case 'follows':
      return { kind: 'hint', message: `${from} at ${bpmText(change.bpm)}, Lumeton follows it` };
    case 'stopped':
      return {
        kind: 'error',
        message: `${from} stopped, Lumeton plays on at ${bpmText(change.bpm)}`,
      };
    case 'outsideRange':
      return {
        kind: 'error',
        message: `${from} at ${bpmText(change.sourceBpm)} lies outside ${rules.minBpm} to ${rules.maxBpm}, Lumeton plays on at ${bpmText(change.bpm)}`,
      };
  }
}
