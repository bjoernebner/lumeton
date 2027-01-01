import type { Meta, StoryObj } from '@storybook/react-vite';
import { ENGINE_CATALOG } from '../../../.storybook/engineCatalog';
import { PULSE } from '../../../.storybook/example/effects';
import type { Form } from '../../protocol/wireTypes';
import { graphModel } from './graphModel';
import { NO_WIRE } from './graphWiring';
import { PlaceBlock } from './PlaceBlock';

function placeOf(form: Form) {
  const { place, pluggedResults } = graphModel(
    {
      ...PULSE,
      nodes: PULSE.nodes.map((node) => (node.place ? { ...node, place: { form } } : node)),
    },
    ENGINE_CATALOG,
  );
  if (!place) throw new Error('The example effect has no Place.');
  return { card: place, wiring: { wire: NO_WIRE, pluggedResults, onResultPointerDown: () => {} } };
}

const meta = {
  title: 'Organisms/Effect/PlaceBlock',
  component: PlaceBlock,
  parameters: { layout: 'centered' },
  args: {
    ...placeOf('line'),
    forms: ENGINE_CATALOG.place.forms,
    selected: false,
    readOnly: false,
    onPress: () => {},
    onSetForm: () => {},
  },
  render: (args) => (
    <div
      style={{
        width: 'var(--ui-graph-rail-w)',
        padding: '10px 8px 10px 10px',
        boxSizing: 'border-box',
      }}
    >
      <PlaceBlock {...args} />
    </div>
  ),
} satisfies Meta<typeof PlaceBlock>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Line: Story = {};

/** No results, because all lights are the same. */
export const Point: Story = { args: placeOf('point') };

export const Area: Story = { args: placeOf('area') };

export const Selected: Story = { args: { selected: true } };

export const ReadOnly: Story = { args: { readOnly: true } };
