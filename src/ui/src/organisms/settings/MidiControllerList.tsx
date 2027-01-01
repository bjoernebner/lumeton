import { WarningMark } from '../../atoms/WarningMark';
import { cx } from '../../lib/cx';
import { placedEntries } from '../../lib/libraryTrees';
import { midiInputKey, midiInputName, sameMidiInput } from '../../lib/midiInput';
import { SelectInput, type SelectOption } from '../../molecules/SelectInput';
import type { MidiInput } from '../../protocol/wireTypes';
import { commands } from '../../state/commands';
import { useEngineStore, useLiveStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';

const NONE = '';

/** A device with its controller profile. The name of the profile opens it in the library. */
function ControllerRow({
  input,
  profileId,
  profiles,
  factoryProfileIds,
  away,
}: {
  input: MidiInput;
  profileId: string | null;
  profiles: readonly SelectOption[];
  /** Decides which library the link opens. */
  factoryProfileIds: ReadonlySet<string>;
  away: boolean;
}) {
  const name = midiInputName(input);
  const openInSettings = useUiStore((s) => s.openLibraryEntryInSettings);
  const profile = profiles.find((option) => option.value === profileId);
  const known = profileId === null || profile !== undefined;
  const options: SelectOption[] = [
    { value: NONE, label: 'none' },
    ...profiles,
    // A deleted profile is still listed, so the row can say that it is missing.
    ...(known || profileId === null ? [] : [{ value: profileId, label: 'missing profile' }]),
  ];
  return (
    <div className={cx('midi-controller-row', away && 'is-away')}>
      <span className="midi-controller-name shortens" title={name}>
        {name}
      </span>
      <SelectInput
        value={profileId ?? NONE}
        ariaLabel={`Controller profile of ${name}`}
        options={options}
        link={
          profile
            ? {
                title: `Open ${profile.label} in controller profiles`,
                onOpen: () =>
                  openInSettings(
                    'controllerProfile',
                    factoryProfileIds.has(profile.value) ? 'factory' : 'user',
                    profile.value,
                  ),
              }
            : undefined
        }
        onChange={(value) => commands.setControllerProfile(input, value === NONE ? null : value)}
      />
      <span className="midi-controller-state">
        {away ? (
          <>
            <WarningMark title={`${name} not found. Its profile stays.`} />
            not found
          </>
        ) : null}
        {!known ? <WarningMark title="The profile is not in the library." /> : null}
      </span>
    </div>
  );
}

/**
 * The MIDI devices with their controller profiles. A device with a profile stays in the list while it is not
 * connected.
 */
export function MidiControllerList() {
  const inputs = useLiveStore((s) => s.midiInputs);
  const controllers = useEngineStore((s) => s.session.prefs.controllers);
  const factory = useEngineStore((s) => s.libraryFactory.controllerProfiles);
  const user = useEngineStore((s) => s.libraryUser.controllerProfiles);
  const profiles: SelectOption[] = [...placedEntries(factory), ...placedEntries(user)]
    .map(({ entry }) => ({ value: entry.id, label: entry.name }))
    .sort((a, b) => a.label.localeCompare(b.label));
  const factoryProfileIds = new Set(placedEntries(factory).map(({ entry }) => entry.id));
  const away = controllers
    .map((item) => item.input)
    .filter((input) => !inputs.some((listed) => sameMidiInput(listed, input)));
  const profileOf = (input: MidiInput) =>
    controllers.find((item) => sameMidiInput(item.input, input))?.profileId ?? null;
  const noDevice = away.length === 0 && !inputs.some((input) => input.kind === 'port');
  return (
    <div className="midi-controller-list">
      <div className="settings-group midi-controller-group">
        <span>controllers</span>
        <span>profile</span>
      </div>
      {[...inputs, ...away].map((input) => (
        <ControllerRow
          key={midiInputKey(input)}
          input={input}
          profileId={profileOf(input)}
          profiles={profiles}
          factoryProfileIds={factoryProfileIds}
          away={away.includes(input)}
        />
      ))}
      {noDevice ? <div className="settings-placeholder">no MIDI device found</div> : null}
    </div>
  );
}
