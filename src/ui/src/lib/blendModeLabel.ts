import type { BlendMode } from '../protocol/wireTypes';

const BLEND_MODE_LABELS: Record<BlendMode, string> = {
  override: 'Override',
  lighten: 'Lighten',
  darken: 'Darken',
  screen: 'Screen',
  additive: 'Additive',
  relative: 'Relative',
};

export function blendModeLabel(mode: BlendMode): string {
  return BLEND_MODE_LABELS[mode];
}
