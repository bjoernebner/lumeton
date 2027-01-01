import type {
  Clip,
  ClipParameter,
  ClipParameterRef,
  ClipScene,
  ParameterSetting,
  Effect,
  EffectType,
  Group,
  Mode,
  PinValue,
  Scene,
} from '../protocol/wireTypes';
import type { ShareReading } from '../lib/readUnits';
import { siblingNumbers } from '../lib/siblingNames';
import { effectParameters } from './effectControls';
import { isSceneGroup } from './groupTypes';

/** What the clips of a track play, which is the type of its group. */
export type SourceType = EffectType | 'scene';

export function groupSourceType(group: Group): SourceType {
  return group.content.type;
}

/** Null for a Scene clip. */
export function clipEffectId(clip: Clip): string | null {
  return 'effect' in clip.content ? clip.content.effect.effectId : null;
}

/** Null for a clip that plays an effect. */
export function sceneOfClip(clip: Clip): ClipScene | null {
  return 'scene' in clip.content ? clip.content.scene : null;
}

/** Empty for any type but Scene. */
export function groupScenes(group: Group | undefined): readonly Scene[] {
  return group && isSceneGroup(group) ? group.content.scenes : [];
}

/** The name of the effect, or `Scene`. The clip has a name of its own (`clip.name`). */
export function clipEffectName(clip: Clip, effects: readonly Effect[]): string {
  const effectId = clipEffectId(clip);
  if (effectId === null) return 'Scene';
  return effects.find((effect) => effect.id === effectId)?.name ?? '';
}

/** Null for a Scene clip, which reads nothing from the lights. */
export function clipMode(clip: Clip): Mode | null {
  return 'effect' in clip.content ? clip.content.effect.mode : null;
}

export type ClipParameterSetting = ClipParameter | ({ kind: 'scene' } & ParameterSetting<string>);

/** The id of the blend among the parameters of a clip, only in the UI. */
export const CLIP_BLEND = 'blend';

/** The id of the scene among the parameters of a clip, only in the UI. */
const CLIP_SCENE = 'scene';

export function clipParameterRef(id: string): ClipParameterRef {
  if (id === CLIP_BLEND) return 'blend';
  if (id === CLIP_SCENE) return 'scene';
  return { parameter: id };
}

/**
 * By id: the blend first, then the parameters of the effect. A Scene clip only has its scene. Read-only,
 * because the object is put together here.
 */
export function clipParameters(clip: Clip): Record<string, ClipParameterSetting> {
  if ('scene' in clip.content)
    return { [CLIP_SCENE]: { kind: 'scene', ...clip.content.scene.sceneId } };
  const { blend, parameters } = clip.content.effect;
  return { [CLIP_BLEND]: { kind: 'percent', ...blend }, ...parameters };
}

export interface ClipParameterDefinition {
  id: string;
  name: string;
  /** Set for the saturation of a color: the id of its hue. */
  hueId?: string;
  /** Undefined for a parameter that is no percent. */
  reading?: ShareReading;
  /** The value of `Reset`. */
  standard?: PinValue;
}

const BLEND_DEFINITION: ClipParameterDefinition = {
  id: CLIP_BLEND,
  name: 'blend',
  reading: 'level',
  standard: { percent: 1 },
};

/**
 * The parameters of a clip in their order. A motion reads in degrees on a Motion group with real degrees,
 * otherwise in percent.
 */
export function clipParameterDefinitions(
  clip: Clip,
  effects: readonly Effect[],
  group: Group | undefined,
): ClipParameterDefinition[] {
  if ('scene' in clip.content) return [{ id: CLIP_SCENE, name: 'scene' }];
  const effect = effects.find((item) => item.id === clipEffectId(clip));
  if (!effect) return [BLEND_DEFINITION];
  const hueIds = new Map(
    effect.nodes.flatMap(({ control }) => {
      const [hue, saturation] = control?.kind === 'color' ? control.parameters : [];
      return hue && saturation ? [[saturation.id, hue.id] as const] : [];
    }),
  );
  const inDegrees =
    effect.type === 'motion' &&
    group?.content.type === 'motion' &&
    group.content.motionMapping === 'realDegrees';
  const ofEffect = effectParameters(effect).map(
    ({ id, name, default: standard, reading: ofControl }) => {
      const reading = ofControl === 'motion' && inDegrees ? 'motionDegrees' : ofControl;
      const hueId = hueIds.get(id);
      return {
        id,
        name,
        standard,
        ...(hueId === undefined ? {} : { hueId }),
        ...(reading === undefined ? {} : { reading }),
      };
    },
  );
  return [BLEND_DEFINITION, ...ofEffect];
}

/** With numbers for scenes of the same name. */
export function sceneLabels(scenes: readonly Scene[]): string[] {
  const numbers = siblingNumbers(scenes);
  return scenes.map(({ id, name }) => {
    const number = numbers.get(id);
    return number === undefined ? name : `${name} ${number}`;
  });
}
