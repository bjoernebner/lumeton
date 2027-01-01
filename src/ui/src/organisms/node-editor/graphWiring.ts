/** Which pins can be connected, and the commands for it. */

import type { PalettePin, PaletteResult } from '../../protocol/wireTypes';
import { pinTakesWire, wireRefusal, type WireRefusal } from '../../show/catalog/wiring';
import { upstreamCardIds, type GraphWire, type PinEnd } from '../../show/effectGraph';
import { commands } from '../../state/commands';
import type { GraphModel } from './graphModel';

/** The wire being drawn, as the sockets need it. */
export interface WireInHand {
  from: PinEnd | null;
  /** Always false for a wire drawn back from an input. */
  goesInto: (into: PinEnd) => boolean;
  /** For a wire drawn back from an input. */
  comesFrom: (from: PinEnd) => boolean;
}

export const NO_WIRE: WireInHand = { from: null, goesInto: () => false, comesFrom: () => false };

export function resultOf(graph: GraphModel, { nodeId, pin }: PinEnd): PaletteResult | undefined {
  return graph.cardById.get(nodeId)?.results.find((result) => result.name === pin);
}

export function inputOf(graph: GraphModel, { nodeId, pin }: PinEnd): PalettePin | undefined {
  return graph.cardById.get(nodeId)?.inputs.find((input) => input.name === pin);
}

/**
 * The inputs of the right kind that would not close a loop. Wired ones count too, because the new wire
 * replaces the old one.
 */
export function inputsFor(graph: GraphModel, from: PinEnd): (into: PinEnd) => boolean {
  const kind = resultOf(graph, from)?.kind;
  const upstream = upstreamCardIds(graph.wires, from.nodeId);
  return (into) => {
    const input = inputOf(graph, into);
    return (
      kind !== undefined &&
      input !== undefined &&
      !upstream.has(into.nodeId) &&
      pinTakesWire(input, kind)
    );
  };
}

/** The results of the right kind that would not close a loop. */
export function resultsFor(graph: GraphModel, into: PinEnd): (from: PinEnd) => boolean {
  const input = inputOf(graph, into);
  return (from) => {
    const result = resultOf(graph, from);
    return (
      input !== undefined &&
      result !== undefined &&
      pinTakesWire(input, result.kind) &&
      !upstreamCardIds(graph.wires, from.nodeId).has(into.nodeId)
    );
  };
}

/** Undefined if they can be connected. */
export function refusalOf(graph: GraphModel, from: PinEnd, into: PinEnd): WireRefusal | undefined {
  const result = resultOf(graph, from);
  const input = inputOf(graph, into);
  if (!result || !input) return undefined;
  const closesLoop = upstreamCardIds(graph.wires, from.nodeId).has(into.nodeId);
  return wireRefusal(graph.catalog, result, input, closesLoop);
}

export function plugWire(graph: GraphModel, from: PinEnd, into: PinEnd): void {
  if (inputsFor(graph, from)(into)) commands.connectPins(graph.effect.id, from, into);
}

/** Moves a wire to another input, or deletes it if `into` does not accept it. */
export function replugWire(graph: GraphModel, wire: GraphWire, into: PinEnd | null): void {
  if (into?.nodeId === wire.into.nodeId && into.pin === wire.into.pin) return;
  if (into && inputsFor(graph, wire.from)(into)) {
    commands.moveWire(graph.effect.id, wire.into, into);
  } else commands.disconnectPin(graph.effect.id, wire.into.nodeId, wire.into.pin);
}
