import type { KeyboardEvent, MouseEvent } from 'react';
import { cx } from '../lib/cx';
import { whenEnterIsLetGo, whenPointerIsLetGo } from '../lib/heldFlash';

/**
 * Launches a perform row in every track, on the press and not on the release. Without a name it shows the
 * number of the row. With Shift it is a flash that plays while held; the key captures the pointer, so a
 * release outside counts too. A row without clips launches nothing.
 */
export function PerformCueButton({
  row,
  name = null,
  waiting = false,
  quiet = false,
  onPress,
  onRelease,
  onContextMenu,
}: {
  /** From 0; shown from 1. */
  row: number;
  name?: string | null;
  waiting?: boolean;
  /** No track has a clip in this row. */
  quiet?: boolean;
  /** `flash` with Shift: the row plays until `onRelease`. */
  onPress: (flash: boolean) => void;
  /** The end of a flash. */
  onRelease: () => void;
  onContextMenu?: (e: MouseEvent) => void;
}) {
  // Enter launches; Space stays play and pause.
  const pressKey = (e: KeyboardEvent) => {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat || quiet) return;
    if (e.shiftKey) whenEnterIsLetGo(onRelease);
    onPress(e.shiftKey);
  };
  return (
    <button
      type="button"
      className={cx('perform-cue', waiting && 'is-waiting', quiet && 'is-quiet')}
      title={cueTitle(row, name, quiet)}
      onPointerDown={(e) => {
        if (e.button !== 0 || quiet) return;
        if (e.shiftKey) whenPointerIsLetGo(e.currentTarget, e.pointerId, onRelease);
        onPress(e.shiftKey);
      }}
      onKeyDown={pressKey}
      onContextMenu={onContextMenu}
    >
      <PerformCueGlyph empty={quiet} />
      {name ? (
        <span className="perform-cue-name shortens">{name}</span>
      ) : (
        <span className="perform-cue-row">{row + 1}</span>
      )}
    </button>
  );
}

/** Without clips only its space stays, so the name does not move when the first clip comes. */
export function PerformCueGlyph({ empty }: { empty: boolean }) {
  return (
    <svg className="perform-cue-glyph" viewBox="0 0 8 8" width="8" height="8" aria-hidden>
      {empty ? null : <path d="M2.1 1.3 L6.7 4 L2.1 6.7 Z" />}
    </svg>
  );
}

function cueTitle(row: number, name: string | null, quiet: boolean): string {
  const cue = name ? `cue ${row + 1} "${name}"` : `cue ${row + 1}`;
  return quiet ? `No clips in ${cue}` : `Launch ${cue} in every track · Shift: flash while held`;
}
