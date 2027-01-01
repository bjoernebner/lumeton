import type { KeyboardEvent, MouseEvent, ReactNode } from 'react';
import { NameWithSuffix } from '../atoms/NameWithSuffix';
import { PlayModeGlyph } from '../atoms/PlayModeGlyph';
import { cx } from '../lib/cx';
import { whenEnterIsLetGo, whenPointerIsLetGo } from '../lib/heldFlash';
import type { PlayMode } from '../protocol/wireTypes';

/**
 * A perform row of a track, with a clip or empty. Only the start cell on the left launches, and on the press,
 * so a hit lands on its beat. Its glyph is the play mode, and it fills up while the launch waits. A press on
 * the body selects the clip and may start a drag, a double-click opens it; on an empty pad a double-click
 * calls `onAdd`. Enter launches the focused pad, Space stays play and pause. With Shift it is a flash that
 * plays while held; the cell captures the pointer, so a release outside counts too.
 */
export function PerformPad({
  name,
  play = 'loop',
  playing = false,
  waiting = false,
  countIn,
  picked = false,
  dropTarget = false,
  dragged = false,
  progress,
  onLaunch,
  onRelease,
  onPick,
  onOpen,
  onAdd,
  onContextMenu,
}: {
  /** Null for an empty pad. */
  name: string | null;
  play?: PlayMode;
  playing?: boolean;
  /** The launch waits for the next beat. */
  waiting?: boolean;
  /** Drawn in the start cell while the launch waits. */
  countIn?: ReactNode;
  /** The selected clip, or the empty place for a paste. */
  picked?: boolean;
  /** A dragged effect that fits the track is over this pad. */
  dropTarget?: boolean;
  /** The pad being dragged, at the place where it would land. */
  dragged?: boolean;
  /** Drawn over the name while the clip plays. */
  progress?: ReactNode;
  /** `flash` with Shift: the clip plays until `onRelease`. */
  onLaunch?: (flash: boolean) => void;
  /** The end of a flash. */
  onRelease?: () => void;
  onPick?: () => void;
  /** On a double-click. */
  onOpen?: () => void;
  /** On a double-click on an empty pad. */
  onAdd?: () => void;
  onContextMenu?: (e: MouseEvent) => void;
}) {
  if (name === null) {
    return (
      <button
        type="button"
        className={cx(
          'perform-pad is-empty',
          picked && 'is-picked',
          dropTarget && 'is-drop-target',
        )}
        aria-label="Empty pad"
        data-tour="empty"
        onClick={onPick}
        onDoubleClick={onAdd}
        onContextMenu={onContextMenu}
      />
    );
  }
  const release = () => onRelease?.();
  // The pad keeps the focus.
  const pressKey = (e: KeyboardEvent) => {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat) return;
    if (e.shiftKey) whenEnterIsLetGo(release);
    onLaunch?.(e.shiftKey);
  };
  return (
    <button
      type="button"
      className={cx(
        'perform-pad',
        playing && 'is-playing',
        waiting && 'is-waiting',
        picked && 'is-picked',
        dropTarget && 'is-drop-target',
        dragged && 'is-dragged',
      )}
      title={name}
      onPointerDown={(e) => {
        if (e.button === 0) onPick?.();
      }}
      onDoubleClick={onOpen}
      onKeyDown={pressKey}
      onContextMenu={onContextMenu}
    >
      {progress}
      <span
        className="perform-pad-start"
        data-tour="start"
        title={`Launch ${name} (${play}) · Shift: flash while held`}
        onPointerDown={(e) => {
          if (e.button !== 0) return;
          // The cell must neither select nor start a drag.
          e.stopPropagation();
          if (e.shiftKey) whenPointerIsLetGo(e.currentTarget, e.pointerId, release);
          onLaunch?.(e.shiftKey);
        }}
        onDoubleClick={(e) => e.stopPropagation()}
      >
        {waiting ? countIn : null}
        <PlayModeGlyph play={play} />
      </span>
      <NameWithSuffix className="perform-pad-name shortens" name={name} />
    </button>
  );
}
