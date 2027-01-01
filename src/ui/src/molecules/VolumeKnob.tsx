import { Button } from '../atoms/Button';
import { KnobFace } from '../atoms/KnobFace';
import { Tooltip } from '../atoms/Tooltip';
import { useHoverTooltip } from '../hooks/useHoverTooltip';
import { cx } from '../lib/cx';
import { Knob } from './Knob';

/** Turns the word of the knob into a mute key. */
export interface VolumeMute {
  muted: boolean;
  /** `Mute audio`, for example. */
  title: string;
  /** The key keeps the width of the longer word. */
  mutedLegend: string;
  onToggle: () => void;
}

/**
 * The volume of the program audio: a mute key, a small knob and the value. The caller passes 0 while muted.
 * No reset by double-click, because full volume at once would be too loud.
 */
export function VolumeKnob({
  legend,
  mute,
  rest,
  value,
  ariaLabel,
  onChange,
  onChangeEnd,
}: {
  legend: string;
  mute: VolumeMute;
  /** Why no audio can sound at the moment. The knob is gray and says `mutedLegend` until it is gone. */
  rest?: string;
  /** 0 to 1. */
  value: number;
  ariaLabel: string;
  onChange: (share: number) => void;
  onChangeEnd?: () => void;
}) {
  if (rest !== undefined) return <RestingVolume legend={legend} mute={mute} reason={rest} />;
  const valueText = `${Math.round(value * 100)}%`;
  return (
    <div className="volume-knob">
      <Button
        className="volume-knob-mute"
        title={mute.title}
        pressed={mute.muted}
        onClick={mute.onToggle}
      >
        <Words legend={legend} mute={mute} muted={mute.muted} />
      </Button>
      <Knob
        level
        small
        value={value}
        // One percent per step.
        step={0.01}
        valueText={valueText}
        ariaLabel={ariaLabel}
        onChange={onChange}
        onChangeEnd={onChangeEnd}
      />
      <output className="volume-knob-figure">{valueText}</output>
    </div>
  );
}

/** Both words lie on top of each other, so the width stays the same. */
function Words({ legend, mute, muted }: { legend: string; mute: VolumeMute; muted: boolean }) {
  return (
    <>
      <span className={cx('volume-knob-word', muted && 'is-hidden')}>{legend}</span>
      <span className={cx('volume-knob-word', !muted && 'is-hidden')}>{mute.mutedLegend}</span>
    </>
  );
}

function RestingVolume({
  legend,
  mute,
  reason,
}: {
  legend: string;
  mute: VolumeMute;
  reason: string;
}) {
  const tooltip = useHoverTooltip(true);
  return (
    <div className="volume-knob is-resting" {...tooltip.handlers}>
      <span className="volume-knob-mute">
        <Words legend={legend} mute={mute} muted />
      </span>
      <span className="knob">
        <KnobFace face={{ kind: 'level', share: 0 }} small />
      </span>
      <span className="volume-knob-figure">0%</span>
      {tooltip.anchor && <Tooltip anchor={tooltip.anchor} text={reason} />}
    </div>
  );
}
