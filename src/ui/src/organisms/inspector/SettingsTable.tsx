import { useRef, useState } from 'react';
import { Button } from '../../atoms/Button';
import { CommitField } from '../../atoms/CommitField';
import { NameWithSuffix } from '../../atoms/NameWithSuffix';
import { SettingMark } from '../../atoms/SettingMark';
import { WarningMark } from '../../atoms/WarningMark';
import { isTypingTarget } from '../../keyboard/shortcuts';
import { cx } from '../../lib/cx';
import { hsCss } from '../../lib/hsCss';
import { EDIT_KEYS, isEditKey } from '../../lib/keyCommands';
import { menuWords } from '../../lib/labels';
import { oneLine } from '../../lib/textFields';
import { ContextMenu } from '../../molecules/ContextMenu';
import { NumberField } from '../../molecules/NumberField';
import { SettingSection } from '../../molecules/SettingSection';
import type {
  Capability,
  CapabilityColor,
  Channels,
  FixtureType,
  Setting,
} from '../../protocol/wireTypes';
import { newSetting } from '../../show/capabilityDraft';
import { chFull, settingNumbers } from '../../show/fixtureParts';
import type { GoboPictures } from '../../show/fixtureDrawing';
import { sameColor, WHEEL_COLORS } from '../../show/settingColors';
import { settingLook } from './settingLook';

/** What a setting can show, by the kind of its capability. */
export type SettingMarkKind = 'color' | 'image' | 'dark';

/** Other marks stay. */
function withMark(
  setting: Setting,
  mark: { color?: CapabilityColor | undefined; image?: string | undefined; dark?: boolean },
) {
  const next: Setting = { ...setting };
  for (const key of ['color', 'image', 'dark'] as const) {
    if (!(key in mark)) continue;
    const value = mark[key];
    if (value === undefined || value === false) delete next[key];
    else Object.assign(next, { [key]: value });
  }
  return next;
}

/**
 * The settings of a capability, one row each. `+` adds one on the next free values, Delete removes the
 * focused row.
 */
export function SettingsTable({
  fixtureType,
  capability,
  settings,
  ch,
  mark,
  pictures,
  warning,
  readOnly = false,
  onChange,
}: {
  fixtureType: FixtureType;
  capability: Capability;
  settings: readonly Setting[];
  ch: Channels;
  mark: SettingMarkKind;
  /** By name. */
  pictures: GoboPictures;
  warning: string | null;
  readOnly?: boolean;
  onChange: (settings: Setting[]) => void;
}) {
  const numbers = settingNumbers(settings);
  if (readOnly && settings.length === 0) return null;
  const setAt = (index: number, next: Setting) =>
    onChange(settings.map((item, at) => (at === index ? next : item)));
  const removeAt = (index: number) => onChange(settings.filter((_, at) => at !== index));
  return (
    <SettingSection
      head={
        <span className="settings-head">
          settings
          {warning ? <WarningMark title={warning} /> : null}
        </span>
      }
      title="Named DMX values of the capability, as the manual lists them"
      keys={
        readOnly ? undefined : (
          <Button
            look="tiny"
            title="A new setting on the next free values"
            onClick={() => {
              const made = newSetting(fixtureType, capability);
              if (made) onChange([...settings, made]);
            }}
          >
            +
          </Button>
        )
      }
    >
      {settings.length > 0 ? (
        <ul className="settings-table" aria-label="Settings">
          {settings.map((setting, index) => (
            <li
              key={index}
              className="setting-line"
              onKeyDown={(e) => {
                if (
                  readOnly ||
                  !isEditKey(e.nativeEvent, EDIT_KEYS.delete) ||
                  isTypingTarget(e.target)
                ) {
                  return;
                }
                e.preventDefault();
                e.stopPropagation();
                removeAt(index);
              }}
            >
              {readOnly ? (
                <SettingText setting={setting} number={numbers.get(index)} pictures={pictures} />
              ) : (
                <SettingFields
                  setting={setting}
                  full={chFull(ch)}
                  number={numbers.get(index)}
                  mark={mark}
                  pictures={pictures}
                  onChange={(next) => setAt(index, next)}
                />
              )}
            </li>
          ))}
        </ul>
      ) : null}
    </SettingSection>
  );
}

/** For a library type. */
function SettingText({
  setting,
  number,
  pictures,
}: {
  setting: Setting;
  number: number | undefined;
  pictures: GoboPictures;
}) {
  const look = settingLook(setting, pictures);
  return (
    <span className="setting-line-fields is-read-only">
      <span className="setting-line-dmx">{setting.dmxFrom}</span>
      <span className="setting-line-dmx">{setting.dmxTo}</span>
      <span className="setting-line-mark">{look ? <SettingMark look={look} /> : null}</span>
      <NameWithSuffix className="setting-line-name" name={setting.name} number={number} />
    </span>
  );
}

/** The values stay as typed, even if they run backward; the engine warns about it. */
function SettingFields({
  setting,
  full,
  number,
  mark,
  pictures,
  onChange,
}: {
  setting: Setting;
  full: number;
  number: number | undefined;
  mark: SettingMarkKind;
  pictures: GoboPictures;
  onChange: (setting: Setting) => void;
}) {
  return (
    <span className="setting-line-fields">
      <NumberField
        className="setting-line-end"
        value={setting.dmxFrom}
        min={0}
        max={full}
        ariaLabel="Setting from"
        title={`from: the smallest DMX value, 0 to ${full}`}
        onChange={(dmxFrom) => onChange({ ...setting, dmxFrom })}
      />
      <NumberField
        className="setting-line-end"
        value={setting.dmxTo}
        min={0}
        max={full}
        ariaLabel="Setting to"
        title={`to: the greatest DMX value, 0 to ${full}`}
        onChange={(dmxTo) => onChange({ ...setting, dmxTo })}
      />
      <MarkKey setting={setting} mark={mark} pictures={pictures} onChange={onChange} />
      <span className="setting-line-name-well">
        <CommitField
          value={setting.name}
          className="value-field setting-line-name-field"
          ariaLabel="Setting name"
          sanitize={oneLine}
          onCommit={(name) => {
            if (name.trim() !== '') onChange({ ...setting, name: name.trim() });
          }}
        />
        {number === undefined ? null : <span className="setting-line-number">{number}</span>}
      </span>
    </span>
  );
}

/**
 * A color, or dark on a color wheel, is picked from a menu; a gobo and dark elsewhere are switched. A gobo gets
 * the name of its setting, by which the stage finds the picture in the source file.
 */
function MarkKey({
  setting,
  mark,
  pictures,
  onChange,
}: {
  setting: Setting;
  mark: SettingMarkKind;
  pictures: GoboPictures;
  onChange: (setting: Setting) => void;
}) {
  const [menuAt, setMenuAt] = useState<{ x: number; y: number } | null>(null);
  const colorKey = useRef<HTMLSpanElement>(null);
  switch (mark) {
    case 'color':
      return (
        <>
          <Button
            className="setting-line-key"
            title="The color this setting puts into the beam, or dark: the light is out"
            onClick={() => {
              const at = colorKey.current?.getBoundingClientRect();
              if (at) setMenuAt({ x: at.left, y: at.bottom + 2 });
            }}
          >
            <span ref={colorKey} className="setting-line-key-face">
              <SettingMark look={settingLook(setting, pictures) ?? { kind: 'none' }} />
            </span>
          </Button>
          {menuAt ? (
            <ContextMenu
              x={menuAt.x}
              y={menuAt.y}
              items={[
                ...WHEEL_COLORS.map(({ name, color }) => ({
                  label: menuWords(name),
                  icon: <SettingMark look={{ kind: 'color', css: hsCss(color) }} />,
                  checked: sameColor(setting.color, color),
                  onSelect: () => onChange(withMark(setting, { color, dark: false })),
                })),
                {
                  label: 'Dark',
                  icon: <SettingMark look={{ kind: 'dark' }} />,
                  checked: setting.dark === true,
                  startsPart: true,
                  onSelect: () => onChange(withMark(setting, { color: undefined, dark: true })),
                },
                {
                  label: 'None',
                  checked: setting.color === undefined && !setting.dark,
                  onSelect: () => onChange(withMark(setting, { color: undefined, dark: false })),
                },
              ]}
              onClose={() => setMenuAt(null)}
            />
          ) : null}
        </>
      );
    case 'image':
      return (
        <Button
          className={cx('setting-line-key', setting.image !== undefined && 'is-on')}
          pressed={setting.image !== undefined}
          title="A gobo in the beam; without one the setting is open"
          onClick={() =>
            onChange(
              withMark(setting, {
                image: setting.image === undefined ? setting.name : undefined,
              }),
            )
          }
        >
          <SettingMark
            look={
              setting.image === undefined
                ? { kind: 'none' }
                : { kind: 'image', picture: pictures[setting.image] ?? null }
            }
          />
        </Button>
      );
    case 'dark':
      return (
        <Button
          className="setting-line-key"
          pressed={setting.dark === true}
          title="dark: the light is out in this setting"
          onClick={() => onChange(withMark(setting, { dark: !setting.dark }))}
        >
          <SettingMark look={setting.dark ? { kind: 'dark' } : { kind: 'none' }} />
        </Button>
      );
  }
}
