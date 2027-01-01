import { readFileModes, sendCommand, sendFileCommand } from '../connection';
import type { Capability, FixturePart, FixtureType, MixerColor } from '../../protocol/wireTypes';
import { dimmerOfDarkWheel, newCapability, type MadeKind } from '../../show/capabilityDraft';
import { uuid } from '../../show/blank';
import { findCapability, findPart } from '../../show/fixtureParts';
import { typeNodeId, type TypeNode } from '../../show/typeTree';
import { selectionNow, useUiStore } from '../uiStore';
import { activeStage, editFixtureType, engineState, startInlineRename } from './context';

/** Selects a new node and opens its name field. */
function nameNewNode(fixtureTypeId: string, node: TypeNode) {
  useUiStore.getState().selectInFixtureType(fixtureTypeId, node);
  startInlineRename(typeNodeId(node));
}

const isLumtypePath = (path: string) => path.toLowerCase().endsWith('.lumtype');

/**
 * Asks for the DMX mode if a fixture file has several, then calls `bring`. A `.lumtype` has none, and the
 * engine knows every other format.
 */
export function withFileMode(
  path: string,
  to: 'show' | 'library',
  bring: (mode: string | undefined) => void,
) {
  if (isLumtypePath(path)) {
    bring(undefined);
    return;
  }
  const op = to === 'show' ? 'fixtureType.importFile' : 'library.importFile';
  readFileModes(path, op, (modes) => {
    const [only] = modes;
    if (modes.length === 1 && only) bring(only.name);
    else if (modes.length > 1) useUiStore.getState().askFileMode({ path, modes, to });
  });
}

export const fixtureTypesCommands = {
  addFixtureType: () => {
    const stage = activeStage();
    if (!stage) return;
    const fixtureType: FixtureType = {
      id: uuid(),
      manufacturer: '',
      name: 'Fixture Type',
      parts: [],
      defaults: [],
      capabilities: [],
    };
    sendCommand('fixtureType.put', { stageId: stage.id, fixtureType });
    useUiStore.getState().openFixtureType(fixtureType.id);
    startInlineRename(fixtureType.id);
  },
  duplicateFixtureType: (fixtureTypeId: string) => {
    const copyId = uuid();
    sendCommand('fixtureType.duplicate', { id: fixtureTypeId, copyId }, (ack) => {
      if (ack.ok) useUiStore.getState().openFixtureType(copyId);
    });
  },
  removeFixtureType: (fixtureTypeId: string) =>
    sendCommand('fixtureType.remove', { id: fixtureTypeId }),
  /**
   * Adds the type of a file to the active stage and opens it. The DMX mode is asked first.
   */
  importFixtureTypeFile: (path: string) =>
    withFileMode(path, 'show', (mode) => fixtureTypesCommands.importFixtureTypeMode(path, mode)),
  importFixtureTypeMode: (path: string, mode: string | undefined) => {
    const stage = activeStage();
    if (!stage) return;
    const copyId = uuid();
    const body = { stageId: stage.id, path, copyId, ...(mode === undefined ? {} : { mode }) };
    sendFileCommand('fixtureType.importFile', body, (ack) => {
      if (ack.ok) useUiStore.getState().openFixtureType(copyId);
    });
  },
  exportFixtureTypeToFile: (fixtureTypeId: string, path: string) =>
    sendFileCommand('fixtureType.exportToFile', { id: fixtureTypeId, path }),
  renameFixtureType: (fixtureTypeId: string, name: string) =>
    editFixtureType(fixtureTypeId, (type) => {
      type.name = name;
    }),
  setFixtureTypeManufacturer: (fixtureTypeId: string, manufacturer: string) =>
    editFixtureType(fixtureTypeId, (type) => {
      type.manufacturer = manufacturer;
    }),
  setFixtureTypePartFields: (
    fixtureTypeId: string,
    partId: string,
    fields: Partial<Pick<FixturePart, 'name' | 'offset' | 'rotation'>>,
  ) =>
    editFixtureType(fixtureTypeId, (type) => {
      const part = findPart(type, partId);
      if (part) Object.assign(part, fields);
    }),
  /** For a drag on the stage, as one undo step. `refused` is called when the engine refuses. */
  placePart: (
    fixtureTypeId: string,
    partId: string,
    pose: Pick<FixturePart, 'offset' | 'rotation'>,
    refused: () => void,
  ) =>
    editFixtureType(
      fixtureTypeId,
      (type) => {
        const part = findPart(type, partId);
        if (part) Object.assign(part, pose);
      },
      (ack) => {
        if (!ack.ok) refused();
      },
    ),
  /** At the center of its parent; null is the type itself. */
  addTypePart: (fixtureTypeId: string, parentPartId: string | null) => {
    const id = uuid();
    editFixtureType(fixtureTypeId, (type) => {
      const parent = parentPartId ? findPart(type, parentPartId) : type;
      parent?.parts.push({
        id,
        name: 'Part',
        offset: { x: 0, y: 0, z: 0 },
        rotation: { x: 0, y: 0, z: 0 },
        parts: [],
      });
    });
    nameNewNode(fixtureTypeId, { kind: 'part', partId: id });
  },
  /** The engine puts the copied capabilities on free channels. */
  duplicateFixtureTypePart: (fixtureTypeId: string, partId: string) =>
    sendCommand('fixtureType.edit', { fixtureTypeId, edit: { duplicatePart: partId } }),
  /** Returns false when no part of a stage type is selected. */
  duplicateSelectedPart: (): boolean => {
    const selection = selectionNow();
    if (selection?.kind !== 'fixtureType' || selection.inside?.kind !== 'part') return false;
    const onStage = activeStage()?.fixtureTypes.some((item) => item.id === selection.fixtureTypeId);
    if (!onStage) return false;
    sendCommand('fixtureType.edit', {
      fixtureTypeId: selection.fixtureTypeId,
      edit: { duplicatePart: selection.inside.partId },
    });
    return true;
  },
  /**
   * New channels rest at 0. With fewer channels a capability may be left on a missing one, which gives a
   * warning.
   */
  setChannelCount: (fixtureTypeId: string, count: number) =>
    editFixtureType(fixtureTypeId, (type) => {
      type.defaults = Array.from({ length: count }, (_, index) => type.defaults[index] ?? 0);
    }),
  /** `channel` counts from 1. */
  setChannelDefault: (fixtureTypeId: string, channel: number, value: number) =>
    editFixtureType(fixtureTypeId, (type) => {
      if (channel >= 1 && channel <= type.defaults.length) type.defaults[channel - 1] = value;
    }),
  /**
   * Adds a capability on free channels and selects it. Only a Custom one has a name, so only its name field
   * opens.
   */
  addCapability: (fixtureTypeId: string, kind: MadeKind, partId: string | null) => {
    const fixtureType = activeStage()?.fixtureTypes.find((item) => item.id === fixtureTypeId);
    if (!fixtureType) return;
    const capabilities = newCapability(kind, fixtureType, partId, uuid);
    const [made] = capabilities;
    if (!made) return;
    const edit = { addCapabilities: capabilities };
    sendCommand('fixtureType.edit', { fixtureTypeId, edit }, (ack) => {
      if (!ack.ok) return;
      const node: TypeNode = { kind: 'capability', capabilityId: made.id };
      if (made.kind === 'custom') nameNewNode(fixtureTypeId, node);
      else useUiStore.getState().selectInFixtureType(fixtureTypeId, node);
    });
  },
  /** The engine puts the color on a free channel. */
  addMixerColor: (fixtureTypeId: string, capabilityId: string, mixerColor: MixerColor) =>
    sendCommand('fixtureType.edit', {
      fixtureTypeId,
      edit: { addMixerColor: { capabilityId, mixerColor } },
    }),
  /** Replaces the capability with the same id. A color wheel may bring its Virtual Dimmer along. */
  putCapability: (fixtureTypeId: string, capability: Capability) =>
    editFixtureType(fixtureTypeId, (type) => {
      const index = type.capabilities.findIndex((item) => item.id === capability.id);
      const before = type.capabilities[index];
      if (!before) return;
      type.capabilities[index] = capability;
      const warnings = engineState()?.fixtureTypeWarnings;
      const dimmer = warnings && dimmerOfDarkWheel(type, before, capability, warnings, uuid);
      if (dimmer) type.capabilities.push(dimmer);
    }),
  /**
   * By the index from `fixtureType.readSourceOffers`. The engine reads the file again and refuses an offer
   * that does not fit.
   */
  addSourceOffers: (fixtureTypeId: string, offers: readonly number[]) =>
    sendCommand('fixtureType.addFromSource', { fixtureTypeId, offers: [...offers] }),
  /** Null is the type itself. */
  moveCapabilityToPart: (fixtureTypeId: string, capabilityId: string, partId: string | null) =>
    editFixtureType(fixtureTypeId, (type) => {
      const capability = findCapability(type, capabilityId);
      if (!capability) return;
      if (partId) capability.partId = partId;
      else delete capability.partId;
    }),
  /** For a part or a Custom capability; the others have no name. An empty name is ignored. */
  renameTypeNode: (fixtureTypeId: string, node: TypeNode, name: string) => {
    if (node.kind === 'part') {
      fixtureTypesCommands.setFixtureTypePartFields(fixtureTypeId, node.partId, { name });
      return;
    }
    const own = name.trim();
    if (own === '') return;
    editFixtureType(fixtureTypeId, (type) => {
      const capability = findCapability(type, node.capabilityId);
      if (capability?.kind === 'custom') capability.name = own;
    });
  },
  /** The engine also removes what depends on it. */
  removeTypeNode: (fixtureTypeId: string, node: TypeNode) => {
    const edit =
      node.kind === 'part' ? { removePart: node.partId } : { removeCapability: node.capabilityId };
    sendCommand('fixtureType.edit', { fixtureTypeId, edit });
  },
};
