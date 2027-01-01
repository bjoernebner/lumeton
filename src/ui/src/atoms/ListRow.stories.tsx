import type { Meta, StoryObj } from '@storybook/react-vite';
import { ListRow } from './ListRow';
import { NameWithSuffix } from './NameWithSuffix';

const meta = {
  title: 'Atoms/Lists/ListRow',
  component: ListRow,
  decorators: [
    (Story) => (
      <div style={{ width: 272 }}>
        <ul className="list-rows">
          <Story />
        </ul>
      </div>
    ),
  ],
} satisfies Meta<typeof ListRow>;
export default meta;
type Story = StoryObj<typeof meta>;

/** A fixture type and the numbers of its fixtures. */
export const Default: Story = {
  args: {
    name: 'Moving Head Wash',
    value: '7-10',
    title: 'Open Moving Head Wash in type',
    onClick: () => {},
  },
};

/** A group in the color of its track. */
export const WithAccent: Story = {
  args: {
    name: <NameWithSuffix name="Back Dim" number={2} />,
    accent: 'var(--ui-accent-orange)',
    title: 'Open Back Dim in assign',
    onClick: () => {},
  },
};

/** Not a link, so it does not react to the pointer. */
export const ShownOnly: Story = {
  args: { name: 'none', value: '23, 24' },
};
