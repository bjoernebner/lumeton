import type {
  Catalog,
  ControlKind,
  NodeCategory,
  EditorPosition,
  Effect,
  EffectNode,
  Form,
  GradientStop,
  PlaceSettings,
  PalettePin,
  PaletteResult,
} from '../protocol/wireTypes';
import { OUTPUT_ID, allPins, pinWire } from './effectPins';
import {
  controlKindOf,
  controlKindWord,
  controlParameters,
  type ControlParameter,
} from './effectControls';

/** A card on the canvas, the Output, or a block of the rail. The values stay in the effect (`findPin`). */
export interface GraphCard {
  id: string;
  /** `Output` for the Output card. */
  type: string;
  /** The name as shown: `Phase Shift`. */
  typeLabel: string;
  category: NodeCategory | 'control' | 'place' | 'output';
  /** Given by the user. */
  label?: string;
  description: string;
  /** None for the Place, a Control and the Output. */
  position?: EditorPosition;
  inputs: PalettePin[];
  results: PaletteResult[];
  /** For a Control: its parameters, and whether they are its results or are converted into them. */
  control?: {
    kind: ControlKind;
    kindWord: string;
    parameters: readonly ControlParameter[];
  };
  /** For node types with randomness. */
  seed?: number;
  /** For a Gradient. */
  stops?: readonly GradientStop[];
  /** For the Place, whose form decides its results. */
  place?: PlaceSettings;
}

export interface PinEnd {
  nodeId: string;
  pin: string;
}

/** An input takes at most one wire, so the input identifies it. */
export interface GraphWire {
  id: string;
  from: PinEnd;
  into: PinEnd;
}

export function graphCards(effect: Effect, catalog: Catalog): GraphCard[] {
  const nodes = effect.nodes.flatMap((node) => {
    const card = nodeCard(node, catalog);
    return card ? [card] : [];
  });
  return [...nodes, outputCard(effect, catalog)];
}

export function graphCard(effect: Effect, cardId: string, catalog: Catalog): GraphCard | undefined {
  if (cardId === OUTPUT_ID) return outputCard(effect, catalog);
  const node = effect.nodes.find((item) => item.id === cardId);
  return node && nodeCard(node, catalog);
}

export function isOutputCard(card: GraphCard): boolean {
  return card.id === OUTPUT_ID;
}

/** The Place and the Output cannot be removed or labelled. */
export function isFixedCard(card: GraphCard): boolean {
  return card.category === 'place' || card.category === 'output';
}

function isRailCard(card: GraphCard): boolean {
  return card.category === 'place' || card.category === 'control';
}

/** Every card but those of the rail and the Output, which is fixed at the right edge. */
export function isCanvasCard(card: GraphCard): boolean {
  return !isRailCard(card) && !isOutputCard(card);
}

/** The form of its Place. */
export function effectForm(effect: Effect): Form | undefined {
  return effect.nodes.find((node) => node.place)?.place?.form;
}

export function graphWires(effect: Effect): GraphWire[] {
  return allPins(effect).flatMap(({ nodeId, key, pin }) => {
    const wire = pinWire(pin);
    if (!wire) return [];
    const from = { nodeId: wire.node, pin: wire.result };
    return [{ id: `${nodeId}:${key}`, from, into: { nodeId, pin: key } }];
  });
}

/** Includes `cardId` itself. */
export function upstreamCardIds(wires: readonly GraphWire[], cardId: string): Set<string> {
  const upstream = new Set([cardId]);
  const open = [cardId];
  while (open.length > 0) {
    const id = open.pop();
    for (const wire of wires) {
      if (wire.into.nodeId !== id || upstream.has(wire.from.nodeId)) continue;
      upstream.add(wire.from.nodeId);
      open.push(wire.from.nodeId);
    }
  }
  return upstream;
}

/** The cards that reach the Output. All others change no light. */
export function liveCardIds(wires: readonly GraphWire[]): Set<string> {
  return upstreamCardIds(wires, OUTPUT_ID);
}

function nodeCard(node: EffectNode, catalog: Catalog): GraphCard | undefined {
  if (node.control) {
    const kind = controlKindOf(catalog, node);
    return {
      id: node.id,
      type: node.type,
      typeLabel: 'Control',
      category: 'control',
      description: `${kind?.description ?? ''} ${catalog.control.description}`.trim(),
      inputs: [],
      results: kind?.results ?? [],
      control: {
        kind: node.control.kind,
        kindWord: controlKindWord(kind),
        parameters: controlParameters(node),
      },
    };
  }
  if (node.place) {
    const { form } = node.place;
    return {
      id: node.id,
      type: node.type,
      typeLabel: 'place',
      category: 'place',
      description: catalog.place.description,
      inputs: [],
      results: catalog.place.forms.find((item) => item.form === form)?.results ?? [],
      place: node.place,
    };
  }
  const listed = catalog.nodes.find((item) => item.type === node.type);
  if (!listed) return undefined;
  return {
    id: node.id,
    type: node.type,
    typeLabel: listed.label,
    category: listed.category,
    ...(node.label ? { label: node.label } : {}),
    description: listed.description,
    ...(node.position ? { position: node.position } : {}),
    inputs: listed.pins,
    results: listed.results,
    ...(node.seed !== undefined ? { seed: node.seed } : {}),
    ...(node.stops ? { stops: node.stops } : {}),
  };
}

function outputCard(effect: Effect, catalog: Catalog): GraphCard {
  const { output } = catalog;
  return {
    id: OUTPUT_ID,
    type: 'Output',
    typeLabel: 'output',
    category: 'output',
    description: output.description,
    inputs: output.types.find((entry) => entry.type === effect.type)?.pins ?? [],
    results: [],
  };
}

/** As with a level or a color. */
export function resultsAreParameters(card: GraphCard): boolean {
  return card.control !== undefined && card.control.parameters.length === card.results.length;
}

/**
 * A Control is named by its parameters (`Rate`, or `Hue · Sat` for a color), another node by its label or
 * type.
 */
export function cardName(card: GraphCard): string {
  if (!card.control) return card.label ?? card.typeLabel;
  return card.control.parameters.map((parameter) => parameter.name).join(' · ');
}

export function isCycleKind(kind: ControlKind): boolean {
  return kind === 'beatCycle' || kind === 'timeCycle';
}

/** For a Control the name of the parameter behind the result, for other nodes their label or type. */
export function resultSourceName(card: GraphCard, result: string): string {
  if (!card.control) return card.label ?? card.typeLabel;
  const { parameters } = card.control;
  const index = resultsAreParameters(card)
    ? card.results.findIndex((item) => item.name === result)
    : 0;
  return (parameters[index] ?? parameters[0])?.name ?? card.typeLabel;
}
