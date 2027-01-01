import { useCallback, useMemo, useRef, type PointerEvent } from 'react';
import type { RowClickKeys } from '../../molecules/BrowserRow';
import type { ContextMenuItem } from '../../molecules/ContextMenu';
import type { Stage } from '../../protocol/wireTypes';
import { capabilitiesOfPart, fixtureTypeOf } from '../../show/fixtureDisplay';
import { findPart, heldBy } from '../../show/fixtureParts';
import { addedPicks, belongsTo, pickKey, toggledPicks, type Picked } from '../../show/lampPick';
import { pickedRowsOf } from '../../state/selection';
import { selectionNow, useUiStore } from '../../state/uiStore';
import { useSelection } from '../../state/useShowViews';
import { clickOrCarry } from '../stage/clickOrCarry';
import { carryPicked, picksNow, takePicks } from '../stage/stagePick';
import { useChosenGroupLamps } from '../stage/useChosenGroupLamps';
import { useZoneGroupMenuItems } from '../stage/useZoneGroupMenuItems';
import {
  rowsOnScreen,
  type FixtureListRow,
  type FixtureListScope,
  type FixtureListUse,
} from './fixtureListRows';

const NO_PICKS: readonly Picked[] = [];
const MODE = { explain: 'monitor', build: 'patch', fill: 'assign' } as const;

/** What is grabbed in `assign`, the lamps of the chosen group in `monitor`, otherwise the selection. */
export function usePickedRows(use: FixtureListUse): readonly Picked[] {
  const grabbed = useUiStore((s) => s.grabbed);
  const selection = useSelection();
  const groupLamps = useChosenGroupLamps();
  const selected = useMemo(() => pickedRowsOf(selection), [selection]);
  if (use === 'read') return NO_PICKS;
  if (use === 'fill') return grabbed;
  return use === 'explain' && groupLamps ? groupLamps : selected;
}

/** Another object after every pick. */
const pickOf = (use: FixtureListUse) =>
  use === 'fill' ? useUiStore.getState().grabbed : selectionNow();

/** What the rows of the list show as picked, and what the pointer does on them. */
export interface RowPicking {
  isPicked(row: Picked): boolean;
  /** Also with only something in it. */
  isFixtureTouched(fixtureId: string): boolean;
  /** Whether the last click in this list made the current pick. */
  isPickedHere(): boolean;
  click(row: Picked, keys: RowClickKeys): void;
  /** Starts a drag into the group once the pointer moves. The click stays with the row. */
  press(event: PointerEvent, row: Picked): void;
  /** In `assign`: for everything grabbed if the row belongs to it, otherwise for the row alone. */
  menuItems(row: Picked): readonly ContextMenuItem[];
}

/**
 * Rows are picked like files: a click picks one, Ctrl adds it or takes it out, Shift picks the rows of its
 * kind from the last clicked one on, and with Ctrl adds them.
 */
export function useRowPicking(
  { use, stage, tree }: FixtureListScope,
  rows: readonly FixtureListRow[],
  picks: readonly Picked[],
): RowPicking {
  const lastClick = useRef<{ row: Picked; made: unknown } | null>(null);
  const carried = useRef(false);
  const shown = useMemo(() => {
    const keys = new Set(picks.map(pickKey));
    const isIn = belongsTo(tree, picks);
    const fixtureIds = new Set(picks.map((picked) => picked.fixtureId));
    return {
      isIn,
      isPicked: (row: Picked) => (row.kind === 'fixture' ? isIn(row) : keys.has(pickKey(row))),
      isFixtureTouched: (fixtureId: string) => fixtureIds.has(fixtureId),
    };
  }, [tree, picks]);
  const zoneGroupMenuItems = useZoneGroupMenuItems();
  const isPickedHere = useCallback(() => lastClick.current?.made === pickOf(use), [use]);

  const pickRow = (row: Picked, { toggles, range }: RowClickKeys): Picked => {
    if (use === 'read') return row;
    const mode = MODE[use];
    // The Inspector and the FX Chain explain exactly one capability.
    if (row.kind === 'capability' && use !== 'fill') {
      useUiStore.getState().selectFixture(row.fixtureId, row.instanceId);
      return row;
    }
    const before = picksNow(mode);
    if (range) {
      const onScreen = rowsOnScreen(rows, tree, useUiStore.getState().browserExpandedRows);
      // After a pick on the stage the last click in the list no longer counts.
      const anchor = isPickedHere() ? lastClick.current?.row : before.at(-1);
      const { from, reached } = rowsUpTo(onScreen, anchor, row);
      takePicks(mode, toggles ? addedPicks(tree, before, reached) : reached, true);
      return from;
    }
    if (toggles) takePicks(mode, toggledPicks(tree, before, [row]), true);
    else if (use !== 'explain' || !explainPart(stage, row)) takePicks(mode, [row], true);
    return row;
  };

  return {
    isPicked: shown.isPicked,
    isFixtureTouched: shown.isFixtureTouched,
    isPickedHere,
    click: (row, keys) => {
      // A drag that ends on its own row ends in a click.
      if (carried.current) return;
      const from = pickRow(row, keys);
      lastClick.current = { row: from, made: pickOf(use) };
    },
    press: (event, row) => {
      carried.current = false;
      // A finger that moves scrolls the list.
      if (event.button !== 0 || event.pointerType === 'touch') return;
      clickOrCarry(event.nativeEvent, {
        onCarry: () => {
          carried.current = true;
          carryPicked(row, (grabbed) => belongsTo(tree, grabbed)(row));
        },
      });
    },
    menuItems: (row) => {
      if (use !== 'fill') return [];
      const own = zoneGroupMenuItems([row]);
      return own.length > 0 && shown.isIn(row) ? zoneGroupMenuItems(picks) : own;
    },
  };
}

/** The rows of its kind between the two, in list order. Only the row itself if `anchor` is not on the screen. */
function rowsUpTo(
  onScreen: readonly Picked[],
  anchor: Picked | undefined,
  row: Picked,
): { from: Picked; reached: Picked[] } {
  const placeOf = (picked: Picked) =>
    onScreen.findIndex((item) => pickKey(item) === pickKey(picked));
  const from = anchor ? placeOf(anchor) : -1;
  if (!anchor || from < 0) return { from: row, reached: [row] };
  const to = placeOf(row);
  return {
    from: anchor,
    reached: onScreen
      .slice(Math.min(from, to), Math.max(from, to) + 1)
      .filter((item) => item.kind === row.kind),
  };
}

/** Its Dim, or its first capability. Returns false for one without any, and for what is no part. */
function explainPart(stage: Stage, row: Picked): boolean {
  if (row.kind !== 'part') return false;
  const { fixtureId, partId } = row;
  const fixture = stage.fixtures.find((item) => item.id === fixtureId);
  const fixtureType = fixture && fixtureTypeOf(stage.fixtureTypes, fixture);
  const part = fixtureType && findPart(fixtureType, partId);
  if (!part) return false;
  const own = capabilitiesOfPart({ fixture, fixtureType }, part, null);
  const explained = own.find(({ capability }) => heldBy(capability) === 'dim') ?? own[0];
  if (!explained) return false;
  useUiStore.getState().selectFixture(fixtureId, explained.instance.id, partId);
  return true;
}
