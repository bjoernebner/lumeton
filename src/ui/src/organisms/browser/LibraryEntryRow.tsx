import { useEffect, useRef, type DragEvent } from 'react';
import { startPatchDrag } from '../../hooks/patchDrag';
import { setEffectDragData } from '../../lib/clipContentDrag';
import { LIBRARY_ENTRY_MIME } from '../../lib/dragTypes';
import { STOP_FIRST } from '../../lib/labels';
import type { BrowserLibraryKind, LibrarySource } from '../../lib/libraryTrees';
import { BrowserRow } from '../../molecules/BrowserRow';
import { rowMenu } from '../../molecules/rowMenu';
import type { LibraryEntry } from '../../protocol/wireTypes';
import { commands } from '../../state/commands';
import { useLiveStore } from '../../state/connectedStores';
import { exportToFile } from '../../state/fileDialogs';
import { stageModeOf } from '../../state/uiLayout';
import { useUiStore } from '../../state/uiStore';
import {
  useOpenLibraryEffect,
  useOpenLibraryFixtureType,
  useOpenLibraryStage,
  useSelection,
} from '../../state/useShowViews';
import { EffectGlyphs } from './EffectRowList';
import { libraryEffectFacts } from './effectRows';

/**
 * The import command per kind. A stage plays at once after the import, so it is only possible while the show
 * is stopped.
 */
const KINDS: Record<
  BrowserLibraryKind,
  {
    rename: (id: string, name: string) => void;
    remove: (id: string) => void;
    owner: 'Show' | 'Stage';
    importToOwner: (id: string) => void;
  }
> = {
  effect: {
    rename: (id, name) => commands.renameLibraryEntry('effect', id, name),
    remove: (id) => commands.deleteLibraryEntry('effect', id),
    owner: 'Show',
    importToOwner: commands.importEffectToShow,
  },
  fixtureType: {
    rename: (id, name) => commands.renameLibraryEntry('fixtureType', id, name),
    remove: (id) => commands.deleteLibraryEntry('fixtureType', id),
    owner: 'Stage',
    importToOwner: commands.importFixtureTypeToStage,
  },
  stage: {
    rename: (id, name) => commands.renameLibraryEntry('stage', id, name),
    remove: (id) => commands.deleteLibraryEntry('stage', id),
    owner: 'Show',
    importToOwner: (id) => commands.importLibraryStageToShow(id),
  },
};

/** Opens an entry read-only. Not for a stage, which opens on a click. */
const OPENS: Partial<
  Record<BrowserLibraryKind, (id: string) => { label: string; onOpen: () => void }>
> = {
  effect: (id) => ({ label: 'Open in Effect', onOpen: () => commands.openLibraryEffect(id) }),
  fixtureType: (id) => ({
    label: 'Open in Type',
    onOpen: () => commands.openLibraryFixtureType(id),
  }),
};

/**
 * An entry can be dragged onto its target, and one of the user library into a folder. A stage is only
 * imported from the menu.
 */
function startEntryDrag(e: DragEvent, entry: LibraryEntry, source: LibrarySource) {
  if (entry.kind === 'effect') {
    setEffectDragData(e, entry.id, entry.type);
  } else if (entry.kind === 'fixtureType') {
    startPatchDrag(e, {
      kind: 'fixtureType',
      fixtureTypeId: entry.id,
      channelCount: entry.channelCount,
    });
  }
  if (source === 'user') {
    e.dataTransfer.setData(LIBRARY_ENTRY_MIME, entry.id);
    e.dataTransfer.effectAllowed = 'copyMove';
  } else {
    e.dataTransfer.effectAllowed = 'copy';
  }
}

/**
 * A library entry. It is imported by drag or menu, and one of the user library can be renamed and deleted. A
 * click selects it, or opens it read-only in the workspace that shows its kind.
 */
export function LibraryEntryRow({
  entry,
  label = entry.name,
  kind: entryKind,
  source,
  folder,
  listScrolls = false,
}: {
  entry: LibraryEntry;
  /** Replaces the name, for a mode of a device. */
  label?: string;
  kind: BrowserLibraryKind;
  source: LibrarySource;
  /** For a search hit. */
  folder?: string | null;
  /** The list scrolls to the entry itself, because it renders only the visible rows. */
  listScrolls?: boolean;
}) {
  const rowRef = useRef<HTMLDivElement>(null);
  const renaming = useUiStore((s) => s.inlineRenameId === entry.id);
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const picked = useUiStore((s) => s.pickedLibraryEntryId === entry.id);
  const pickLibraryEntry = useUiStore((s) => s.pickLibraryEntry);
  const kind = KINDS[entryKind];
  const ofUser = source === 'user';
  const inEffect = useUiStore((s) => s.workspace === 'effect');
  // In Arrange and Perform a click selects the effect, so the row follows the selection.
  const selects = useUiStore((s) => s.workspace === 'arrange' || s.workspace === 'perform');
  const selection = useSelection();
  const selectedHere =
    selection?.kind === 'libraryEffect' && selection.effectId === entry.id && selects;
  const filled = entry.kind === 'effect' && selects ? selectedHere : picked;
  const inGraph = useOpenLibraryEffect()?.id === entry.id && inEffect;
  const inType = useUiStore((s) => stageModeOf(s) === 'type');
  const inPatch = useUiStore((s) => s.workspace === 'patch');
  const playing = useLiveStore((s) => s.playing);
  const inTypeView = useOpenLibraryFixtureType()?.id === entry.id && inType;
  const inStagePatch = useUiStore((s) => stageModeOf(s) === 'patch');
  const inStageView = useOpenLibraryStage()?.id === entry.id && inStagePatch;
  const shown = inGraph || inTypeView || inStageView;
  const effectFacts = libraryEffectFacts(entry);
  // After the Browser has restored its scroll position.
  useEffect(() => {
    if (filled && !listScrolls) rowRef.current?.scrollIntoView({ block: 'nearest' });
  }, [filled, listScrolls]);
  return (
    <div ref={rowRef} className="tree-node-content" data-tour={`entry/${entry.id}`}>
      <BrowserRow
        selected={filled}
        isPlace={shown}
        open={shown ? undefined : OPENS[entryKind]?.(entry.id)}
        leading={effectFacts ? <EffectGlyphs row={effectFacts} /> : undefined}
        label={label}
        where={folder ?? undefined}
        title={entry.kind === 'effect' ? entry.description : undefined}
        onSelect={() => {
          if (entry.kind === 'effect' && selects) {
            commands.selectLibraryEffect(entry.id);
            return;
          }
          pickLibraryEntry(entry.id);
          // A click opens the effect read-only.
          if (entry.kind === 'effect' && inEffect) commands.openLibraryEffect(entry.id);
          // In `patch` a click shows the type or the stage in place of the current one.
          if (entry.kind === 'fixtureType' && inPatch) commands.openLibraryFixtureType(entry.id);
          if (entry.kind === 'stage' && inPatch) commands.openLibraryStage(entry.id);
        }}
        onRename={ofUser ? (name) => kind.rename(entry.id, name) : undefined}
        menuItems={rowMenu({
          importTo: {
            owner: kind.owner,
            onSelect: () => kind.importToOwner(entry.id),
            blockedBy: entryKind === 'stage' && playing ? STOP_FIRST : null,
          },
          exportToFile: () => void exportToFile(entryKind, entry, 'library'),
          remove: ofUser ? () => kind.remove(entry.id) : undefined,
        })}
        renaming={renaming}
        onRenameStart={() => startInlineRename(entry.id)}
        onRenameDone={clearInlineRename}
        draggable={entryKind !== 'stage' || ofUser}
        onDragStart={(e) => startEntryDrag(e, entry, source)}
      />
    </div>
  );
}
