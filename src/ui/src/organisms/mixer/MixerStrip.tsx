import type { ReactNode } from 'react';
import { NameWithSuffix } from '../../atoms/NameWithSuffix';
import { TypeSymbol } from '../../atoms/TypeSymbol';
import { KEY_COMMANDS } from '../../lib/keyCommands';
import { ChannelFader } from '../../molecules/ChannelFader';
import { ChannelPad } from '../../molecules/ChannelPad';
import { MixerPlace } from '../../molecules/MixerPlace';
import { PerformStopButton } from '../../molecules/PerformStopButton';
import type { Group, Track } from '../../protocol/wireTypes';
import { cx } from '../../lib/cx';
import { levelText } from '../../lib/mixerKnobs';
import { groupSourceType, type SourceType } from '../../show/clipContent';
import { type EffectGroup, isEffectGroup } from '../../show/groupTypes';
import { commands } from '../../state/commands';
import { useEngineStore, useLiveStore, useShownMixerValue } from '../../state/connectedStores';
import { trackPerform } from '../../state/liveStore';
import { allGroups } from '../../show/showLookup';
import { turnedMixerValues } from '../../show/liveControls';
import { useUiStore } from '../../state/uiStore';
import { accentColorCss } from '../../theme/colorPalette';
import type { ProgramView } from '../performance/performGeometry';
import { GroupMenu } from '../group/GroupMenu';
import { endTrackDrag, startTrackDrag, useTrackHeader } from '../track/useTrackHeader';
import { MixerControl } from './MixerControl';
import { LevelKnob, MixerKnobControls, TRACK_CONTROL_TITLE } from './MixerKnobParts';

/**
 * The mixer strip of a track. The values belong to the group, so they are the same in every program. With Alt
 * a control acts on every track (`MixerControl`). A Scene track has no Blend, speed or scale, because a scene
 * is never blended. The strip is also a track head: it can be dragged, takes other tracks and shows whether a
 * dragged effect fits.
 */
export function MixerStrip({
  track,
  group,
  selected,
  firstScene,
  nameNumber,
  view,
  width,
  full,
  dragType,
}: {
  track: Track;
  /** Has the name, color, Mute, Solo and knobs. */
  group: Group;
  selected: boolean;
  /** Carries the divider on its left edge. */
  firstScene: boolean;
  nameNumber: number | undefined;
  view: ProgramView;
  width: number;
  full: boolean;
  /** Null while no effect is dragged. */
  dragType: SourceType | null;
}) {
  const select = useUiStore((s) => s.select);
  const header = useTrackHeader(track, group);
  const color = accentColorCss(group.color);
  const effectGroup = isEffectGroup(group) ? group : null;
  const dragFits = dragType === null ? null : dragType === groupSourceType(group);
  const keys = (
    <>
      <GroupSwitch group={group} switchName="muted" label="Mute" />
      <GroupSwitch group={group} switchName="soloed" label="Solo" />
      <GroupBlind groupId={group.id} />
    </>
  );
  const knobs = effectGroup ? (
    <MixerKnobControls
      groupId={group.id}
      stored={effectGroup.content.mix}
      accent={color}
      owner={group.name}
      full={full}
    />
  ) : null;
  return (
    <div
      className={cx(
        'mixer-strip',
        selected && 'is-selected',
        firstScene && 'is-first-scene',
        header.reorderTarget && 'is-reorder-target',
        dragFits === true && 'takes-drag',
        dragFits === false && 'refuses-drag',
      )}
      style={{ width, ['--track-color' as string]: color }}
      aria-label={`Mixer of ${group.name}`}
      {...header.handlers}
    >
      <div
        className="mixer-head"
        draggable
        onDragStart={(e) => startTrackDrag(e, track, group)}
        onDragEnd={endTrackDrag}
        onPointerDown={() => select({ kind: 'group', groupId: group.id })}
      >
        <span className="mixer-head-slab" aria-hidden />
        {view === 'perform' ? (
          <TrackStopKey trackId={track.id} name={group.name} />
        ) : (
          <>
            <TypeSymbol type={groupSourceType(group)} />
            <NameWithSuffix
              className="mixer-head-name shortens"
              name={group.name}
              number={nameNumber}
            />
          </>
        )}
      </div>
      {full ? (
        <>
          {knobs}
          {effectGroup ? (
            <GroupBlend group={effectGroup} color={color} full keys={keys} />
          ) : (
            <MixerPlace fader keys={keys} />
          )}
        </>
      ) : (
        <div className="mixer-compact">
          {knobs}
          {effectGroup ? (
            <GroupBlend group={effectGroup} color={color} full={false} keys={keys} />
          ) : (
            <MixerPlace compact fader keys={keys} />
          )}
        </div>
      )}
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

/** Mute or Solo. With Alt every track gets the new state, as one undo step. */
function GroupSwitch({
  group,
  switchName,
  label,
}: {
  group: Group;
  switchName: 'muted' | 'soloed';
  label: 'Mute' | 'Solo';
}) {
  const on = group[switchName];
  const anyOn = useEngineStore((s) => allGroups(s.show).some((item) => item[switchName]));
  const toggle = () =>
    switchName === 'muted'
      ? commands.toggleGroupMute(group.id)
      : commands.toggleGroupSolo(group.id);
  return (
    <MixerControl
      reset={{ onSelect: toggle, disabled: !on }}
      resetAll={{
        onSelect: () => commands.setOnEveryGroup(switchName, false),
        disabled: !anyOn,
      }}
    >
      {(altHeld) => (
        <ChannelPad
          pressed={on}
          label={label}
          title={`${label} ${on ? 'on' : 'off'}. Hold Alt to switch all tracks.`}
          shortcut={switchName === 'muted' ? KEY_COMMANDS.muteTrack : KEY_COMMANDS.soloTrack}
          onToggle={() => {
            if (altHeld()) commands.setOnEveryGroup(switchName, !on);
            else toggle();
          }}
        >
          {label === 'Mute' ? 'M' : 'S'}
        </ChannelPad>
      )}
    </MixerControl>
  );
}

/**
 * Blind: the group plays only in the preview on the stage and not on the output. With Alt every track gets
 * the new state.
 */
function GroupBlind({ groupId }: { groupId: string }) {
  const on = useLiveStore((s) => s.blindGroupIds.includes(groupId));
  const anyOn = useLiveStore((s) => s.blindGroupIds.length > 0);
  const show = useEngineStore((s) => s.show);
  const allGroupIds = () => allGroups(show).map((group) => group.id);
  return (
    <MixerControl
      reset={{ onSelect: () => commands.setBlind([groupId], false), disabled: !on }}
      resetAll={{ onSelect: () => commands.setBlind(allGroupIds(), false), disabled: !anyOn }}
    >
      {(altHeld) => (
        <ChannelPad
          pressed={on}
          label="Blind"
          title={`Blind ${on ? 'on' : 'off'}. Shows the track on the stage without changing the output. Hold Alt to switch all tracks.`}
          onToggle={() => commands.setBlind(altHeld() ? allGroupIds() : [groupId], !on)}
        >
          B
        </ChannelPad>
      )}
    </MixerControl>
  );
}

/** A long fader, or a knob in the compact mixer. With Alt it sets every track. */
function GroupBlend({
  group,
  color,
  full,
  keys,
}: {
  group: EffectGroup;
  color: string;
  full: boolean;
  keys: ReactNode;
}) {
  const blend = useShownMixerValue({ knob: 'blend', groupId: group.id }, group.content.mix.blend);
  const anyTurned = useEngineStore(
    (s) => turnedMixerValues(allGroups(s.show), s.mixerDrafts, 'blend').length > 0,
  );
  const legend = { name: 'blend', value: levelText(blend), neutral: blend === 1 };
  const reset = (all: boolean) => {
    if (all) {
      commands.resetOnEveryTrack('blend');
      return;
    }
    commands.setBlend(group.id, 1);
    commands.endGesture();
  };
  const control = (
    <MixerControl
      title={TRACK_CONTROL_TITLE}
      gesture="double-click"
      reset={{ onSelect: () => reset(false), disabled: blend === 1 }}
      resetAll={{ onSelect: () => reset(true), disabled: !anyTurned }}
    >
      {(altHeld) => {
        const props = {
          value: blend,
          ariaLabel: `Blend of ${group.name}`,
          onChange: (share: number) => {
            if (altHeld()) commands.setOnEveryTrack('blend', share);
            else commands.setBlend(group.id, share);
          },
          onChangeEnd: commands.endGesture,
          onReset: () => reset(altHeld()),
        };
        return full ? (
          <ChannelFader {...props} color={color} />
        ) : (
          <MixerPlace compact fader legend={legend} keys={keys}>
            <LevelKnob {...props} accent={color} />
          </MixerPlace>
        );
      }}
    </MixerControl>
  );
  if (!full) return control;
  return (
    <MixerPlace fader legend={legend} keys={keys}>
      {control}
    </MixerPlace>
  );
}

function TrackStopKey({ trackId, name }: { trackId: string; name: string }) {
  const busy = useLiveStore((s) => {
    const perform = trackPerform(s, trackId);
    return (perform?.row ?? null) !== null || perform?.waiting?.kind === 'launch';
  });
  const waiting = useLiveStore((s) => trackPerform(s, trackId)?.waiting?.kind === 'stop');
  return (
    <PerformStopButton
      word="stop"
      title={`Stop ${name}`}
      waiting={waiting}
      disabled={!busy}
      onStop={() => commands.stopPerform(trackId)}
    />
  );
}
