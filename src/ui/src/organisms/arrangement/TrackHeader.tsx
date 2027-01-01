import { memo } from 'react';
import { NameWithSuffix } from '../../atoms/NameWithSuffix';
import { DisclosureButton } from '../../molecules/DisclosureButton';
import { DisclosureChevron } from '../../atoms/DisclosureChevron';
import { InlineEdit } from '../../molecules/InlineEdit';
import { accentColorCss } from '../../theme/colorPalette';
import { cx } from '../../lib/cx';
import { ROW_H } from '../../lib/rowGeometry';
import { WarningMark } from '../../atoms/WarningMark';
import { TypeSymbol } from '../../atoms/TypeSymbol';
import { groupSourceType } from '../../show/clipContent';
import { commands } from '../../state/commands';
import { useUiStore } from '../../state/uiStore';
import type { Group, Track } from '../../protocol/wireTypes';
import { GroupMenu } from '../group/GroupMenu';
import { TrackHeightGrip } from './TrackHeightGrip';
import { emptyOnStageTitle, useEmptyOnStage, useNotSetUpWarning } from '../track/useEmptyOnStage';
import { endTrackDrag, startTrackDrag, useTrackHeader } from '../track/useTrackHeader';

/** Whether the track takes the dragged effect; null while nothing is dragged. */
export type TrackDropKind = 'takes' | 'refuses' | null;

/**
 * The head of a track. Dragging it changes the order, a double-click on the name renames the group. A group
 * that is empty on this stage is shown faded. It gets its sibling number and not the list of tracks, so an
 * edit of one track renders only that head.
 */
export const TrackHeader = memo(function TrackHeader({
  track,
  group,
  nameNumber,
  selected,
  unfoldedRows,
  drop,
}: {
  track: Track;
  /** Has the name, color, Mute and Solo of the track. */
  group: Group;
  /** `siblingNumbers` */
  nameNumber: number | undefined;
  selected: boolean;
  /** Null while folded. */
  unfoldedRows: number | null;
  drop: TrackDropKind;
}) {
  const select = useUiStore((s) => s.select);
  const toggleTrackFolded = useUiStore((s) => s.toggleTrackFolded);
  const header = useTrackHeader(track, group);
  const folded = unfoldedRows === null;
  const renaming = useUiStore((s) => s.inlineRenameId === group.id);
  const startInlineRename = useUiStore((s) => s.startInlineRename);
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  const emptyOn = useEmptyOnStage(group);
  const warning = useNotSetUpWarning(group);
  const name = (
    <span
      className="track-name"
      title={emptyOn === null ? group.name : emptyOnStageTitle(emptyOn)}
      onDoubleClick={() => startInlineRename(group.id)}
    >
      <NameWithSuffix name={group.name} number={nameNumber} />
    </span>
  );

  return (
    <div
      className={cx(
        'track-header',
        selected && 'selected',
        !folded && 'is-unfolded',
        emptyOn !== null && 'is-empty',
        drop === 'takes' && 'drop-takes',
        drop === 'refuses' && 'drop-refuses',
        header.reorderTarget && 'reorder-target',
      )}
      style={{
        height: (unfoldedRows ?? 1) * ROW_H,
        ['--track-color' as string]: accentColorCss(group.color),
      }}
      // While the name field is open, the pointer selects text.
      draggable={!renaming}
      onDragStart={(e) => startTrackDrag(e, track, group)}
      onDragEnd={endTrackDrag}
      // Buttons stop their pointer events, so only the head itself selects the track.
      onPointerDown={() => select({ kind: 'group', groupId: group.id })}
      {...header.handlers}
    >
      <div className="track-header-slab" aria-hidden />
      <div className="track-header-line">
        <DisclosureButton
          className="track-fold"
          expanded={!folded}
          label="Fold"
          title={folded ? 'Unfold track' : 'Fold track'}
          onToggle={() => toggleTrackFolded(track.id)}
        >
          <DisclosureChevron open={!folded} />
        </DisclosureButton>
        <TypeSymbol type={groupSourceType(group)} />
        {renaming ? (
          <InlineEdit
            label={group.name}
            onRename={(name) => commands.renameGroup(group.id, name)}
            onDone={clearInlineRename}
            pinnedAcross
          />
        ) : (
          name
        )}
        {warning && !renaming ? <WarningMark title={warning} /> : null}
      </div>
      {unfoldedRows === null ? null : <TrackHeightGrip trackId={track.id} rows={unfoldedRows} />}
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
});
