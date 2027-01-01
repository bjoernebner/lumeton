import type {
  MixerColor,
  FxChainBlend,
  FxChainChannel,
  FxChainChannelRole,
  FxChainMix,
  FxChainSkip,
} from '../protocol/wireTypes';
import { byteOfShare } from './clamp';

/**
 * The texts of the FX Chain. A Dim and a color are in percent, a motion in percent of the travel, Generic and
 * Scene in DMX values.
 */

const FX_CHAIN_SKIP_LABELS: Record<FxChainSkip, string> = {
  muted: 'muted',
  notSoloed: 'not soloed',
  notBlind: 'not blind',
  noClip: 'no clip at this point',
  stopped: 'stopped',
  blendZero: 'blend 0%',
  maskZero: 'mask 0%',
};

export function fxChainSkipLabel(skip: FxChainSkip): string {
  return FX_CHAIN_SKIP_LABELS[skip];
}

/** Motion past an end stop reads over 100. */
export function percentText(share: number): string {
  return `${Math.round(share * 100)}%`;
}

interface ValuePart {
  readonly label: string;
  readonly figure: string;
}

/** One text (`45%`), or several named ones with a common unit (`R 96 G 0 B 100 %`). */
export type ChainValue =
  | { readonly kind: 'single'; readonly text: string }
  | { readonly kind: 'parts'; readonly parts: readonly ValuePart[]; readonly unit: string }
  | { readonly kind: 'none' };

export function chainValue(mix: FxChainMix): ChainValue {
  const figure = (share: number) => String(Math.round(share * 100));
  switch (mix.kind) {
    case 'empty':
      return { kind: 'none' };
    case 'dim':
      return { kind: 'single', text: percentText(mix.dim) };
    case 'color':
      return {
        kind: 'parts',
        parts: [
          { label: 'R', figure: figure(mix.r) },
          { label: 'G', figure: figure(mix.g) },
          { label: 'B', figure: figure(mix.b) },
        ],
        unit: '%',
      };
    case 'motion':
      return {
        kind: 'parts',
        parts: [
          { label: 'pan', figure: figure(mix.pan) },
          { label: 'tilt', figure: figure(mix.tilt) },
        ],
        unit: '%',
      };
    case 'channel':
      return { kind: 'single', text: String(byteOfShare(mix.value)) };
  }
}

/** Null for a value with several parts. */
export function singleText(value: ChainValue): string | null {
  return value.kind === 'single' ? value.text : null;
}

/** The axes that are past an end stop. */
export function endStopText(mix: FxChainMix): string | null {
  if (mix.kind !== 'motion') return null;
  const past = (['pan', 'tilt'] as const).filter((axis) => mix[axis] < 0 || mix[axis] > 1);
  return past.length > 0 ? `${past.join(' and ')} at end stop` : null;
}

const MIXER_COLOR_LABELS: Record<MixerColor, string> = {
  red: 'R',
  green: 'G',
  blue: 'B',
  cyan: 'C',
  magenta: 'M',
  yellow: 'Y',
  amber: 'A',
  lime: 'L',
  indigo: 'I',
  blueGreen: 'BG',
  pink: 'P',
  white: 'W',
  warmWhite: 'WW',
  coldWhite: 'CW',
};

/** `DMX` for a level, the letter of a mixer color, `wheel`, `pan` or `tilt`. */
export function channelRoleLabel(role: FxChainChannelRole): string {
  switch (role.kind) {
    case 'level':
      return 'DMX';
    case 'mixerColor':
      return MIXER_COLOR_LABELS[role.mixerColor];
    case 'wheel':
      return 'wheel';
    case 'pan':
      return 'pan';
    case 'tilt':
      return 'tilt';
  }
}

/** `ch 70`, `ch 2-5` or `ch 66, 68`. */
export function channelsText(channels: readonly FxChainChannel[]): string | null {
  const addresses = channels.map((channel) => channel.address).toSorted((a, b) => a - b);
  const first = addresses[0];
  const last = addresses[addresses.length - 1];
  if (first === undefined || last === undefined) return null;
  if (first === last) return `ch ${first}`;
  return last - first === addresses.length - 1
    ? `ch ${first}-${last}`
    : `ch ${addresses.join(', ')}`;
}

/** What keeps the blend below full, or null. */
export function blendFactorsText(blend: FxChainBlend): string | null {
  const factors = [
    blend.fadeEdge ? `fade ${blend.fadeEdge}` : null,
    blend.fader < 1 ? `fader ${percentText(blend.fader)}` : null,
    blend.clipBlend < 1 ? `clip blend ${percentText(blend.clipBlend)}` : null,
  ].filter((factor) => factor !== null);
  return factors.length > 0 ? factors.join(' · ') : null;
}
