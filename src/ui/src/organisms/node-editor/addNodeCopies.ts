import type { Catalog, Effect, EffectNode } from '../../protocol/wireTypes';
import { copyNodes, newNodesFrom, type CopiedNodes } from '../../show/copiedNodes';
import { graphCards, isCanvasCard } from '../../show/effectGraph';
import { snapGraphPos } from '../../lib/viewZoom';
import { commands } from '../../state/commands';
import { useUiStore } from '../../state/uiStore';
import { dropOffset, placementFootprint, placementGap } from './cardPlacement';
import { OVERVIEW_UNTIL_PCT, type Box, type Point } from './nodeEditorGeometry';

function boundsOf(boxes: readonly Box[]): Box {
  const x = Math.min(...boxes.map((box) => box.x));
  const y = Math.min(...boxes.map((box) => box.y));
  const right = Math.max(...boxes.map((box) => box.x + box.w));
  const bottom = Math.max(...boxes.map((box) => box.y + box.h));
  return { x, y, w: right - x, h: bottom - y };
}

/**
 * Adds copies of the nodes and selects them. `wish` gives the place for the whole group, from its current box
 * and the gap to keep. The group keeps its layout and lands on the nearest free spot. Controls go to the end
 * of the rail.
 */
function addCopies(
  effect: Effect,
  catalog: Catalog,
  nodes: readonly EffectNode[],
  wish: (box: Box, gap: Point) => Point,
) {
  const pct = useUiStore.getState().graphZoomPct;
  // At some zooms a card may be drawn either way, so the larger size counts.
  const zoom = { pct, overview: pct < OVERVIEW_UNTIL_PCT };
  const footprints = (of: Effect) =>
    graphCards(of, catalog).flatMap((card) =>
      isCanvasCard(card) && card.position
        ? [{ id: card.id, box: placementFootprint(card, card.position, zoom) }]
        : [],
    );
  const resting = footprints(effect).map(({ box }) => box);
  const added = footprints({ ...effect, nodes: [...nodes] }).map(({ box }) => box);
  let shift = { x: 0, y: 0 };
  if (added.length > 0) {
    const box = boundsOf(added);
    const wished = wish(box, placementGap(zoom));
    const step = snapGraphPos(wished.x - box.x, wished.y - box.y);
    const moved = added.map((item) => ({ ...item, x: item.x + step.x, y: item.y + step.y }));
    // Not further left or up than the graph or the wanted place, so all of it stays reachable.
    const edge = boundsOf([...resting, ...moved]);
    const offset = dropOffset(moved, resting, zoom, edge);
    shift = { x: step.x + offset.x, y: step.y + offset.y };
  }
  commands.addGraphNodes(
    effect.id,
    nodes.map((node) =>
      node.position
        ? { ...node, position: { x: node.position.x + shift.x, y: node.position.y + shift.y } }
        : node,
    ),
  );
}

/** Below the originals, with their inputs still wired. */
export function duplicateNodes(effect: Effect, catalog: Catalog, nodeIds: readonly string[]) {
  const nodes = newNodesFrom(copyNodes(effect, nodeIds), effect, catalog);
  addCopies(effect, catalog, nodes, (box, gap) => ({ x: box.x, y: box.y + box.h + gap.y }));
}

/** With the top left corner at `at`, or the center if `centered` is set. */
export function pasteNodes(
  effect: Effect,
  catalog: Catalog,
  copied: CopiedNodes,
  { at, centered }: { at: Point; centered: boolean },
) {
  const nodes = newNodesFrom(copied, effect, catalog);
  addCopies(effect, catalog, nodes, (box) =>
    centered ? { x: at.x - box.w / 2, y: at.y - box.h / 2 } : at,
  );
}
