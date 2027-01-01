import { useEffect, useLayoutEffect, useRef } from 'react';
import { useRowWindow } from '../../hooks/useRowWindow';
import type { FactoryTypeRow } from '../../lib/factoryTypes';
import { BrowserRow } from '../../molecules/BrowserRow';
import { TreeNode } from '../../molecules/TreeNode';
import { useUiStore } from '../../state/uiStore';
import { BROWSER_ROW_H } from './layout';
import { LibraryEntryRow } from './LibraryEntryRow';
import { useFactoryTypeRows } from './useFactoryTypeRows';

/**
 * The factory fixture types as a tree of manufacturers, devices and modes, or as a flat list of devices
 * during a search. There are thousands, so only the visible rows are rendered and the list itself scrolls to
 * a selected mode.
 */
export function FactoryTypeList({ search }: { search: string }) {
  const { rows, toggle } = useFactoryTypeRows('browser', search);
  const { listRef, first, end, room, scrollToRow, scrollToTop } = useRowWindow<HTMLUListElement>(
    rows.length,
    BROWSER_ROW_H,
  );
  const searching = search.trim() !== '';
  // The best hits come first.
  useLayoutEffect(() => {
    if (searching) scrollToTop();
  }, [searching, search, scrollToTop]);

  const pickedId = useUiStore((s) => s.pickedLibraryEntryId);
  const pickedRow = rows.findIndex((row) => row.kind === 'mode' && row.key === pickedId);
  const latestPickedRow = useRef(pickedRow);
  useLayoutEffect(() => {
    latestPickedRow.current = pickedRow;
  });
  // Only when the selection changes or the tree opens to it, not whenever rows above it change.
  const idToShow = pickedRow < 0 || searching ? null : pickedId;
  useEffect(() => {
    if (idToShow !== null) scrollToRow(latestPickedRow.current);
  }, [idToShow, scrollToRow]);

  return (
    <ul className="tree-list factory-type-tree" ref={listRef} style={room}>
      {rows.slice(first, end).map((row) => (
        <FactoryTypeNode key={row.key} row={row} onToggle={() => toggle(row.key)} />
      ))}
    </ul>
  );
}

function FactoryTypeNode({ row, onToggle }: { row: FactoryTypeRow; onToggle: () => void }) {
  if (row.kind === 'mode') {
    return (
      <TreeNode
        depth={row.depth}
        row={
          <LibraryEntryRow
            entry={row.entry}
            label={row.label}
            kind="fixtureType"
            source="factory"
            listScrolls
          />
        }
      />
    );
  }
  const manufacturer = row.kind === 'device' ? (row.manufacturer ?? undefined) : undefined;
  return (
    <TreeNode
      depth={row.depth}
      expanded={row.open}
      onToggle={onToggle}
      toggleLabel={row.kind}
      row={
        <BrowserRow
          label={row.name}
          where={manufacturer}
          title={manufacturer}
          onSelect={onToggle}
        />
      }
    />
  );
}
