import { useEffect, useRef, useState, type MouseEvent, type RefObject } from 'react';
import { BeatGrid } from '../../atoms/BeatGrid';
import { cx } from '../../lib/cx';
import { desktopOnly, isDesktopApp } from '../../lib/desktopApp';
import type { Program } from '../../protocol/wireTypes';
import { beatAt, secondsAt, type TempoMap } from '../../show/tempoMap';
import { chooseProgramAudio } from '../../state/programAudio';
import { useEngineStore, useLiveStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { isAudioFileDrag, linkDroppedAudio } from './audioDrop';
import { useDropTarget } from '../../hooks/useDropTarget';
import { RIGHT_COLUMN_W, TOP_ROW_H } from '../../lib/rowGeometry';
import { STRIP_BARS_H, STRIP_WAVE_H } from './layout';
import { paintAudioWaveform } from './paintAudioWaveform';
import { useAudioRest } from '../../state/useAudioRest';
import { useSelection } from '../../state/useShowViews';
import { ContextMenu } from '../../molecules/ContextMenu';
import { addMarkerMenuItems, useMarkerDrag, type StripMenu } from './markerDrag';
import { MarkerLines, RulerBand } from './TimeStripMarkers';

type StripProps = {
  program: Program;
  map: TempoMap;
  peaks: readonly number[];
  /** In seconds; 0 without readable audio. */
  audioSeconds: number;
  /** In px, may be wider than the waveform. */
  timelineWidth: number;
  beatPx: number;
  /** The scroll view of the tracks, which decides what part of the waveform is visible. */
  scrollRef: RefObject<HTMLDivElement | null>;
};

/**
 * The strip above the tracks: the ruler moves the playhead, a click on the waveform selects the audio, and
 * markers stand as lines with their texts. The audio runs in seconds, so the waveform stretches with the
 * tempo. A right-click adds a marker. Without audio the strip takes a dropped file, or a double-click to
 * choose one.
 */
export function TimeStrip({
  program,
  map,
  peaks,
  audioSeconds,
  timelineWidth,
  beatPx,
  scrollRef,
}: StripProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const select = useUiStore((s) => s.select);
  const selection = useSelection();
  const audioPath = program.audioPath;
  const linked = audioPath !== null;
  const missing = useEngineStore((s) => s.programsWithoutAudioFile.includes(program.id));
  // A linked file without peaks is still decoding or has failed; the host reports a failure as audioError.
  const audioError = useLiveStore((s) => s.audioError);
  const rest = useAudioRest();
  const drop = useDropTarget(
    (e) => !linked && isAudioFileDrag(e),
    (e) => void linkDroppedAudio(program.id, e),
  );
  const drag = useMarkerDrag(program, map, beatPx);
  const [menu, setMenu] = useState<StripMenu | null>(null);
  const offsetSeconds = program.audioOffsetMs / 1000;
  const waveEnd = audioSeconds > 0 ? beatAt(map, offsetSeconds + audioSeconds) * beatPx : 0;

  // Not a layout effect, because the scroll view comes later in the same commit and its ref is not set yet. A
  // zoom renders synchronously, so this still runs before the paint.
  useEffect(() => {
    const canvas = canvasRef.current;
    const scroller = scrollRef.current;
    if (!canvas || !scroller || peaks.length === 0) return;
    // The sticky track heads cover the last RIGHT_COLUMN_W pixels.
    const paint = () =>
      paintAudioWaveform(
        canvas,
        peaks,
        {
          audioSecondsAt: (px) => secondsAt(map, px / beatPx) - offsetSeconds,
          durationSeconds: audioSeconds,
          viewLeft: scroller.scrollLeft,
          viewWidth: Math.max(0, scroller.clientWidth - RIGHT_COLUMN_W),
        },
        STRIP_WAVE_H,
      );
    paint();
    scroller.addEventListener('scroll', paint, { passive: true });
    const resize = new ResizeObserver(paint);
    resize.observe(scroller);
    return () => {
      scroller.removeEventListener('scroll', paint);
      resize.disconnect();
    };
  }, [linked, peaks, map, beatPx, offsetSeconds, audioSeconds, scrollRef]);

  const placeholder = placeholderText(linked, missing, audioError, drop.over, isDesktopApp);
  const openAddMenu = (e: MouseEvent<HTMLElement>) => {
    e.preventDefault();
    const beat = (e.clientX - e.currentTarget.getBoundingClientRect().left) / beatPx;
    const items = addMarkerMenuItems(program, map, beatPx, beat, e.altKey);
    setMenu({ x: e.clientX, y: e.clientY, items });
  };

  return (
    <div
      className={cx('time-strip', drop.over && 'drop-target')}
      style={{ width: timelineWidth, height: TOP_ROW_H }}
      {...drop.handlers}
    >
      <RulerBand map={map} beatPx={beatPx} width={timelineWidth} />
      <div
        className="time-strip-seek"
        data-seek
        style={{ height: STRIP_BARS_H }}
        onContextMenu={openAddMenu}
      />
      <div
        className={cx('time-strip-wave', selection?.kind === 'audio' && 'selected')}
        style={{ top: STRIP_BARS_H, height: STRIP_WAVE_H }}
        title={(linked ? rest : undefined) ?? audioPath ?? (isDesktopApp ? undefined : desktopOnly)}
        onPointerDown={(e) => {
          if (e.button === 0) select({ kind: 'audio', programId: program.id });
        }}
        onDoubleClick={() => {
          if (!linked && isDesktopApp) void chooseProgramAudio(program.id);
        }}
        onContextMenu={openAddMenu}
      >
        <BeatGrid width={timelineWidth} beatPx={beatPx} map={map} />
        {linked && peaks.length > 0 ? (
          <canvas ref={canvasRef} className={cx('time-strip-canvas', rest && 'is-resting')} />
        ) : placeholder ? (
          <div className="time-strip-placeholder">
            <span>{placeholder}</span>
          </div>
        ) : null}
        {linked && waveEnd > 0 && waveEnd < timelineWidth ? (
          <div
            className="time-strip-past-end"
            style={{ left: waveEnd, width: timelineWidth - waveEnd }}
            title="Beyond audio file (silent)"
          />
        ) : null}
        <MarkerLines
          program={program}
          map={map}
          beatPx={beatPx}
          drag={drag}
          bottomRowTaken={placeholder !== ''}
          onMenu={setMenu}
        />
      </div>
      {menu ? (
        <ContextMenu x={menu.x} y={menu.y} items={menu.items} onClose={() => setMenu(null)} />
      ) : null}
    </div>
  );
}

/** In a browser with remote access the empty strip says nothing, because no audio can be added there. */
function placeholderText(
  linked: boolean,
  missing: boolean,
  audioError: string | null,
  dropOver: boolean,
  inDesktopApp: boolean,
): string {
  if (!linked) {
    if (!inDesktopApp) return '';
    return dropOver ? 'drop to link audio' : 'double-click or drop an audio file here';
  }
  if (missing) return 'Audio file missing. Pick it again in the Inspector.';
  if (audioError) return 'Audio file not readable, see the Log. Pick another in the Inspector.';
  return 'Loading audio…';
}
