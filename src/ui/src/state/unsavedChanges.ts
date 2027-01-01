import { create } from 'zustand';
import { engineState } from './commands/context';
import { isLocked } from './lock';

export type LeavingShow = 'close' | 'new' | 'open';

export interface UnsavedQuestion {
  readonly leaving: LeavingShow;
  /** Runs after Save or Discard. */
  readonly proceed: () => void;
}

/** Null while no question is open. */
export const useUnsavedQuestion = create<{ question: UnsavedQuestion | null }>(() => ({
  question: null,
}));

/**
 * Runs `proceed` at once, or asks first if there are unsaved changes. While the lock is on it does not ask,
 * because the lock stops the action anyway. A second call keeps the first question.
 */
export function askBeforeLeaving(leaving: LeavingShow, proceed: () => void): void {
  const keptByLock = leaving !== 'close' && isLocked();
  if (keptByLock || !engineState()?.session.dirty) {
    proceed();
    return;
  }
  if (useUnsavedQuestion.getState().question) return;
  useUnsavedQuestion.setState({ question: { leaving, proceed } });
}

export const isOpenQuestion = (question: UnsavedQuestion) =>
  useUnsavedQuestion.getState().question === question;

export function dropUnsavedQuestion(): void {
  useUnsavedQuestion.setState({ question: null });
}
