import { byGroupType, isSceneGroup } from '../../show/groupTypes';
import { PlayModeGlyph } from '../../atoms/PlayModeGlyph';
import { SegmentedControl } from '../../atoms/SegmentedControl';
import { SettingRow } from '../../atoms/SettingRow';
import { SettingText } from '../../atoms/SettingText';
import { TypeSymbol } from '../../atoms/TypeSymbol';
import { blendModeLabel } from '../../lib/blendModeLabel';
import {
  axisOf,
  axisOptions,
  axisTitle,
  directionOf,
  directionOptions,
  modeNumbers,
} from '../../lib/modeAxes';
import { PLAY_MODE_TITLE, PLAY_MODES } from '../../lib/playMode';
import { byType, siblingNumbers } from '../../lib/siblingNames';
import { ModeAxisRow } from '../../molecules/ModeAxisRow';
import { NameLink } from '../../molecules/NameLink';
import { SelectInput } from '../../molecules/SelectInput';
import { SettingSection } from '../../molecules/SettingSection';
import type {
  BlendMode,
  Clip,
  Group,
  HoldsKind,
  Mode,
  PlayMode,
  Track,
} from '../../protocol/wireTypes';
import { clipEffectId, clipEffectName, clipMode, groupSourceType } from '../../show/clipContent';
import { commands } from '../../state/commands';
import { useEngineStore } from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { useActiveTempoMap, useAllGroups } from '../../state/useShowViews';
import { segmentAtBeat, segmentBarBeats } from '../../show/tempoMap';
import { accentColorCss } from '../../theme/colorPalette';
import { ClipParameterRows } from './ClipParameterRows';
import { ClipFades } from './ClipFades';
import { ClipLength } from './ClipLength';
import { ClipStart } from './ClipStart';

/**
 * The settings of a clip, then its parameters. A Scene clip has no fades, mode or blend, and a Generic clip
 * always uses Override.
 */
export function ClipInspectorBody({
  track,
  group,
  clip,
}: {
  track: Track;
  group: Group;
  clip: Clip;
}) {
  const map = useActiveTempoMap();
  const pad = track.performClips.find((placed) => placed?.clip.id === clip.id);
  const arranged = track.arrangementClips.find((placed) => placed.clip.id === clip.id);
  // A pad has no place in the program, so it uses the first meter.
  const barBeats = segmentBarBeats(segmentAtBeat(map, arranged?.start ?? 0));
  const mode = clipMode(clip);
  const put = (edited: Clip) => commands.putClip(track.id, edited);
  return (
    <div
      className="setting-form"
      style={{ ['--track-color' as string]: accentColorCss(group.color) }}
    >
      <SettingSection className="clip-settings">
        <PlaysRow clip={clip} />
        <OnGroupRow group={group} />
        {arranged ? (
          <SettingRow
            label="start"
            value={
              <ClipStart
                placed={arranged}
                map={map}
                onChange={(moved) => commands.placeClip(track.id, moved)}
              />
            }
          />
        ) : null}
        {pad ? (
          <SettingRow label="play">
            <SelectInput
              ariaLabel={`How ${clip.name} plays on`}
              value={pad.play}
              options={PLAY_MODES.map((item) => ({
                value: item,
                label: item,
                title: PLAY_MODE_TITLE[item],
                icon: <PlayModeGlyph play={item} />,
              }))}
              onChange={(item) => commands.setPlayMode(track.id, clip.id, item as PlayMode)}
            />
          </SettingRow>
        ) : null}
        <SettingRow
          label="length"
          value={<ClipLength clip={clip} barBeats={barBeats} onChange={put} />}
        />
        {isSceneGroup(group) ? null : (
          <SettingRow label="fades">
            <ClipFades clip={clip} barBeats={barBeats} onChange={put} />
          </SettingRow>
        )}
        {isSceneGroup(group) || group.content.type === 'generic' ? null : (
          <BlendModeRow trackId={track.id} group={group} clip={clip} />
        )}
        {/* A point has no axes. */}
        {mode && modeNumbers(mode).length > 0 ? (
          <AxisRows trackId={track.id} clipId={clip.id} mode={mode} holds={group.holds.kind} />
        ) : null}
      </SettingSection>
      <ClipParameterRows trackId={track.id} clip={clip} group={group} />
    </div>
  );
}

/** Opens the graph of the effect. */
function PlaysRow({ clip }: { clip: Clip }) {
  const effects = useEngineStore((s) => s.show.effects);
  const openEffect = useUiStore((s) => s.openEffect);
  const effectId = clipEffectId(clip);
  const effect = effects.find((item) => item.id === effectId);
  if (!effect) {
    return (
      <SettingRow label="plays">
        <SettingText>{clipEffectName(clip, effects)}</SettingText>
      </SettingRow>
    );
  }
  return (
    <SettingRow label="plays">
      <TypeSymbol type={effect.type} />
      <NameLink
        name={effect.name}
        number={siblingNumbers(effects, byType).get(effect.id)}
        title={`Open ${effect.name} in effect`}
        onOpen={() => openEffect(effect.id)}
      />
    </SettingRow>
  );
}

/** Opens the group in `assign`. */
function OnGroupRow({ group }: { group: Group }) {
  const groups = useAllGroups();
  const openGroup = useUiStore((s) => s.openGroup);
  return (
    <SettingRow label="on">
      <TypeSymbol type={group.content.type} />
      <NameLink
        name={group.name}
        number={siblingNumbers(groups, byGroupType).get(group.id)}
        title={`Open ${group.name} in assign`}
        onOpen={() => openGroup(group.id)}
      />
    </SettingRow>
  );
}

/** Only the modes for this type of group. */
function BlendModeRow({ trackId, group, clip }: { trackId: string; group: Group; clip: Clip }) {
  const rules = useEngineStore((s) => s.catalog.blendModes);
  return (
    <SettingRow label="mode">
      <SelectInput
        ariaLabel={`Blend mode of ${clip.name}`}
        value={clip.blendMode}
        options={rules[groupSourceType(group)].map((item) => ({
          value: item,
          label: blendModeLabel(item),
        }))}
        onChange={(item) => commands.setClipBlendMode(trackId, clip.id, item as BlendMode)}
      />
    </SettingRow>
  );
}

/** A row per axis. For an area `aspect` decides whether both share one scale. */
function AxisRows({
  trackId,
  clipId,
  mode,
  holds,
}: {
  trackId: string;
  clipId: string;
  mode: Mode;
  /** Decides which axes can be chosen. */
  holds: HoldsKind;
}) {
  const catalog = useEngineStore((s) => s.catalog);
  const axes = axisOptions(catalog, holds);
  const directions = directionOptions(catalog);
  const rows = modeNumbers(mode).map(([number, modeAxis]) => (
    <ModeAxisRow
      key={number}
      number={number}
      value={modeAxis}
      axes={axes}
      directions={directions}
      title={axisTitle(catalog, number, modeAxis)}
      onChange={(axisValue, directionValue) => {
        const axis = axisOf(catalog, axisValue);
        const direction = directionOf(catalog, directionValue);
        if (axis && direction) {
          commands.setClipModeAxis(trackId, clipId, number, { axis, direction });
        }
      }}
    />
  ));
  if (mode.form !== 'area') return rows;
  return (
    <>
      {rows}
      <SettingRow label="aspect" title={ASPECT_TITLE}>
        <SegmentedControl
          options={ASPECT_OPTIONS}
          selected={mode.linked ? 'keep' : 'stretch'}
          ariaLabel="Aspect of x and y"
          onSelect={(aspect) => commands.setClipModeLinked(trackId, clipId, aspect === 'keep')}
        />
      </SettingRow>
    </>
  );
}

const ASPECT_OPTIONS = [
  { value: 'keep', label: 'keep' },
  { value: 'stretch', label: 'stretch' },
];

const ASPECT_TITLE =
  'Keep: x and y share one scale. The longer side runs 0 to 1, the shorter one as fast and centered, so rings stay round. Stretch: x and y each run 0 to 1 over their own side.';
