import type { SettingMarkLook } from '../../atoms/SettingMark';
import { hsCss } from '../../lib/hsCss';
import type { Setting } from '../../protocol/wireTypes';
import type { GoboPictures } from '../../show/fixtureDrawing';

/** Dark comes before a gobo, and a gobo before a color. Null without a mark. */
export function settingLook(setting: Setting, pictures: GoboPictures): SettingMarkLook | null {
  if (setting.dark) return { kind: 'dark' };
  if (setting.image !== undefined)
    return { kind: 'image', picture: pictures[setting.image] ?? null };
  if (setting.color) return { kind: 'color', css: hsCss(setting.color) };
  return null;
}
