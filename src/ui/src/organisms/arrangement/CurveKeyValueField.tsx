import { useLayoutEffect, useRef, type SyntheticEvent } from 'react';
import { Button } from '../../atoms/Button';
import { cx } from '../../lib/cx';
import { readingEnds, readOfShare } from '../../lib/readUnits';
import { temperatureText, typedTemperature } from '../../lib/temperatureText';
import { NumberField } from '../../molecules/NumberField';
import { SelectInput } from '../../molecules/SelectInput';
import { typedLaneValue, type ClipCurveLane } from '../../show/clipCurves';
import type { Point } from './curvePlot';

/**
 * The visible part of the lanes around `element`: the nearest box that scrolls or cuts off sideways, without
 * the strip under the sticky track heads (its scroll padding).
 */
function visibleLaneSpan(element: HTMLElement): { left: number; right: number } {
  for (let box = element.parentElement; box; box = box.parentElement) {
    const style = getComputedStyle(box);
    if (style.overflowX === 'visible') continue;
    const rect = box.getBoundingClientRect();
    const covered = Number.parseFloat(style.scrollPaddingLeft);
    return {
      left: rect.left + (Number.isNaN(covered) ? 0 : covered),
      right: rect.left + box.clientLeft + box.clientWidth,
    };
  }
  return { left: 0, right: window.innerWidth };
}

/** Moves a popup sideways before the first paint, so it is not hidden by the track heads or the edge. */
function useKeptInLanes(anchorX: number) {
  const popupRef = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const popup = popupRef.current;
    if (!popup) return;
    popup.style.translate = '';
    const box = popup.getBoundingClientRect();
    const span = visibleLaneSpan(popup);
    const shift = Math.max(span.left - box.left, Math.min(0, span.right - box.right));
    if (shift !== 0) popup.style.translate = `${shift}px 0`;
  }, [anchorX]);
  return popupRef;
}

const keepHere = (e: SyntheticEvent) => e.stopPropagation();

/** The field for the value of a key. A scene or a note value is picked from a list. */
export function CurveKeyValueField({
  lane,
  value,
  at,
  onChange,
  onClose,
}: {
  lane: ClipCurveLane;
  value: number;
  at: Point;
  onChange: (value: number) => void;
  onClose: () => void;
}) {
  const popupRef = useKeptInLanes(at.x);
  const { options, reading, range } = lane;
  const typing = {
    className: 'automation-key-value-input',
    typing: true,
    ariaLabel: 'Automation key value',
    onChange: (typed: number) => onChange(typedLaneValue(lane, typed)),
    onTypingEnd: onClose,
  };
  return (
    <div
      ref={popupRef}
      className={cx('automation-key-value-edit', options && 'automation-key-value-pick')}
      style={{ left: at.x, top: Math.max(2, at.y - 12) }}
      onClick={keepHere}
      onPointerDown={keepHere}
      onDoubleClick={keepHere}
    >
      {options ? (
        <>
          <SelectInput
            ariaLabel={lane.noteValues ? 'Automation key note value' : 'Automation key option'}
            value={String(Math.round(value))}
            options={options.map((label, index) => ({ value: String(index), label }))}
            onChange={(index) => {
              onChange(Number(index));
              onClose();
            }}
          />
          <Button look="tiny" title="Cancel" onClick={onClose}>
            ×
          </Button>
        </>
      ) : reading === 'temperature' ? (
        <NumberField
          {...typing}
          {...readingEnds(reading)}
          value={readOfShare(reading, value)}
          step={1}
          format={temperatureText}
          parse={typedTemperature}
        />
      ) : (
        <NumberField
          {...typing}
          {...(reading ? readingEnds(reading) : { min: range.min, max: range.max })}
          value={reading ? readOfShare(reading, value) : value}
          step={range.domain === 'integer' ? 1 : 0.1}
          decimals={range.domain === 'integer' ? 0 : 1}
        />
      )}
    </div>
  );
}
