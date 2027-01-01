import type { Axis, HoldsKind, Catalog, Direction, Mode, ModeAxis } from '../protocol/wireTypes';

/** In the order in which the effect reads them. */
export type ModeNumber = 'x' | 'y';

/** None for a point, x for a line, x and y for an area. */
export function modeNumbers(mode: Mode): Array<[ModeNumber, ModeAxis]> {
  switch (mode.form) {
    case 'point':
      return [];
    case 'line':
      return [['x', mode.x]];
    case 'area':
      return [
        ['x', mode.x],
        ['y', mode.y],
      ];
  }
}

/** Turns the axes to what the group holds. The directions stay. */
export function modeOn(mode: Mode, source: HoldsKind, axes: Catalog['place']['axes']): Mode {
  const turned = (modeAxis: ModeAxis): ModeAxis => {
    const listed = axes.find((item) => item.axis === modeAxis.axis);
    return listed && listed.source !== source
      ? { ...modeAxis, axis: listed.counterpart }
      : modeAxis;
  };
  switch (mode.form) {
    case 'point':
      return mode;
    case 'line':
      return { ...mode, x: turned(mode.x) };
    case 'area':
      return { ...mode, x: turned(mode.x), y: turned(mode.y) };
  }
}

/** The name of the axis and its description from the catalog. */
function axisMeaning(catalog: Catalog, axis: Axis): string {
  const description = catalog.place.axes.find((item) => item.axis === axis)?.description;
  return description ? `${axis}: ${description}` : axis;
}

/** Column and row on a grid; width, depth and height in a zone. */
export function axisOptions(catalog: Catalog, source: HoldsKind) {
  return catalog.place.axes
    .filter((item) => item.source === source)
    .map(({ axis }) => ({ value: axis, label: axis, title: axisMeaning(catalog, axis) }));
}

export function axisOf(catalog: Catalog, value: string): Axis | undefined {
  return catalog.place.axes.find((item) => item.axis === value)?.axis;
}

/** In catalog order. */
export function directionOptions(catalog: Catalog): DirectionOption[] {
  return catalog.place.directions.map(({ direction, label, description }) => ({
    value: direction,
    label,
    title: `${label}: ${description}`,
  }));
}

export interface DirectionOption {
  value: Direction;
  label: string;
  title: string;
}

export function directionOf(catalog: Catalog, value: string): Direction | undefined {
  return catalog.place.directions.find((item) => item.direction === value)?.direction;
}

/** The number, its axis and its direction, for a tooltip. */
export function axisTitle(catalog: Catalog, number: ModeNumber, modeAxis: ModeAxis): string {
  const direction = catalog.place.directions.find((item) => item.direction === modeAxis.direction);
  return `${number} · ${axisMeaning(catalog, modeAxis.axis)}, ${direction?.label ?? modeAxis.direction}`;
}

/** `row · center out` for a line, `column · forward, row · reverse` for an area, null for a point. */
export function modeTitle(catalog: Catalog, mode: Mode): string | null {
  const numbers = modeNumbers(mode).map(([, { axis, direction }]) => {
    const label = catalog.place.directions.find((item) => item.direction === direction)?.label;
    return `${axis} · ${label ?? direction}`;
  });
  return numbers.length > 0 ? numbers.join(', ') : null;
}
