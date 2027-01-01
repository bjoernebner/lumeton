import { memo, useState } from 'react';
import { BeatGrid } from '../../atoms/BeatGrid';
import { Tooltip } from '../../atoms/Tooltip';
import { fadeReadout } from '../../lib/clipFade';
import { cx } from '../../lib/cx';
import { CLIP_GAP, ROW_H } from '../../lib/rowGeometry';
import { ContextMenu } from '../../molecules/ContextMenu';
import type { ArrangedClip, Clip, Group } from '../../protocol/wireTypes';
import { isSceneGroup } from '../../show/groupTypes';
import { barAt, type TempoMap } from '../../show/tempoMap';
import { commands } from '../../state/commands';
import { useLiveStore } from '../../state/connectedStores';
import { trackOverridden } from '../../state/liveStore';
import { useUiStore } from '../../state/uiStore';
import { accentColorCss } from '../../theme/colorPalette';
import { PASTE_NEEDS, clipMenuItems } from '../track/clipMenuItems';
import { useSelectNothingOnEmpty } from '../track/useSelectNothingOnEmpty';
import { ClipBlock, ClipCopy, type ClipLaneLook } from './ClipBlock';
import { useContentDrop } from './contentDrop';
import { DropGhost } from './DropGhost';
import { beatAtPointer } from './pointerBeat';
import { TrackHeightGrip } from './TrackHeightGrip';
import { useClipDrag } from './useClipDrag';

/** The lane itself or its grid. */
const isEmptyGround = (target: EventTarget, lane: HTMLElement) =>
  target === lane ||
  (target instanceof Element && target.closest('.beat-grid')?.parentElement === lane);

/**
 * The row of a track on the timeline. A click on an empty stretch clears the selection, a right-click there
 * can paste a clip. Clips come from dragged effects or copies; only a Scene track also adds one on a
 * double-click. Memoized, so scrolling and edits of other tracks do not render it.
 */
export const ClipLane = memo(function ClipLane({
  trackId,
  clips,
  group,
  unfoldedRows,
  silent,
  width,
  beatPx,
  map,
  selectedClipId,
}: {
  trackId: string;
  clips: readonly ArrangedClip[];
  group: Group;
  /** Null while folded. */
  unfoldedRows: number | null;
  silent: boolean;
  width: number;
  beatPx: number;
  map: TempoMap;
  selectedClipId: string | null;
}) {
  const rowH = (unfoldedRows ?? 1) * ROW_H;
  const overridden = useLiveStore((s) => trackOverridden(s, trackId));
  const look: ClipLaneLook = {
    trackId,
    group,
    beatPx,
    map,
    blockHeight: rowH - CLIP_GAP,
    unfolded: unfoldedRows !== null,
    silent,
    overridden,
  };
  const [menu, setMenu] = useState<{ x: number; y: number; clip: Clip } | null>(null);
  const [groundMenu, setGroundMenu] = useState<{ x: number; y: number; beat: number } | null>(null);
  const select = useUiStore((s) => s.select);
  const selectClip = (clipId: string) => select({ kind: 'clip', trackId, clipId });
  const { drag, begin, handlers: dragHandlers } = useClipDrag({ trackId, beatPx, map, selectClip });
  const drop = useContentDrop({ trackId, group, clips, beatPx, map, selectClip });
  const emptyClick = useSelectNothingOnEmpty(isEmptyGround);
  const addSceneClip = (beat: number) => {
    const clipId = commands.addSceneClip(trackId, beat);
    if (clipId) selectClip(clipId);
  };

  return (
    <div
      className={cx('clip-lane', drag?.copies && 'is-copying')}
      style={{ width, height: rowH, ['--track-color' as string]: accentColorCss(group.color) }}
      {...drop.handlers}
      {...emptyClick}
      onDoubleClick={(e) => {
        if (!isSceneGroup(group) || !isEmptyGround(e.target, e.currentTarget)) return;
        addSceneClip(beatAtPointer(e, beatPx));
      }}
      onContextMenu={(e) => {
        if (!isEmptyGround(e.target, e.currentTarget)) return;
        e.preventDefault();
        select({ kind: 'group', groupId: group.id });
        setGroundMenu({ x: e.clientX, y: e.clientY, beat: beatAtPointer(e, beatPx) });
      }}
    >
      <BeatGrid width={width} beatPx={beatPx} map={map} />
      {clips.map((stored) => {
        const { clip } = stored;
        const isDragged = drag?.stored.clip.id === clip.id && !drag.copies;
        return (
          <ClipBlock
            key={clip.id}
            look={look}
            placed={isDragged ? drag.draft : stored}
            selected={clip.id === selectedClipId}
            isDropTarget={drop.spot?.kind === 'clip' && drop.spot.clipId === clip.id}
            onPress={(e, part) => begin(e, stored, part)}
            dragHandlers={dragHandlers}
            onMenu={(at) => {
              selectClip(clip.id);
              setMenu({ ...at, clip });
            }}
          />
        );
      })}
      {unfoldedRows === null ? null : <TrackHeightGrip trackId={trackId} rows={unfoldedRows} />}
      {drop.spot?.kind === 'gap' && (
        <DropGhost stretch={drop.spot} beatPx={beatPx} height={look.blockHeight} />
      )}
      {drag?.copies && <ClipCopy look={look} placed={drag.draft} />}
      {drag?.fade && (
        <Tooltip anchor={drag.fade.readoutAt} text={fadeReadout(drag.draft.clip, drag.fade.side)} />
      )}
      {menu && (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          onClose={() => setMenu(null)}
          items={clipMenuItems({
            trackId,
            groupId: group.id,
            clip: menu.clip,
            duplicate: () => commands.duplicateClip(trackId, menu.clip.id),
          })}
        />
      )}
      {groundMenu && (
        <ContextMenu
          x={groundMenu.x}
          y={groundMenu.y}
          onClose={() => setGroundMenu(null)}
          items={[
            ...(isSceneGroup(group)
              ? [{ label: 'Add Clip', onSelect: () => addSceneClip(groundMenu.beat) }]
              : []),
            {
              label: 'Paste',
              disabled: !commands.canPasteClip(trackId),
              title: PASTE_NEEDS,
              onSelect: () => commands.pasteClipAt(trackId, barAt(map, groundMenu.beat).start),
            },
          ]}
        />
      )}
    </div>
  );
});
