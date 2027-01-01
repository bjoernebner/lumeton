import { isTypingTarget, ShortcutLayer, useShortcut } from '../../keyboard/shortcuts';
import { answersFor, type CheckedFixture } from '../../show/checkAnswers';
import { answer, nextQuestion, previousQuestion } from '../../state/fixtureCheck';

/** In the order of the answers. */
const ANSWER_KEYS = ['1', '2', '3', '4', '5'];

/**
 * The controls of the check do not count, so Enter and the arrow keys still work after a click on an answer.
 */
function holdsFocus(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    target !== document.body &&
    target.tabIndex >= 0 &&
    target.closest('.check-corner') === null
  );
}

/** During a check: Enter gives the first answer, a digit one of them, ↑ and ↓ go back and forth. */
export function useCheckKeys(asked: CheckedFixture | undefined) {
  useShortcut(ShortcutLayer.app, (e) => {
    if (!asked) return false;
    if (isTypingTarget(e.target) || e.ctrlKey || e.metaKey || e.altKey) return false;
    // A focused control outside the check keeps Enter and the arrow keys.
    if (!ANSWER_KEYS.includes(e.key) && holdsFocus(e.target)) return false;
    if (e.key === 'ArrowUp') {
      previousQuestion();
      return true;
    }
    if (e.key === 'ArrowDown') {
      nextQuestion();
      return true;
    }
    const given = answersFor(asked.fixtureType)[e.key === 'Enter' ? 0 : ANSWER_KEYS.indexOf(e.key)];
    if (!given) return false;
    answer(given);
    return true;
  });
}
