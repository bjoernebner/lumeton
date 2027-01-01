import { Button } from '../atoms/Button';
import { cx } from '../lib/cx';

/**
 * Returns a track, or all of them, to the arrangement on the next beat. It shows whether something plays,
 * whether the stop waits for the beat, or whether there is nothing to stop.
 */
export function PerformStopButton({
  word,
  title,
  waiting,
  disabled = false,
  onStop,
}: {
  word: string;
  title: string;
  waiting: boolean;
  disabled?: boolean;
  onStop: () => void;
}) {
  return (
    <Button
      className={cx('perform-stop', waiting && 'is-waiting')}
      title={title}
      disabled={disabled}
      onClick={onStop}
    >
      <svg className="perform-stop-glyph" viewBox="0 0 14 14" aria-hidden>
        <rect x="3" y="3" width="8" height="8" />
      </svg>
      <span>{word}</span>
    </Button>
  );
}
