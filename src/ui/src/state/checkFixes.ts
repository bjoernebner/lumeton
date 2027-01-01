import type { FixtureOrientation } from '../lib/beamDirection';
import type { FixtureType, PatchAddress } from '../protocol/wireTypes';
import { fixtureTypeOf } from '../show/fixtureDisplay';
import { motionOf, mountingFor, testDegrees } from '../show/mountingFinder';
import { commands } from './commands';
import { answersOn, checkNow, setCheck, stageNow } from './fixtureCheck';
import { NO_MOUNTING, type MountingAnswers } from './uiSlices/checkSlice';

/**
 * The fixes that the check offers. They are normal edits with undo, unlike the light of the check itself.
 */

/** Moves the fixture in question to another address. */
export function moveFixtureTo(startAddress: PatchAddress) {
  const { fixtureId } = checkNow();
  if (fixtureId === null) return;
  commands.updateFixture(fixtureId, { startAddress });
  askAgain();
}

/** Another DMX mode is another type. */
export function changeTypeOfFixture(fixtureId: string, fixtureTypeId: string) {
  commands.setFixtureType(fixtureId, fixtureTypeId);
  askAgain();
}

/** The result of the mounting questions, shown until `apply` writes it. */
export function foundRotation(
  fixtureType: FixtureType,
  { home, tilted, pansAsTyped }: MountingAnswers,
): FixtureOrientation | null {
  const motion = motionOf(fixtureType);
  if (!motion || !home || !tilted || pansAsTyped === null) return null;
  return mountingFor(home, tilted, Math.sign(testDegrees(motion.tilt)));
}

/** Writes the rotation, and swaps the pan ends of a type that pans the other way. Then it asks again. */
export function applyFoundRotation() {
  const { fixtureId, mounting } = checkNow();
  const stage = stageNow();
  const fixture = stage?.fixtures.find((item) => item.id === fixtureId);
  const fixtureType = stage && fixture && fixtureTypeOf(stage.fixtureTypes, fixture);
  const found = fixtureType && foundRotation(fixtureType, mounting);
  if (!found) return;
  commands.applyMounting(fixture.id, found, mounting.pansAsTyped === false);
  askAgain();
}

/** After a fix the fixture counts as open, and the head moves again. */
function askAgain() {
  const check = checkNow();
  const stage = stageNow();
  if (!stage || check.fixtureId === null) return;
  const { [check.fixtureId]: _fixed, ...answers } = answersOn(check, stage.id);
  setCheck({
    ...check,
    answers: { ...check.answers, [stage.id]: answers },
    mounting: NO_MOUNTING,
    sweep: check.sweep + 1,
  });
}
