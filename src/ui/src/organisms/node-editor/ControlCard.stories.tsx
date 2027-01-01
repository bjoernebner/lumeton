import type { Meta, StoryObj } from '@storybook/react-vite';
import { COLOR, PULSE } from '../../../.storybook/example/effects';
import { ENGINE_CATALOG } from '../../../.storybook/engineCatalog';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { ownFrame } from '../../../.storybook/ownFrame';
import type { Effect } from '../../protocol/wireTypes';
import { ControlCard } from './ControlCard';
import { graphModel } from './graphModel';
import { NO_WIRE } from './graphWiring';
import { railLayout } from './railLayout';

function controlOf(effect: Effect, nodeId: string) {
  const graph = graphModel(effect, ENGINE_CATALOG);
  const card = graph.cardById.get(nodeId);
  if (!card?.control) throw new Error(`The example effect has no Control "${nodeId}".`);
  return {
    card,
    control: card.control,
    live: graph.liveIds.has(nodeId),
    parameterNumbers: graph.parameterNumbers,
    wiring: { wire: NO_WIRE, pluggedResults: graph.pluggedResults, onResultPointerDown: () => {} },
  };
}

const EVERY_KIND: Effect = {
  id: 'every-kind',
  name: 'Every kind',
  type: 'dim',
  nodes: ENGINE_CATALOG.control.kinds.map(({ kind, parameters }) => ({
    id: kind,
    type: 'Control',
    control: {
      kind,
      parameters: parameters.map((parameter) => ({
        id: `${kind}-${parameter.name}`,
        name: parameter.name,
        default: parameter.default,
      })),
    },
  })),
  output: {},
};

/** With room for the sockets, which stand out. */
const RAIL = {
  position: 'relative',
  width: 'var(--ui-graph-rail-w)',
  padding: '10px 8px 10px 10px',
  boxSizing: 'border-box',
} as const;

const meta = {
  title: 'Organisms/Effect/ControlCard',
  component: ControlCard,
  parameters: { layout: 'centered', ...ownFrame(160) },
  args: {
    ...controlOf(PULSE, 'pulse-size-control'),
    top: 0,
    selected: false,
    dragging: false,
    readOnly: false,
    onPress: () => {},
    onContextMenu: () => {},
    onRename: () => {},
    onSetDefault: () => {},
  },
  render: (args) => (
    <div style={{ ...RAIL, height: 130 }}>
      <div style={{ position: 'relative' }}>
        <ControlCard {...args} />
      </div>
    </div>
  ),
} satisfies Meta<typeof ControlCard>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Level: Story = { decorators: [inExampleShow()] };

/** Phase and step from one duration. */
export const BeatCycle: Story = {
  decorators: [inExampleShow()],
  args: controlOf(PULSE, 'pulse-rate-control'),
};

/** Two parameters, so two names. */
export const Color: Story = {
  decorators: [inExampleShow()],
  args: controlOf(COLOR, 'color-control'),
};

export const Selected: Story = { decorators: [inExampleShow()], args: { selected: true } };

/** Reaches no output. */
export const DeadBranch: Story = { decorators: [inExampleShow()], args: { live: false } };

export const Renaming: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'effect', inlineRenameId: 'pulse-size' } })],
};

export const ReadOnly: Story = { decorators: [inExampleShow()], args: { readOnly: true } };

/** In the order of the menu. */
export const EveryKind: Story = {
  decorators: [inExampleShow()],
  parameters: ownFrame(760),
  render: (args) => {
    const { controls } = graphModel(EVERY_KIND, ENGINE_CATALOG);
    const { tops, height } = railLayout(controls, null);
    return (
      <div style={RAIL}>
        <div style={{ position: 'relative', height }}>
          {controls.map((card) => (
            <ControlCard
              key={card.id}
              {...args}
              {...controlOf(EVERY_KIND, card.id)}
              live
              top={tops.get(card.id) ?? 0}
            />
          ))}
        </div>
      </div>
    );
  },
};
