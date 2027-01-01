import type { Meta, StoryObj } from '@storybook/react-vite';
import { pressFirstButton } from '../../.storybook/play';
import { MenuItem } from '../atoms/MenuItem';
import { MenuRule } from '../atoms/MenuRule';
import { BrowserRow } from './BrowserRow';
import { ChoiceList, ChoiceMark } from './ChoiceList';

const PROGRAMS = ['Deep House', 'Sports Rock', 'Encore'];

const meta = {
  title: 'Molecules/Lists/ChoiceList',
  component: ChoiceList,
  parameters: { layout: 'centered' },
  args: {
    name: 'Deep House',
    title: 'Program',
    ariaLabel: 'Program',
    children: (close: () => void) => (
      <>
        <ul className="tree-list">
          {PROGRAMS.map((program) => (
            <li key={program}>
              <BrowserRow
                leading={<ChoiceMark chosen={program === 'Deep House'} />}
                label={program}
                onSelect={close}
                rightClickSelects={false}
                menuItems={[{ label: 'Delete', deletes: true, onSelect: () => {} }]}
              />
            </li>
          ))}
        </ul>
        <MenuRule />
        <MenuItem onSelect={() => {}}>+ program</MenuItem>
      </>
    ),
  },
} satisfies Meta<typeof ChoiceList>;
export default meta;
type Story = StoryObj<typeof meta>;

/** The list ends with an entry that adds a program. */
export const Programs: Story = {};

export const Open: Story = { play: pressFirstButton };

/** Told apart by a number. */
export const SameNames: Story = {
  args: { name: 'Encore', number: 2 },
};

/** The key keeps its width. */
export const LongName: Story = {
  args: { name: 'The Long Way Home, extended version' },
  decorators: [
    (Story) => (
      <div style={{ width: 140, display: 'grid' }}>
        <Story />
      </div>
    ),
  ],
};
