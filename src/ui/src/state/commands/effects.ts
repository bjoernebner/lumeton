import { sendCommand, sendFileCommand, sendGestureCommand } from '../connection';
import { blankEffect, uuid } from '../../show/blank';
import type { PinEnd } from '../../show/effectGraph';
import { findPin, pinAddress, pinWire, writePin } from '../../show/effectPins';
import { EFFECT_TYPE_LABELS } from '../../lib/labels';
import { moveControl, updateParameter } from '../../show/effectControls';
import type {
  ControlSettings,
  Effect,
  EffectNode,
  EffectType,
  Form,
  GradientStop,
  PaletteControlKind,
  PinValue,
} from '../../protocol/wireTypes';
import { useUiStore } from '../uiStore';
import {
  commitEffect,
  endGesture,
  engineState,
  show,
  startInlineRename,
  streamEffect,
  withEffect,
} from './context';

/** Does nothing for a pin with a wire. */
function assignPin(effect: Effect, nodeId: string, key: string, assign: PinValue) {
  if (pinWire(findPin(effect, nodeId, key))) return;
  writePin(effect, nodeId, key, { assign });
}

/**
 * The wire that was held while the new node was picked. `takes`: from result `from` into `pin` of the new
 * node. `gives`: from result `pin` of the new node into `into`.
 */
export type NewNodeWire =
  | { direction: 'takes'; from: PinEnd; pin: string }
  | { direction: 'gives'; pin: string; into: PinEnd };

/** Adds a node with a wire as one undo step. The wire goes through `connectPins`, so the engine checks it. */
function addWired(effectId: string, add: (effect: Effect) => void, from: PinEnd, into: PinEnd) {
  streamEffect(effectId, add);
  const pin = pinAddress(into.nodeId, into.pin);
  const wire = { node: from.nodeId, result: from.pin };
  sendGestureCommand('effect.edit', { effectId, edit: { connectPins: { pin, wire } } });
  endGesture();
}

export const effectsCommands = {
  /** The type cannot be changed later, because it decides the pins of the Output. */
  addEffect: (type: EffectType) => {
    const catalog = engineState()?.catalog;
    if (!catalog) return;
    const effect = blankEffect(uuid(), `${EFFECT_TYPE_LABELS[type]} Effect`, type, catalog.place);
    commitEffect(effect);
    useUiStore.getState().openEffect(effect.id);
    startInlineRename(effect.id);
  },
  renameEffect: (effectId: string, name: string) =>
    withEffect(effectId, (effect) => {
      effect.name = name;
    }),
  /** An empty text removes the description. */
  describeEffect: (effectId: string, description: string) =>
    withEffect(effectId, (effect) => {
      if (description) effect.description = description;
      else delete effect.description;
    }),
  removeEffect: (effectId: string) => sendCommand('effect.remove', { id: effectId }),
  importEffectFile: (path: string) =>
    sendFileCommand('effect.importFile', { path, copyId: uuid() }),
  exportEffectToFile: (effectId: string, path: string) =>
    sendFileCommand('effect.exportToFile', { id: effectId, path }),
  /** The engine removes wires from results that are gone and resets the mode of the clips. */
  setEffectForm: (effectId: string, form: Form) =>
    sendCommand('effect.edit', { effectId, edit: { setForm: { form } } }),
  /**
   * Adds a Control at the end of the rail and opens its name field. Every clip of the effect gets its
   * parameters.
   */
  addControlNode: (effectId: string, kind: PaletteControlKind) => {
    const id = uuid();
    const control: ControlSettings = {
      kind: kind.kind,
      parameters: kind.parameters.map((parameter) => ({
        id: uuid(),
        ...structuredClone(parameter),
      })),
    };
    const first = control.parameters[0]?.id;
    if (first === undefined) return undefined;
    startInlineRename(first);
    withEffect(effectId, (effect) => {
      effect.nodes.push({ id, type: 'Control', control });
    });
    return id;
  },
  renameParameter: (effectId: string, parameterId: string, name: string) =>
    withEffect(effectId, (effect) =>
      updateParameter(effect, parameterId, (parameter) => ({ ...parameter, name })),
    ),
  /** An empty label, or the name of the type, removes the label. */
  labelGraphNode: (effectId: string, nodeId: string, label: string) =>
    withEffect(effectId, (effect) => {
      const node = effect.nodes.find((item) => item.id === nodeId);
      if (!node) return;
      const typeLabel = engineState()?.catalog.nodes.find((item) => item.type === node.type)?.label;
      if (label && label !== typeLabel) node.label = label;
      else delete node.label;
    }),
  /** During a gesture. Only new clips and Reset use the default. */
  setParameterDefault: (effectId: string, parameterId: string, value: PinValue) =>
    streamEffect(effectId, (effect) =>
      updateParameter(effect, parameterId, (parameter) => ({ ...parameter, default: value })),
    ),
  reorderEffectControls: (effectId: string, nodeId: string, toIndex: number) =>
    withEffect(effectId, (effect) => moveControl(effect, nodeId, toIndex)),
  /** With `wire` the new node is connected in the same undo step. Returns its id. */
  addGraphNode: (
    effectId: string,
    type: string,
    pos: { x: number; y: number },
    wire?: NewNodeWire,
  ) => {
    const catalog = engineState()?.catalog;
    const listed = catalog?.nodes.find((node) => node.type === type);
    if (!catalog || !listed) return undefined;
    const pins: EffectNode['pins'] = {};
    for (const pin of listed.pins) {
      if (pin.assign) pins[pin.name] = { assign: structuredClone(pin.assign) };
    }
    const node: EffectNode = {
      id: uuid(),
      type,
      position: { x: pos.x, y: pos.y },
      ...(listed.seed !== undefined ? { seed: listed.seed } : {}),
      ...(listed.stops ? { stops: structuredClone(listed.stops) } : {}),
      ...(Object.keys(pins).length > 0 ? { pins } : {}),
    };
    const add = (effect: Effect) => {
      effect.nodes.push(node);
    };
    if (!wire) withEffect(effectId, add);
    else if (wire.direction === 'takes') {
      addWired(effectId, add, wire.from, { nodeId: node.id, pin: wire.pin });
    } else addWired(effectId, add, { nodeId: node.id, pin: wire.pin }, wire.into);
    return node.id;
  },
  /** One undo step. The new nodes are selected. */
  addGraphNodes: (effectId: string, nodes: readonly EffectNode[]) =>
    withEffect(
      effectId,
      (effect) => {
        effect.nodes.push(...nodes);
      },
      (ack) => {
        if (ack.ok) useUiStore.getState().selectGraphNodes(nodes.map((node) => node.id));
      },
    ),
  /** Pins wired to a removed node go back to their default. */
  removeGraphNodes: (effectId: string, nodeIds: readonly string[]) =>
    sendCommand('effect.edit', { effectId, edit: { removeNodes: [...nodeIds] } }),
  /**
   * One undo step for all nodes. `onRejected` is called when the engine refuses, because it publishes nothing
   * then.
   */
  setNodeCanvasPositions: (
    effectId: string,
    positions: Readonly<Record<string, { x: number; y: number }>>,
    onRejected?: () => void,
  ) =>
    withEffect(
      effectId,
      (effect) => {
        for (const [nodeId, position] of Object.entries(positions)) {
          const node = effect.nodes.find((item) => item.id === nodeId);
          if (node) node.position = position;
        }
      },
      (ack) => {
        if (!ack.ok) onRejected?.();
      },
    ),
  /** During a gesture; `endGesture` makes it one undo step. */
  setPinValue: (effectId: string, nodeId: string, key: string, value: PinValue) =>
    streamEffect(effectId, (effect) => assignPin(effect, nodeId, key, value)),
  /** During a gesture. */
  setNodeSeed: (effectId: string, nodeId: string, seed: number) =>
    streamEffect(effectId, (effect) => {
      const node = effect.nodes.find((item) => item.id === nodeId);
      if (node?.seed !== undefined) node.seed = seed;
    }),
  /** During a gesture. `stops` must be sorted by position. */
  setNodeStops: (effectId: string, nodeId: string, stops: readonly GradientStop[]) =>
    streamEffect(effectId, (effect) => {
      const node = effect.nodes.find((item) => item.id === nodeId);
      if (node?.stops) node.stops = structuredClone([...stops]);
    }),
  connectPins: (effectId: string, from: PinEnd, to: PinEnd) => {
    const wire = { node: from.nodeId, result: from.pin };
    const pin = pinAddress(to.nodeId, to.pin);
    sendCommand('effect.edit', { effectId, edit: { connectPins: { pin, wire } } });
  },
  /** The pin goes back to its default. */
  disconnectPin: (effectId: string, toNode: string, toPin: string) =>
    sendCommand('effect.edit', {
      effectId,
      edit: { disconnectPin: { pin: pinAddress(toNode, toPin) } },
    }),
  /** As one undo step. */
  moveWire: (effectId: string, from: PinEnd, to: PinEnd) => {
    const effect = show()?.effects.find((item) => item.id === effectId);
    const wire = effect && pinWire(findPin(effect, from.nodeId, from.pin));
    if (!wire) return;
    sendGestureCommand('effect.edit', {
      effectId,
      edit: { disconnectPin: { pin: pinAddress(from.nodeId, from.pin) } },
    });
    sendGestureCommand('effect.edit', {
      effectId,
      edit: { connectPins: { pin: pinAddress(to.nodeId, to.pin), wire } },
    });
    endGesture();
  },
};
