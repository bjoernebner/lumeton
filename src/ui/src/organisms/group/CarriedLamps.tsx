import { useEffect, useRef } from 'react';
import type { Stage } from '../../protocol/wireTypes';
import {
  capabilityInstanceLabel,
  capabilityNumber,
  findCapabilityInstance,
  fixtureLabelById,
  fixtureTypeOf,
} from '../../show/fixtureDisplay';
import { normalizedPicks, pickedText, pickTreeOf, type Picked } from '../../show/lampPick';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage } from '../../state/useShowViews';

/**
 * The label at the pointer while something is dragged into a group. A release anywhere ends the drag; the
 * group below the pointer has handled it before.
 */
export function CarriedLamps() {
  const carrying = useUiStore((s) => s.carrying);
  const grabbed = useUiStore((s) => s.grabbed);
  return carrying ? <CarriedWord picks={grabbed} /> : null;
}

function CarriedWord({ picks }: { picks: readonly Picked[] }) {
  const stage = useActiveStage();
  const word = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const follow = (e: PointerEvent) => {
      if (!word.current) return;
      word.current.hidden = false;
      word.current.style.transform = `translate(${e.clientX + 12}px, ${e.clientY + 8}px)`;
    };
    const drop = () => useUiStore.getState().endCarry();
    document.body.classList.add('is-carrying-lamps');
    window.addEventListener('pointermove', follow);
    window.addEventListener('pointerup', drop);
    window.addEventListener('pointercancel', drop);
    return () => {
      document.body.classList.remove('is-carrying-lamps');
      window.removeEventListener('pointermove', follow);
      window.removeEventListener('pointerup', drop);
      window.removeEventListener('pointercancel', drop);
    };
  }, []);
  return (
    <div ref={word} className="carried-word" hidden>
      {carriedWord(picks, stage)}
    </div>
  );
}

/** `3 RGBW PAR` or `15.3 Dim` for a single one, otherwise `4 fixtures, 11 lamps`. */
function carriedWord(picks: readonly Picked[], stage: Stage): string {
  const tree = pickTreeOf(stage);
  const [only, ...others] = normalizedPicks(tree, picks);
  if (only && others.length === 0) {
    if (only.kind === 'fixture') return fixtureLabelById(stage, only.fixtureId);
    const found =
      only.kind === 'capability' ? findCapabilityInstance(stage.fixtures, only.instanceId) : null;
    const fixtureType = found && fixtureTypeOf(stage.fixtureTypes, found.fixture);
    if (fixtureType) {
      const number = capabilityNumber({ ...found, fixtureType });
      return `${number} ${capabilityInstanceLabel(fixtureType, found.capability)}`;
    }
  }
  return pickedText(tree, picks);
}
