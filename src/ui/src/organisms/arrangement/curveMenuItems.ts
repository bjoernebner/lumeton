import { EDIT_KEYS } from '../../lib/keyCommands';
import type { ContextMenuItem } from '../../molecules/ContextMenu';
import type { AutomationKey, Segment } from '../../protocol/wireTypes';
import { commands } from '../../state/commands';
import type { CurveSpot } from '../../state/uiSlices/curvesSlice';
import { useUiStore } from '../../state/uiStore';

/** The ways from one key to the next. */
const SEGMENT_LABELS: Record<Segment, string> = { linear: 'Linear', hold: 'Hold', curve: 'Curve' };
const SEGMENT_KINDS = Object.keys(SEGMENT_LABELS) as Segment[];

/**
 * Copy, Cut and Delete act on all selected keys. Keys of a stepped lane always hold, so they have no choice
 * of the segment.
 */
export function curveKeyMenuItems({
  spot,
  keyIndex,
  outSegment,
  stepped,
  pickedKeys,
  editValue,
}: {
  spot: CurveSpot;
  keyIndex: number;
  outSegment: AutomationKey<number>['outSegment'];
  stepped: boolean;
  pickedKeys: readonly number[];
  editValue: () => void;
}): ContextMenuItem[] {
  const { trackId, clipId, laneId } = spot;
  const segments = stepped ? [] : SEGMENT_KINDS;
  return [
    { label: 'Edit Value', onSelect: editValue },
    ...segments.map((segment) => ({
      label: `${segment === outSegment ? '✓ ' : ''}${SEGMENT_LABELS[segment]} to Next Key`,
      onSelect: () => commands.setAutomationOutSegment(trackId, clipId, laneId, keyIndex, segment),
    })),
    {
      label: 'Copy',
      shortcut: EDIT_KEYS.copy,
      onSelect: () => commands.copyKeys(spot, pickedKeys),
    },
    { label: 'Cut', shortcut: EDIT_KEYS.cut, onSelect: () => commands.cutKeys(spot, pickedKeys) },
    {
      label: 'Delete',
      deletes: true,
      shortcut: EDIT_KEYS.delete,
      onSelect: () => {
        commands.removeAutomationKeys(trackId, clipId, laneId, pickedKeys);
        useUiStore.getState().selectKeys(null);
      },
    },
  ];
}

/** For a click beside the curve. */
export function curveGroundMenuItems(spot: CurveSpot, clipBeat: number): ContextMenuItem[] {
  return [
    {
      label: 'Paste',
      shortcut: EDIT_KEYS.paste,
      disabled: !commands.canPasteKeys(spot),
      title: 'Paste needs keys copied from a curve of the same kind',
      onSelect: () => commands.pasteKeys({ ...spot, clipBeat }),
    },
  ];
}
