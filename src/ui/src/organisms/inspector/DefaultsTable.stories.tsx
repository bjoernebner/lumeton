import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { SPOT } from '../../../.storybook/example/stage';
import { ownFrame } from '../../../.storybook/ownFrame';
import { DefaultsTable } from './DefaultsTable';

const meta = {
  title: 'Organisms/Inspector/DefaultsTable',
  component: DefaultsTable,
  parameters: { layout: 'centered', ...ownFrame(300) },
  args: { fixtureType: SPOT },
  decorators: [inExampleShow()],
  render: (args) => (
    <div style={{ width: 272 }}>
      <DefaultsTable {...args} />
    </div>
  ),
} satisfies Meta<typeof DefaultsTable>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Two fixtures of the type hang on the stage. */
export const Spot: Story = {};

export const WithoutFixture: Story = {
  args: { fixtureType: { ...SPOT, id: 'spot-elsewhere' } },
};

/** A type of the library. */
export const ReadOnly: Story = {
  args: { readOnly: true },
};
