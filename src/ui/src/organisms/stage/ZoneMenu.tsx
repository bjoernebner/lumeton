import { inspectorNameId } from '../../lib/inspectorNameId';
import { ContextMenu, type ContextMenuItem } from '../../molecules/ContextMenu';
import { useUiStore } from '../../state/uiStore';
import { useZoneMenuItems } from './useZoneMenuItems';

/**
 * For the edge of the zone's box and the head of its Inspector. The row in the Browser has the same menu, but
 * renames in the row.
 */
export function ZoneMenu({
  zoneId,
  at,
  onClose,
}: {
  zoneId: string;
  at: { x: number; y: number };
  onClose: () => void;
}) {
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const items: ContextMenuItem[] = [
    { label: 'Rename', onSelect: () => startInlineRename(inspectorNameId(zoneId)) },
    ...useZoneMenuItems(zoneId),
  ];
  return <ContextMenu x={at.x} y={at.y} onClose={onClose} items={items} />;
}
