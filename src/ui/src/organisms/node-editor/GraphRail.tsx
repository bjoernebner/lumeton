import {
  useState,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
} from 'react';
import type { PaletteControlKind } from '../../protocol/wireTypes';
import { noPlaceFor } from '../../show/effectControls';
import type { GraphCard, PinEnd } from '../../show/effectGraph';
import { commands } from '../../state/commands';
import { useUiStore } from '../../state/uiStore';
import { AddControlRow } from './AddControlRow';
import { ControlCard } from './ControlCard';
import type { GraphModel } from './graphModel';
import type { WireInHand } from './graphWiring';
import type { Point } from './nodeEditorGeometry';
import { PlaceBlock } from './PlaceBlock';
import type { RailLayout } from './railLayout';

/**
 * The panel on the left of the graph with the inputs of the effect: the Place, then the Controls in parameter
 * order. It does not move with the canvas. Dragging a Control sorts it.
 */
export function GraphRail({
  railRef,
  graph,
  layout,
  selectedIds,
  wire,
  draggedId,
  readOnly,
  onScroll,
  onPress,
  onResultPointerDown,
  onContextMenu,
}: {
  railRef: RefObject<HTMLDivElement | null>;
  graph: GraphModel;
  layout: RailLayout;
  selectedIds: ReadonlySet<string>;
  wire: WireInHand;
  draggedId: string | null;
  /** For a library effect. */
  readOnly: boolean;
  onScroll: () => void;
  /** Selects the card and may start a drag. */
  onPress: (card: GraphCard, e: ReactPointerEvent) => void;
  onResultPointerDown: (from: PinEnd, e: ReactPointerEvent) => void;
  onContextMenu: (card: GraphCard, e: ReactMouseEvent) => void;
}) {
  const selectGraphNode = useUiStore((s) => s.selectGraphNode);
  // Also for a right-click beside the cards.
  const [addMenu, setAddMenu] = useState<Point | null>(null);
  const { effect, catalog, place, controls } = graph;
  const wiring = { wire, pluggedResults: graph.pluggedResults, onResultPointerDown };

  const addControl = (kind: PaletteControlKind) => {
    const added = commands.addControlNode(effect.id, kind);
    if (added) selectGraphNode(added);
  };

  return (
    <div
      className="graph-rail"
      ref={railRef}
      onScroll={onScroll}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        if (!readOnly) setAddMenu({ x: e.clientX, y: e.clientY });
      }}
    >
      {place ? (
        <PlaceBlock
          card={place}
          forms={catalog.place.forms}
          selected={selectedIds.has(place.id)}
          wiring={wiring}
          readOnly={readOnly}
          onPress={(e) => onPress(place, e)}
          onSetForm={(form) => commands.setEffectForm(effect.id, form)}
        />
      ) : null}
      <div className="graph-rail-stack" style={{ height: layout.height }}>
        {controls.map((card) =>
          card.control ? (
            <ControlCard
              key={card.id}
              card={card}
              control={card.control}
              top={layout.tops.get(card.id) ?? 0}
              parameterNumbers={graph.parameterNumbers}
              selected={selectedIds.has(card.id)}
              live={graph.liveIds.has(card.id)}
              dragging={draggedId === card.id}
              wiring={wiring}
              readOnly={readOnly}
              onPress={(e) => onPress(card, e)}
              onContextMenu={(e) => onContextMenu(card, e)}
              onRename={(parameter, name) =>
                commands.renameParameter(effect.id, parameter.id, name)
              }
              onSetDefault={(parameter, value) =>
                commands.setParameterDefault(effect.id, parameter.id, value)
              }
            />
          ) : null,
        )}
      </div>
      {readOnly ? null : (
        <AddControlRow
          kinds={catalog.control.kinds}
          blockedBy={(kind) => noPlaceFor(effect, kind, catalog.control.maxParameters)}
          railRef={railRef}
          menu={addMenu}
          onMenu={setAddMenu}
          onAdd={addControl}
        />
      )}
    </div>
  );
}
