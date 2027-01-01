import { useEffect } from 'react';
import { InfoMark } from '../../atoms/InfoMark';
import { SegmentedControl } from '../../atoms/SegmentedControl';
import { cx } from '../../lib/cx';
import { midiChannelsText, midiInputKey, midiInputName, sameMidiInput } from '../../lib/midiInput';
import { SelectInput, type SelectOption } from '../../molecules/SelectInput';
import type { MidiChannels, MidiInput, TempoSource } from '../../protocol/wireTypes';
import { commands } from '../../state/commands';
import { useEngineStore, useLiveStore } from '../../state/connectedStores';
import { MidiControllerList } from './MidiControllerList';
import { SettingsPageHead } from './SettingsPageHead';

const OFF = 'off';
const NO_INPUT = 'noInput';

const TEMPO_FROM_OUTSIDE =
  'With tap, midi and link the arrangement and the pads follow that tempo.\nThe audio of the program and the tempos of its markers rest. The meters still count.\nWith link a program waits until Link is on the same beat of the bar.';

const TEMPO_OPTIONS: readonly { value: TempoSource; label: string }[] = [
  { value: 'markers', label: 'markers' },
  { value: 'tap', label: 'tap' },
  { value: 'midiClock', label: 'midi' },
  { value: 'link', label: 'link' },
];

const PROGRAMS_FROM_MIDI =
  'Program change 1 starts the first program, 2 the second, and so on.\nStart plays the active program from bar 1, stop stops it.\nContinue plays from the position the DAW sends, or from where it stopped.';

const PADS_FROM_MIDI =
  'A note holds a pad for as long as it sounds.\nChannel 1 to 15 is the track, the note is the row: C1 is row 1, C#1 row 2.\nChannel 16 plays the whole row.';

/**
 * The input of a role. A chosen device that is not connected stays in the list. On Linux and on a Mac the
 * input `Lumeton` always exists.
 */
function DeviceLine({
  info,
  ariaLabel,
  chosen,
  onChoose,
}: {
  info: string;
  ariaLabel: string;
  chosen: MidiInput | null;
  onChoose: (input: MidiInput | null) => void;
}) {
  const inputs = useLiveStore((s) => s.midiInputs);
  const listed = chosen === null || inputs.some((input) => sameMidiInput(input, chosen));
  const offered = listed || chosen === null ? inputs : [...inputs, chosen];
  const options: SelectOption[] = [
    { value: OFF, label: 'off' },
    ...offered.map((input) => ({ value: midiInputKey(input), label: midiInputName(input) })),
    ...(inputs.some((input) => input.kind === 'port')
      ? []
      : [{ value: NO_INPUT, label: 'no MIDI input found', inactive: true }]),
  ];
  return (
    <div className="settings-line">
      <span className="settings-line-label">
        device
        <InfoMark text={info} />
      </span>
      <SelectInput
        value={chosen === null ? OFF : midiInputKey(chosen)}
        ariaLabel={ariaLabel}
        options={options}
        onChange={(key) => onChoose(offered.find((input) => midiInputKey(input) === key) ?? null)}
      />
    </div>
  );
}

/** The input that selects programs and may send the clock. */
function ProgramControlGroup() {
  const programControl = useEngineStore((s) => s.session.prefs.programControl);
  const rules = useEngineStore((s) => s.catalog.prefs);
  const tempo = useEngineStore((s) => s.session.prefs.tempo);
  const channelChoices: MidiChannels[] = [
    { kind: 'omni' },
    ...Array.from({ length: rules.lastMidiChannel - rules.firstMidiChannel + 1 }, (_, i) => ({
      kind: 'one' as const,
      channel: rules.firstMidiChannel + i,
    })),
  ];
  const channels = channelChoices.map((choice) => ({
    value: midiChannelsText(choice),
    label: midiChannelsText(choice),
  }));
  const off = programControl.input === null;
  return (
    <>
      <div className="settings-group">programs</div>
      <DeviceLine
        info={PROGRAMS_FROM_MIDI}
        ariaLabel="Device of the program control"
        chosen={programControl.input}
        onChoose={commands.setProgramControlInput}
      />
      <div className={cx('settings-line', off && 'is-inactive')}>
        <span className="settings-line-label">channel</span>
        <SelectInput
          value={midiChannelsText(programControl.channels)}
          ariaLabel="MIDI channel of the program control"
          options={channels}
          disabled={off}
          onChange={(text) => {
            const choice = channelChoices.find((item) => midiChannelsText(item) === text);
            if (choice) commands.setProgramControlChannels(choice);
          }}
        />
      </div>
      <div className="settings-line">
        <span className="settings-line-label">
          tempo
          <InfoMark text={TEMPO_FROM_OUTSIDE} />
        </span>
        <SegmentedControl
          options={TEMPO_OPTIONS.map((option) =>
            off && option.value === 'midiClock'
              ? { ...option, inactive: 'Choose a device first' }
              : option,
          )}
          selected={tempo}
          ariaLabel="Where the tempo comes from"
          onSelect={(value) => {
            const source = TEMPO_OPTIONS.find((option) => option.value === value)?.value;
            if (source) commands.setTempoSource(source);
          }}
        />
      </div>
    </>
  );
}

/** The input whose notes hold pads. */
function DawGroup() {
  const dawInput = useEngineStore((s) => s.session.prefs.dawInput);
  return (
    <>
      <div className="settings-group">daw</div>
      <DeviceLine
        info={PADS_FROM_MIDI}
        ariaLabel="Device of the DAW"
        chosen={dawInput}
        onChoose={commands.setDawInput}
      />
    </>
  );
}

/** The page `midi`. It reads the library anew when it opens, so profiles added by hand show up. */
export function MidiPage() {
  useEffect(() => {
    commands.listLibrary();
  }, []);
  return (
    <>
      <SettingsPageHead title="midi" />
      <ProgramControlGroup />
      <DawGroup />
      <MidiControllerList />
    </>
  );
}
