import { useCallback, useEffect, useRef } from 'react';
import { startPatchDrag } from '../../hooks/patchDrag';
import { siblingNumbers } from '../../lib/siblingNames';
import { textMatches } from '../../lib/textMatches';
import { BrowserRow } from '../../molecules/BrowserRow';
import { BrowserSection } from '../../molecules/BrowserSection';
import type { AddAction } from '../../molecules/AddButton';
import { countOf, STOP_FIRST } from '../../lib/labels';
import { desktopOnly } from '../../lib/desktopApp';
import { warningGroupIds } from '../../show/zones';
import type { ContextMenuItem } from '../../molecules/ContextMenu';
import { rowMenu } from '../../molecules/rowMenu';
import type { Fixture, FixtureType, Stage } from '../../protocol/wireTypes';
import { channelCountOf } from '../../show/fixtureParts';
import { commands } from '../../state/commands';
import { exportToFile, importFromFile } from '../../state/fileDialogs';
import { fixtureIdOf, wholeFixtureIdsOf } from '../../state/selection';
import { stageModeOf } from '../../state/uiLayout';
import { useUiStore } from '../../state/uiStore';
import {
  useActiveStage,
  useDeleteBlockedReason,
  useOpenFixtureType,
  useOpenLibraryFixtureType,
  useSelection,
} from '../../state/useShowViews';
import { AssignSections, MonitorGroups } from './AssignSections';
import { BrowserLayout } from './BrowserLayout';
import { useFileModeChoice } from './fileModeChoice';
import { newFixtureType } from './newFixtureType';
import { FactoryTypeList } from './FactoryTypeList';
import { LibraryList } from './LibraryList';
import { userLibraryAdd } from './userLibraryAdd';
import { useBrowserSearch } from './useBrowserSearch';
import { useNameFieldInView } from './useNameFieldInView';
import { warningLines } from '../../show/fixtureWarnings';
import { useEngineStore, useLiveStore } from '../../state/connectedStores';

/**
 * The Browser of `patch`, `assign` and `monitor`. All list the stages of the show. `patch` adds the fixture
 * types and the libraries, `assign` groups and zones (`AssignSections`), `monitor` the groups
 * (`MonitorGroups`). While a stage has no type, `patch` shows the factory library.
 */
export function StageBrowser({ building }: { building: boolean }) {
  const [search, setSearch] = useBrowserSearch();
  const { id: stageId, fixtureTypes } = useActiveStage();
  const workspace = useUiStore((s) => s.workspace);
  const assigning = workspace === 'assign';
  const stages = useEngineStore((s) => s.show.stages);
  const shownTypes = fixtureTypes.filter((fixtureType) => textMatches(search, fixtureType.name));
  const shownStages = stages.filter((stage) => textMatches(search, stage.name));
  const chosen = useUiStore((s) => s.browserLists.patch);
  const source = building ? chosen : 'show';
  const setBrowserList = useUiStore((s) => s.setBrowserList);
  const folded = useUiStore((s) => s.foldedBrowserSections);
  const toggleSection = useUiStore((s) => s.toggleBrowserSection);
  const clear = useCallback(() => setSearch(''), [setSearch]);
  useNameFieldInView('fixtureType', {
    inShow: (id) =>
      fixtureTypes.some((fixtureType) => fixtureType.id === id)
        ? shownTypes.some((fixtureType) => fixtureType.id === id)
          ? 'shown'
          : 'hidden'
        : null,
    search,
    narrowed: false,
    clear,
  });
  useNameFieldInView('stage', {
    inShow: (id) =>
      stages.some((stage) => stage.id === id)
        ? shownStages.some((stage) => stage.id === id)
          ? 'shown'
          : 'hidden'
        : null,
    search,
    narrowed: false,
    clear,
  });
  const addStage = useAddStage();
  const stageAction =
    source === 'show' ? addStage : source === 'user' ? userLibraryAdd('stage') : null;
  const typeAction =
    source === 'show' ? newFixtureType() : source === 'user' ? userLibraryAdd('fixtureType') : null;
  const fileModeChoice = useFileModeChoice(source === 'show' ? 'show' : 'library');
  // Only once per stage, so the user can switch back to `show`. Not while a new stage is being named, because
  // its name field is in `show`.
  const naming = useUiStore((s) => s.inlineRenameId === stageId);
  const empty = building && fixtureTypes.length === 0;
  const turnedFor = useRef<string | null>(null);
  useEffect(() => {
    if (!empty) {
      turnedFor.current = null;
      return;
    }
    if (naming || turnedFor.current === stageId) return;
    turnedFor.current = stageId;
    setBrowserList('patch', 'factory');
  }, [empty, naming, stageId, setBrowserList]);

  return (
    <BrowserLayout
      name={building ? 'patch' : assigning ? 'assign' : 'monitor'}
      source={{
        shown: source,
        sources: building ? ['factory', 'user', 'show'] : ['show'],
        onSwitch: (next) => setBrowserList('patch', next),
      }}
      search={search}
      onSearch={setSearch}
    >
      <BrowserSection
        name="stages"
        open={!folded.has('stages')}
        onToggle={() => toggleSection('stages')}
        add={building && stageAction ? { title: 'New stage', action: stageAction } : undefined}
      >
        {source === 'show' ? (
          <StageRows stages={shownStages} building={building} />
        ) : (
          <LibraryList source={source} kind="stage" search={search} />
        )}
      </BrowserSection>
      {building ? (
        <BrowserSection
          name="types"
          open={!folded.has('types')}
          onToggle={() => toggleSection('types')}
          add={
            typeAction
              ? { title: 'New type', action: typeAction, choice: fileModeChoice }
              : undefined
          }
        >
          {source === 'show' ? (
            <FixtureTypesList fixtureTypes={fixtureTypes} shown={shownTypes} />
          ) : source === 'factory' ? (
            <FactoryTypeList search={search} />
          ) : (
            <LibraryList source={source} kind="fixtureType" search={search} />
          )}
        </BrowserSection>
      ) : null}
      {assigning ? <AssignSections search={search} /> : null}
      {workspace === 'monitor' ? <MonitorGroups search={search} /> : null}
    </BrowserLayout>
  );
}

/** Only while the show is stopped, because the new stage plays at once. */
function useAddStage(): AddAction {
  const playing = useLiveStore((s) => s.playing);
  return {
    items: [
      {
        label: 'Stage',
        disabled: playing,
        title: playing ? STOP_FIRST : undefined,
        onSelect: () => commands.addStage(),
      },
      {
        label: 'From File…',
        startsPart: true,
        disabled: playing || desktopOnly !== undefined,
        title: desktopOnly ?? (playing ? STOP_FIRST : undefined),
        onSelect: () => void importFromFile('stage', 'show'),
      },
    ],
  };
}

/**
 * The stages of the show. A click plays on a stage and is not possible while the show plays. A stage with
 * groups that are not set up shows a warning. Only `patch` duplicates, exports and deletes stages.
 */
function StageRows({ stages, building }: { stages: readonly Stage[]; building: boolean }) {
  const allStages = useEngineStore((s) => s.show.stages);
  const activeStageId = useEngineStore((s) => s.session.activeStageId);
  const groupsOnStages = useEngineStore((s) => s.groupsOnStages);
  const playing = useLiveStore((s) => s.playing);
  const selection = useSelection();
  const inlineRenameId = useUiStore((s) => s.inlineRenameId);
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const goTo = useUiStore((s) => s.goTo);
  const patchMode = useUiStore((s) => s.patchMode);
  const setPatchMode = useUiStore((s) => s.setPatchMode);
  const deleteBlockedReason = useDeleteBlockedReason();
  const numbers = siblingNumbers(allStages);
  return (
    <ul className="tree-list">
      {stages.map((stage) => {
        const isActive = stage.id === activeStageId;
        const selected = building && isActive && selection?.kind === 'stage';
        const warnings = warningGroupIds(groupsOnStages, stage).length;
        return (
          <li key={stage.id}>
            <BrowserRow
              isPlace={isActive}
              selected={selected}
              label={stage.name}
              labelNumber={numbers.get(stage.id)}
              warning={
                warnings > 0 ? `${countOf(warnings, 'group')} not set up on ${stage.name}` : null
              }
              title={!isActive && playing ? STOP_FIRST : undefined}
              onSelect={() => {
                commands.openStage(stage.id);
                // Returns from the open type to its stage.
                if (building && patchMode === 'type') setPatchMode('patch');
              }}
              selectDisabled={!isActive && playing}
              open={
                building
                  ? undefined
                  : {
                      label: 'Open in Patch',
                      onOpen: () => {
                        commands.openStage(stage.id);
                        goTo('patch');
                      },
                    }
              }
              // A right-click must not switch the stage.
              rightClickSelects={false}
              onRename={(name) => commands.renameStage(stage.id, name)}
              menuItems={
                building
                  ? rowMenu({
                      duplicate: () => commands.duplicateStage(stage.id),
                      duplicateBlockedBy: playing ? STOP_FIRST : null,
                      exportToFile: () => void exportToFile('stage', stage, 'show'),
                      extras: [
                        {
                          label: 'Export to Library',
                          onSelect: () => commands.exportStageToLibrary(stage.id),
                        },
                      ],
                      remove: () => commands.removeStage(stage.id),
                      removeBlockedBy: deleteBlockedReason(stage.id),
                      removeByKey: selected,
                    })
                  : []
              }
              renaming={inlineRenameId === stage.id}
              onRenameStart={() => startInlineRename(stage.id)}
              onRenameDone={clearInlineRename}
            />
          </li>
        );
      })}
    </ul>
  );
}

function FixtureTypesList({
  fixtureTypes,
  shown,
}: {
  fixtureTypes: readonly FixtureType[];
  /** Those that match the search. */
  shown: readonly FixtureType[];
}) {
  const { fixtures } = useActiveStage();
  const typeWarnings = useEngineStore((s) => s.fixtureTypeWarnings);
  const selection = useSelection();
  const selectedFixture = fixtures.find((item) => item.id === fixtureIdOf(selection));
  const wholeIds = wholeFixtureIdsOf(selection);
  const wholeFixtures = fixtures.filter((item) => wholeIds.includes(item.id));
  const inType = useUiStore((s) => stageModeOf(s) === 'type');
  const stageFixtureTypeId = useOpenFixtureType()?.id;
  // While a library type is open, no type of the stage is.
  const openFixtureTypeId = useOpenLibraryFixtureType() ? undefined : stageFixtureTypeId;
  // In `type` the open type, in `patch` the type of the selected fixture.
  const placeId = inType ? openFixtureTypeId : selectedFixture?.fixtureTypeId;
  const select = useUiStore((s) => s.select);
  const openFixtureType = useUiStore((s) => s.openFixtureType);
  const inlineRenameId = useUiStore((s) => s.inlineRenameId);
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const deleteBlockedReason = useDeleteBlockedReason();
  const numbers = siblingNumbers(fixtureTypes);
  return (
    <ul className="tree-list">
      {shown.map((fixtureType) => {
        const selected =
          selection?.kind === 'fixtureType' &&
          selection.fixtureTypeId === fixtureType.id &&
          selection.inside === null;
        return (
          <li key={fixtureType.id}>
            <BrowserRow
              isPlace={fixtureType.id === placeId}
              selected={selected}
              label={fixtureType.name}
              labelNumber={numbers.get(fixtureType.id)}
              warning={warningLines(fixtureType, typeWarnings)}
              // Also selects the type, so Delete acts on it.
              onSelect={() => {
                openFixtureType(fixtureType.id);
                select({ kind: 'fixtureType', fixtureTypeId: fixtureType.id, inside: null });
              }}
              // A right-click keeps the selected fixtures, which `Apply to Selected Fixtures` needs.
              rightClickSelects={false}
              onRename={(name) => commands.renameFixtureType(fixtureType.id, name)}
              menuItems={rowMenu({
                duplicate: () => commands.duplicateFixtureType(fixtureType.id),
                exportToLibrary: () => commands.exportFixtureTypeToLibrary(fixtureType.id),
                exportToFile: () => void exportToFile('fixtureType', fixtureType, 'show'),
                extras: [applyToSelectedItem(fixtureType, wholeFixtures)],
                remove: () => commands.removeFixtureType(fixtureType.id),
                removeBlockedBy: deleteBlockedReason(fixtureType.id),
                removeByKey: selected,
              })}
              renaming={inlineRenameId === fixtureType.id}
              onRenameStart={() => startInlineRename(fixtureType.id)}
              onRenameDone={clearInlineRename}
              draggable
              onDragStart={(e) => {
                e.dataTransfer.effectAllowed = 'copy';
                startPatchDrag(e, {
                  kind: 'fixtureType',
                  fixtureTypeId: fixtureType.id,
                  channelCount: channelCountOf(fixtureType),
                });
              }}
            />
          </li>
        );
      })}
    </ul>
  );
}

/** Gives this type to all fixtures that are selected whole, as one undo step. */
function applyToSelectedItem(
  fixtureType: FixtureType,
  selectedFixtures: readonly Fixture[],
): ContextMenuItem {
  const [only] = selectedFixtures;
  const changing = selectedFixtures.filter((item) => item.fixtureTypeId !== fixtureType.id);
  const why = !only
    ? 'Select a fixture in patch first'
    : changing.length > 0
      ? null
      : selectedFixtures.length === 1
        ? `Fixture ${only.number} already has this type`
        : 'The selected fixtures already have this type';
  return {
    label: 'Apply to Selected Fixtures',
    startsPart: true,
    disabled: why !== null,
    title: why ?? undefined,
    onSelect: () =>
      commands.applyFixtureType(
        changing.map((item) => item.id),
        fixtureType.id,
      ),
  };
}
