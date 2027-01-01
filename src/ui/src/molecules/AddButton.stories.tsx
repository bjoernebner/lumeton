import type { Meta, StoryObj } from '@storybook/react-vite';
import { pressFirstButton } from '../../.storybook/play';
import { TypeSymbol } from '../atoms/TypeSymbol';
import { AddButton } from './AddButton';

const meta = {
  title: 'Molecules/Lists/AddButton',
  component: AddButton,
  parameters: { layout: 'centered' },
  args: { title: 'New zone', action: { add: () => {} } },
} satisfies Meta<typeof AddButton>;
export default meta;
type Story = StoryObj<typeof meta>;

/** With one kind of thing `+` adds it at once. */
export const AddsAtOnce: Story = {};

/** With several kinds `+` opens a menu. */
export const WithMenu: Story = {
  args: {
    title: 'New group',
    action: {
      items: [
        { label: 'Dim', icon: <TypeSymbol type="dim" />, onSelect: () => {} },
        { label: 'Color', icon: <TypeSymbol type="color" />, onSelect: () => {} },
        { label: 'Motion', icon: <TypeSymbol type="motion" />, onSelect: () => {} },
      ],
    },
  },
  play: pressFirstButton,
};

/** Which DMX mode of a file to take, asked where the menu was. */
export const WithChoice: Story = {
  args: {
    title: 'New type',
    action: { items: [{ label: 'From File…', onSelect: () => {} }] },
    choice: {
      heading: 'JDC 1.gdtf',
      items: [
        { label: 'Mode 1 Compressed Pro', detail: '14ch', onSelect: () => {} },
        { label: 'Mode 2 Normal', detail: '23ch', onSelect: () => {} },
      ],
      onClose: () => {},
    },
  },
  play: pressFirstButton,
};

/** The tooltip says why. */
export const Disabled: Story = {
  args: { title: 'A show has at most 64 groups', disabled: true },
};
