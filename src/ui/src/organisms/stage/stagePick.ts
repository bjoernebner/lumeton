import { fixtureTypeOf } from '../../show/fixtureDisplay';
import { heldLamps } from '../../show/groupFill';
import {
  normalizedPicks,
  pickTreeOf,
  toggledPicks,
  type Picked,
  type PickTree,
} from '../../show/lampPick';
import { activeStage, groupById, heldOnStage } from '../../show/showLookup';
import { connectedStores } from '../../state/connectedStores';
import { lockStopsDrag } from '../../state/lock';
import { lampsSelection, picksOf } from '../../state/selection';
import type { BigStageMode } from '../../state/uiLayout';
import { selectionNow, useUiStore } from '../../state/uiStore';
import { explainedCapabilities } from '../fx-chain/explainedCapabilities';

/** The Dim, or without one the first entry of the fixture's menu. */
export function explainFirstCapability(fixtureId: string) {
  const engine = connectedStores()?.engine.getState();
  const stage = engine && activeStage(engine.show, engine.session);
  const fixture = stage?.fixtures.find((item) => item.id === fixtureId);
  const fixtureType = stage && fixture && fixtureTypeOf(stage.fixtureTypes, fixture);
  if (!fixture || !fixtureType) return;
  const offered = explainedCapabilities(fixture, fixtureType);
  const all = [...offered.mixed, ...offered.channels];
  const first = all.find((item) => item.kind === 'dim') ?? all[0];
  if (first) useUiStore.getState().selectFixture(fixture.id, first.capability.id);
}

/** What the big stage of a mode shows as picked. Ctrl goes on from it. */
export function picksNow(mode: BigStageMode): readonly Picked[] {
  if (mode === 'assign') return useUiStore.getState().grabbed;
  const selection = selectionNow();
  const engine = connectedStores()?.engine.getState();
  if (mode !== 'monitor' || selection?.kind !== 'group' || !engine) return picksOf(selection);
  const stage = activeStage(engine.show, engine.session);
  const group = groupById(engine.show, selection.groupId);
  return group
    ? heldLamps(stage, group, new Set(heldOnStage(engine.groupsOnStages, stage, group)))
    : [];
}

/**
 * Grabs them in `assign`, otherwise they become the selection: one whole fixture counts as a click on it,
 * nothing as a click on free stage. `inOrder` as `grabbedInOrder`.
 */
export function takePicks(mode: BigStageMode, picks: readonly Picked[], inOrder: boolean) {
  const { grab, select, selectFixture } = useUiStore.getState();
  if (mode === 'assign') {
    grab(picks, inOrder);
    return;
  }
  const tree = activePickTree();
  if (!tree) return;
  const selection = lampsSelection(normalizedPicks(tree, picks));
  if (selection?.kind !== 'fixture')
    select(selection ?? (mode === 'patch' ? { kind: 'stage' } : null));
  else if (mode === 'patch') selectFixture(selection.fixtureId);
  else explainFirstCapability(selection.fixtureId);
}

/** What a click or a frame on the stage reached. */
export function pickOnStage(mode: BigStageMode, reached: readonly Picked[], toggles: boolean) {
  const tree = toggles ? activePickTree() : null;
  if (!tree) {
    takePicks(mode, reached, false);
    return;
  }
  const before = picksNow(mode);
  const inOrder = before.length > 0 && useUiStore.getState().grabbedInOrder;
  takePicks(mode, toggledPicks(tree, before, reached), inOrder);
}

function activePickTree(): PickTree | null {
  const engine = connectedStores()?.engine.getState();
  return engine ? pickTreeOf(activeStage(engine.show, engine.session)) : null;
}

/** Whether a fixture is drawn as grabbed, whole or in part. A capability alone is not drawn. */
export const looksGrabbed = (grabbed: readonly Picked[], fixtureId: string): boolean =>
  grabbed.some((picked) => picked.fixtureId === fixtureId && picked.kind !== 'capability');

/** Starts the drag into the group: with everything grabbed if the press was on that, else with it alone. */
export function carryPicked(pressed: Picked, isGrabbed: (grabbed: readonly Picked[]) => boolean) {
  if (lockStopsDrag()) return;
  const { grabbed, grab, carry } = useUiStore.getState();
  if (!isGrabbed(grabbed)) grab([pressed]);
  carry();
}
