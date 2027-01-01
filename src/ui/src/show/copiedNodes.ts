import type { Catalog, Effect, EffectNode } from '../protocol/wireTypes';
import { uuid } from './blank';
import { graphCards } from './effectGraph';

/** The wires still name the nodes of effect `effectId`. */
export interface CopiedNodes {
  effectId: string;
  nodes: readonly EffectNode[];
}

export function copyNodes(effect: Effect, nodeIds: readonly string[]): CopiedNodes {
  const nodes = effect.nodes.filter((node) => nodeIds.includes(node.id));
  return { effectId: effect.id, nodes: structuredClone(nodes) };
}

/**
 * New nodes with the same values and the wires among them. Within the same effect they also keep the wires
 * from other nodes, if the result still exists; all other inputs go back to their default.
 */
export function newNodesFrom(copied: CopiedNodes, effect: Effect, catalog: Catalog): EffectNode[] {
  const newIds = new Map(copied.nodes.map((node) => [node.id, uuid()]));
  const results = new Set(
    copied.effectId === effect.id
      ? graphCards(effect, catalog).flatMap((card) =>
          card.results.map((result) => `${card.id}:${result.name}`),
        )
      : [],
  );
  return copied.nodes.map((original) => {
    const node = structuredClone(original);
    node.id = newIds.get(original.id) ?? uuid();
    if (node.control) {
      node.control.parameters = node.control.parameters.map((parameter) => ({
        ...parameter,
        id: uuid(),
      }));
    }
    for (const [key, pin] of Object.entries(node.pins ?? {})) {
      if (!pin || !('wire' in pin)) continue;
      const copy = newIds.get(pin.wire.node);
      if (copy !== undefined) pin.wire.node = copy;
      else if (!results.has(`${pin.wire.node}:${pin.wire.result}`)) delete node.pins?.[key];
    }
    return node;
  });
}
