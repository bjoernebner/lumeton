import type { MouseEvent, PointerEvent } from 'react';
import { ClipFace } from '../../molecules/ClipFace';
import type { ArrangedClip, Group } from '../../protocol/wireTypes';
import { FADE_GRIP_PX } from '../../lib/clipFade';
import { cx } from '../../lib/cx';
import { CLIP_H } from '../../lib/rowGeometry';
import { isSceneGroup } from '../../show/groupTypes';
import type { TempoMap } from '../../show/tempoMap';
import { useUiStore } from '../../state/uiStore';
import { accentColorCss } from '../../theme/colorPalette';
import { ClipBlockCurve, ClipBlockLaneKey } from './ClipBlockCurve';
import { CLIP_TOP } from './layout';
import type { ClipDragPart } from './useClipDrag';

/** On narrower blocks the fade grips would cover the grips at the edges. */
const FADE_GRIPS_MIN_PX = 24;

export interface ClipLaneLook {
  trackId: string;
  group: Group;
  beatPx: number;
  map: TempoMap;
  /** An unfolded track shows the curve below the name. */
  blockHeight: number;
  unfolded: boolean;
  /** Muted, not on Solo while others are, or with the blend at 0. */
  silent: boolean;
  /** A perform clip plays on the track instead. */
  overridden: boolean;
}

/** In the block, and at the place of a copy during a Ctrl drag. */
function ClipBar({
  look,
  placed,
  withLaneKey = false,
}: {
  look: ClipLaneLook;
  placed: ArrangedClip;
  withLaneKey?: boolean;
}) {
  const { clip } = placed;
  return (
    <ClipFace
      clip={clip}
      name={clip.name}
      color={accentColorCss(look.group.color)}
      beatPx={look.beatPx}
      height={CLIP_H}
      silent={look.silent}
      overridden={look.overridden}
      trail={
        withLaneKey ? (
          <ClipBlockLaneKey trackId={look.trackId} clip={clip} group={look.group} />
        ) : undefined
      }
    />
  );
}

/** Where the copy will land. */
export function ClipCopy({ look, placed }: { look: ClipLaneLook; placed: ArrangedClip }) {
  return (
    <div
      className="clip-block is-copy"
      style={{
        left: placed.start * look.beatPx,
        top: CLIP_TOP,
        width: placed.clip.length * look.beatPx,
        height: CLIP_H,
      }}
    >
      <ClipBar look={look} placed={placed} />
    </div>
  );
}

/**
 * A clip on the timeline. Drag the body to move it, the edges to trim it and the grips at the top corners for
 * the fades. A double-click opens its curves.
 */
export function ClipBlock({
  look,
  placed,
  selected,
  isDropTarget,
  onPress,
  dragHandlers,
  onMenu,
}: {
  look: ClipLaneLook;
  /** The stored clip, or its state during a drag. */
  placed: ArrangedClip;
  selected: boolean;
  /** A dragged effect would replace the content. */
  isDropTarget: boolean;
  onPress: (e: PointerEvent<HTMLElement>, part: ClipDragPart) => void;
  dragHandlers: Record<
    'onPointerMove' | 'onPointerUp' | 'onPointerCancel',
    (e: PointerEvent<HTMLElement>) => void
  >;
  onMenu: (at: { x: number; y: number }) => void;
}) {
  const openField = useUiStore((s) => s.openField);
  const { trackId, group, beatPx, map, blockHeight, unfolded, overridden } = look;
  const { clip } = placed;
  const width = clip.length * beatPx;
  /** The grips only drag; a double-click works on the rest of the block. */
  const grip = (part: ClipDragPart) => ({
    onDoubleClick: (e: MouseEvent) => e.stopPropagation(),
    onPointerDown: (e: PointerEvent<HTMLElement>) => onPress(e, part),
  });
  return (
    <div
      data-clip-id={clip.id}
      className={cx('clip-block', selected && 'selected', isDropTarget && 'is-drop-target')}
      style={{ left: placed.start * beatPx, top: CLIP_TOP, width, height: blockHeight }}
      title={clip.name}
      onPointerDown={(e) => onPress(e, 'body')}
      onClick={(e) => e.stopPropagation()}
      onDoubleClick={(e) => {
        e.stopPropagation();
        openField('curves');
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        onMenu({ x: e.clientX, y: e.clientY });
      }}
      {...dragHandlers}
    >
      <div className="clip-block-face" style={{ height: CLIP_H }}>
        <ClipBar look={look} placed={placed} withLaneKey={unfolded} />
      </div>
      {unfolded && (
        <ClipBlockCurve
          trackId={trackId}
          clip={clip}
          group={group}
          start={placed.start}
          beatPx={beatPx}
          map={map}
          top={CLIP_H}
          height={blockHeight - CLIP_H}
          overridden={overridden}
          selected={selected}
        />
      )}
      <div className="clip-block-edge start" {...grip('start')} />
      <div className="clip-block-edge end" {...grip('end')} />
      {width >= FADE_GRIPS_MIN_PX && !isSceneGroup(group) && (
        <>
          <div
            className="clip-fade-grip in"
            style={{ left: clip.fadeIn * beatPx }}
            title="Fade in"
            {...grip('fadeIn')}
          />
          <div
            className="clip-fade-grip out"
            style={{ left: width - clip.fadeOut * beatPx - FADE_GRIP_PX }}
            title="Fade out"
            {...grip('fadeOut')}
          />
        </>
      )}
    </div>
  );
}
