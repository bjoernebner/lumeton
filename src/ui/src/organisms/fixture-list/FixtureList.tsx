import { useMemo } from 'react';
import { Button } from '../../atoms/Button';
import { FoldAllGlyph } from '../../atoms/FoldAllGlyph';
import { patchDragOf } from '../../hooks/patchDrag';
import { useDropTarget } from '../../hooks/useDropTarget';
import { cx } from '../../lib/cx';
import type { Stage } from '../../protocol/wireTypes';
import { pickTreeOf } from '../../show/lampPick';
import { commands } from '../../state/commands';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage } from '../../state/useShowViews';
import { ListBeside } from '../browser/BrowserLayout';
import {
  fixtureListRows,
  rowKeysOf,
  type FixtureListScope,
  type FixtureListUse,
} from './fixtureListRows';
import { FixtureRow } from './FixtureRow';
import { usePickedRows, useRowPicking } from './listPick';
import { useOpenToPicked } from './rowFold';
import { useOpenGroupFill } from './useOpenGroupFill';

/**
 * The fixtures of the active stage in patch order. In `patch` a fixture type can be dropped here and lands
 * after the last fixture. With `stage` it shows a library stage read-only.
 */
export function FixtureList({ use, stage: readStage }: { use: FixtureListUse; stage?: Stage }) {
  const activeStage = useActiveStage();
  const stage = readStage ?? activeStage;
  const fill = useOpenGroupFill(use, stage);
  const tree = useMemo(() => pickTreeOf(stage, fill?.fitting), [stage, fill]);
  const scope: FixtureListScope = { use, stage, fill, tree };
  const rows = useMemo(() => fixtureListRows(stage, fill), [stage, fill]);
  const picks = usePickedRows(use);
  const picking = useRowPicking(scope, rows, picks);
  useOpenToPicked(tree, picks);
  // Only `patch` changes the patch.
  const typeDrop = useDropTarget(
    (e) => use === 'build' && patchDragOf(e)?.kind === 'fixtureType',
    (e) => {
      const drag = patchDragOf(e);
      if (drag?.kind === 'fixtureType') commands.patchFixtureAfterLast(drag.fixtureTypeId);
    },
  );
  const saysWhenEmpty = fill ? fill.none : use === 'build' ? 'drag a type here' : null;
  return (
    <div className="fixture-list-drop" {...typeDrop.handlers}>
      <div className="fixture-list-head">
        <FoldAllKey rowKeys={useMemo(() => rows.flatMap(rowKeysOf), [rows])} />
        <span className="fixture-list-head-columns">
          <span className="fixture-list-head-address">address</span>
          <span>name</span>
          <span className="fixture-list-head-number">#</span>
        </span>
      </div>
      <ListBeside scrollKey="fixtures" empty={rows.length === 0 ? saysWhenEmpty : null}>
        <ul className={cx('tree-list', typeDrop.over && 'is-type-drop')}>
          {rows.map((row) => (
            <FixtureRow key={row.fixture.id} scope={scope} row={row} picking={picking} />
          ))}
        </ul>
      </ListBeside>
    </div>
  );
}

/** Opens every fixture with its parts, or closes them when all are open. */
function FoldAllKey({ rowKeys }: { rowKeys: readonly string[] }) {
  const allOpen = useUiStore(
    (s) => rowKeys.length > 0 && rowKeys.every((key) => s.browserExpandedRows.has(key)),
  );
  const expandRows = useUiStore((s) => s.expandBrowserRows);
  const foldRows = useUiStore((s) => s.foldBrowserRows);
  return (
    <Button
      className="tree-node-expand fixture-list-fold-all"
      title={allOpen ? 'Fold all fixtures' : 'Unfold all fixtures'}
      disabled={rowKeys.length === 0}
      onClick={() => (allOpen ? foldRows(rowKeys) : expandRows(rowKeys))}
    >
      <FoldAllGlyph fold={allOpen} />
    </Button>
  );
}
