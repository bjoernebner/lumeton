import { useState } from 'react';
import { PercentSlider } from '../../atoms/PercentSlider';
import { SettingRow } from '../../atoms/SettingRow';
import { gradientColorAt } from '../../lib/gradientColors';
import { fullHueCss, hueGradientCss, saturationCss, saturationGradientCss } from '../../lib/hsCss';
import { readOfShare, shareOfRead, type ShareReading } from '../../lib/readUnits';
import { GradientStopBar } from '../../molecules/GradientStopBar';
import { NumberField } from '../../molecules/NumberField';
import { SettingSection } from '../../molecules/SettingSection';
import type { GradientStop } from '../../protocol/wireTypes';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { lockStopsDrag } from '../../state/lock';
import { useValueDraft } from '../../state/useValueDraft';
import { LimitedKey } from './LimitedKey';

/** Rounded to 0.1 % or 0.1°, so two stops dragged onto each other share one position. */
const tenth = (reading: ShareReading, share: number) =>
  shareOfRead(reading, Math.round(readOfShare(reading, share) * 10) / 10);

/** The sorted stops after the move, and the new index of the moved one. */
function moveStop(
  stops: readonly GradientStop[],
  index: number,
  position: number,
): { stops: GradientStop[]; index: number } {
  const stop = stops[index];
  if (!stop) return { stops: [...stops], index };
  const others = stops.filter((_, at) => at !== index);
  // On the position of another stop, the moved one stays on the side it came from.
  const rightward = position > stop.position;
  const at = others.filter((other) =>
    rightward ? other.position <= position : other.position < position,
  ).length;
  others.splice(at, 0, { ...stop, position });
  return { stops: others, index: at };
}

/** Where `+` adds a stop. */
function middleOfBiggestGap(stops: readonly GradientStop[]): number {
  const edges = [0, ...stops.map((stop) => stop.position), 1];
  let best = { width: -1, middle: 0.5 };
  for (let index = 1; index < edges.length; index++) {
    const from = edges[index - 1] ?? 0;
    const to = edges[index] ?? 1;
    if (to - from > best.width) best = { width: to - from, middle: (from + to) / 2 };
  }
  return best.middle;
}

/** The bar with the stops, and the values of the selected one. */
export function GradientStopsBlock({
  effectId,
  nodeId,
  stops: stored,
}: {
  effectId: string;
  nodeId: string;
  stops: readonly GradientStop[];
}) {
  const { minStops, maxStops } = useEngineStore((s) => s.catalog.gradient);
  const [stops, setDraft] = useValueDraft(stored);
  const [chosen, setChosen] = useState(0);
  const selected = Math.min(chosen, stops.length - 1);
  const stop = stops[selected];

  const change = (next: readonly GradientStop[], nextSelected = selected) => {
    if (lockStopsDrag()) return;
    setDraft(next);
    setChosen(nextSelected);
    commands.setNodeStops(effectId, nodeId, next);
  };
  const changeOnce = (next: readonly GradientStop[], nextSelected: number) => {
    change(next, nextSelected);
    commands.endGesture();
  };
  const moveTo = (position: number) => {
    const moved = moveStop(stops, selected, tenth('level', position));
    change(moved.stops, moved.index);
  };
  const editColor = (edit: Partial<Pick<GradientStop, 'hue' | 'saturation'>>) =>
    change(stops.map((item, index) => (index === selected ? { ...item, ...edit } : item)));

  const add = () => {
    const position = tenth('level', middleOfBiggestGap(stops));
    const color = gradientColorAt(stops, position);
    const added = {
      position,
      hue: tenth('hue', color.hue),
      saturation: tenth('level', color.saturation),
    };
    const at = stops.filter((item) => item.position <= position).length;
    changeOnce([...stops.slice(0, at), added, ...stops.slice(at)], at);
  };
  const remove = () =>
    changeOnce(
      stops.filter((_, index) => index !== selected),
      Math.max(0, selected - 1),
    );

  const atMin = stops.length <= minStops;
  const atMax = stops.length >= maxStops;
  const keys = (
    <span className="gradient-stops-keys">
      <LimitedKey
        title="Remove stop"
        limit={atMin ? `A gradient has at least ${minStops} stops.` : null}
        onClick={remove}
      >
        -
      </LimitedKey>
      <LimitedKey
        title="Add stop"
        limit={atMax ? `A gradient has at most ${maxStops} stops.` : null}
        onClick={add}
      >
        +
      </LimitedKey>
    </span>
  );

  return (
    <SettingSection head="stops" keys={keys}>
      <GradientStopBar
        stops={stops}
        selected={selected}
        onSelect={setChosen}
        onMove={moveTo}
        onMoveEnd={commands.endGesture}
        onRemove={() => {
          if (!atMin) remove();
        }}
      />
      {stop ? (
        <>
          <SettingRow
            label="position"
            title="Where the stop sits on the gradient"
            value={
              <NumberField
                value={readOfShare('level', stop.position)}
                min={0}
                max={100}
                unit="%"
                live
                ariaLabel="Stop position"
                onChange={(percent) => moveTo(shareOfRead('level', percent))}
                onChangeEnd={commands.endGesture}
              />
            }
          />
          <SettingRow
            label="hue"
            value={
              <NumberField
                value={readOfShare('hue', stop.hue)}
                min={0}
                max={360}
                step={2}
                unit="°"
                wrap
                swatch={fullHueCss}
                live
                ariaLabel="Stop hue"
                onChange={(degrees) => editColor({ hue: shareOfRead('hue', degrees) })}
                onChangeEnd={commands.endGesture}
              />
            }
          >
            <PercentSlider
              value={stop.hue}
              ariaLabel="Stop hue"
              track={hueGradientCss(stop.saturation)}
              onChange={(share) => editColor({ hue: tenth('hue', share) })}
              onChangeEnd={commands.endGesture}
            />
          </SettingRow>
          <SettingRow
            label="saturation"
            value={
              <NumberField
                value={readOfShare('level', stop.saturation)}
                min={0}
                max={100}
                unit="%"
                swatch={saturationCss(stop.hue)}
                live
                ariaLabel="Stop saturation"
                onChange={(percent) => editColor({ saturation: shareOfRead('level', percent) })}
                onChangeEnd={commands.endGesture}
              />
            }
          >
            <PercentSlider
              value={stop.saturation}
              ariaLabel="Stop saturation"
              track={saturationGradientCss(stop.hue, 'to right')}
              onChange={(share) => editColor({ saturation: tenth('level', share) })}
              onChangeEnd={commands.endGesture}
            />
          </SettingRow>
        </>
      ) : null}
    </SettingSection>
  );
}
