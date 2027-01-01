import type { Stage } from '../protocol/wireTypes';
import {
  checkedFixtures,
  firstAsked,
  nextOpenFixtureId,
  type CheckAnswer,
  type CheckAnswers,
} from '../show/checkAnswers';
import { activeStage } from '../show/showLookup';
import { connectedStores } from './connectedStores';
import { picksOf, type Selection } from './selection';
import { NO_MOUNTING, type FixtureCheck, type MountingAnswers } from './uiSlices/checkSlice';
import { selectionNow, useUiStore } from './uiStore';

/** The steps of the check (`FixtureCheck`). `checkFixes.ts` edits the show. */

const NO_ANSWERS: CheckAnswers = {};

/** The most fixtures to go back. */
const BACK_LIMIT = 100;

export function answersOn(check: FixtureCheck, stageId: string): CheckAnswers {
  return check.answers[stageId] ?? NO_ANSWERS;
}

export function stageNow(): Stage | null {
  const engine = connectedStores()?.engine.getState();
  return engine ? activeStage(engine.show, engine.session) : null;
}

export function checkNow(): FixtureCheck {
  return useUiStore.getState().check;
}

export function setCheck(check: FixtureCheck) {
  useUiStore.getState().setCheck(check);
}

/** Also of a part or capability. Null when several fixtures or something else is selected. */
export function selectedFixtureId(selection: Selection | null): string | null {
  const [first, ...more] = new Set(picksOf(selection).map((pick) => pick.fixtureId));
  return first !== undefined && more.length === 0 ? first : null;
}

/** Asks about a fixture and selects it, so the Inspector and the list show it. */
function ask(check: FixtureCheck, fixtureId: string, back = check.back) {
  setCheck({ ...check, fixtureId, back, mounting: NO_MOUNTING });
  if (selectedFixtureId(selectionNow()) !== fixtureId) {
    useUiStore.getState().selectFixture(fixtureId);
  }
}

/** The fixture asked before goes onto `back`. */
function askNext(check: FixtureCheck, fixtureId: string) {
  const { back, fixtureId: before } = check;
  ask(check, fixtureId, before === null ? back : [...back, before].slice(-BACK_LIMIT));
}

/** Nothing is left to ask, so the fixture asked last does not stay selected either. */
function endCheck(check: FixtureCheck) {
  setCheck({ ...check, fixtureId: null, back: [], mounting: NO_MOUNTING });
  if (selectedFixtureId(selectionNow()) === check.fixtureId) useUiStore.getState().select(null);
}

/** Where to begin is in `firstAsked`. */
export function startCheck() {
  const check = checkNow();
  const stage = stageNow();
  if (!stage) return;
  const first = firstAsked(
    checkedFixtures(stage),
    answersOn(check, stage.id),
    selectedFixtureId(selectionNow()),
  );
  if (first) ask(check, first.fixture.id);
}

/** The answers stay. */
export function stopCheck() {
  setCheck({ ...checkNow(), fixtureId: null, back: [], mounting: NO_MOUNTING });
}

/** A fixture that is selected during the check is asked about. */
export function askSelected(selection: Selection | null) {
  const check = checkNow();
  const stage = stageNow();
  const fixtureId = selectedFixtureId(selection);
  if (!stage || check.fixtureId === null || fixtureId === null || fixtureId === check.fixtureId) {
    return;
  }
  if (checkedFixtures(stage).some(({ fixture }) => fixture.id === fixtureId)) {
    askNext(check, fixtureId);
  }
}

/** Stays when this is the only open fixture, and ends the check when none is open. */
export function nextQuestion() {
  const check = checkNow();
  const stage = stageNow();
  if (!stage || check.fixtureId === null) return;
  const answers = answersOn(check, stage.id);
  const next = nextOpenFixtureId(checkedFixtures(stage), answers, check.fixtureId);
  if (next !== null) askNext(check, next);
  else if (answers[check.fixtureId] !== undefined) endCheck(check);
}

/** With its answer. */
export function previousQuestion() {
  const check = checkNow();
  const before = check.back.at(-1);
  if (before !== undefined) ask(check, before, check.back.slice(0, -1));
}

/** For a fixture that has left the stage or lights no more: the check goes on, or ends. */
export function leaveGoneFixture() {
  const check = checkNow();
  const stage = stageNow();
  if (!stage || check.fixtureId === null) return;
  const checked = checkedFixtures(stage);
  const left = {
    ...check,
    back: check.back.filter((id) => checked.some(({ fixture }) => fixture.id === id)),
  };
  const next = nextOpenFixtureId(checked, answersOn(check, stage.id), null);
  if (next !== null) ask(left, next);
  else endCheck(left);
}

/** `as on the stage` goes on to the next fixture; any other answer stays and offers its fixes. */
export function answer(given: CheckAnswer) {
  const check = checkNow();
  const stage = stageNow();
  if (!stage || check.fixtureId === null) return;
  const answers = { ...answersOn(check, stage.id), [check.fixtureId]: given };
  setCheck({
    ...check,
    answers: { ...check.answers, [stage.id]: answers },
    mounting: NO_MOUNTING,
  });
  if (given === 'asOnStage') nextQuestion();
}

export function resetCheck() {
  const check = checkNow();
  const stage = stageNow();
  if (stage) setCheck({ ...check, answers: { ...check.answers, [stage.id]: NO_ANSWERS } });
}

export function moveHeadAgain() {
  const check = checkNow();
  setCheck({ ...check, sweep: check.sweep + 1 });
}

/** Clears the answers that follow. */
export function answerMounting(answers: Partial<MountingAnswers>) {
  const check = checkNow();
  const mounting: MountingAnswers =
    answers.home !== undefined
      ? { ...NO_MOUNTING, home: answers.home }
      : answers.tilted !== undefined
        ? { ...check.mounting, tilted: answers.tilted, pansAsTyped: null }
        : { ...check.mounting, pansAsTyped: answers.pansAsTyped ?? null };
  setCheck({ ...check, mounting, sweep: check.sweep + 1 });
}
