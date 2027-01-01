import { DirectionGlyph } from '../atoms/DirectionGlyph';
import { SettingRow } from '../atoms/SettingRow';
import type { DirectionOption } from '../lib/modeAxes';
import type { ModeAxis } from '../protocol/wireTypes';
import { SelectInput, type SelectOption } from './SelectInput';

/**
 * One number of a clip's mode as a setting row: its axis, and the direction as a key at the end of the field.
 * The options come from the catalog (`axisOptions`, `directionOptions`).
 */
export function ModeAxisRow({
  number,
  value,
  axes,
  directions,
  title,
  onChange,
}: {
  /** `x` or `y`. */
  number: string;
  value: ModeAxis;
  axes: SelectOption[];
  directions: readonly DirectionOption[];
  /** What the number reads on this axis. */
  title?: string;
  /** With the values of the options. */
  onChange: (axis: string, direction: string) => void;
}) {
  return (
    <SettingRow
      label={number}
      title={title}
      fieldKey={
        <SelectInput
          form="cap"
          lit={value.direction !== 'forward'}
          ariaLabel={`Direction of ${number}`}
          value={value.direction}
          options={directions.map((option) => ({
            ...option,
            icon: <DirectionGlyph direction={option.value} />,
          }))}
          onChange={(direction) => onChange(value.axis, direction)}
        />
      }
    >
      <SelectInput
        ariaLabel={`Axis of ${number}`}
        value={value.axis}
        options={axes}
        onChange={(axis) => onChange(axis, value.direction)}
      />
    </SettingRow>
  );
}
