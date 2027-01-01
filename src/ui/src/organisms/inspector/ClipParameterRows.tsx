import { isSceneGroup } from '../../show/groupTypes';
import { Button } from '../../atoms/Button';
import { CurveGlyph } from '../../atoms/CurveGlyph';
import { NameWithSuffix } from '../../atoms/NameWithSuffix';
import { PercentSlider } from '../../atoms/PercentSlider';
import { SettingRow } from '../../atoms/SettingRow';
import {
  controlScalarRange,
  turnedWholeNumber,
  type ControlScalarRange,
} from '../../lib/controlScalars';
import { scaleShare, valueOfScaleShare } from '../../lib/curveScale';
import { fullHueCss, hueGradientCss, saturationCss, saturationGradientCss } from '../../lib/hsCss';
import {
  noteValueChoiceId,
  noteValueFromChoiceId,
  noteValueSelectOptions,
} from '../../lib/noteValueChoices';
import {
  isSignedReading,
  readOfShare,
  readingEnds,
  readingUnit,
  shareOfRead,
  signedFigure,
} from '../../lib/readUnits';
import { clamp01 } from '../../lib/clamp';
import { temperatureGradientCss } from '../../lib/temperatureCss';
import { temperatureShortText, typedTemperature } from '../../lib/temperatureText';
import { inspectorNameId } from '../../lib/inspectorNameId';
import { NameField } from '../../molecules/NameField';
import { NumberField } from '../../molecules/NumberField';
import { ResetMenu } from '../../molecules/ResetMenu';
import { SelectInput } from '../../molecules/SelectInput';
import { SettingSection } from '../../molecules/SettingSection';
import type {
  Catalog,
  Clip,
  ParameterSample,
  ParameterSetting,
  Group,
  NoteValue,
  PinValue,
} from '../../protocol/wireTypes';
import {
  CLIP_BLEND,
  clipParameterDefinitions,
  clipParameters,
  groupScenes,
  clipParameterRef,
  type ClipParameterDefinition,
} from '../../show/clipContent';
import { clipParameterLanes, laneTitle, type ClipCurveLane } from '../../show/clipCurves';
import {
  shownParameterValue,
  shownNoteValue,
  shownSceneId,
  type ControlDrafts,
} from '../../show/liveControls';
import { commands } from '../../state/commands';
import {
  useEngineStore,
  useTrackControlDrafts,
  useTrackLiveControls,
} from '../../state/connectedStores';
import { useUiStore } from '../../state/uiStore';
import { openSceneOfGroup } from '../group/openSceneInAssign';

/** The control for the fixed value of a row. */
type RowForm =
  /** For a level or a motion. */
  | 'slider'
  /** Shows every hue. */
  | 'hue'
  /** On a log scale. */
  | 'milliseconds'
  /** From white to the hue of the color. */
  | 'saturation'
  /** From warm to cold white. */
  | 'temperature'
  /** Only a number field, for a step. */
  | 'counter'
  | 'noteValue'
  | 'scene';

interface ParameterRow {
  lane: ClipCurveLane;
  form: RowForm;
  parameterId: string;
  /** For a saturation: the parameter with the hue. */
  hueId?: string;
  /** From the engine's catalog. */
  range: ControlScalarRange;
  /** For milliseconds, whose step depends on the value. */
  turn?: (start: number, steps: number) => number;
  /** The value of `Reset`; a scene has none. */
  standard?: PinValue;
}

/** In the order of the parameters. */
function parameterRows(
  clip: Clip,
  lanes: readonly ClipCurveLane[],
  definitions: readonly ClipParameterDefinition[],
  catalog: Catalog,
): ParameterRow[] {
  const parameters = clipParameters(clip);
  return lanes.flatMap((lane): ParameterRow[] => {
    const parameterId = lane.id;
    const parameter = parameters[parameterId];
    const definition = definitions.find((item) => item.id === parameterId);
    if (!parameter || !definition) return [];
    const base = {
      lane,
      parameterId,
      ...(definition.standard ? { standard: definition.standard } : {}),
    };
    switch (parameter.kind) {
      case 'scene':
        return [{ ...base, form: 'scene', range: lane.range }];
      case 'noteValue':
        return [{ ...base, form: 'noteValue', range: lane.range }];
      case 'milliseconds': {
        const range = controlScalarRange(catalog, 'milliseconds');
        const turn = (start: number, steps: number) =>
          turnedWholeNumber('milliseconds', range, start, steps);
        return [{ ...base, form: 'milliseconds', range, turn }];
      }
      case 'step':
        return [{ ...base, form: 'counter', range: controlScalarRange(catalog, parameter.kind) }];
      case 'percent': {
        const range = controlScalarRange(catalog, 'percent');
        const { hueId } = definition;
        if (lane.reading === 'hue' || lane.reading === 'temperature')
          return [{ ...base, form: lane.reading, range }];
        return hueId === undefined
          ? [{ ...base, form: 'slider', range }]
          : [{ ...base, form: 'saturation', range, hueId }];
      }
    }
  });
}

const isWhole = ({ form }: ParameterRow) => form === 'counter' || form === 'milliseconds';

/** Undefined for a temperature, which reads in words. */
function unitOf(row: ParameterRow): string | undefined {
  if (row.form === 'temperature') return undefined;
  const { reading } = row.lane;
  return reading ? readingUnit(reading) : (row.range.unit ?? undefined);
}

/**
 * The parameters of a clip, `blend` first. The key at the end of a row switches between a fixed value and a
 * curve; a value on a curve cannot be changed here and has no `Reset`.
 */
export function ClipParameterRows({
  trackId,
  clip,
  group,
}: {
  trackId: string;
  clip: Clip;
  group: Group;
}) {
  const catalog = useEngineStore((s) => s.catalog);
  const effects = useEngineStore((s) => s.show.effects);
  const live = useTrackLiveControls(trackId);
  const drafts = useTrackControlDrafts(trackId);
  const definitions = clipParameterDefinitions(clip, effects, group);
  const lanes = clipParameterLanes(clip, definitions, groupScenes(group), catalog);
  const rows = parameterRows(clip, lanes, definitions, catalog);
  return (
    <SettingSection head={isSceneGroup(group) ? undefined : 'parameters'}>
      {rows.map((row) => (
        <ParameterRowView
          key={row.lane.id}
          trackId={trackId}
          groupId={group.id}
          clip={clip}
          row={row}
          live={live}
          drafts={drafts}
        />
      ))}
    </SettingSection>
  );
}

function ParameterRowView(setter: SetterProps) {
  const { trackId, clip, row } = setter;
  const { lane } = row;
  const chooseLane = useUiStore((s) => s.chooseLane);
  const openField = useUiStore((s) => s.openField);
  const onCurve = lane.active;
  const title = laneTitle(lane);
  const cells = {
    label: <NameWithSuffix className="shortens" name={lane.name} number={lane.number} />,
    title: lane.id === CLIP_BLEND ? BLEND_TITLE : title,
    fieldKey: (
      <Button
        look="field"
        className="clip-parameter-curve-key"
        pressed={onCurve}
        title={onCurve ? `Give ${title} a fixed value` : `Let ${title} follow a curve in this clip`}
        label={`${title} follows a curve`}
        onClick={() => {
          // Also shows the curve in the field.
          chooseLane(clip.id, lane.id);
          openField('curves');
          commands.toggleLaneCurve(trackId, clip.id, lane.id);
        }}
      >
        <CurveGlyph />
      </Button>
    ),
  };
  if (row.form === 'scene') {
    return (
      <SettingRow {...cells}>
        <SceneSetter {...setter} />
      </SettingRow>
    );
  }
  const reset = onCurve ? null : rowReset(trackId, clip, row);
  const slider = row.form !== 'counter' && row.form !== 'noteValue';
  const content =
    row.form === 'noteValue' ? (
      <SettingRow {...cells}>
        <NoteValueSetter {...setter} />
      </SettingRow>
    ) : (
      <SettingRow {...cells} value={<NumberSetterField {...setter} />}>
        {slider ? <NumberSetterSlider {...setter} onReset={reset?.onReset} /> : null}
      </SettingRow>
    );
  return reset ? (
    <ResetMenu
      onReset={reset.onReset}
      atStandard={reset.atStandard}
      {...(slider ? { gesture: 'double-click' as const } : {})}
    >
      {content}
    </ResetMenu>
  ) : (
    content
  );
}

function rowReset(
  trackId: string,
  clip: Clip,
  row: ParameterRow,
): { onReset: () => void; atStandard: boolean } | null {
  const { standard } = row;
  const setting = rowSetting(clip, row);
  if (!standard || !setting || !('value' in setting)) return null;
  const end = (set: () => void) => () => {
    set();
    commands.endGesture();
  };
  if ('noteValue' in standard) {
    return {
      onReset: end(() =>
        commands.setClipNoteValue(trackId, clip.id, row.parameterId, standard.noteValue),
      ),
      atStandard: JSON.stringify(setting.value) === JSON.stringify(standard.noteValue),
    };
  }
  const value = Object.values(standard)[0] as number;
  return {
    onReset: end(() => commands.setClipParameter(trackId, clip.id, row.parameterId, value)),
    atStandard: setting.value === value,
  };
}

/** A tooltip, because `blend` is easily mistaken for brightness. */
const BLEND_TITLE =
  'How strongly this clip covers the tracks above it; how bright the light is, its effect says.';

interface SetterProps {
  trackId: string;
  groupId: string;
  clip: Clip;
  row: ParameterRow;
  live: readonly ParameterSample[];
  drafts: ControlDrafts;
}

function rowSetting(clip: Clip, row: ParameterRow) {
  return clipParameters(clip)[row.parameterId];
}

/** The current value as on the wire, and its setter. */
function useNumberSetter({ trackId, clip, row, live, drafts }: SetterProps) {
  const setting = rowSetting(clip, row) as ParameterSetting<number> | undefined;
  const target = { trackId, clipId: clip.id, parameter: clipParameterRef(row.parameterId) };
  const value = setting ? shownParameterValue(target, setting, live, drafts) : row.range.min;
  const { min, max } = row.range;
  const fit = (n: number) => Math.min(max, Math.max(min, isWhole(row) ? Math.round(n) : n));
  const set = (n: number) => commands.setClipParameter(trackId, clip.id, row.parameterId, fit(n));
  return { value, set };
}

/** The hue a saturation belongs to, as a share. */
function shownHue({ trackId, clip, row, live, drafts }: SetterProps): number {
  const hue = clipParameters(clip)[row.hueId ?? ''] as ParameterSetting<number> | undefined;
  const target = { trackId, clipId: clip.id, parameter: clipParameterRef(row.hueId ?? '') };
  return hue ? shownParameterValue(target, hue, live, drafts) : 0;
}

/** The background of a slider for colors. */
function sliderTrack(props: SetterProps): string | undefined {
  switch (props.row.form) {
    case 'hue':
      return hueGradientCss(1);
    case 'temperature':
      return temperatureGradientCss();
    case 'saturation':
      return saturationGradientCss(shownHue(props), 'to right');
    default:
      return undefined;
  }
}

function NumberSetterSlider(props: SetterProps & { onReset: (() => void) | undefined }) {
  const { row, onReset } = props;
  const { value, set } = useNumberSetter(props);
  const { min, max } = row.range;
  const span = Math.max(1e-6, max - min);
  const share =
    row.form === 'milliseconds' ? scaleShare(value, row.range, true) : (value - min) / span;
  const valueOfShare = (s: number) =>
    row.form === 'milliseconds' ? valueOfScaleShare(s, row.range, true) : min + s * span;
  return (
    <PercentSlider
      value={share}
      ariaLabel={laneTitle(row.lane)}
      locked={row.lane.active}
      fill="var(--track-color)"
      track={sliderTrack(props)}
      centered={isSignedReading(row.lane.reading)}
      onChange={(s) => set(valueOfShare(s))}
      onChangeEnd={commands.endGesture}
      {...(onReset ? { onReset } : {})}
    />
  );
}

/** In the unit the user reads. */
function NumberSetterField(props: SetterProps) {
  const { row } = props;
  const { value: stored, set: store } = useNumberSetter(props);
  const { reading } = row.lane;
  const value = reading ? readOfShare(reading, stored) : stored;
  const { min, max } = reading ? readingEnds(reading) : row.range;
  const set = (n: number) => store(reading ? clamp01(shareOfRead(reading, n)) : n);
  return (
    <NumberField
      value={value}
      min={min}
      max={max}
      step={row.form === 'hue' ? 2 : 1}
      unit={unitOf(row)}
      wrap={row.form === 'hue'}
      {...(row.form === 'hue' ? { swatch: fullHueCss } : {})}
      {...(row.form === 'saturation' ? { swatch: saturationCss(shownHue(props)) } : {})}
      {...(row.form === 'temperature'
        ? { format: temperatureShortText, parse: typedTemperature }
        : isSignedReading(reading)
          ? { format: signedFigure }
          : {})}
      {...(row.turn ? { turn: row.turn } : {})}
      live
      locked={row.lane.active}
      ariaLabel={laneTitle(row.lane)}
      onChange={set}
      onChangeEnd={commands.endGesture}
    />
  );
}

function NoteValueSetter({ trackId, clip, row, live, drafts }: SetterProps) {
  const setting = rowSetting(clip, row) as ParameterSetting<NoteValue> | undefined;
  if (!setting) return null;
  const target = { trackId, clipId: clip.id, parameter: clipParameterRef(row.parameterId) };
  const value = shownNoteValue(target, setting, live, drafts);
  return (
    <span className="clip-parameter-note">
      <SelectInput
        ariaLabel={laneTitle(row.lane)}
        value={noteValueChoiceId(value)}
        options={noteValueSelectOptions(value)}
        locked={row.lane.active}
        onChange={(id) => {
          const next = noteValueFromChoiceId(id);
          if (!next) return;
          commands.setClipNoteValue(trackId, clip.id, row.parameterId, next);
          commands.endGesture();
        }}
      />
    </span>
  );
}

/** The option that adds a scene. */
const NEW_SCENE = '+';

/** The scene of a Scene clip. `+ scene` adds one and opens its name field in place of the list. */
function SceneSetter({ trackId, groupId, clip, row, live, drafts }: SetterProps) {
  const setting = rowSetting(clip, row) as ParameterSetting<string> | undefined;
  const sceneIds = row.lane.sceneIds ?? [];
  const target = { trackId, clipId: clip.id, parameter: clipParameterRef(row.parameterId) };
  const shown = setting ? shownSceneId(target, setting, sceneIds, live, drafts) : null;
  const naming = useUiStore((s) => shown != null && s.inlineRenameId === inspectorNameId(shown));
  const clearInlineRename = useUiStore((s) => s.clearInlineRename);
  if (!setting) return null;
  const shownIndex = shown == null ? -1 : sceneIds.indexOf(shown);
  if (naming && shown != null) {
    return (
      <NameField
        className="value-field value-field--wide"
        value={row.lane.options?.[shownIndex] ?? ''}
        ariaLabel="Name"
        autoFocus
        selectOnMount
        onCommit={(name) => commands.renameScene(groupId, shown, name)}
        onEscape={clearInlineRename}
        onBlurDone={clearInlineRename}
      />
    );
  }
  const shownName = row.lane.options?.[shownIndex];
  return (
    <SelectInput
      ariaLabel="Scene"
      value={shown ?? ''}
      locked={row.lane.active}
      link={
        shown != null && shownName !== undefined
          ? {
              title: `Open ${shownName} in assign`,
              onOpen: () => openSceneOfGroup(groupId, shown),
            }
          : undefined
      }
      options={[
        ...sceneIds.map((id, index) => ({
          value: id,
          label: row.lane.options?.[index] ?? '',
        })),
        { value: NEW_SCENE, label: '+ scene', startsPart: true },
      ]}
      onChange={(sceneId) => {
        if (sceneId === NEW_SCENE) {
          commands.addSceneForClip(trackId, clip.id);
          return;
        }
        commands.setClipScene(trackId, clip.id, sceneId);
        commands.endGesture();
      }}
    />
  );
}
