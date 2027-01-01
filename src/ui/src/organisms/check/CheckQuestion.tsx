import { Button } from '../../atoms/Button';
import { WarningMark } from '../../atoms/WarningMark';
import { WorkspaceBarTitle } from '../../atoms/WorkspaceBarTitle';
import { cx } from '../../lib/cx';
import { silentUniverseReason } from '../../lib/dmxOutput';
import type { UniverseNumber } from '../../protocol/wireTypes';
import {
  answersFor,
  CHECK_ANSWER_LABELS,
  type CheckAnswer,
  type CheckedFixture,
} from '../../show/checkAnswers';
import { useLiveStore } from '../../state/connectedStores';
import { answer, nextQuestion, previousQuestion } from '../../state/fixtureCheck';
import type { FixtureCheck } from '../../state/uiSlices/checkSlice';
import { CheckFixes } from './CheckFixes';

/** The fixture in question with the answers and the fixes. */
export function CheckQuestion({
  check,
  asked,
  given,
}: {
  check: FixtureCheck;
  asked: CheckedFixture;
  given: CheckAnswer | undefined;
}) {
  const { fixture, fixtureType } = asked;
  return (
    <>
      <div className="check-head">
        <WorkspaceBarTitle kind="fixture" name={`${fixture.number} ${fixtureType.name}`} />
        <SilentUniverseMark universe={fixture.startAddress.universe} />
        <span className="check-head-keys">
          <Button
            look="text"
            title="The fixture before (↑)"
            disabled={check.back.length === 0}
            onClick={previousQuestion}
          >
            ‹
          </Button>
          <Button look="text" title="The next open fixture (↓)" onClick={nextQuestion}>
            ›
          </Button>
        </span>
      </div>
      <div className="check-answer-list" role="radiogroup" aria-label="Answer">
        {answersFor(fixtureType).map((choice, index) => {
          const chosen = given === choice;
          const label = CHECK_ANSWER_LABELS[choice];
          return (
            <button
              key={choice}
              type="button"
              role="radio"
              aria-checked={chosen}
              className={cx(
                'check-answer',
                chosen && 'is-chosen',
                chosen && choice !== 'asOnStage' && 'is-not-in-order',
              )}
              title={`${label} (${index === 0 ? 'Enter, ' : ''}${index + 1})`}
              onClick={() => answer(choice)}
            >
              {label}
            </button>
          );
        })}
      </div>
      <div className="setting-form check-form">
        <CheckFixes mounting={check.mounting} asked={asked} given={given} />
      </div>
    </>
  );
}

/** The real light cannot answer if nothing is sent on its universe. */
function SilentUniverseMark({ universe }: { universe: UniverseNumber }) {
  const reason = useLiveStore((s) => silentUniverseReason(s.dmxOutputs, universe));
  return reason === null ? null : <WarningMark title={reason} />;
}
