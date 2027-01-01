import type { Meta, StoryObj } from '@storybook/react-vite';
import { fn } from 'storybook/test';
import { ENGINE_CATALOG } from '../../../.storybook/engineCatalog';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { pinTakesWire } from '../../show/catalog/wiring';
import type { Effect } from '../../protocol/wireTypes';
import { graphCard, graphCards, graphWires, type GraphCard } from '../../show/effectGraph';
import { graphInputStates } from './graphInputStates';
import { GraphNodeCard } from './GraphNodeCard';
import { NO_WIRE } from './graphWiring';
import {
  estimateNodeHeight,
  NODE_W,
  overviewCardHeight,
  overviewCardWidth,
  pinRows,
} from './nodeEditorGeometry';

const at = { x: 0, y: 0 };

/** A small graph with some nodes that lead nowhere, for the stories below. */
const effect: Effect = {
  id: 'effect',
  name: 'Pulse',
  type: 'dim',
  nodes: [
    { id: 'place', type: 'Place', place: { form: 'line' } },
    {
      id: 'rate',
      type: 'Control',
      control: {
        kind: 'beatCycle',
        parameters: [
          {
            id: 'rate-parameter',
            name: 'Speed',
            default: { noteValue: { numerator: 1, denominator: 4 } },
          },
        ],
      },
    },
    {
      id: 'lift',
      type: 'Control',
      control: {
        kind: 'level',
        parameters: [{ id: 'lift-parameter', name: 'Lift', default: { percent: 0.25 } }],
      },
    },
    {
      id: 'sine',
      type: 'Sine',
      position: at,
      label: 'Wave X',
      pins: { phase: { wire: { node: 'rate', result: 'phase' } } },
    },
    {
      id: 'mix',
      type: 'Mix',
      position: at,
      pins: {
        a: { wire: { node: 'sine', result: 'out' } },
        b: { assign: { percent: 1 } },
        amount: { wire: { node: 'lift', result: 'out' } },
      },
    },
    {
      id: 'dice',
      type: 'RandomStep',
      position: at,
      seed: 3,
      pins: { step: { wire: { node: 'rate', result: 'step' } } },
    },
    {
      id: 'chase',
      type: 'ChaseStep',
      position: at,
      pins: {
        index: { wire: { node: 'place', result: 'xIndex' } },
        step: { wire: { node: 'rate', result: 'step' } },
      },
    },
    {
      id: 'sunset',
      type: 'Gradient',
      position: at,
      stops: [
        { position: 0, hue: 0.9306, saturation: 1 },
        { position: 0.45, hue: 0.0333, saturation: 1 },
        { position: 1, hue: 0.125, saturation: 0.85 },
      ],
      pins: { position: { wire: { node: 'sine', result: 'out' } } },
    },
  ],
  output: { level: { wire: { node: 'mix', result: 'out' } } },
};

const inputStates = (missing: readonly string[] = []) =>
  graphInputStates(effect, graphCards(effect, ENGINE_CATALOG), new Set(missing));

function cardOf(id: string): GraphCard {
  const card = graphCard(effect, id, ENGINE_CATALOG);
  if (!card) throw new Error(`no card ${id} in the story effect`);
  return card;
}

const PAD = 24;

const meta = {
  title: 'Organisms/Effect/GraphNodeCard',
  component: GraphNodeCard,
  decorators: [inExampleShow()],
  parameters: { layout: 'centered' },
  args: {
    card: cardOf('sine'),
    effectType: 'dim',
    position: { left: PAD, top: PAD },
    selected: false,
    dead: false,
    inputStates: inputStates(),
    pluggedResults: new Set(
      graphWires(effect).map((wire) => `${wire.from.nodeId}:${wire.from.pin}`),
    ),
    wire: NO_WIRE,
    overview: null,
    onPress: fn(),
    onInputPointerDown: fn(),
    onResultPointerDown: fn(),
    onSetValue: fn(),
    onSetSeed: fn(),
    onRenameLabel: fn(),
  },
  render: (args) => (
    <div
      style={{
        position: 'relative',
        width: NODE_W + 2 * PAD,
        height: estimateNodeHeight(pinRows(args.card)) + 2 * PAD,
      }}
    >
      <GraphNodeCard {...args} />
    </div>
  ),
} satisfies Meta<typeof GraphNodeCard>;
export default meta;
type Story = StoryObj<typeof meta>;

/** With a label. */
export const Wired: Story = {};

export const FixedValues: Story = {
  args: { card: cardOf('mix') },
};

export const Seeded: Story = {
  args: { card: cardOf('dice') },
};

/** It takes the index of each light from the Place. */
export const Chase: Story = {
  args: { card: cardOf('chase') },
};

export const GradientStops: Story = {
  args: { card: cardOf('sunset') },
};

export const Selected: Story = {
  args: { selected: true },
};

export const DeadBranch: Story = {
  args: { dead: true },
};

/** The engine reports an input without a value. */
export const Missing: Story = {
  args: { card: cardOf('mix'), inputStates: inputStates(['mix:a']) },
};

/** The inputs that accept the wire are marked, wired ones too. */
export const WiringPercent: Story = {
  args: {
    card: cardOf('mix'),
    wire: {
      ...NO_WIRE,
      goesInto: ({ pin }) =>
        cardOf('mix').inputs.some((input) => input.name === pin && pinTakesWire(input, 'percent')),
    },
  },
};

export const Output: Story = {
  args: { card: cardOf('output') },
};

export const EmptyOutput: Story = {
  args: {
    card: cardOf('output'),
    inputStates: graphInputStates(
      { ...effect, output: {} },
      graphCards(effect, ENGINE_CATALOG),
      new Set(['output:level']),
    ),
  },
};

/** At a zoom of 60 %. */
export const Overview: Story = {
  args: {
    card: cardOf('mix'),
    overview: {
      width: overviewCardWidth(60),
      height: overviewCardHeight(cardOf('mix')),
      unscale: 1,
      onZoomIn: fn(),
    },
  },
};

export const OverviewMissing: Story = {
  args: {
    card: cardOf('mix'),
    inputStates: inputStates(['mix:a']),
    overview: {
      width: overviewCardWidth(60),
      height: overviewCardHeight(cardOf('mix')),
      unscale: 1,
      onZoomIn: fn(),
    },
  },
};

const COLUMNS = 4;
const GAP = 24;

/** In the order of the catalog. */
export const EveryNode: Story = {
  parameters: { layout: 'padded' },
  render: (args) => {
    const every: Effect = {
      ...effect,
      nodes: ENGINE_CATALOG.nodes.map((node) => ({
        id: node.type,
        type: node.type,
        position: at,
        seed: node.seed,
        stops: node.stops,
      })),
      output: {},
    };
    const cards = graphCards(every, ENGINE_CATALOG);
    const states = graphInputStates(every, cards, new Set());
    const rows: GraphCard[][] = [];
    cards.forEach((card, i) => {
      const row = Math.floor(i / COLUMNS);
      (rows[row] ??= []).push(card);
    });
    let top = PAD;
    const placed = rows.flatMap((row) => {
      const rowTop = top;
      top += Math.max(...row.map((card) => estimateNodeHeight(pinRows(card)))) + GAP;
      return row.map((card, column) => ({
        card,
        position: { left: PAD + column * (NODE_W + GAP), top: rowTop },
      }));
    });
    return (
      <div style={{ position: 'relative', width: PAD + COLUMNS * (NODE_W + GAP), height: top }}>
        {placed.map(({ card, position }) => (
          <GraphNodeCard
            key={card.id}
            {...args}
            card={card}
            position={position}
            inputStates={states}
          />
        ))}
      </div>
    );
  },
};
