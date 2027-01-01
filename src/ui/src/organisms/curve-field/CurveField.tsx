import { isSceneGroup } from '../../show/groupTypes';
import { useEffect, useRef, useState } from 'react';
import { EmptyState } from '../../atoms/EmptyState';
import { SegmentedControl } from '../../atoms/SegmentedControl';
import { TypeSymbol } from '../../atoms/TypeSymbol';
import { WorkspaceBarTitle } from '../../atoms/WorkspaceBarTitle';
import { WorkspaceBar } from '../../molecules/WorkspaceBar';
import type { ClipCurveLane } from '../../show/clipCurves';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { useActiveProgram, useActiveTempoMap } from '../../state/useShowViews';
import { secondsAt, startOnly } from '../../show/tempoMap';
import { accentColorCss } from '../../theme/colorPalette';
import { AutomationCurveEditor } from '../arrangement/AutomationCurveEditor';
import { paintAudioWaveform } from '../arrangement/paintAudioWaveform';
import type { ProgramView } from '../performance/performGeometry';
import { useCurvedLanes } from '../track/useCurvedLanes';
import { CurveDisplay, type ShownStretch } from './CurveDisplay';
import { CURVE_FIELD_PAD_PX } from './layout';
import { useShownClip, type ShownClip } from './useShownClip';
import { clipEffectId } from '../../show/clipContent';

/** The curves of the clip selected in Arrange or Perform. A text shows if no clip is selected. */
export function CurveField({ view }: { view: ProgramView }) {
  const shown = useShownClip(view);
  const { curved, shown: curve } = useCurvedLanes(shown?.clip ?? null, shown?.group);
  return (
    <div
      className="curve-field"
      aria-label="Curves"
      style={shown ? { ['--track-color' as string]: accentColorCss(shown.group.color) } : undefined}
    >
      <CurveFieldBar shown={shown} curved={curved} curve={curve} />
      {shown ? (
        <ClipCurve key={shown.clip.id} shown={shown} curve={curve} />
      ) : (
        <EmptyState>select a clip to see its curves</EmptyState>
      )}
    </div>
  );
}

/**
 * The bar with the name of the clip and a segment per curve. A Scene clip has only one curve, so it has no
 * choice.
 */
function CurveFieldBar({
  shown,
  curved,
  curve,
}: {
  shown: ShownClip | null;
  curved: readonly ClipCurveLane[];
  curve: ClipCurveLane | null;
}) {
  const chooseLane = useUiStore((s) => s.chooseLane);
  const effects = useEngineStore((s) => s.show.effects);
  const effectId = shown ? clipEffectId(shown.clip) : null;
  const symbol = effectId === null ? 'scene' : effects.find((item) => item.id === effectId)?.type;
  return (
    <WorkspaceBar
      className="curve-field-bar"
      end={
        shown && curve && !isSceneGroup(shown.group) ? (
          <SegmentedControl
            ariaLabel="Curve"
            selected={curve.id}
            options={curved.map((lane) => ({
              value: lane.id,
              label: lane.name,
              number: lane.number,
            }))}
            onSelect={(laneId) => chooseLane(shown.clip.id, laneId)}
          />
        ) : null
      }
    >
      {shown ? (
        <WorkspaceBarTitle
          kind="curves"
          symbol={symbol ? <TypeSymbol type={symbol} /> : undefined}
          name={shown.clip.name}
        />
      ) : (
        <WorkspaceBarTitle kind="curves" />
      )}
    </WorkspaceBar>
  );
}

function ClipCurve({ shown, curve }: { shown: ShownClip; curve: ClipCurveLane | null }) {
  const { track, group, clip, startInProgram } = shown;
  const programMap = useActiveTempoMap();
  // A perform clip has no place in the program, so it counts from bar 1.
  const map = startInProgram === null ? startOnly(programMap) : programMap;
  return (
    <CurveDisplay
      clip={clip}
      lane={curve}
      map={map}
      startBeat={startInProgram ?? 0}
      playingBeat={shown.playingBeat}
      onFadesChange={
        isSceneGroup(group) ? undefined : (edited) => commands.putClip(track.id, edited)
      }
      backdrop={
        startInProgram === null
          ? undefined
          : (stretch) => <ProgramAudioUnderClip start={startInProgram} shown={stretch} />
      }
      plot={({ height, beatPx }) =>
        curve ? (
          <AutomationCurveEditor
            lane={curve}
            trackId={track.id}
            clip={clip}
            trackColor={group.color}
            beatPx={beatPx}
            height={height}
            pad={CURVE_FIELD_PAD_PX}
            selected
            overridden={shown.overridden}
          />
        ) : null
      }
    />
  );
}

/** The waveform behind the curve, in Arrange. */
function ProgramAudioUnderClip({ start, shown }: { start: number; shown: ShownStretch }) {
  const peaks = useEngineStore((s) => s.audioPeaks);
  const seconds = useEngineStore((s) => s.audioDurationSeconds) ?? 0;
  const program = useActiveProgram();
  const map = useActiveTempoMap();
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [scrollLeft, setScrollLeft] = useState(0);
  const offsetSeconds = program.audioOffsetMs / 1000;
  // Over the whole height, like the grid.
  const { view, width, height, beatPx } = shown;
  useEffect(() => {
    const follow = () => setScrollLeft(view.scrollLeft);
    follow();
    view.addEventListener('scroll', follow);
    return () => view.removeEventListener('scroll', follow);
  }, [view]);
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || seconds <= 0) return;
    paintAudioWaveform(
      canvas,
      peaks,
      {
        audioSecondsAt: (px) => secondsAt(map, start + px / beatPx) - offsetSeconds,
        durationSeconds: seconds,
        viewLeft: scrollLeft,
        viewWidth: width,
      },
      height,
    );
  }, [peaks, seconds, map, offsetSeconds, start, beatPx, width, height, scrollLeft]);
  if (seconds <= 0 || peaks.length === 0) return null;
  return <canvas ref={canvasRef} className="curve-field-program-audio" aria-hidden />;
}
