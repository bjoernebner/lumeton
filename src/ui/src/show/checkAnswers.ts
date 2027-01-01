import type { Fixture, FixtureType, Stage } from '../protocol/wireTypes';
import { fixtureTypeOf } from './fixtureDisplay';
import { isMixed } from './fixtureParts';
import { byPatchOrder } from './fixturePatch';
import { motionOf } from './mountingFinder';

/** What the real light does, compared with the stage. */
export type CheckAnswer =
  'asOnStage' | 'movesOtherwise' | 'lightsOtherwise' | 'anotherOne' | 'none';

export const CHECK_ANSWER_LABELS: Record<CheckAnswer, string> = {
  asOnStage: 'as on the stage',
  movesOtherwise: 'moves otherwise',
  lightsOtherwise: 'lights otherwise',
  anotherOne: 'another one lights',
  none: 'none',
};

/** By fixture id. A fixture without an answer is open. */
export type CheckAnswers = Readonly<Partial<Record<string, CheckAnswer>>>;

/** For the tooltip of a row and the list `not in order`. */
export function notInOrderReason(answer: CheckAnswer): string {
  return answer === 'none' ? 'does not light' : CHECK_ANSWER_LABELS[answer];
}

/** A head without a known travel is not moved, so nobody can say that it moves otherwise. */
export function answersFor(fixtureType: FixtureType): CheckAnswer[] {
  return [
    'asOnStage',
    ...(motionOf(fixtureType) ? (['movesOtherwise'] as const) : []),
    'lightsOtherwise',
    'anotherOne',
    'none',
  ];
}

export interface CheckedFixture {
  readonly fixture: Fixture;
  readonly fixtureType: FixtureType;
}

/** The check has nothing to show on a fixture without Dim, Color and Motion, such as a hazer. */
export function isChecked(fixtureType: FixtureType): boolean {
  return fixtureType.capabilities.some(isMixed);
}

/** In patch order. */
export function checkedFixtures(stage: Stage): CheckedFixture[] {
  return stage.fixtures.toSorted(byPatchOrder).flatMap((fixture) => {
    const fixtureType = fixtureTypeOf(stage.fixtureTypes, fixture);
    return fixtureType && isChecked(fixtureType) ? [{ fixture, fixtureType }] : [];
  });
}

/** After `afterId`, then from the start. Null when no other one is open. */
export function nextOpenFixtureId(
  checked: readonly CheckedFixture[],
  answers: CheckAnswers,
  afterId: string | null,
): string | null {
  const ids = checked.map(({ fixture }) => fixture.id);
  const after = afterId === null ? -1 : ids.indexOf(afterId);
  const ordered = [...ids.slice(after + 1), ...ids.slice(0, after + 1)];
  return ordered.find((id) => id !== afterId && answers[id] === undefined) ?? null;
}

/**
 * Where `start` begins: the selected fixture, else the first open one, else the first that is not in order.
 * Null when there is nothing left to ask.
 */
export function firstAsked(
  checked: readonly CheckedFixture[],
  answers: CheckAnswers,
  selectedId: string | null,
): CheckedFixture | null {
  const openId = nextOpenFixtureId(checked, answers, null);
  return (
    checked.find(({ fixture }) => fixture.id === selectedId) ??
    checked.find(({ fixture }) => fixture.id === openId) ??
    checked.find(({ fixture }) => answers[fixture.id] !== 'asOnStage') ??
    null
  );
}
