import { useRef } from 'react';
import { Knob } from '../../molecules/Knob';
import { MixerPlace } from '../../molecules/MixerPlace';
import { StepKnob } from '../../molecules/StepKnob';
import { clamp } from '../../lib/clamp';
import {
  hueText,
  knobIsNeutral,
  levelText,
  type MixerKnob,
  NEUTRAL_HUE,
  NEUTRAL_SPEED,
  NEUTRAL_SCALE,
  speedText,
  scaleText,
} from '../../lib/mixerKnobs';
import { turnedMixerValues } from '../../show/liveControls';
import { allGroups } from '../../show/showLookup';
import { commands } from '../../state/commands';
import { useEngineStore, useShownMixerValue } from '../../state/connectedStores';
import { MixerControl } from './MixerControl';

export const TRACK_CONTROL_TITLE = 'Double-click resets. Hold Alt to act on all tracks.';

/** White, because the master belongs to no track. */
export const MASTER_CAP = 'var(--ui-ink)';

/** For Reset All. */
function useAnyTurned(knob: 'blend' | MixerKnob): boolean {
  return useEngineStore(
    (s) => turnedMixerValues(allGroups(s.show), s.mixerDrafts, knob).length > 0,
  );
}

/**
 * Steps through the speeds of the catalog. It counts from the last value sent, because the knob renders one
 * frame later and a quick step would be lost.
 */
function useSpeedSteps(speed: number, send: (speed: number) => void) {
  const { speedSteps } = useEngineStore((s) => s.catalog.mixerKnobs);
  const sentSpeed = useRef<number | null>(null);
  const stepIndex = (factor: number) =>
    Math.max(
      0,
      speedSteps.findIndex((step) => step === factor),
    );
  return {
    face: { kind: 'detents', count: speedSteps.length, index: stepIndex(speed) } as const,
    step: (steps: number) => {
      const from = stepIndex(sentSpeed.current ?? speed);
      const to = speedSteps[clamp(from + steps, 0, speedSteps.length - 1)];
      if (to === undefined) return;
      sentSpeed.current = to;
      send(to);
    },
    end: () => {
      sentSpeed.current = null;
      commands.endGesture();
    },
  };
}

/** Blend or the Master Dim in the compact mixer. */
export function LevelKnob({
  value,
  accent,
  ariaLabel,
  onChange,
  onChangeEnd,
  onReset,
}: {
  /** 0 to 1, neutral at 1. */
  value: number;
  accent: string;
  ariaLabel: string;
  onChange: (share: number) => void;
  onChangeEnd: () => void;
  onReset: () => void;
}) {
  return (
    <Knob
      level
      small
      value={value}
      defaultValue={1}
      // One percent per step.
      step={0.01}
      valueText={levelText(value)}
      accent={accent}
      ariaLabel={ariaLabel}
      onChange={onChange}
      onChangeEnd={onChangeEnd}
      onReset={onReset}
    />
  );
}

/** The knobs `speed` and `scale` of a strip. With Alt a turn or a reset acts on every track. */
export function MixerKnobControls({
  groupId,
  stored,
  accent,
  owner,
  full,
}: {
  groupId: string;
  /** As stored in the show. */
  stored: { speed: number; scale: number };
  /** The color of the track. */
  accent: string;
  /** The name of the track, for screen readers. */
  owner: string;
  full: boolean;
}) {
  const { maxScale } = useEngineStore((s) => s.catalog.mixerKnobs);
  const speed = useShownMixerValue({ knob: 'speed', groupId }, stored.speed);
  const scale = useShownMixerValue({ knob: 'scale', groupId }, stored.scale);
  const anySpeedTurned = useAnyTurned('speed');
  const anyScaleTurned = useAnyTurned('scale');
  const speedNeutral = knobIsNeutral('speed', speed);
  const scaleNeutral = knobIsNeutral('scale', scale);
  // As it was at the press, for the whole drag.
  const altTurn = useRef(false);
  const setKnob = (knob: MixerKnob, value: number) => {
    if (altTurn.current) commands.setOnEveryTrack(knob, value);
    else commands.setTrackMixerValue(groupId, knob, value);
  };
  const resetKnob = (knob: MixerKnob, all: boolean) => {
    if (all) {
      commands.resetOnEveryTrack(knob);
      return;
    }
    commands.setTrackMixerValue(groupId, knob, knob === 'speed' ? NEUTRAL_SPEED : NEUTRAL_SCALE);
    commands.endGesture();
  };
  const speedSteps = useSpeedSteps(speed, (to) => setKnob('speed', to));
  return (
    <>
      <MixerControl
        title={TRACK_CONTROL_TITLE}
        tour={`speed/${groupId}`}
        gesture="double-click"
        reset={{ onSelect: () => resetKnob('speed', false), disabled: speedNeutral }}
        resetAll={{ onSelect: () => resetKnob('speed', true), disabled: !anySpeedTurned }}
      >
        {(altHeld) => (
          <MixerPlace
            compact={!full}
            legend={{ name: 'speed', value: speedText(speed), neutral: speedNeutral }}
          >
            <StepKnob
              face={speedSteps.face}
              valueText={speedText(speed)}
              accent={accent}
              small={!full}
              ariaLabel={`speed of ${owner}`}
              onStep={(steps) => {
                altTurn.current = altHeld();
                speedSteps.step(steps);
              }}
              onStepEnd={speedSteps.end}
              onReset={() => resetKnob('speed', altHeld())}
            />
          </MixerPlace>
        )}
      </MixerControl>
      <MixerControl
        title={TRACK_CONTROL_TITLE}
        gesture="double-click"
        reset={{ onSelect: () => resetKnob('scale', false), disabled: scaleNeutral }}
        resetAll={{ onSelect: () => resetKnob('scale', true), disabled: !anyScaleTurned }}
      >
        {(altHeld) => (
          <MixerPlace
            compact={!full}
            legend={{ name: 'scale', value: scaleText(scale), neutral: scaleNeutral }}
          >
            <Knob
              value={scale / maxScale}
              defaultValue={NEUTRAL_SCALE / maxScale}
              // One percent per step.
              step={0.01 / maxScale}
              valueText={scaleText(scale)}
              accent={accent}
              small={!full}
              ariaLabel={`scale of ${owner}`}
              onChange={(share) => {
                altTurn.current = altHeld();
                setKnob('scale', share * maxScale);
              }}
              onChangeEnd={commands.endGesture}
              onReset={() => resetKnob('scale', altHeld())}
            />
          </MixerPlace>
        )}
      </MixerControl>
    </>
  );
}

/** The two knobs of the master strip. The master exists once, so Alt does nothing here and there is no `Reset All`. */
export function MasterKnobControls({ full }: { full: boolean }) {
  const master = useEngineStore((s) => s.show.master);
  const { maxHueShift } = useEngineStore((s) => s.catalog.mixerKnobs);
  const speed = useShownMixerValue({ knob: 'masterSpeed' }, master.speed);
  const hue = useShownMixerValue({ knob: 'masterHue' }, master.hue);
  const speedNeutral = speed === NEUTRAL_SPEED;
  const hueNeutral = hue === NEUTRAL_HUE;
  const speedSteps = useSpeedSteps(speed, commands.setMasterSpeed);
  const resetSpeed = () => {
    commands.setMasterSpeed(NEUTRAL_SPEED);
    commands.endGesture();
  };
  const resetHue = () => {
    commands.setMasterHue(NEUTRAL_HUE);
    commands.endGesture();
  };
  // The knob reads a share 0 to 1 with 0° in the middle.
  const span = 2 * maxHueShift;
  const shareOfHue = (turn: number) => (turn + maxHueShift) / span;
  return (
    <>
      <MixerControl
        title="Makes every track faster or slower. Double-click resets."
        gesture="double-click"
        reset={{ onSelect: resetSpeed, disabled: speedNeutral }}
      >
        {() => (
          <MixerPlace
            compact={!full}
            legend={{ name: 'speed', value: speedText(speed), neutral: speedNeutral }}
          >
            <StepKnob
              face={speedSteps.face}
              valueText={speedText(speed)}
              accent={MASTER_CAP}
              small={!full}
              ariaLabel="master speed"
              onStep={speedSteps.step}
              onStepEnd={speedSteps.end}
              onReset={resetSpeed}
            />
          </MixerPlace>
        )}
      </MixerControl>
      <MixerControl
        title="Turns the colors of all Color groups. Scenes keep theirs. Double-click resets."
        gesture="double-click"
        reset={{ onSelect: resetHue, disabled: hueNeutral }}
      >
        {() => (
          <MixerPlace
            compact={!full}
            legend={{ name: 'hue', value: hueText(hue), neutral: hueNeutral }}
          >
            <Knob
              value={shareOfHue(hue)}
              defaultValue={shareOfHue(NEUTRAL_HUE)}
              // One degree per step.
              step={1 / 360 / span}
              valueText={hueText(hue)}
              accent={MASTER_CAP}
              small={!full}
              ariaLabel="master hue"
              onChange={(share) => commands.setMasterHue(share * span - maxHueShift)}
              onChangeEnd={commands.endGesture}
              onReset={resetHue}
            />
          </MixerPlace>
        )}
      </MixerControl>
    </>
  );
}
