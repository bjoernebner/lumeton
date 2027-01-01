import { useMemo, useRef, type MouseEvent } from 'react';
import { Button } from '../../atoms/Button';
import { WorkspaceBarTitle } from '../../atoms/WorkspaceBarTitle';
import { NameLink } from '../../molecules/NameLink';
import { WorkspaceBar } from '../../molecules/WorkspaceBar';
import {
  checkedFixtures,
  firstAsked,
  notInOrderReason,
  type CheckAnswers,
  type CheckedFixture,
} from '../../show/checkAnswers';
import {
  answersOn,
  resetCheck,
  selectedFixtureId,
  startCheck,
  stopCheck,
} from '../../state/fixtureCheck';
import { useUiStore } from '../../state/uiStore';
import { useActiveStage, useSelection } from '../../state/useShowViews';
import { CheckQuestion } from './CheckQuestion';
import { useCheckKeys } from './useCheckKeys';

/**
 * The fixture check in the corner of `patch`: how many fixtures have an answer, the keys, and under them the
 * current question, or once every fixture has an answer those that are not in order. The corner grows with
 * the question.
 */
export function CheckCorner() {
  const check = useUiStore((s) => s.check);
  const stage = useActiveStage();
  const selection = useSelection();
  const answers = answersOn(check, stage.id);
  const checked = useMemo(() => checkedFixtures(stage), [stage]);
  const answered = checked.filter(({ fixture }) => answers[fixture.id] !== undefined).length;
  const asked = checked.find(({ fixture }) => fixture.id === check.fixtureId);
  const through = !asked && answered === checked.length;
  useCheckKeys(asked);
  const startOnly = useOneClickOnStart();
  return (
    <section className="check-corner" aria-label="Check" onClickCapture={startOnly}>
      <WorkspaceBar
        end={
          <>
            {checked.length > 0 ? (
              <span className="check-count">
                {answered}
                <span className="figure-word">of</span>
                {checked.length}
              </span>
            ) : null}
            {asked ? (
              <Button
                look="text"
                title="Stops the check and takes its light away"
                onClick={stopCheck}
              >
                stop
              </Button>
            ) : (
              <>
                {answered > 0 ? (
                  <Button
                    look="text"
                    title={`Forgets the answers on ${stage.name}`}
                    onClick={resetCheck}
                  >
                    reset all
                  </Button>
                ) : null}
                <StartKey
                  first={firstAsked(checked, answers, selectedFixtureId(selection))}
                  empty={checked.length === 0}
                />
              </>
            )}
          </>
        }
      >
        <WorkspaceBarTitle kind="check" />
      </WorkspaceBar>
      {asked ? (
        <div className="check-pane">
          <CheckQuestion check={check} asked={asked} given={answers[asked.fixture.id]} />
        </div>
      ) : through ? (
        <NotInOrder checked={checked} answers={answers} />
      ) : null}
    </section>
  );
}

function StartKey({ first, empty }: { first: CheckedFixture | null; empty: boolean }) {
  return (
    <Button
      look="text"
      className="check-start"
      title={
        first
          ? `Checks the real lights from ${first.fixture.number} ${first.fixtureType.name}`
          : empty
            ? 'No light on this stage'
            : 'Every fixture is as on the stage'
      }
      disabled={!first}
      onClick={startCheck}
    >
      start
    </Button>
  );
}

/**
 * `start` makes the corner grow, so the second click of a double-click would hit another control. This
 * swallows it.
 */
function useOneClickOnStart() {
  const onStart = useRef(false);
  return (e: MouseEvent<HTMLElement>) => {
    if (e.detail <= 1) {
      onStart.current = e.target instanceof Element && e.target.closest('.check-start') !== null;
    } else if (onStart.current) {
      e.stopPropagation();
      e.preventDefault();
    }
  };
}

/** The result, each with a link that selects the fixture. */
function NotInOrder({
  checked,
  answers,
}: {
  checked: readonly CheckedFixture[];
  answers: CheckAnswers;
}) {
  const selectFixture = useUiStore((s) => s.selectFixture);
  const wrong = checked.flatMap((item) => {
    const given = answers[item.fixture.id];
    return given && given !== 'asOnStage' ? [{ ...item, given }] : [];
  });
  if (wrong.length === 0) return null;
  return (
    <div className="check-pane">
      <div className="check-head">
        <WorkspaceBarTitle name="not in order" />
      </div>
      <ul className="check-not-in-order">
        {wrong.map(({ fixture, fixtureType, given }) => (
          <li key={fixture.id}>
            <span className="check-count is-not-in-order">{fixture.number}</span>
            <span className="check-found">
              <NameLink
                name={fixtureType.name}
                title={`Select fixture ${fixture.number}`}
                onOpen={() => selectFixture(fixture.id)}
              />
              <span className="check-reason">{notInOrderReason(given)}</span>
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}
