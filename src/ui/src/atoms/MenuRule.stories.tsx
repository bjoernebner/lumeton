import type { Meta, StoryObj } from '@storybook/react-vite';
import { MenuItem } from './MenuItem';
import { MenuRule } from './MenuRule';

const meta = {
  title: 'Atoms/Menus/MenuRule',
  component: MenuRule,
  parameters: { layout: 'centered' },
  decorators: [
    (Story) => (
      <div className="context-menu" style={{ position: 'static', width: 200 }}>
        <MenuItem onSelect={() => {}}>Duplicate</MenuItem>
        <Story />
        <MenuItem onSelect={() => {}}>Delete</MenuItem>
      </div>
    ),
  ],
} satisfies Meta<typeof MenuRule>;
export default meta;
type Story = StoryObj<typeof meta>;

export const BeforeDelete: Story = {};
