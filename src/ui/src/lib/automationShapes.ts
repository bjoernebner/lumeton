import type { Segment } from '../protocol/wireTypes';

export type AutomationShape = 'Sine' | 'Triangle' | 'Square' | 'RampUp' | 'RampDown' | 'Ease';

export const AUTOMATION_SHAPES: readonly { id: AutomationShape; label: string }[] = [
  { id: 'Sine', label: 'Sine' },
  { id: 'Triangle', label: 'Triangle' },
  { id: 'Square', label: 'Square' },
  { id: 'RampUp', label: 'Ramp Up' },
  { id: 'RampDown', label: 'Ramp Down' },
  { id: 'Ease', label: 'Ease' },
];

/** `at` and `value` run from 0 to 1 over the chosen range and the range of the lane. */
export interface ShapeCorner {
  at: number;
  value: number;
  outSegment: Segment;
}

/**
 * As few keys as possible, so the shape stays easy to edit. Curve segments follow a half sine within about 1
 * %.
 */
export function shapeCorners(shape: AutomationShape): ShapeCorner[] {
  switch (shape) {
    case 'Sine':
      return [
        { at: 0, value: 0, outSegment: 'curve' },
        { at: 0.5, value: 1, outSegment: 'curve' },
        { at: 1, value: 0, outSegment: 'linear' },
      ];
    case 'Triangle':
      return [
        { at: 0, value: 0, outSegment: 'linear' },
        { at: 0.5, value: 1, outSegment: 'linear' },
        { at: 1, value: 0, outSegment: 'linear' },
      ];
    case 'Square':
      return [
        { at: 0, value: 1, outSegment: 'hold' },
        { at: 0.5, value: 0, outSegment: 'hold' },
        { at: 1, value: 0, outSegment: 'linear' },
      ];
    case 'RampUp':
      return [
        { at: 0, value: 0, outSegment: 'linear' },
        { at: 1, value: 1, outSegment: 'linear' },
      ];
    case 'RampDown':
      return [
        { at: 0, value: 1, outSegment: 'linear' },
        { at: 1, value: 0, outSegment: 'linear' },
      ];
    case 'Ease':
      return [
        { at: 0, value: 0, outSegment: 'curve' },
        { at: 1, value: 1, outSegment: 'linear' },
      ];
  }
}
