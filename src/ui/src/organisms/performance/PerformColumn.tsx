import { NameWithSuffix } from '../../atoms/NameWithSuffix';
import { useRef, useState, type DragEvent, type MouseEvent, type PointerEvent } from 'react';
import { PlayModeGlyph } from '../../atoms/PlayModeGlyph';
import { WarningMark } from '../../atoms/WarningMark';
import { TypeSymbol } from '../../atoms/TypeSymbol';
import { useHeldDraft } from '../../state/useHeldDraft';
import { holdsCommandKey } from '../../lib/commandKey';
import { cx } from '../../lib/cx';
import { EDIT_KEYS } from '../../lib/keyCommands';
import { menuWords } from '../../lib/labels';
import { DRAG_THRESHOLD_PX } from '../../lib/dragThreshold';
import { lockStopsDrag } from '../../state/lock';
import { PLAY_MODE_TITLE, PLAY_MODES } from '../../lib/playMode';
import { ContextMenu } from '../../molecules/ContextMenu';
import { InlineEdit } from '../../molecules/InlineEdit';
import { PerformPad } from '../../molecules/PerformPad';
import type { Group, PerformClip, Track } from '../../protocol/wireTypes';
import { movedPerformRows } from '../../show/trackClips';
import { groupSourceType, type SourceType } from '../../show/clipContent';
import { isSceneGroup } from '../../show/groupTypes';
import { draggedSourceType, clipContentFromDrag } from '../../lib/clipContentDrag';
import { commands } from '../../state/commands';
import { useLiveStore } from '../../state/connectedStores';
import { trackPerform } from '../../state/liveStore';
import { accentColorCss } from '../../theme/colorPalette';
import { useUiStore } from '../../state/uiStore';
import { useSelection } from '../../state/useShowViews';
import { ROW_H, TOP_ROW_H } from '../../lib/rowGeometry';
import { windowFollowsFocus, type PagedWindow } from './performGeometry';
import { GroupMenu } from '../group/GroupMenu';
import { PASTE_NEEDS, clipMenuItems } from '../track/clipMenuItems';
import { emptyOnStageTitle, useEmptyOnStage, useNotSetUpWarning } from '../track/useEmptyOnStage';
import { endTrackDrag, startTrackDrag, useTrackHeader } from '../track/useTrackHeader';

/** A pad dragged to another row. Ctrl copies it. */
interface PadDrag {
  from: number;
  to: number;
  copy: boolean;
  startY: number;
  moving: boolean;
}

/** The visible row nearest to `clientY`. */
function rowAt(list: HTMLElement | null, shown: PagedWindow, clientY: number): number {
  let nearest = shown.start;
  let distance = Infinity;
  Array.from(list?.children ?? []).forEach((pad, row) => {
    if (row < shown.start || row >= shown.start + shown.size) return;
    const rect = pad.getBoundingClientRect();
    const away = Math.abs(clientY - (rect.top + rect.bottom) / 2);
    if (away < distance) {
      nearest = row;
      distance = away;
    }
  });
  return nearest;
}

/**
 * The column of a track with its head and pads. The left cell of a pad launches the clip, the rest selects
 * and drags it. An effect of the right type can be dropped on any pad: a clip then plays it instead, an empty
 * pad gets a new clip, and the create row gets a new row with it.
 */
export function PerformColumn({
  track,
  group,
  firstScene,
  nameNumber,
  width,
  rows,
  padWindow,
  createRow,
  selected,
  silenced,
  selectedClipId,
  dragType,
  onPadLaunch,
  onPadRelease,
  onPadSelect,
  onEmptyOpen,
}: {
  track: Track;
  /** Has the name, color, Mute and Solo. */
  group: Group;
  /** Carries the divider on its left edge. */
  firstScene: boolean;
  /** `siblingNumbers` */
  nameNumber: number | undefined;
  width: number;
  /** The same for every column. */
  rows: number;
  /** The same for every column. */
  padWindow: PagedWindow;
  /** Takes an effect for a new row; for Scenes a double-click adds a clip. */
  createRow: boolean;
  selected: boolean;
  silenced: boolean;
  /** Also set for a clip in another column. */
  selectedClipId: string | null;
  /** Null while no effect is dragged. */
  dragType: SourceType | null;
  /** With `flash` (Shift) the clip plays until `onPadRelease`. */
  onPadLaunch: (row: number, flash: boolean) => void;
  onPadRelease: (row: number) => void;
  onPadSelect: (clipId: string) => void;
  /** For a double-click. */
  onEmptyOpen: (row: number) => void;
}) {
  const select = useUiStore((s) => s.select);
  const openField = useUiStore((s) => s.openField);
  const setPadStart = useUiStore((s) => s.setPadWindowStart);
  const listRef = useRef<HTMLDivElement>(null);
  const createRef = useRef<HTMLDivElement>(null);
  const header = useTrackHeader(track, group);
  const emptyOn = useEmptyOnStage(group);
  const warning = useNotSetUpWarning(group);
  const playingRow = useLiveStore((s) => trackPerform(s, track.id)?.row ?? null);
  const coveredRow = useLiveStore((s) => trackPerform(s, track.id)?.coveredRow ?? null);
  const waitingLaunchRow = useLiveStore((s) => {
    const waiting = trackPerform(s, track.id)?.waiting;
    return waiting?.kind === 'launch' ? waiting.row : null;
  });
  const [padMenu, setPadMenu] = useState<{ x: number; y: number; placed: PerformClip } | null>(
    null,
  );
  const [placeMenu, setPlaceMenu] = useState<{ x: number; y: number; row: number } | null>(null);
  const selection = useSelection();
  const selectedRow =
    selection?.kind === 'emptyPad' && selection.trackId === track.id ? selection.row : null;
  const selectRow = (row: number) => select({ kind: 'emptyPad', trackId: track.id, row });
  const renamingId = useUiStore((s) => s.inlineRenameId);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const { draft: drag, held, setDraft: setDrag, hold } = useHeldDraft<PadDrag>();
  const [dropRow, setDropRow] = useState<number | null>(null);
  const sourceType = groupSourceType(group);
  const dragFits = dragType === null ? null : dragType === sourceType;
  // Pads of the same name are told apart by their row.
  const clipNames: Record<string, string> = Object.fromEntries(
    track.performClips.flatMap((placed) => (placed ? [[placed.clip.id, placed.clip.name]] : [])),
  );

  const dragged = drag?.moving
    ? movedPerformRows(
        track.performClips,
        drag.from,
        drag.to,
        drag.copy ? (placed) => ({ ...placed, play: 'loop' }) : null,
      )
    : null;
  const shownClips = dragged ?? track.performClips;
  // During a drag these states move with the clip.
  const clipIdAt = (row: number | null) => (row === null ? null : track.performClips[row]?.clip.id);
  const playingClipId = clipIdAt(playingRow);
  const coveredClipId = clipIdAt(coveredRow);
  const waitingClipId = clipIdAt(waitingLaunchRow);

  const startDrag = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    const from = rowAt(listRef.current, padWindow, e.clientY);
    if (!track.performClips[from]) return;
    setDrag({ from, to: from, copy: holdsCommandKey(e), startY: e.clientY, moving: false });
  };
  const moveDrag = (e: PointerEvent<HTMLDivElement>) => {
    if (!drag || held) return;
    if (!drag.moving) {
      if (Math.abs(e.clientY - drag.startY) < DRAG_THRESHOLD_PX) return;
      // While locked nothing can be moved.
      if (lockStopsDrag()) {
        setDrag(null);
        return;
      }
      e.currentTarget.setPointerCapture(e.pointerId);
    }
    setDrag({
      ...drag,
      to: rowAt(listRef.current, padWindow, e.clientY),
      copy: holdsCommandKey(e),
      moving: true,
    });
  };
  const endDrag = (e: PointerEvent<HTMLDivElement>) => {
    if (held) return;
    if (!drag?.moving || !dragged) {
      setDrag(null);
      return;
    }
    const released = { ...drag, copy: holdsCommandKey(e) };
    commands.movePerformClip(track.id, drag.from, drag.to, holdsCommandKey(e), hold(released));
  };

  const takesDrag = (e: DragEvent) => draggedSourceType(e) === sourceType;
  /** Over the create row it is the row after the last one. */
  const dropRowAt = (clientY: number) => {
    const create = createRef.current?.getBoundingClientRect();
    return createRow && create && clientY >= create.top
      ? rows
      : rowAt(listRef.current, padWindow, clientY);
  };
  const dropHandlers = {
    onDragOver: (e: DragEvent<HTMLDivElement>) => {
      if (!takesDrag(e)) return;
      e.preventDefault();
      e.dataTransfer.dropEffect = 'copy';
      const row = dropRowAt(e.clientY);
      if (row !== dropRow) setDropRow(row);
    },
    onDragLeave: (e: DragEvent<HTMLDivElement>) => {
      if (e.currentTarget.contains(e.relatedTarget as Node)) return;
      setDropRow(null);
    },
    onDrop: (e: DragEvent<HTMLDivElement>) => {
      setDropRow(null);
      if (!takesDrag(e)) return;
      e.preventDefault();
      const content = clipContentFromDrag(e);
      if (!content) return;
      const row = dropRowAt(e.clientY);
      const placed = track.performClips[row];
      if (placed) {
        commands.setClipContent(track.id, placed.clip.id, content);
        onPadSelect(placed.clip.id);
        return;
      }
      const clipId = commands.addPerformClip(track.id, row, content);
      if (clipId) onPadSelect(clipId);
    },
  };

  const openPadMenu = (e: MouseEvent, placed: PerformClip) => {
    e.preventDefault();
    e.stopPropagation();
    onPadSelect(placed.clip.id);
    setPadMenu({ x: e.clientX, y: e.clientY, placed });
  };

  return (
    <div
      className={cx(
        'perform-column',
        firstScene && 'is-first-scene',
        selected && 'is-selected',
        silenced && 'is-silenced',
        emptyOn !== null && 'is-empty',
        header.reorderTarget && 'is-reorder-target',
        dragFits === true && 'takes-drag',
        dragFits === false && 'refuses-drag',
      )}
      style={{
        width,
        ['--track-color' as string]: accentColorCss(group.color),
      }}
      {...header.handlers}
    >
      <div
        className="perform-column-head"
        style={{ height: TOP_ROW_H }}
        onPointerDown={() => select({ kind: 'group', groupId: group.id })}
      >
        <div className="perform-column-slab" aria-hidden />
        <span
          className="perform-column-title"
          title={emptyOn === null ? group.name : emptyOnStageTitle(emptyOn)}
          // An open name field needs the pointer to select text.
          draggable={renamingId !== group.id}
          onDragStart={(e) => startTrackDrag(e, track, group)}
          onDragEnd={endTrackDrag}
        >
          <TypeSymbol type={groupSourceType(group)} />
          {renamingId === group.id ? (
            <InlineEdit
              label={group.name}
              onRename={(name) => commands.renameGroup(group.id, name)}
              onDone={clearInlineRename}
            />
          ) : (
            <NameWithSuffix
              className="perform-column-name shortens"
              name={group.name}
              number={nameNumber}
            />
          )}
          {warning && renamingId !== group.id ? <WarningMark title={warning} /> : null}
        </span>
      </div>

      <div
        className={cx(
          'perform-column-pads',
          drag?.moving && !held && (drag.copy ? 'is-copying' : 'is-dragging'),
        )}
        data-tour={`pads/${track.id}`}
        onPointerDown={startDrag}
        onPointerMove={moveDrag}
        onPointerUp={endDrag}
        onPointerCancel={() => {
          if (!held) setDrag(null);
        }}
        {...dropHandlers}
      >
        <div className="perform-pad-window" style={{ height: padWindow.size * ROW_H }}>
          <div
            ref={listRef}
            className="perform-pad-list"
            style={{ transform: `translateY(${-padWindow.start * ROW_H}px)` }}
            onFocus={windowFollowsFocus(padWindow, setPadStart)}
          >
            {Array.from({ length: rows }, (_, row) => {
              const placed = shownClips[row] ?? null;
              if (!placed) {
                return (
                  <PerformPad
                    key={row}
                    name={null}
                    picked={selectedRow === row}
                    dropTarget={dropRow === row}
                    onPick={() => selectRow(row)}
                    onAdd={() => onEmptyOpen(row)}
                    onContextMenu={(e) => {
                      e.preventDefault();
                      e.stopPropagation();
                      selectRow(row);
                      setPlaceMenu({ x: e.clientX, y: e.clientY, row });
                    }}
                  />
                );
              }
              const { clip, play } = placed;
              const draggedHere = dragged !== null && !held && drag?.to === row;
              // The copy is a new clip, so it neither plays nor waits.
              const original = !(dragged !== null && drag?.to === row && drag.copy);
              const playing = original && clip.id === playingClipId;
              return (
                <PerformPad
                  key={row}
                  name={clipNames[clip.id] ?? ''}
                  play={play}
                  playing={playing || (original && clip.id === coveredClipId)}
                  waiting={original && clip.id === waitingClipId}
                  countIn={<PadCountIn />}
                  picked={selectedClipId === clip.id}
                  dropTarget={dropRow === row}
                  dragged={draggedHere}
                  progress={
                    playing ? <PadProgress trackId={track.id} length={clip.length} /> : null
                  }
                  onLaunch={(flash) => onPadLaunch(row, flash)}
                  onRelease={() => onPadRelease(row)}
                  onPick={() => onPadSelect(clip.id)}
                  onOpen={() => openField('curves')}
                  onContextMenu={(e) => openPadMenu(e, placed)}
                />
              );
            })}
          </div>
        </div>
        <div ref={createRef} className="perform-create-block">
          {createRow ? (
            <div
              className={cx('perform-create-row', dropRow === rows && 'is-drop-target')}
              data-tour="empty"
              onPointerDown={(e) => e.stopPropagation()}
              onDoubleClick={() => onEmptyOpen(rows)}
            />
          ) : null}
        </div>
      </div>
      {padMenu ? (
        <ContextMenu
          x={padMenu.x}
          y={padMenu.y}
          onClose={() => setPadMenu(null)}
          items={[
            ...PLAY_MODES.map((play) => ({
              label: menuWords(play),
              title: PLAY_MODE_TITLE[play],
              icon: <PlayModeGlyph play={play} />,
              checked: padMenu.placed.play === play,
              onSelect: () => commands.setPlayMode(track.id, padMenu.placed.clip.id, play),
            })),
            ...clipMenuItems({
              trackId: track.id,
              groupId: group.id,
              clip: padMenu.placed.clip,
              duplicate: () => commands.duplicatePerformClip(track.id, padMenu.placed.clip.id),
            }).map((item, index) => (index === 0 ? { ...item, startsPart: true } : item)),
          ]}
        />
      ) : null}
      {placeMenu ? (
        <ContextMenu
          x={placeMenu.x}
          y={placeMenu.y}
          onClose={() => setPlaceMenu(null)}
          items={[
            // There is no effect to drop on a Scene pad.
            ...(isSceneGroup(group)
              ? [{ label: 'Add Clip', onSelect: () => onEmptyOpen(placeMenu.row) }]
              : []),
            {
              label: 'Paste',
              shortcut: EDIT_KEYS.paste,
              disabled: !commands.canPasteClip(track.id),
              title: PASTE_NEEDS,
              onSelect: () => commands.pasteClipInRow(track.id, placeMenu.row),
            },
          ]}
        />
      ) : null}
      {header.menuAt ? (
        <GroupMenu
          group={group}
          at={header.menuAt}
          renameId={group.id}
          onClose={header.closeMenu}
        />
      ) : null}
    </div>
  );
}

/** Shows how close a waiting launch is. It follows every frame, but only exists while the launch waits. */
function PadCountIn() {
  const beat = useLiveStore((s) => s.beatInBar - Math.floor(s.beatInBar));
  return (
    <span
      className="perform-pad-count-in"
      // A transform needs no layout.
      style={{ transform: `scaleY(${beat.toFixed(3)})` }}
      aria-hidden
    />
  );
}

/** The only part of the column that follows every frame. */
function PadProgress({ trackId, length }: { trackId: string; length: number }) {
  const beat = useLiveStore((s) => trackPerform(s, trackId)?.clipBeat ?? 0);
  return (
    <span className="perform-pad-progress-track" aria-hidden>
      <span
        className="perform-pad-progress"
        // A transform needs no layout.
        style={{
          transform: `translateX(${((Math.min(1, beat / Math.max(1e-6, length)) - 1) * 100).toFixed(2)}%)`,
        }}
      />
    </span>
  );
}
