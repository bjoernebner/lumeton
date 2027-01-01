import { useLayoutEffect, useRef } from 'react';
import { pickKey, type Picked, type PickTree } from '../../show/lampPick';
import { pickedRowsOf } from '../../state/selection';
import { useUiStore } from '../../state/uiStore';
import { useSelection } from '../../state/useShowViews';
import { rowKeysAbove } from './fixtureListRows';

/** Opens the rows above what is newly picked. What was picked before stays folded. */
export function useOpenToPicked(tree: PickTree, picks: readonly Picked[]) {
  const expandRows = useUiStore((s) => s.expandBrowserRows);
  const known = useRef<ReadonlySet<string>>(new Set());
  useLayoutEffect(() => {
    const added = picks.filter((picked) => !known.current.has(pickKey(picked)));
    known.current = new Set(picks.map(pickKey));
    const keys = added.flatMap((picked) => rowKeysAbove(tree, picked));
    if (keys.length > 0) expandRows(keys);
  }, [picks, tree, expandRows]);
}

/**
 * The open state of a row and its toggle; none for a row without content. Folding a row over the selected
 * capability clears the selection, so the Inspector never shows a hidden one.
 */
export function useRowFold(
  tree: PickTree,
  row: Picked,
  hasChildren: boolean,
): { open: boolean; toggle: (() => void) | undefined } {
  const rowKey = pickKey(row);
  const expanded = useUiStore((s) => s.browserExpandedRows.has(rowKey));
  const toggleRow = useUiStore((s) => s.toggleBrowserRow);
  const select = useUiStore((s) => s.select);
  const selection = useSelection();
  if (!hasChildren) return { open: false, toggle: undefined };
  const toggle = () => {
    const [explained] = selection?.kind === 'fixture' ? pickedRowsOf(selection) : [];
    if (expanded && explained && rowKeysAbove(tree, explained).includes(rowKey)) select(null);
    toggleRow(rowKey);
  };
  return { open: expanded, toggle };
}
