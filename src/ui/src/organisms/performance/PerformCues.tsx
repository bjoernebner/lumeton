import { useState, type MouseEvent, type ReactNode } from 'react';
import { Button } from '../../atoms/Button';
import { CommitField } from '../../atoms/CommitField';
import { ContextMenu } from '../../molecules/ContextMenu';
import { PerformCueButton, PerformCueGlyph } from '../../molecules/PerformCueButton';
import { commands } from '../../state/commands';
import { cueNameId } from '../../state/commands/perform';
import { useUiStore } from '../../state/uiStore';
import { useLiveStore } from '../../state/connectedStores';
import { RIGHT_COLUMN_W, ROW_H, TOP_ROW_H } from '../../lib/rowGeometry';
import { windowFollowsFocus, type PagedWindow } from './performGeometry';

/**
 * The cues on the right of the pads, one key per row. A cue launches its row in every track. The menu renames
 * cues, and inserts and deletes rows in every track; the names move with their rows.
 */
export function PerformCues({
  corner,
  padWindow,
  rows,
  cueNames,
  usedRows,
  onDeleteRow,
  rowHasClip,
  canInsertRow,
  onAddRow,
}: {
  corner: ReactNode;
  /** The same as for the columns. */
  padWindow: PagedWindow;
  rows: number;
  cueNames: readonly (string | null)[];
  /** Up to the last clip or the last cue with a name. */
  usedRows: number;
  /** For an unused row it only hides the row. */
  onDeleteRow: (row: number) => void;
  /** In any track. */
  rowHasClip: (row: number) => boolean;
  /** False if a clip would move past the last row. */
  canInsertRow: (row: number) => boolean;
  /** Null at the maximum number of rows. */
  onAddRow: (() => void) | null;
}) {
  const [menu, setMenu] = useState<{ x: number; y: number; row: number } | null>(null);
  const renamingId = useUiStore((s) => s.inlineRenameId);
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const setPadStart = useUiStore((s) => s.setPadWindowStart);

  return (
    <div className="perform-cues" style={{ width: RIGHT_COLUMN_W }}>
      <div className="perform-cues-head" style={{ height: TOP_ROW_H }}>
        {corner}
      </div>
      <div className="perform-cues-keys">
        <div className="perform-pad-window" style={{ height: padWindow.size * ROW_H }}>
          <div
            className="perform-pad-list"
            style={{ transform: `translateY(${-padWindow.start * ROW_H}px)` }}
            onFocus={windowFollowsFocus(padWindow, setPadStart)}
          >
            {Array.from({ length: rows }, (_, row) =>
              renamingId === cueNameId(row) ? (
                <div key={row} className="perform-cue-rename">
                  <PerformCueGlyph empty={!rowHasClip(row)} />
                  <CommitField
                    value={cueNames[row] ?? ''}
                    ariaLabel={`Name of row ${row + 1}`}
                    placeholder={`${row + 1}`}
                    autoFocus
                    selectOnMount
                    onCommit={(name) => commands.renameCue(row, name || null)}
                    onEscape={clearInlineRename}
                    onBlurDone={clearInlineRename}
                  />
                </div>
              ) : (
                <CueKey
                  key={row}
                  row={row}
                  name={cueNames[row] ?? null}
                  quiet={!rowHasClip(row)}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    setMenu({ x: e.clientX, y: e.clientY, row });
                  }}
                />
              ),
            )}
          </div>
        </div>
        <div className="perform-create-block">
          {onAddRow ? (
            <Button className="perform-create-row" title="Show one more row" onClick={onAddRow}>
              +
            </Button>
          ) : null}
        </div>
      </div>
      {menu ? (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          onClose={() => setMenu(null)}
          items={[
            {
              label: 'Rename',
              onSelect: () => startInlineRename(cueNameId(menu.row)),
            },
            {
              label: 'Insert Row Above',
              disabled: menu.row >= usedRows || !canInsertRow(menu.row),
              onSelect: () => commands.insertPerformRow(menu.row),
            },
            {
              label: 'Insert Row Below',
              disabled: menu.row + 1 >= usedRows || !canInsertRow(menu.row + 1),
              onSelect: () => commands.insertPerformRow(menu.row + 1),
            },
            {
              label: 'Delete Row',
              deletes: true,
              onSelect: () => onDeleteRow(menu.row),
            },
          ]}
        />
      ) : null}
    </div>
  );
}

/** Reads from the live stream only whether a track waits for its row. */
function CueKey({
  row,
  name,
  quiet,
  onContextMenu,
}: {
  row: number;
  name: string | null;
  quiet: boolean;
  onContextMenu: (e: MouseEvent) => void;
}) {
  const waiting = useLiveStore((s) =>
    s.performs.some((item) => item.waiting?.kind === 'launch' && item.waiting.row === row),
  );
  return (
    <PerformCueButton
      row={row}
      name={name}
      waiting={waiting}
      quiet={quiet}
      onPress={(flash) => commands.launchPerformCue(row, flash)}
      onRelease={() => commands.releasePerformCue(row)}
      onContextMenu={onContextMenu}
    />
  );
}
