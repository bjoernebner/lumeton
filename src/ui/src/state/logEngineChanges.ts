import { dmxOutputLogLines } from '../lib/dmxOutput';
import { midiInputLogLine, sameMidiInput } from '../lib/midiInput';
import type { BrokenLibraryFile, LiveMessage, Prefs, ShowMessage } from '../protocol/wireTypes';
import { appendCommonLog } from './log';

/** The engine sends states, not events, so the Log gets a line for each change. */

interface LibraryErrors {
  readonly fileErrors: readonly string[];
  readonly brokenFiles: readonly BrokenLibraryFile[];
}

const libraryErrorsOf = ({ fileErrors, brokenFiles }: LibraryErrors) => [
  ...fileErrors,
  ...brokenFiles.map((file) => file.message),
];

export function logNewLibraryErrors(previous: LibraryErrors | null, listing: LibraryErrors) {
  const known = previous ? libraryErrorsOf(previous) : [];
  for (const error of libraryErrorsOf(listing)) {
    if (!known.includes(error)) appendCommonLog('library', error);
  }
}

export function logNewMissingAudio(
  previousProgramIds: readonly string[],
  { show, programsWithoutAudioFile }: ShowMessage,
) {
  for (const program of show.programs) {
    if (!programsWithoutAudioFile.includes(program.id) || previousProgramIds.includes(program.id))
      continue;
    appendCommonLog(
      'audio',
      `Audio file of "${program.name}" is missing: ${program.audioPath ?? ''}`,
    );
  }
}

/** `previous` is null for the first live message of a connection. */
export function logLiveChanges(previous: LiveMessage | null, live: LiveMessage, prefs: Prefs) {
  if (live.audioError && live.audioError !== previous?.audioError) {
    appendCommonLog('audio', live.audioError);
  }
  logDmxOutputChanges(previous, live);
  logMidiInputChanges(previous, live, prefs);
}

function logDmxOutputChanges(previous: LiveMessage | null, live: LiveMessage) {
  for (const line of dmxOutputLogLines(previous?.dmxOutputs ?? null, live.dmxOutputs)) {
    appendCommonLog('dmx', line.message, line.kind);
  }
  for (const reason of live.unusableDmxDevices) {
    if (!previous?.unusableDmxDevices.includes(reason)) appendCommonLog('dmx', reason);
  }
}

function logMidiInputChanges(previous: LiveMessage | null, live: LiveMessage, prefs: Prefs) {
  const roles = [
    {
      input: prefs.programControl.input,
      before: previous?.programControlInput,
      now: live.programControlInput,
    },
    { input: prefs.dawInput, before: previous?.dawInput, now: live.dawInput },
    ...live.controllerInputs.map(({ input, status }) => ({
      input,
      before: previous?.controllerInputs.find((view) => sameMidiInput(view.input, input))?.status,
      now: status,
    })),
  ];
  roles.forEach(({ input, before, now }, i) => {
    // An input with several roles gets one line.
    if (roles.findIndex((other) => sameMidiInput(other.input, input)) !== i) return;
    const line = midiInputLogLine(input, before ?? null, now);
    if (line) appendCommonLog('midi', line.message, line.kind);
  });
}
