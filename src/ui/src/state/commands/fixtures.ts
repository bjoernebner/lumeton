import { sendCommand } from '../connection';
import { selectionNow, useUiStore } from '../uiStore';
import type { FixtureOrientation } from '../../lib/beamDirection';
import type {
  Fixture,
  NewFixtureAddress,
  PatchAddress,
  StagePoint,
} from '../../protocol/wireTypes';
import { uuid } from '../../show/blank';
import { fixtureTypeOf } from '../../show/fixtureDisplay';
import { shownMapUniverse, withUniverse } from '../../show/fixturePatch';
import { pickedFixture } from '../../show/lampPick';
import { topMiddle } from '../../show/stageBounds';
import { lampsSelection, wholeFixtureIdsOf } from '../selection';
import { activeStage, editDocument, withActiveStage } from './context';

type FixturePlacement = Partial<
  Pick<
    Fixture,
    'number' | 'x' | 'y' | 'z' | 'rotationXDeg' | 'rotationYDeg' | 'rotationZDeg' | 'startAddress'
  >
>;

/** On the active stage. */
function editFixture(fixtureId: string, edit: (fixture: Fixture) => void) {
  withActiveStage((stage) => {
    const fixture = stage.fixtures.find((item) => item.id === fixtureId);
    if (fixture) edit(fixture);
  });
}

export const fixturesCommands = {
  /**
   * Adds a fixture at an address, in the middle of the stage at its top without `droppedAt`. Then `patch`
   * shows it, selected.
   */
  patchFixture: (
    fixtureTypeId: string,
    startAddress: NewFixtureAddress,
    droppedAt?: StagePoint,
  ) => {
    const stage = activeStage();
    if (!stage) return;
    const fixtureId = uuid();
    const place = droppedAt ?? topMiddle(stage);
    const body = { stageId: stage.id, fixtureTypeId, startAddress, place, fixtureId };
    sendCommand('fixture.patch', body, (ack) => {
      if (!ack.ok) return;
      const ui = useUiStore.getState();
      ui.setPatchMode('patch');
      ui.selectFixture(fixtureId);
    });
  },
  /**
   * On the first address after all fixtures in the universe of the DMX map. The engine finds the address and
   * refuses when there is no room.
   */
  patchFixtureAfterLast: (fixtureTypeId: string, droppedAt?: StagePoint) => {
    const stage = activeStage();
    if (!stage) return;
    const universe = shownMapUniverse(useUiStore.getState().dmxMapUniverse, stage.universes);
    fixturesCommands.patchFixture(fixtureTypeId, { kind: 'afterLast', universe }, droppedAt);
  },
  /**
   * Also changes the DMX mode, because every mode is a type. Number, place, mounting and address stay, but
   * the capabilities leave their groups.
   */
  setFixtureType: (fixtureId: string, fixtureTypeId: string) =>
    sendCommand('fixture.setType', { fixtureId, fixtureTypeId }),
  /** `setFixtureType` for several fixtures as one undo step. */
  applyFixtureType: (fixtureIds: readonly string[], fixtureTypeId: string) =>
    withActiveStage((stage) => {
      for (const fixture of stage.fixtures) {
        if (fixtureIds.includes(fixture.id)) fixture.fixtureTypeId = fixtureTypeId;
      }
    }),
  /** One undo step. The engine finds the addresses and places. The copies are selected. */
  duplicateFixtures: (fixtureIds: readonly string[]) => {
    const copies = fixtureIds.map((id) => ({ id, copyId: uuid() }));
    sendCommand('fixture.duplicate', { copies }, (ack) => {
      if (!ack.ok) return;
      const picks = copies.map(({ copyId }) => pickedFixture(copyId));
      useUiStore.getState().select(lampsSelection(picks));
    });
  },
  /** Copies fixtures that are selected whole. Returns false without any. */
  duplicateSelectedFixtures: (): boolean => {
    const selection = selectionNow();
    if (selection?.kind === 'fixture' && selection.instanceId) return false;
    const fixtureIds = wholeFixtureIdsOf(selection);
    if (fixtureIds.length === 0) return false;
    fixturesCommands.duplicateFixtures(fixtureIds);
    return true;
  },
  updateFixture: (fixtureId: string, patch: FixturePlacement) =>
    editFixture(fixtureId, (fixture) => Object.assign(fixture, patch)),
  /** One undo step. */
  moveFixturesTo: (moved: readonly { fixtureId: string; startAddress: PatchAddress }[]) =>
    withActiveStage((stage) => {
      for (const { fixtureId, startAddress } of moved) {
        const fixture = stage.fixtures.find((item) => item.id === fixtureId);
        // Assigned field by field, so an unchanged address does not count as an edit.
        if (fixture) Object.assign(fixture.startAddress, startAddress);
      }
    }),
  /** Adds the universe to the stage and moves the fixture there, as one undo step. */
  patchFixtureInNewUniverse: (fixtureId: string, startAddress: PatchAddress) =>
    withActiveStage((stage) => {
      const fixture = stage.fixtures.find((item) => item.id === fixtureId);
      if (!fixture) return;
      stage.universes = withUniverse(stage.universes, startAddress.universe);
      fixture.startAddress = startAddress;
    }),
  /**
   * The result of the mounting questions. `swapPan` swaps the pan ends in the fixture type, in the same undo
   * step.
   */
  applyMounting: (fixtureId: string, rotation: FixtureOrientation, swapPan: boolean) =>
    withActiveStage((stage) => {
      const fixture = stage.fixtures.find((item) => item.id === fixtureId);
      if (!fixture) return;
      Object.assign(fixture, rotation);
      const fixtureType = fixtureTypeOf(stage.fixtureTypes, fixture);
      const motion = fixtureType?.capabilities.find((item) => item.kind === 'motion');
      const pan = swapPan && motion?.kind === 'motion' ? motion.pan : undefined;
      if (pan) [pan.fromDeg, pan.toDeg] = [pan.toDeg, pan.fromDeg];
    }),
  /** One undo step. */
  removeFixtures: (fixtureIds: readonly string[]) =>
    sendCommand('fixture.remove', { ids: [...fixtureIds] }),
  /** For a drag on the stage, as one undo step. `refused` is called when the engine refuses. */
  placeFixtures: (
    placed: readonly {
      fixtureId: string;
      pose: Pick<Fixture, 'x' | 'y' | 'z' | 'rotationXDeg' | 'rotationYDeg' | 'rotationZDeg'>;
    }[],
    refused: () => void,
  ) =>
    editDocument(
      activeStage(),
      (stage) => {
        for (const { fixtureId, pose } of placed) {
          const fixture = stage.fixtures.find((item) => item.id === fixtureId);
          if (fixture) Object.assign(fixture, pose);
        }
      },
      (stage) =>
        sendCommand('stage.put', stage, (ack) => {
          if (!ack.ok) refused();
        }),
    ),
};
