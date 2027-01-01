import { useEffect, useRef } from 'react';
import type { HeadAngles } from '../protocol/wireTypes';
import { checkedFixtures, type CheckedFixture } from '../show/checkAnswers';
import { motionOf, testDegrees } from '../show/mountingFinder';
import { commands } from '../state/commands';
import { sendConsole } from '../state/connection';
import { answersOn, askSelected, leaveGoneFixture, stopCheck } from '../state/fixtureCheck';
import { stageModeOf } from '../state/uiLayout';
import { useUiStore } from '../state/uiStore';
import { useActiveStage, useSelection } from '../state/useShowViews';

const PAN_SWEEP_MS = 3000;

/**
 * The light of the fixture check, sent as console messages: only the fixture in question is lit. The check
 * runs only on the active stage in `patch` with the Inspector open; whatever takes that away stops it.
 */
export function useFixtureCheck() {
  const askedId = useUiStore((s) => s.check.fixtureId);
  const running = askedId !== null;
  const onStage = useUiStore(
    (s) => stageModeOf(s) === 'patch' && s.openLibraryStageId === null && s.docks.inspector,
  );
  useEffect(() => {
    if (running && !onStage) stopCheck();
  }, [running, onStage]);

  // Another stage stops the check; a removed fixture only moves it on.
  const stage = useActiveStage();
  const stageId = useRef(stage.id);
  useEffect(() => {
    if (stageId.current === stage.id) return;
    stageId.current = stage.id;
    stopCheck();
  }, [stage.id]);
  const asked = running
    ? checkedFixtures(stage).find(({ fixture }) => fixture.id === askedId)
    : undefined;
  const gone = running && !asked;
  useEffect(() => {
    if (gone) leaveGoneFixture();
  }, [gone]);

  const selection = useSelection();
  useEffect(() => {
    if (running) askSelected(selection);
  }, [running, selection]);

  const lit = onStage && asked ? asked : null;
  useHighlight(lit?.fixture.id ?? null);
  useHeadAim(lit);
}

function useHighlight(fixtureId: string | null) {
  // One list replaces the other, so the show does not flash up between two fixtures.
  useEffect(() => {
    if (fixtureId !== null) sendConsole({ kind: 'highlight', fixtureIds: [fixtureId] });
  }, [fixtureId]);
  const lit = fixtureId !== null;
  useEffect(() => {
    if (!lit) return;
    return () => sendConsole({ kind: 'highlight', fixtureIds: [] });
  }, [lit]);
}

/**
 * Moves the head of the fixture: a tilt and a slow pan, or what the mounting question needs, at most a right
 * angle and within its travel. A head without a known travel is not moved.
 */
function useHeadAim(asked: CheckedFixture | null) {
  const stageId = useActiveStage().id;
  const check = useUiStore((s) => s.check);
  const { mounting, sweep } = check;
  const motion = asked && motionOf(asked.fixtureType);
  const fixtureId = asked?.fixture.id ?? null;
  const tiltDeg = motion ? testDegrees(motion.tilt) : 0;
  const panDeg = motion ? testDegrees(motion.pan) : 0;
  const asksMounting =
    fixtureId !== null && answersOn(check, stageId)[fixtureId] === 'movesOtherwise';
  const move: 'home' | 'tilted' | 'sweep' | 'result' | null = !motion
    ? null
    : !asksMounting
      ? 'sweep'
      : mounting.home === null
        ? 'home'
        : mounting.tilted === null
          ? 'tilted'
          : mounting.pansAsTyped === null
            ? 'sweep'
            : 'result';

  useEffect(() => {
    if (!fixtureId || !move) return;
    const aim = (angles: HeadAngles) => commands.aimHead(fixtureId, angles);
    if (move !== 'sweep') {
      aim({
        panDeg: move === 'result' ? panDeg : 0,
        tiltDeg: move === 'home' ? 0 : tiltDeg,
      });
      return;
    }
    // The sweep starts with the first frame.
    let start: number | null = null;
    let frame = 0;
    const step = (now: number) => {
      start ??= now;
      const share = Math.min(1, (now - start) / PAN_SWEEP_MS);
      aim({ panDeg: panDeg * share, tiltDeg });
      if (share < 1) frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [fixtureId, move, panDeg, tiltDeg, sweep]);

  // Lets go of the head when the check leaves it.
  const moving = move !== null;
  useEffect(() => {
    if (!fixtureId || !moving) return;
    return () => commands.aimHead(fixtureId, null);
  }, [fixtureId, moving]);
}
