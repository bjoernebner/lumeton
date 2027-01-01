import { useState, type CSSProperties, type DragEvent, type MouseEvent } from 'react';
import { EmptyState } from '../../atoms/EmptyState';
import { cx } from '../../lib/cx';
import { GROUP_CELL_MIME } from '../../lib/dragTypes';
import { EDIT_KEYS } from '../../lib/keyCommands';
import { ContextMenu } from '../../molecules/ContextMenu';
import type { Group } from '../../protocol/wireTypes';
import type { GroupMember } from '../../show/groupFill';
import { groupGridOf } from '../../show/showLookup';
import { commands } from '../../state/commands';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage, useSelection } from '../../state/useShowViews';
import { fxChainItem } from '../fx-chain/showInFxChain';
import { accentColorCss } from '../../theme/colorPalette';

/**
 * The grid of a group on the active stage, one cell per capability in reading order. Cells can be dragged to
 * swap them, and Delete empties one. Empty cells count, so a row never wraps.
 */
export function GroupGrid({
  group,
  members,
}: {
  group: Group;
  members: ReadonlyMap<string, GroupMember>;
}) {
  const stage = useActiveStage();
  const grid = groupGridOf(stage, group.id);
  const selection = useSelection();
  const select = useUiStore((s) => s.select);
  const [dropCell, setDropCell] = useState<number | null>(null);
  const [menu, setMenu] = useState<{ x: number; y: number; capability: GroupMember } | null>(null);
  const selectedCell =
    selection?.kind === 'cell' && selection.groupId === group.id ? selection.cell : null;
  const selectCell = (cell: number) => select({ kind: 'cell', groupId: group.id, cell });

  const openMenu = (e: MouseEvent, capability: GroupMember) => {
    e.preventDefault();
    setMenu({ x: e.clientX, y: e.clientY, capability });
  };

  if (!grid) return <EmptyState>{EMPTY_GROUP}</EmptyState>;

  const allowDrop = (e: DragEvent, cell: number) => {
    if (!Array.from(e.dataTransfer.types).includes(GROUP_CELL_MIME)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'move';
    setDropCell(cell);
  };
  const drop = (e: DragEvent, cell: number) => {
    if (!Array.from(e.dataTransfer.types).includes(GROUP_CELL_MIME)) return;
    e.preventDefault();
    setDropCell(null);
    const [groupId, from] = e.dataTransfer.getData(GROUP_CELL_MIME).split('\t');
    if (groupId !== group.id || Number(from) === cell) return;
    commands.moveGroupCell(group.id, Number(from), cell);
    selectCell(cell);
  };

  const renderCell = (cell: number) => {
    const id = grid.cells[cell] ?? null;
    const capability = id === null ? undefined : members.get(id);
    return (
      <span
        key={cell}
        className={cx(
          'group-cell',
          !capability && 'is-empty',
          selectedCell === cell && 'is-selected',
          dropCell === cell && 'is-drop',
        )}
        title={capability ? cellTitle(capability) : undefined}
        data-empty-cell={capability ? undefined : cell}
        draggable={capability !== undefined}
        onDragStart={(e) => {
          if (!capability) return;
          e.dataTransfer.setData(GROUP_CELL_MIME, `${group.id}\t${cell}`);
          e.dataTransfer.effectAllowed = 'move';
        }}
        onDragOver={(e) => allowDrop(e, cell)}
        onDragLeave={() => setDropCell(null)}
        onDrop={(e) => drop(e, cell)}
        onClick={() => selectCell(cell)}
        onContextMenu={(e) => {
          if (!capability) return;
          selectCell(cell);
          openMenu(e, capability);
        }}
      >
        {capability ? <CellText capability={capability} /> : null}
      </span>
    );
  };

  return (
    <div
      className="group-grid"
      role="group"
      aria-label={`Cells of ${group.name}`}
      style={{ '--group-color': accentColorCss(group.color) } as CSSProperties}
    >
      <div className="group-row" aria-hidden>
        <span className="group-row-number" />
        <div className="group-cells">
          {Array.from({ length: grid.columns }, (_, column) => (
            <span key={column} className="group-column-number">
              {column + 1}
            </span>
          ))}
        </div>
      </div>
      {Array.from({ length: grid.rows }, (_, row) => (
        <div key={row} className="group-row">
          <span className="group-row-number">{row + 1}</span>
          <div className="group-cells">
            {Array.from({ length: grid.columns }, (_, column) =>
              renderCell(row * grid.columns + column),
            )}
          </div>
        </div>
      ))}
      {menu ? (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          onClose={() => setMenu(null)}
          items={[
            fxChainItem(menu.capability.fixture.id, menu.capability.id),
            {
              label: `Remove from ${group.name}`,
              deletes: true,
              shortcut: EDIT_KEYS.delete,
              onSelect: () => commands.removeFromGroup(group.id, [menu.capability.id]),
            },
          ]}
        />
      ) : null}
    </div>
  );
}

function CellText({ capability }: { capability: GroupMember }) {
  return (
    <>
      <b>{capability.number}</b>
      {capability.label}
    </>
  );
}

const cellTitle = ({ number, label }: GroupMember) => `${number} ${label}`;

/** In the middle of an empty grid or scene table. */
export const EMPTY_GROUP = 'drag fixtures here from the stage, or click them and then here';
