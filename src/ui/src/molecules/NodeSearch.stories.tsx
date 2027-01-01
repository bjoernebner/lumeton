import type { Meta, StoryObj } from '@storybook/react-vite';
import { ownFrame } from '../../.storybook/ownFrame';
import { fn } from 'storybook/test';
import { ENGINE_CATALOG } from '../../.storybook/engineCatalog';
import { NodeSearch } from './NodeSearch';

const meta = {
  title: 'Molecules/Menus/NodeSearch',
  component: NodeSearch,
  parameters: { layout: 'fullscreen', ...ownFrame(580) },
  args: {
    left: 24,
    top: 24,
    catalog: ENGINE_CATALOG,
    wire: null,
    onPick: fn(),
    onDropWire: fn(),
    onClose: fn(),
  },
  decorators: [
    (Story) => (
      <div style={{ height: 560, background: 'var(--ui-panel-ground)', position: 'relative' }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof NodeSearch>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Every node type by category. */
export const Everything: Story = {};

/** A percent wire was dropped on the canvas: matching nodes first, the rest folded. */
export const TakesPercent: Story = {
  args: { wire: { direction: 'takes', kind: 'percent' } },
};

/** Dragged from the Index of a chase: nodes that give the index of a light. */
export const GivesIndex: Story = {
  args: { wire: { direction: 'gives', kind: 'lightIndex' } },
};
