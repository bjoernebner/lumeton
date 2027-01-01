import type { ReactNode } from 'react';
import { Tooltip } from '../atoms/Tooltip';
import { useHoverTooltip } from '../hooks/useHoverTooltip';
import { cx } from '../lib/cx';
import { whenEnterIsLetGo, whenPointerIsLetGo } from '../lib/heldFlash';
import type { Nudge } from '../protocol/wireTypes';

/**
 * Taps the beat in the middle. The keys beside it bend the beat while they are held, or with `steps` move it
 * by a whole one. `onNudge` gets `null` when the key comes up.
 */
export function TapKeys({
  steps,
  onTap,
  onNudge,
}: {
  steps: boolean;
  onTap: () => void;
  onNudge: (nudge: Nudge | null) => void;
}) {
  const letGo = () => onNudge(null);
  return (
    <div className="tap-keys" role="group" aria-label="Tap keys">
      <PressKey
        title={steps ? 'One beat back' : 'Slow the beat down'}
        onPress={() => onNudge('back')}
        onRelease={letGo}
      >
        <NudgeGlyph path="M7 1.5v7L1.5 5z" />
      </PressKey>
      <PressKey title={steps ? 'Tap the beat' : 'Tap tempo'} className="tap-key" onPress={onTap}>
        tap
      </PressKey>
      <PressKey
        title={steps ? 'One beat ahead' : 'Speed the beat up'}
        onPress={() => onNudge('ahead')}
        onRelease={letGo}
      >
        <NudgeGlyph path="M3 1.5v7L8.5 5z" />
      </PressKey>
    </div>
  );
}

/** Acts when the pointer goes down, so a tap lands on the beat. Enter works like the pointer. */
function PressKey({
  title,
  className,
  onPress,
  onRelease,
  children,
}: {
  title: string;
  className?: string;
  onPress: () => void;
  /** The end of the hold, also when the key leaves the page. */
  onRelease?: () => void;
  children: ReactNode;
}) {
  const tooltip = useHoverTooltip(true);
  return (
    <button
      type="button"
      className={cx('press-key', className)}
      aria-label={title}
      {...tooltip.handlers}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        // Without the focus, Space stays play and pause and Chromium draws no focus ring.
        e.preventDefault();
        e.stopPropagation();
        tooltip.handlers.onPointerDown(e);
        if (onRelease) whenPointerIsLetGo(e.currentTarget, e.pointerId, onRelease);
        onPress();
      }}
      onKeyDown={(e) => {
        if (e.key !== 'Enter') return;
        e.preventDefault();
        e.stopPropagation();
        if (e.repeat) return;
        if (onRelease) whenEnterIsLetGo(onRelease);
        onPress();
      }}
    >
      {children}
      {tooltip.anchor && <Tooltip anchor={tooltip.anchor} text={title} />}
    </button>
  );
}

function NudgeGlyph({ path }: { path: string }) {
  return (
    <svg viewBox="0 0 10 10" width="10" height="10" fill="currentColor" aria-hidden>
      <path d={path} />
    </svg>
  );
}
