import {
  useMemo,
  useState,
  type ComponentProps,
  type MouseEvent as ReactMouseEvent,
  type ReactNode,
} from 'react';
import { Button } from '../../atoms/Button';
import { KEY_COMMANDS } from '../../lib/keyCommands';
import { GRAPH_SNAP_PX } from '../../lib/viewZoom';
import { ContextMenu, type ContextMenuItem } from '../../molecules/ContextMenu';
import { NODE_SEARCH_W, NodeSearch } from '../../molecules/NodeSearch';
import { WorkspaceBar } from '../../molecules/WorkspaceBar';
import { ZoomResetButton } from '../../molecules/ZoomResetButton';
import type { Effect } from '../../protocol/wireTypes';
import type { GraphCard, GraphWire, PinEnd } from '../../show/effectGraph';
import { missingPinKey } from '../../show/missingPins';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { graphNodeIdOf, graphNodeIdsOf } from '../../state/selection';
import { useUiStore } from '../../state/uiStore';
import { useSelection } from '../../state/useShowViews';
import type { GraphGesture } from './graphGesture';
import { graphInputStates } from './graphInputStates';
import { graphModel, removableIds } from './graphModel';
import { GraphNodeCard } from './GraphNodeCard';
import { graphNodeMenuItems } from './graphNodeMenuItems';
import { GraphRail } from './GraphRail';
import { GraphWirePreview, GraphWires } from './GraphWires';
import {
  OUTPUT_TOP,
  cardWorldSize,
  overviewCardHeight,
  overviewCardWidth,
  worldOfCanvas,
  type Point,
} from './nodeEditorGeometry';
import { tidyGraph } from './tidyGraph';
import { marqueeBox, useGraphGestures } from './useGraphGestures';
import { useGraphKeys } from './useGraphKeys';
import { useGraphLayout } from './useGraphLayout';
import { useNodeSearch } from './useNodeSearch';

/**
 * The node graph of an effect. The Place and the Controls stand in the rail, the Output at the right edge,
 * all other cards on the canvas. See `useGraphLayout` for positions, `useGraphGestures` for the pointer,
 * `useGraphKeys` for the keys and `useNodeSearch` for new nodes.
 *
 * `readOnly` is for library effects: cards can be selected and the view moved, but nothing can be edited.
 */
export function NodeEditor({
  effect,
  readOnly,
  toolbar,
  toolbarEnd,
}: {
  /** From the show or from a library. */
  effect: Effect;
  readOnly: boolean;
  /** At the start of the bar. */
  toolbar: ReactNode;
  /** At the end of the bar. */
  toolbarEnd?: ReactNode;
}) {
  const catalog = useEngineStore((s) => s.catalog);
  const missingPins = useEngineStore((s) => s.missingPins);
  const selection = useSelection();
  const selectedNodeIds = graphNodeIdsOf(selection);
  const selectedIds = new Set(selectedNodeIds);
  const selectGraphNode = useUiStore((s) => s.selectGraphNode);
  const selectGraphNodes = useUiStore((s) => s.selectGraphNodes);
  const setGraphZoomPct = useUiStore((s) => s.setGraphZoomPct);
  const [selectedWireId, selectWire] = useState<string | null>(null);
  const [gesture, setGesture] = useState<GraphGesture | null>(null);
  const [menu, setMenu] = useState<{ at: Point; items: ContextMenuItem[] } | null>(null);

  const graph = useMemo(() => graphModel(effect, catalog), [effect, catalog]);
  const layout = useGraphLayout(graph, gesture, graphNodeIdOf(selection));
  const { canvasRef, worldRef, railRef, outputRef, onScroll } = layout;
  const { zoom, scale, origin, worldSize, moving, positionOf, socketOf } = layout;
  const search = useNodeSearch(graph, layout);
  const hand = useGraphGestures({
    graph,
    layout,
    gesture,
    setGesture,
    selectedNodeIds,
    selectWire,
    search,
    readOnly,
  });

  const tidy = () => {
    search.close();
    commands.setNodeCanvasPositions(effect.id, tidyGraph(graph.cards, graph.wires));
  };

  const openSearchAt = (client: Point) => {
    if (readOnly) return;
    hand.dropWire();
    setMenu(null);
    search.open({ screen: client, place: layout.clientToWorld(client.x, client.y), wire: null });
  };
  const trackPointer = useGraphKeys({
    graph,
    layout,
    selectedNodeIds,
    selectedWireId,
    selectWire,
    openSearchAt,
    readOnly,
  });

  // All entries edit the effect.
  const openMenu = (e: ReactMouseEvent, items: ContextMenuItem[]) => {
    if (!readOnly) setMenu({ at: { x: e.clientX, y: e.clientY }, items });
  };
  const openInputMenu = ({ nodeId, pin }: PinEnd, e: ReactMouseEvent) =>
    openMenu(e, [
      {
        label: 'Disconnect',
        onSelect: () => {
          commands.disconnectPin(effect.id, nodeId, pin);
          selectWire(null);
        },
      },
    ]);
  const openCardMenu = (card: GraphCard, e: ReactMouseEvent) => {
    hand.dropWire();
    selectWire(null);
    const selected = selectedIds.has(card.id);
    if (!selected) selectGraphNode(card.id);
    const ids = selected ? selectedNodeIds : [card.id];
    openMenu(e, graphNodeMenuItems(effect, catalog, removableIds(graph, ids)));
  };
  // A wire is only selected to remove it.
  const pickWire = (wire: GraphWire) => {
    if (readOnly) return;
    selectWire(wire.id);
    selectGraphNodes([]);
  };

  const missing = missingPins.filter(({ effectId }) => effectId === effect.id).map(missingPinKey);
  const inputStates = graphInputStates(effect, graph.cards, new Set(missing));

  const cardProps = (card: GraphCard) =>
    ({
      card,
      effectType: effect.type,
      selected: selectedIds.has(card.id),
      inputStates,
      pluggedResults: graph.pluggedResults,
      wire: hand.wireInHand,
      readOnly,
      onPress: (e) => hand.pressCard(card, e),
      onInputPointerDown: (pin, e) => hand.pressInput({ nodeId: card.id, pin }, e),
      onInputContextMenu: (pin, e) => openInputMenu({ nodeId: card.id, pin }, e),
      onNodeContextMenu: (e) => openCardMenu(card, e),
      onSetValue: (pin, value) => commands.setPinValue(effect.id, card.id, pin, value),
      onSearchForInput: readOnly
        ? undefined
        : (pin) => {
            hand.dropWire();
            search.openForInput({ nodeId: card.id, pin });
          },
    }) satisfies Partial<ComponentProps<typeof GraphNodeCard>>;

  const freeCard = (card: GraphCard) => {
    const { x, y } = positionOf(card);
    return (
      <GraphNodeCard
        key={card.id}
        {...cardProps(card)}
        labelNumber={graph.labelNumbers.get(card.id)}
        position={{ left: x, top: y }}
        dead={!graph.liveIds.has(card.id)}
        dragging={moving?.origins.has(card.id)}
        overview={
          zoom.overview
            ? {
                width: overviewCardWidth(zoom.pct),
                height: overviewCardHeight(card),
                unscale: 1 / scale,
                onZoomIn: (e) => layout.zoomAt(100, e.clientX, e.clientY),
              }
            : null
        }
        onResultPointerDown={(pin, e) => hand.pressResult({ nodeId: card.id, pin }, e)}
        onSetSeed={(seed) => commands.setNodeSeed(effect.id, card.id, seed)}
        onRenameLabel={
          readOnly ? undefined : (label) => commands.labelGraphNode(effect.id, card.id, label)
        }
      />
    );
  };

  /** Where the moved cards will land on the grid. */
  const landingOutlines = () => {
    const landing = moving ? layout.landingAfter(moving, moving.delta) : {};
    return Object.entries(landing).map(([id, at]) => {
      const card = graph.cardById.get(id);
      if (!card) return null;
      const { x, y } = worldOfCanvas(at);
      const { w, h } = cardWorldSize(card, zoom);
      const box = { left: x, top: y, width: w, height: h, borderWidth: 1 / scale };
      return <div key={`landing:${id}`} className="graph-landing" style={box} aria-hidden />;
    });
  };

  /** The wire being drawn, or the one that waits for the search. */
  const looseWire = (): { from: Point; to: Point } | null => {
    if (gesture?.kind === 'wire' && gesture.armed) {
      return { from: socketOf(gesture.from, 'out'), to: gesture.current };
    }
    if (gesture?.kind === 'wireBack' && gesture.armed) {
      return { from: gesture.current, to: socketOf(gesture.into, 'in') };
    }
    if (!search.state?.wire) return null;
    const { wire, place } = search.state;
    return wire.direction === 'takes'
      ? { from: socketOf(wire.from, 'out'), to: place }
      : { from: place, to: socketOf(wire.into, 'in') };
  };
  const rubberBand = looseWire();

  return (
    <section className="node-editor-pane">
      <WorkspaceBar className="graph-bar" end={toolbarEnd}>
        {toolbar}
      </WorkspaceBar>
      <div
        className="node-editor-body"
        onPointerMove={hand.onPointerMove}
        onPointerUp={hand.onPointerEnd}
        onPointerCancel={hand.onPointerEnd}
      >
        <GraphRail
          railRef={railRef}
          graph={graph}
          layout={layout.rail}
          selectedIds={selectedIds}
          wire={hand.wireInHand}
          draggedId={gesture?.kind === 'sortControl' && gesture.armed ? gesture.nodeId : null}
          readOnly={readOnly}
          onScroll={onScroll}
          onPress={hand.pressCard}
          onResultPointerDown={hand.pressResult}
          onContextMenu={openCardMenu}
        />
        <div className="node-canvas-frame">
          <div
            className={gesture?.kind === 'pan' ? 'node-canvas is-panning' : 'node-canvas'}
            ref={canvasRef}
            onPointerDown={hand.pressCanvas}
            {...trackPointer}
            onContextMenu={(e) => {
              // Also when read-only, so the menu of the browser never opens.
              e.preventDefault();
              openSearchAt({ x: e.clientX, y: e.clientY });
            }}
            onScroll={onScroll}
          >
            <div
              className="node-canvas-zoom-spacer"
              style={{
                width: Math.floor(origin.x + worldSize.w * scale),
                height: Math.floor(origin.y + worldSize.h * scale),
                ['--graph-snap-px' as string]: `${GRAPH_SNAP_PX * scale}px`,
                ['--graph-dot-px' as string]: `${scale}px`,
                ['--graph-origin-x' as string]: `${origin.x}px`,
                ['--graph-origin-y' as string]: `${origin.y}px`,
              }}
            >
              <div
                className="node-canvas-world"
                ref={worldRef}
                style={{
                  width: worldSize.w,
                  height: worldSize.h,
                  transform: `translate(${origin.x}px, ${origin.y}px) scale(${scale})`,
                  transformOrigin: '0 0',
                }}
              >
                <GraphWires
                  graph={graph}
                  layout={layout}
                  detached={gesture?.kind === 'wire' && gesture.armed ? gesture.detached : null}
                  selectedIds={selectedIds}
                  selectedWireId={selectedWireId}
                  onSelectWire={pickWire}
                  onWireContextMenu={(wire, e) => {
                    pickWire(wire);
                    openInputMenu(wire.into, e);
                  }}
                />
                {gesture?.kind === 'marquee' && gesture.armed ? (
                  <div
                    className="graph-marquee"
                    style={marqueeBox(gesture.start, gesture.current)}
                    aria-hidden
                  />
                ) : null}
                {landingOutlines()}
                {graph.free.map(freeCard)}
                {rubberBand ? <GraphWirePreview worldSize={worldSize} {...rubberBand} /> : null}
              </div>
            </div>
          </div>
          <div className="view-corner is-top-right">
            <ZoomResetButton pct={zoom.pct} onReset={() => setGraphZoomPct(100)} />
            <Button
              look="text"
              title="Fit graph"
              shortcut={KEY_COMMANDS.fitGraph}
              onClick={layout.fit}
            >
              fit
            </Button>
          </div>
          {graph.output ? (
            // The Output neither zooms nor scrolls.
            <div className="graph-output-dock" ref={outputRef} style={{ top: OUTPUT_TOP }}>
              <GraphNodeCard {...cardProps(graph.output)} dead={false} overview={null} />
            </div>
          ) : null}
        </div>
        {search.state ? (
          <NodeSearch
            // For a wire into an input the search opens to the left, so it does not cover the input.
            left={
              search.state.screen.x - (search.state.wire?.direction === 'gives' ? NODE_SEARCH_W : 0)
            }
            top={search.state.screen.y}
            catalog={catalog}
            wire={search.state.wire}
            onPick={search.pick}
            onDropWire={search.dropWire}
            onTidy={search.state.wire || graph.free.length === 0 ? undefined : tidy}
            onClose={search.close}
          />
        ) : null}
        {hand.refusal ? (
          <div
            className="graph-wire-refusal"
            role="status"
            style={{ left: hand.refusal.at.x + 16, top: hand.refusal.at.y + 18 }}
          >
            {hand.refusal.reason}
            {hand.refusal.way ? <span>{hand.refusal.way}</span> : null}
          </div>
        ) : null}
        {menu ? (
          <ContextMenu
            x={menu.at.x}
            y={menu.at.y}
            items={menu.items}
            onClose={() => setMenu(null)}
          />
        ) : null}
      </div>
    </section>
  );
}
