import type { Effect } from '../../src/protocol/wireTypes';

/** All lights on one level. */
export const LEVEL: Effect = {
  id: 'level-effect',
  name: 'Level',
  description: 'All lights on one level.',
  type: 'dim',
  nodes: [
    {
      id: 'level-control',
      type: 'Control',
      control: {
        kind: 'level',
        parameters: [{ id: 'level-level', name: 'Level', default: { percent: 1 } }],
      },
    },
    { id: 'level-place', type: 'Place', place: { form: 'point' } },
  ],
  output: { level: { wire: { node: 'level-control', result: 'out' } } },
};

/** Breathes on the beat, one light after the other with Spread. */
export const PULSE: Effect = {
  id: 'pulse-effect',
  name: 'Pulse',
  description: 'Soft breathing on the beat; with Spread one light after the other.',
  type: 'dim',
  nodes: [
    {
      id: 'pulse-rate-control',
      type: 'Control',
      control: {
        kind: 'beatCycle',
        parameters: [
          {
            id: 'pulse-rate',
            name: 'Rate',
            default: { noteValue: { numerator: 1, denominator: 4 } },
          },
        ],
      },
    },
    {
      id: 'pulse-size-control',
      type: 'Control',
      control: {
        kind: 'level',
        parameters: [{ id: 'pulse-size', name: 'Size', default: { percent: 1 } }],
      },
    },
    {
      id: 'pulse-spread-control',
      type: 'Control',
      control: {
        kind: 'level',
        parameters: [{ id: 'pulse-spread', name: 'Spread', default: { percent: 0 } }],
      },
    },
    { id: 'pulse-place', type: 'Place', place: { form: 'line' } },
    {
      id: 'pulse-phase',
      type: 'Spread',
      position: { x: 40, y: 40 },
      label: 'Phase per light',
      pins: {
        phase: { wire: { node: 'pulse-rate-control', result: 'phase' } },
        position: { wire: { node: 'pulse-place', result: 'x' } },
        spread: { wire: { node: 'pulse-spread-control', result: 'out' } },
      },
    },
    {
      id: 'pulse-sine',
      type: 'Sine',
      position: { x: 280, y: 40 },
      pins: { phase: { wire: { node: 'pulse-phase', result: 'out' } } },
    },
    {
      id: 'pulse-mix',
      type: 'Mix',
      position: { x: 520, y: 40 },
      label: 'Dip by Size',
      pins: {
        a: { assign: { percent: 1 } },
        b: { wire: { node: 'pulse-sine', result: 'out' } },
        amount: { wire: { node: 'pulse-size-control', result: 'out' } },
      },
    },
  ],
  output: { level: { wire: { node: 'pulse-mix', result: 'out' } } },
};

/** A fixed gradient along the line. */
export const COLOR_GRADIENT: Effect = {
  id: 'color-gradient-effect',
  name: 'Color Gradient',
  description: 'A fixed gradient along the line.',
  type: 'color',
  nodes: [
    { id: 'gradient-place', type: 'Place', place: { form: 'line' } },
    {
      id: 'gradient',
      type: 'Gradient',
      position: { x: 40, y: 40 },
      label: 'Cyan, blue, magenta',
      stops: [
        { position: 0, hue: 0.514, saturation: 1 },
        { position: 0.5, hue: 0.667, saturation: 1 },
        { position: 1, hue: 0.889, saturation: 1 },
      ],
      pins: { position: { wire: { node: 'gradient-place', result: 'x' } } },
    },
  ],
  output: {
    hue: { wire: { node: 'gradient', result: 'hue' } },
    saturation: { wire: { node: 'gradient', result: 'saturation' } },
  },
};

/** One color for all lights, whose two values are a hue and a saturation. */
export const COLOR: Effect = {
  id: 'color-effect',
  name: 'Color',
  description: 'One color for all lights.',
  type: 'color',
  nodes: [
    {
      id: 'color-control',
      type: 'Control',
      control: {
        kind: 'color',
        parameters: [
          { id: 'color-hue', name: 'Hue', default: { percent: 0 } },
          { id: 'color-saturation', name: 'Saturation', default: { percent: 1 } },
        ],
      },
    },
    { id: 'color-place', type: 'Place', place: { form: 'point' } },
  ],
  output: {
    hue: { wire: { node: 'color-control', result: 'hue' } },
    saturation: { wire: { node: 'color-control', result: 'saturation' } },
  },
};

/** The beams fan out from Pan by Spread. */
export const FAN: Effect = {
  id: 'fan-effect',
  name: 'Fan',
  description: 'The beams fan out.',
  type: 'motion',
  nodes: [
    {
      id: 'fan-spread-control',
      type: 'Control',
      control: {
        kind: 'level',
        parameters: [{ id: 'fan-spread', name: 'Spread', default: { percent: 0.25 } }],
      },
    },
    {
      id: 'fan-pan-control',
      type: 'Control',
      control: {
        kind: 'motion',
        parameters: [{ id: 'fan-pan', name: 'Pan', default: { percent: 0.5 } }],
      },
    },
    {
      id: 'fan-tilt-control',
      type: 'Control',
      control: {
        kind: 'motion',
        parameters: [{ id: 'fan-tilt', name: 'Tilt', default: { percent: 0.5 } }],
      },
    },
    { id: 'fan-place', type: 'Place', place: { form: 'line' } },
    {
      id: 'fan-mix',
      type: 'Mix',
      position: { x: 40, y: 40 },
      label: 'Fan out from Pan',
      pins: {
        a: { wire: { node: 'fan-pan-control', result: 'out' } },
        b: { wire: { node: 'fan-place', result: 'x' } },
        amount: { wire: { node: 'fan-spread-control', result: 'out' } },
      },
    },
  ],
  output: {
    pan: { wire: { node: 'fan-mix', result: 'out' } },
    tilt: { wire: { node: 'fan-tilt-control', result: 'out' } },
  },
};
