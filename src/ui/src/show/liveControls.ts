import type {
  ClipParameterRef,
  ParameterSample,
  Group,
  LiveMixer,
  ParameterSetting,
  NoteValue,
  Program,
} from '../protocol/wireTypes';
import { knobIsNeutral, type MixerKnob, type TrackMixerValue } from '../lib/mixerKnobs';
import { noteValueOfBeats } from '../lib/noteValueChoices';
import { type EffectGroup, isEffectGroup } from './groupTypes';
import { trackClips } from './trackClips';

export function followsCurve(setting: ParameterSetting<unknown>): boolean {
  return 'curve' in setting;
}

/** The fixed value, or the first one of the curve. */
export function restingValue<T>(setting: ParameterSetting<T>): T | undefined {
  return 'value' in setting ? setting.value : setting.curve.keys[0]?.value;
}

/** With a Solo anywhere only the Solos count, even for a muted group. Must match the engine. */
export function groupSilenced(
  group: { muted: boolean; soloed: boolean } | undefined,
  anySolo: boolean,
): boolean {
  if (group === undefined) return false;
  return anySolo ? !group.soloed : group.muted;
}

export interface ControlTarget {
  trackId: string;
  clipId: string;
  parameter: ClipParameterRef;
}

/** For comparing two parameters. */
function parameterKey(parameter: ClipParameterRef): string {
  return typeof parameter === 'string' ? parameter : parameter.parameter;
}

/** A number, a note value or the id of a scene. */
export type ControlValue = number | NoteValue | string;

/**
 * A value sent during a gesture, before the published show has it. `released` means the next show carries it.
 */
interface ControlDraft {
  readonly target: ControlTarget;
  readonly value: ControlValue;
  readonly released: boolean;
}

/** By `controlTargetKey`. */
export type ControlDrafts = Readonly<Record<string, ControlDraft>>;

export function controlTargetKey(target: ControlTarget): string {
  return `${target.trackId}/${target.clipId}/${parameterKey(target.parameter)}`;
}

/**
 * Writes the drafts into a copy of the program. An edit of the whole program needs this, or it would
 * overwrite them with the last published values.
 */
export function copyWithControlDrafts(program: Program, drafts: ControlDrafts): Program {
  const copy = structuredClone(program);
  for (const { target, value } of Object.values(drafts)) writeFixed(copy, target, value);
  return copy;
}

function writeFixed(program: Program, target: ControlTarget, value: ControlValue) {
  const track = program.tracks.find((item) => item.id === target.trackId);
  if (!track) return;
  const clip = trackClips(track).find((item) => item.id === target.clipId);
  if (!clip) return;
  const setting =
    'scene' in clip.content
      ? clip.content.scene.sceneId
      : typeof target.parameter === 'string'
        ? clip.content.effect.blend
        : clip.content.effect.parameters[target.parameter.parameter];
  // A value on a curve takes no fixed one.
  if (setting && 'value' in setting) (setting as { value: ControlValue }).value = value;
}

/** A mixer value, which belongs to the show and not to one program. */
export type MixerTarget =
  { readonly knob: 'blend' | MixerKnob; readonly groupId: string } | { readonly knob: MasterValue };

type MasterValue = 'masterDim' | 'masterSpeed' | 'masterHue';

/** By `mixerTargetKey`, see `ControlDraft`. */
export type MixerDrafts = Readonly<Record<string, { value: number; released: boolean }>>;

export function mixerTargetKey(target: MixerTarget): string {
  return 'groupId' in target ? `${target.groupId}/${target.knob}` : target.knob;
}

/** From the live message, which also has what a MIDI controller moves in an unfinished gesture. */
export function liveMixerValue(mixer: LiveMixer, target: MixerTarget): number | undefined {
  if (!('groupId' in target)) {
    if (target.knob === 'masterDim') return mixer.master.masterDim;
    return target.knob === 'masterSpeed' ? mixer.master.speed : mixer.master.hue;
  }
  const group = mixer.groups.find((item) => item.groupId === target.groupId);
  return group?.[target.knob];
}

/** The draft if there is one, else the stored value. */
export function shownMixerValue(target: MixerTarget, stored: number, drafts: MixerDrafts): number {
  return drafts[mixerTargetKey(target)]?.value ?? stored;
}

/** All but the Scene groups. */
export function effectGroups(groups: readonly Group[]): EffectGroup[] {
  return groups.filter(isEffectGroup);
}

/** The groups whose value is not neutral, including drafts. Reset All sets these back. */
export function turnedMixerValues(
  groups: readonly Group[],
  drafts: MixerDrafts,
  knob: TrackMixerValue,
): string[] {
  return effectGroups(groups)
    .filter(
      (group) =>
        !knobIsNeutral(
          knob,
          shownMixerValue({ knob, groupId: group.id }, group.content.mix[knob], drafts),
        ),
    )
    .map((group) => group.id);
}

/** Writes the drafts into a copy of the group, see `copyWithControlDrafts`. */
export function copyWithMixerDrafts(group: Group, drafts: MixerDrafts): Group {
  const copy = structuredClone(group);
  if (!isEffectGroup(copy)) return copy;
  const { id: groupId, content } = copy;
  const { blend, speed, scale } = content.mix;
  content.mix = {
    blend: shownMixerValue({ knob: 'blend', groupId }, blend, drafts),
    speed: shownMixerValue({ knob: 'speed', groupId }, speed, drafts),
    scale: shownMixerValue({ knob: 'scale', groupId }, scale, drafts),
  };
  return copy;
}

export function trackControlDrafts(drafts: ControlDrafts, trackId: string): ControlDrafts {
  return Object.fromEntries(
    Object.entries(drafts).filter(([, draft]) => draft.target.trackId === trackId),
  );
}

/** The groups with their blend at 0, including drafts. */
export function groupsBlendedOut(groups: readonly Group[], drafts: MixerDrafts): string[] {
  return effectGroups(groups)
    .filter(
      (group) =>
        shownMixerValue({ knob: 'blend', groupId: group.id }, group.content.mix.blend, drafts) <= 0,
    )
    .map((group) => group.id);
}

function liveSample(target: ControlTarget, live: readonly ParameterSample[]) {
  return live.find(
    (item) =>
      item.trackId === target.trackId &&
      item.clipId === target.clipId &&
      parameterKey(item.parameter) === parameterKey(target.parameter),
  );
}

/**
 * The draft if there is one, else the fixed value. For a curve the live value while the clip plays, else the
 * first one of the curve.
 */
export function shownParameterValue(
  target: ControlTarget,
  setting: ParameterSetting<number>,
  live: readonly ParameterSample[],
  drafts: ControlDrafts,
): number {
  const draft = drafts[controlTargetKey(target)]?.value;
  if (typeof draft === 'number') return draft;
  if ('value' in setting) return setting.value;
  return liveSample(target, live)?.value ?? restingValue(setting) ?? 0;
}

/** See `shownParameterValue`. A live value is a length in beats. */
export function shownNoteValue(
  target: ControlTarget,
  setting: ParameterSetting<NoteValue>,
  live: readonly ParameterSample[],
  drafts: ControlDrafts,
): NoteValue {
  const draft = drafts[controlTargetKey(target)]?.value;
  if (typeof draft === 'object') return draft;
  if ('value' in setting) return setting.value;
  const hit = liveSample(target, live);
  return (
    (hit && noteValueOfBeats(hit.value)) ??
    restingValue(setting) ?? { numerator: 1, denominator: 4 }
  );
}

/** See `shownParameterValue`. A live value is the index among the scenes of the group. */
export function shownSceneId(
  target: ControlTarget,
  setting: ParameterSetting<string>,
  sceneIds: readonly string[],
  live: readonly ParameterSample[],
  drafts: ControlDrafts,
): string | undefined {
  const draft = drafts[controlTargetKey(target)]?.value;
  if (typeof draft === 'string') return draft;
  if ('value' in setting) return setting.value;
  const hit = liveSample(target, live);
  return (hit && sceneIds[Math.round(hit.value)]) ?? restingValue(setting);
}
