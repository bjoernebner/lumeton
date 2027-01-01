import type { Meta, StoryObj } from '@storybook/react-vite';
import { SegmentedControl } from '../atoms/SegmentedControl';
import { RowOrDropdown } from './RowOrDropdown';
import { SelectInput } from './SelectInput';

const options = [1, 2, 5, 7, 12].map((universe) => ({
  value: String(universe),
  label: `universe ${universe}`,
}));

const meta = {
  title: 'Molecules/Lists/RowOrDropdown',
  component: RowOrDropdown,
  args: {
    // Like the universes of the DMX map.
    className: 'dmx-map-tabs',
    renderRow: () => (
      <SegmentedControl options={options} selected="7" ariaLabel="Universe" onSelect={() => {}} />
    ),
    dropdown: (
      <SelectInput
        form="key"
        value="7"
        options={options}
        ariaLabel="Universe"
        onChange={() => {}}
      />
    ),
  },
} satisfies Meta<typeof RowOrDropdown>;
export default meta;
type Story = StoryObj<typeof meta>;

const room = (width: number) => (Story: () => React.JSX.Element) => (
  <div className="workspace-bar" style={{ width }}>
    <Story />
  </div>
);

export const Fits: Story = { decorators: [room(480)] };

export const TooNarrow: Story = { decorators: [room(280)] };
