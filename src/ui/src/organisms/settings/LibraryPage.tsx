import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { Button } from '../../atoms/Button';
import { SearchInput } from '../../atoms/SearchInput';
import { SegmentedControl } from '../../atoms/SegmentedControl';
import { WarningMark } from '../../atoms/WarningMark';
import { useRowWindow } from '../../hooks/useRowWindow';
import { desktopOnly } from '../../lib/desktopApp';
import { STOP_FIRST } from '../../lib/labels';
import { libraryTreeOf, placedEntries, type LibrarySource } from '../../lib/libraryTrees';
import { midiInputName, sameMidiInput } from '../../lib/midiInput';
import { matchWords, searchWords } from '../../lib/searchWords';
import { siblingNumbers } from '../../lib/siblingNames';
import { ContextMenu, type ContextMenuItem } from '../../molecules/ContextMenu';
import {
  LibraryTable,
  LibraryTableBranch,
  LibraryTableGroup,
  LibraryTablePlaceholder,
  LibraryTableRow,
  type LibraryRowKey,
  type LibraryTableColumn,
} from '../../molecules/LibraryTable';
import type {
  BrokenLibraryFile,
  EffectType,
  LibraryEntry,
  LibraryEntryKind,
  LibraryTree,
} from '../../protocol/wireTypes';
import { commands } from '../../state/commands';
import { useEngineStore, useLiveStore } from '../../state/connectedStores';
import { exportToFile, importFromFile, showInFolder } from '../../state/fileDialogs';
import { useUiStore } from '../../state/uiStore';
import { useFileModeChoice } from '../browser/fileModeChoice';
import { useFactoryTypeRows } from '../browser/useFactoryTypeRows';
import { SettingsPageHead } from './SettingsPageHead';

const SOURCES: readonly { value: LibrarySource; label: string }[] = [
  { value: 'factory', label: 'factory' },
  { value: 'user', label: 'user' },
];

/** As wide as the name columns of `dmx` and `midi`. */
const NAME_WIDTH = '264px';

/** Must match `styles/molecules/library-table.css`. */
const TABLE_ROW_H = 32;

/** In the order of the Browser. */
const EFFECT_GROUPS: readonly EffectType[] = ['dim', 'color', 'motion', 'generic'];

/** Shown while the user library has no entries. */
const EMPTY_USER: Record<LibraryEntryKind, string> = {
  effect: 'no effects of your own yet',
  fixtureType: 'no fixture types of your own yet',
  stage: 'no stages yet',
  controllerProfile: 'no controller profiles yet',
};

/** In a browser with remote access the file dialogs would open on the other computer. */
const FILE_ACTION = { disabled: desktopOnly !== undefined, title: desktopOnly };

/** The workspace that can show the entry. */
const OPENS: Partial<Record<LibraryEntryKind, { label: string; onOpen: (id: string) => void }>> = {
  effect: { label: 'Open in Effect', onOpen: commands.openLibraryEffect },
  fixtureType: { label: 'Open in Type', onOpen: commands.openLibraryFixtureType },
};

const renameFieldId = (entryId: string) => `settingsLibrary/${entryId}`;

/** The other cells of a row. */
interface RowExtras {
  cells?: readonly { content: ReactNode; title: string }[];
  rowKey?: LibraryRowKey;
}

/** A click selects the entry, which shows its key. Entries of the user library can be renamed and deleted. */
function EntryRow({
  kind,
  entry,
  name = entry.name,
  depth,
  number,
  source,
  extras,
}: {
  kind: LibraryEntryKind;
  entry: LibraryEntry;
  /** Replaces the name, for a mode of a device. */
  name?: string;
  depth?: number;
  number?: number;
  source: LibrarySource;
  extras: RowExtras;
}) {
  const picked = useUiStore((s) => s.pickedLibraryEntryId === entry.id);
  const pick = useUiStore((s) => s.pickLibraryEntry);
  const renaming = useUiStore((s) => s.inlineRenameId === renameFieldId(entry.id));
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const toFile: ContextMenuItem = {
    label: 'Export to File…',
    onSelect: () => void exportToFile(kind, entry, 'library'),
    ...FILE_ACTION,
  };
  const opens = OPENS[kind];
  const menuItems: ContextMenuItem[] =
    source === 'user'
      ? [
          { label: 'Rename', onSelect: () => startInlineRename(renameFieldId(entry.id)) },
          toFile,
          {
            label: 'Delete',
            deletes: true,
            onSelect: () => commands.deleteLibraryEntry(kind, entry.id),
          },
        ]
      : [
          ...(opens ? [{ label: opens.label, onSelect: () => opens.onOpen(entry.id) }] : []),
          toFile,
        ];
  return (
    <LibraryTableRow
      name={name}
      nameNumber={number}
      depth={depth}
      cells={extras.cells}
      picked={picked}
      onPick={() => pick(entry.id)}
      rowKey={extras.rowKey}
      menuItems={menuItems}
      renaming={renaming}
      onRename={(name) => commands.renameLibraryEntry(kind, entry.id, name)}
      onRenameDone={clearInlineRename}
    />
  );
}

function fileNameOf(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/**
 * A file in the folder that is not a valid entry. The tooltip has the reason; it can only be shown in its
 * folder or deleted.
 */
function BrokenFileRow({ file }: { file: BrokenLibraryFile }) {
  const picked = useUiStore((s) => s.pickedLibraryEntryId === file.path);
  const pick = useUiStore((s) => s.pickLibraryEntry);
  return (
    <LibraryTableRow
      name={fileNameOf(file.path)}
      warning={file.message}
      picked={picked}
      onPick={() => pick(file.path)}
      menuItems={[
        { label: 'Show in Folder', onSelect: () => void showInFolder(file.path), ...FILE_ACTION },
        {
          label: 'Delete',
          deletes: true,
          onSelect: () => commands.deleteBrokenLibraryFile(file.kind, file.path),
        },
      ]}
    />
  );
}

/** The action of the selected row. */
function useRowKey(kind: LibraryEntryKind): ((id: string) => LibraryRowKey) | undefined {
  const playing = useLiveStore((s) => s.playing);
  const opens = OPENS[kind];
  if (opens) return (id) => ({ label: opens.label, onClick: () => opens.onOpen(id) });
  if (kind !== 'stage') return undefined;
  return (id) => ({
    label: 'Import to Show',
    onClick: () => commands.importLibraryStageToShow(id),
    disabled: playing,
    title: playing ? STOP_FIRST : undefined,
  });
}

/** The controllers that use each profile, by profile id. */
function useProfileUsers(): (profileId: string) => { content: ReactNode; title: string } {
  const controllers = useEngineStore((s) => s.session.prefs.controllers);
  const inputs = useLiveStore((s) => s.midiInputs);
  return (profileId) => {
    const users = controllers
      .filter((item) => item.profileId === profileId)
      .map((item) => ({
        name: midiInputName(item.input),
        away: !inputs.some((input) => sameMidiInput(input, item.input)),
      }));
    return {
      title: users.map((user) => (user.away ? `${user.name} not found` : user.name)).join(', '),
      content: users.map((user, index) => (
        <span key={user.name} className={user.away ? 'library-table-away' : undefined}>
          {index > 0 ? ', ' : ''}
          {user.name}
          {user.away ? ' not found' : ''}
        </span>
      )),
    };
  };
}

function useColumns(kind: LibraryEntryKind): {
  columns: readonly LibraryTableColumn[];
  extrasOf: (entry: LibraryEntry) => RowExtras;
} {
  const rowKey = useRowKey(kind);
  const usersOf = useProfileUsers();
  const keyOf = (entry: LibraryEntry) => (rowKey ? { rowKey: rowKey(entry.id) } : {});
  switch (kind) {
    case 'effect':
      return { columns: [{ heading: 'effect', width: 'minmax(0, 1fr)' }], extrasOf: keyOf };
    case 'fixtureType':
      return {
        columns: [
          { heading: 'type', width: NAME_WIDTH },
          { heading: 'manufacturer', width: 'minmax(0, 1fr)' },
        ],
        extrasOf: (entry) => {
          const manufacturer = entry.kind === 'fixtureType' ? entry.manufacturer : '';
          return { ...keyOf(entry), cells: [{ content: manufacturer, title: manufacturer }] };
        },
      };
    case 'stage':
      return {
        columns: [
          { heading: 'stage', width: NAME_WIDTH },
          { heading: 'fixtures', width: '110px' },
          { heading: 'universes', width: 'minmax(0, 1fr)' },
        ],
        extrasOf: (entry) => {
          if (entry.kind !== 'stage') return keyOf(entry);
          const universes = entry.universes.join(', ');
          const fixtures = String(entry.fixtureCount);
          return {
            ...keyOf(entry),
            cells: [
              { content: fixtures, title: fixtures },
              { content: universes, title: universes },
            ],
          };
        },
      };
    case 'controllerProfile':
      return {
        columns: [
          { heading: 'profile', width: NAME_WIDTH },
          { heading: 'used by', width: 'minmax(0, 1fr)' },
        ],
        extrasOf: (entry) => ({ cells: [usersOf(entry.id)] }),
      };
  }
}

/** Grouped by type, like in the Browser. */
function EffectRows({
  entries,
  source,
}: {
  entries: readonly LibraryEntry[];
  source: LibrarySource;
}) {
  const { extrasOf } = useColumns('effect');
  return EFFECT_GROUPS.map((group) => {
    const inGroup = entries.filter((entry) => entry.kind === 'effect' && entry.type === group);
    if (inGroup.length === 0) return null;
    const numbers = siblingNumbers(inGroup);
    return (
      <div key={group} role="rowgroup" aria-label={group}>
        <LibraryTableGroup label={group} />
        {inGroup.map((entry) => (
          <EntryRow
            key={entry.id}
            kind="effect"
            entry={entry}
            number={numbers.get(entry.id)}
            source={source}
            extras={extrasOf(entry)}
          />
        ))}
      </div>
    );
  });
}

/** The folder of the user library, with a warning if it is missing. */
function FolderLine({ kind }: { kind: LibraryEntryKind }) {
  const folder = useEngineStore((s) => s.libraryUserFolders.find((item) => item.kind === kind));
  if (!folder) return null;
  return (
    <div className="library-folder-line">
      <span className="library-folder-path shortens mono" title={folder.path}>
        {folder.path}
      </span>
      {folder.found ? null : (
        <WarningMark title="Folder not found. Lumeton makes it again with the next entry." />
      )}
      <FileActionKey
        label="show in folder"
        disabled={!folder.found}
        onClick={() => void showInFolder(folder.path)}
      />
    </div>
  );
}

/**
 * A key that opens a file dialog or the file manager, so it is disabled in a browser with remote access. The
 * span carries the tooltip, because a disabled button gets no pointer events.
 */
function FileActionKey({
  label,
  disabled = false,
  onClick,
}: {
  label: string;
  disabled?: boolean;
  onClick: () => void;
}) {
  return (
    <span title={desktopOnly}>
      <Button look="text" disabled={disabled || FILE_ACTION.disabled} onClick={onClick}>
        {label}
      </Button>
    </span>
  );
}

/** Imports a file into the user library. A fixture file with several DMX modes asks for one first. */
function ImportKey({ kind }: { kind: LibraryEntryKind }) {
  const key = useRef<HTMLSpanElement>(null);
  // For the menu of modes below the key.
  const [at, setAt] = useState<{ left: number; bottom: number } | null>(null);
  const choice = useFileModeChoice('library');
  return (
    <span ref={key}>
      <FileActionKey
        label="import from file…"
        onClick={() => {
          const box = key.current?.getBoundingClientRect();
          setAt(box ? { left: box.left, bottom: box.bottom } : null);
          void importFromFile(kind, 'library');
        }}
      />
      {kind === 'fixtureType' && choice && at ? (
        <ContextMenu
          x={at.left}
          y={at.bottom + 2}
          heading={choice.heading}
          items={choice.items}
          onClose={choice.onClose}
        />
      ) : null}
    </span>
  );
}

/**
 * The entries by name, then the broken files. The search looks at the name and, for fixture types, the
 * manufacturer.
 */
function EntryTable({
  kind,
  title,
  tree,
  source,
  search,
}: {
  kind: LibraryEntryKind;
  title: string;
  tree: LibraryTree;
  source: LibrarySource;
  search: string;
}) {
  const brokenFiles = useEngineStore((s) => s.libraryBrokenFiles);
  const { columns, extrasOf } = useColumns(kind);
  const words = searchWords(search);
  const holdsWords = (text: string) => matchWords(words, text.toLowerCase()) !== null;
  const all = placedEntries(tree)
    .map(({ entry }) => entry)
    .sort((one, other) => one.name.localeCompare(other.name));
  const numbers = siblingNumbers(all);
  const entries = all.filter((entry) =>
    holdsWords(entry.kind === 'fixtureType' ? `${entry.manufacturer} ${entry.name}` : entry.name),
  );
  const allBroken = source === 'user' ? brokenFiles.filter((file) => file.kind === kind) : [];
  const broken = allBroken.filter((file) => holdsWords(fileNameOf(file.path)));
  const emptyLine =
    source === 'factory' || all.length > 0 || allBroken.length > 0 ? undefined : EMPTY_USER[kind];
  return (
    <LibraryTable columns={columns} showHeadings={kind !== 'effect'} label={title}>
      {kind === 'effect' ? (
        <EffectRows entries={entries} source={source} />
      ) : (
        entries.map((entry) => (
          <EntryRow
            key={entry.id}
            kind={kind}
            entry={entry}
            number={numbers.get(entry.id)}
            source={source}
            extras={extrasOf(entry)}
          />
        ))
      )}
      {broken.map((file) => (
        <BrokenFileRow key={file.path} file={file} />
      ))}
      {emptyLine ? <LibraryTablePlaceholder>{emptyLine}</LibraryTablePlaceholder> : null}
    </LibraryTable>
  );
}

/**
 * The factory fixture types as a tree, or as a list of devices during a search. Only the visible rows are
 * rendered.
 */
function FactoryTypeTable({ title, search }: { title: string; search: string }) {
  const { rows, toggle } = useFactoryTypeRows('settings', search);
  const { listRef, first, end, room, scrollToTop } = useRowWindow<HTMLDivElement>(
    rows.length,
    TABLE_ROW_H,
  );
  const rowKey = useRowKey('fixtureType');
  const hits = searchWords(search).length > 0;
  // The best hits come first.
  useLayoutEffect(() => {
    if (hits) scrollToTop();
  }, [hits, search, scrollToTop]);
  const type = { heading: 'type', width: hits ? NAME_WIDTH : 'minmax(0, 1fr)' };
  const manufacturer = { heading: 'manufacturer', width: 'minmax(0, 1fr)' };
  return (
    <LibraryTable columns={hits ? [type, manufacturer] : [type]} label={title}>
      <div role="rowgroup" ref={listRef} style={room}>
        {rows.slice(first, end).map((row) =>
          row.kind === 'mode' ? (
            <EntryRow
              key={row.key}
              kind="fixtureType"
              entry={row.entry}
              name={row.label}
              depth={row.depth}
              source="factory"
              extras={{
                cells: hits ? [{ content: '', title: '' }] : [],
                rowKey: rowKey?.(row.entry.id),
              }}
            />
          ) : (
            <LibraryTableBranch
              key={row.key}
              name={row.name}
              depth={row.depth}
              open={row.open}
              cell={row.kind === 'device' ? (row.manufacturer ?? undefined) : undefined}
              onToggle={() => toggle(row.key)}
            />
          ),
        )}
      </div>
    </LibraryTable>
  );
}

/**
 * One library page: the entries of a kind, from the factory or the user library. It reads the folder anew
 * each time it opens, so files added by hand show up.
 */
export function LibraryPage({ kind, title }: { kind: LibraryEntryKind; title: string }) {
  const chosen = useUiStore((s) => s.settingsLibrarySources[kind]);
  const setSource = useUiStore((s) => s.setSettingsLibrarySource);
  const [search, setSearch] = useState('');
  // The factory fixture types have no folders.
  const tree = useEngineStore((s) => {
    if (chosen === 'user') return libraryTreeOf(s.libraryUser, kind);
    return kind === 'fixtureType' ? null : libraryTreeOf(s.libraryFactory, kind);
  });
  useEffect(() => {
    commands.listLibrary();
  }, [kind]);

  return (
    <>
      <SettingsPageHead
        title={title}
        end={
          <>
            {kind === 'fixtureType' ? (
              <SearchInput
                value={search}
                placeholder="Search"
                ariaLabel="Search"
                onChange={setSearch}
              />
            ) : null}
            <SegmentedControl
              options={SOURCES}
              selected={chosen}
              ariaLabel="Library"
              onSelect={(value) => setSource(kind, value === 'user' ? 'user' : 'factory')}
            />
            <ImportKey kind={kind} />
          </>
        }
      />
      <FolderLine kind={kind} />
      {tree ? (
        <EntryTable kind={kind} title={title} tree={tree} source={chosen} search={search} />
      ) : (
        <FactoryTypeTable title={title} search={search} />
      )}
    </>
  );
}
