import { siblingNumbers } from '../../lib/siblingNames';
import type { Catalog, Effect } from '../../protocol/wireTypes';
import { effectParameters } from '../../show/effectControls';
import {
  graphCards,
  graphWires,
  isCanvasCard,
  isFixedCard,
  isOutputCard,
  liveCardIds,
  type GraphCard,
  type GraphWire,
} from '../../show/effectGraph';

/** The cards and wires of an effect. */
export interface GraphModel {
  effect: Effect;
  catalog: Catalog;
  cards: readonly GraphCard[];
  cardById: ReadonlyMap<string, GraphCard>;
  /** On the canvas. */
  free: readonly GraphCard[];
  /** In the rail, in parameter order. */
  controls: readonly GraphCard[];
  place: GraphCard | undefined;
  output: GraphCard | undefined;
  wires: readonly GraphWire[];
  /** Cards with a path to the output. */
  liveIds: ReadonlySet<string>;
  /** Results with a wire, keyed `cardId:result`. */
  pluggedResults: ReadonlySet<string>;
  /** `siblingNumbers`, by parameter id. */
  parameterNumbers: ReadonlyMap<string, number>;
  /** `siblingNumbers`, by card id. */
  labelNumbers: ReadonlyMap<string, number>;
}

export function graphModel(effect: Effect, catalog: Catalog): GraphModel {
  const cards = graphCards(effect, catalog);
  const cardById = new Map(cards.map((card) => [card.id, card]));
  const free = cards.filter(isCanvasCard);
  const wires = graphWires(effect);
  // Numbered from left to right.
  const labelled = free
    .flatMap((card) =>
      card.label ? [{ id: card.id, name: card.label, x: card.position?.x ?? 0 }] : [],
    )
    .sort((a, b) => a.x - b.x);
  return {
    effect,
    catalog,
    cards,
    cardById,
    free,
    controls: cards.filter((card) => card.category === 'control'),
    place: cards.find((card) => card.category === 'place'),
    output: cards.find(isOutputCard),
    wires,
    liveIds: liveCardIds(wires),
    pluggedResults: new Set(wires.map(({ from }) => `${from.nodeId}:${from.pin}`)),
    parameterNumbers: siblingNumbers(effectParameters(effect)),
    labelNumbers: siblingNumbers(labelled),
  };
}

/** Without the Place and the Output. */
export function removableIds(graph: GraphModel, ids: readonly string[]): string[] {
  return ids.filter((id) => {
    const card = graph.cardById.get(id);
    return card !== undefined && !isFixedCard(card);
  });
}
