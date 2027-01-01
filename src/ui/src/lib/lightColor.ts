import type { LightColor } from '../protocol/wireTypes';
import { byteOfShare } from './clamp';

export function rgbCss(light: LightColor): string {
  return `rgb(${byteOfShare(light.r)} ${byteOfShare(light.g)} ${byteOfShare(light.b)})`;
}
