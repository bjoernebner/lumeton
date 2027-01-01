import { pickedFixture } from '../../show/lampPick';
import { activeStage } from '../../show/showLookup';
import { commands } from '../../state/commands';
import { connectedStores } from '../../state/connectedStores';
import { zoneIdOf } from '../../state/selection';
import type { BigStageMode } from '../../state/uiLayout';
import { selectionNow, useUiStore } from '../../state/uiStore';
import type { StageInteraction } from './stageInteraction';
import { carryPicked, explainFirstCapability, looksGrabbed, pickOnStage } from './stagePick';

type WindowPoint = { x: number; y: number };

/** The view adds the menus. */
export function stageInteractionOf(
  mode: BigStageMode,
  menus: {
    openFixtureMenu: (fixtureId: string, at: WindowPoint) => void;
    openZoneMenu: (zoneId: string, at: WindowPoint) => void;
  },
): StageInteraction {
  const { selectFixture, select, setStageView } = useUiStore.getState();
  switch (mode) {
    case 'assign':
      return {
        kind: 'fillGroup',
        pickView: setStageView,
        // A click on free stage also deselects the zone, so the Inspector shows the open group again.
        pickLamps: (reached, toggles) => {
          pickOnStage('assign', reached, toggles);
          const { grabbed, openGroupId } = useUiStore.getState();
          if (grabbed.length === 0 && zoneIdOf(selectionNow()) !== undefined) {
            select(openGroupId ? { kind: 'group', groupId: openGroupId } : null);
          }
        },
        carryFixture: (fixtureId) =>
          carryPicked(pickedFixture(fixtureId), (grabbed) => looksGrabbed(grabbed, fixtureId)),
        openFixtureMenu: menus.openFixtureMenu,
        selectZone: (zoneId) => select({ kind: 'zone', zoneId }),
        // `All` cannot be renamed or deleted.
        openZoneMenu: (zoneId, at) => {
          if (zoneId === null) return;
          select({ kind: 'zone', zoneId });
          menus.openZoneMenu(zoneId, at);
        },
        placeZoneBox: commands.placeZoneBox,
      };
    case 'monitor':
      return {
        kind: 'showLight',
        playsShow: true,
        pickView: setStageView,
        pickFixture: explainFirstCapability,
        pickLamps: (reached, toggles) => pickOnStage('monitor', reached, toggles),
        openFixtureMenu: menus.openFixtureMenu,
      };
    case 'patch':
      return {
        kind: 'moveFixtures',
        pickView: setStageView,
        selectFixture,
        pickLamps: (reached, toggles) => pickOnStage('patch', reached, toggles),
        openFixtureType: openTypeOfFixture,
        placeFixtures: commands.placeFixtures,
      };
  }
}

function openTypeOfFixture(fixtureId: string) {
  const engine = connectedStores()?.engine.getState();
  const stage = engine && activeStage(engine.show, engine.session);
  const fixtureTypeId = stage?.fixtures.find((item) => item.id === fixtureId)?.fixtureTypeId;
  if (fixtureTypeId) useUiStore.getState().openFixtureType(fixtureTypeId);
}
