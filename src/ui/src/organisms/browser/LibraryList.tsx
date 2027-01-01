import { useMemo, useRef, useState, type DragEvent } from 'react';
import { useDropTarget } from '../../hooks/useDropTarget';
import { LIBRARY_ENTRY_MIME } from '../../lib/dragTypes';
import {
  libraryFolderRowKey,
  libraryTreeOf,
  placedEntries,
  type BrowserLibraryKind,
  type LibrarySource,
  type PlacedLibraryEntry,
} from '../../lib/libraryTrees';
import { textMatches } from '../../lib/textMatches';
import { BrowserRow } from '../../molecules/BrowserRow';
import { TreeNode } from '../../molecules/TreeNode';
import type { LibraryEntry, LibraryFolder, LibraryTree } from '../../protocol/wireTypes';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { LibraryEntryRow } from './LibraryEntryRow';

const NEW_FOLDER_NAME = 'Folder';

const isUserEntryDrag = (e: DragEvent) =>
  Array.from(e.dataTransfer.types).includes(LIBRARY_ENTRY_MIME);

/** Null is the top level. */
function dropInto(
  e: DragEvent,
  kind: BrowserLibraryKind,
  tree: LibraryTree,
  folder: string | null,
) {
  const id = e.dataTransfer.getData(LIBRARY_ENTRY_MIME);
  const from = placedEntries(tree).find(({ entry }) => entry.id === id);
  if (from && from.folder !== folder) commands.moveLibraryEntries(kind, [id], folder);
}

/**
 * The name field of a folder that does not exist yet, because two folders cannot share a name. Enter or a
 * click away creates it, Escape uses the proposed name. A rejected name stays in the field.
 */
function NewFolderRow({ kind }: { kind: BrowserLibraryKind }) {
  const [rejected, setRejected] = useState<{ name: string; times: number } | null>(null);
  // Enter commits and then blurs the field, so the folder is only created once.
  const waiting = useRef(false);
  const close = () => {
    const ui = useUiStore.getState();
    if (ui.newLibraryFolderKind === kind) ui.nameNewLibraryFolder(null);
  };
  const make = (name: string) => {
    if (waiting.current) return;
    waiting.current = true;
    commands.createLibraryFolder(kind, name, (ack) => {
      waiting.current = false;
      if (ack.ok) close();
      else setRejected((before) => ({ name, times: (before?.times ?? 0) + 1 }));
    });
  };
  const leave = () => {
    if (waiting.current) return;
    if (rejected) close();
    else make(NEW_FOLDER_NAME);
  };
  return (
    <TreeNode
      row={
        <BrowserRow
          // A new field after each rejection, with the rejected name selected.
          key={rejected?.times ?? 0}
          label={rejected?.name ?? NEW_FOLDER_NAME}
          renaming
          onRename={make}
          onRenameStart={() => {}}
          onRenameDone={leave}
        />
      }
    />
  );
}

/** One of the user library is a drop target. */
function LibraryFolderNode({
  folder,
  source,
  kind,
  tree,
  onHover,
}: {
  folder: LibraryFolder;
  source: LibrarySource;
  kind: BrowserLibraryKind;
  tree: LibraryTree;
  onHover?: (entry: LibraryEntry | null) => void;
}) {
  const key = libraryFolderRowKey(source, kind, folder.name);
  const expanded = useUiStore((s) => s.browserExpandedRows.has(key));
  const toggle = useUiStore((s) => s.toggleBrowserRow);
  const renaming = useUiStore((s) => s.inlineRenameId === key);
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const ofUser = source === 'user';
  const drop = useDropTarget(
    isUserEntryDrag,
    (e) => {
      e.stopPropagation();
      dropInto(e, kind, tree, folder.name);
    },
    'move',
  );
  return (
    <TreeNode
      className={drop.over ? 'library-folder is-drop-target' : 'library-folder'}
      dropTarget={ofUser ? drop.handlers : undefined}
      expanded={expanded}
      onToggle={() => toggle(key)}
      toggleLabel="folder"
      onRowPointerEnter={() => onHover?.(null)}
      row={
        <BrowserRow
          label={folder.name}
          onSelect={() => toggle(key)}
          // A right-click must not open or close the folder.
          rightClickSelects={false}
          onRename={
            ofUser ? (name) => commands.renameLibraryFolder(kind, folder.name, name) : undefined
          }
          renaming={renaming}
          onRenameStart={() => startInlineRename(key)}
          onRenameDone={clearInlineRename}
          menuItems={
            ofUser
              ? [
                  {
                    label: 'Unpack Folder',
                    onSelect: () => commands.unpackLibraryFolder(kind, folder.name),
                  },
                  {
                    label: 'Delete',
                    deletes: true,
                    onSelect: () => commands.deleteLibraryFolder(kind, folder.name),
                  },
                ]
              : []
          }
        />
      }
    >
      <ul className="tree-list tree-list--nested">
        {folder.entries.map((entry) => (
          <TreeNode
            key={entry.id}
            onRowPointerEnter={() => onHover?.(entry)}
            row={<LibraryEntryRow entry={entry} kind={kind} source={source} />}
          />
        ))}
      </ul>
    </TreeNode>
  );
}

/**
 * The entries of one kind, as a tree of folders, or flat while a search or filter is active. In the user
 * library entries can be dragged into folders and out of them. `FactoryTypeList` shows the factory fixture
 * types.
 */
export function LibraryList({
  source,
  kind,
  search,
  passes,
  narrowed = false,
  onHover,
}: (
  | { source: 'user'; kind: BrowserLibraryKind }
  | { source: 'factory'; kind: Exclude<BrowserLibraryKind, 'fixtureType'> }
) & {
  search: string;
  /** The filter beside the search, if there is one. */
  passes?: (entry: LibraryEntry) => boolean;
  /** The hits are shown flat, as in a search. */
  narrowed?: boolean;
  onHover?: (entry: LibraryEntry | null) => void;
}) {
  const tree = useEngineStore((s) =>
    source === 'factory'
      ? libraryTreeOf(s.libraryFactory, kind)
      : libraryTreeOf(s.libraryUser, kind),
  );
  const naming = useUiStore((s) => s.newLibraryFolderKind === kind) && source === 'user';
  const hits = useMemo((): readonly PlacedLibraryEntry[] | null => {
    if (search.trim() === '' && !narrowed) return null;
    return placedEntries(tree).filter(
      ({ entry }) => textMatches(search, entry.name) && (passes?.(entry) ?? true),
    );
  }, [tree, search, narrowed, passes]);

  const room = (
    <ul className="tree-list" onPointerLeave={() => onHover?.(null)}>
      {hits
        ? hits.map(({ entry, folder }) => (
            <li key={entry.id} onPointerEnter={() => onHover?.(entry)}>
              <LibraryEntryRow entry={entry} kind={kind} source={source} folder={folder} />
            </li>
          ))
        : [
            naming ? <NewFolderRow key="newFolder" kind={kind} /> : null,
            ...tree.folders.map((folder) => (
              <LibraryFolderNode
                key={`folder/${folder.name}`}
                folder={folder}
                source={source}
                kind={kind}
                tree={tree}
                onHover={onHover}
              />
            )),
            ...tree.entries.map((entry) => (
              <TreeNode
                key={entry.id}
                onRowPointerEnter={() => onHover?.(entry)}
                row={<LibraryEntryRow entry={entry} kind={kind} source={source} />}
              />
            )),
          ]}
    </ul>
  );
  if (source === 'factory') return <div className="library-tree">{room}</div>;
  return (
    <div
      className="library-tree library-drop-room"
      onDragOver={(e) => {
        if (!isUserEntryDrag(e)) return;
        e.preventDefault();
        e.dataTransfer.dropEffect = 'move';
      }}
      onDrop={(e) => {
        if (!isUserEntryDrag(e)) return;
        e.preventDefault();
        dropInto(e, kind, tree, null);
      }}
    >
      {room}
    </div>
  );
}
