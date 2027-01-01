import type { Meta, StoryObj } from '@storybook/react-vite';
import { rightClick } from '../../.storybook/play';
import { ColorSwatch } from '../atoms/ColorSwatch';
import { FormIcon } from '../atoms/FormIcon';
import { TypeSymbol } from '../atoms/TypeSymbol';
import { BrowserRow } from './BrowserRow';

const meta = {
  title: 'Molecules/Lists/BrowserRow',
  component: BrowserRow,
  decorators: [
    (Story) => (
      <div style={{ width: 220, background: 'var(--ui-panel)', padding: 4 }}>
        <Story />
      </div>
    ),
  ],
  args: {
    label: 'Club Stage',
    onSelect: () => {},
    onRename: () => {},
    onRenameStart: () => {},
    menuItems: [{ label: 'Delete', deletes: true, onSelect: () => {} }],
  },
} satisfies Meta<typeof BrowserRow>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

/** With the symbols of type and form. */
export const Effect: Story = {
  args: {
    label: 'Wave',
    leading: (
      <>
        <TypeSymbol type="dim" />
        <FormIcon form="line" />
      </>
    ),
  },
};

/** The name shortens, its number stays. */
export const LongName: Story = {
  args: { label: '16-Cell RGB Pixel Bar Extended', labelNumber: 2 },
};

export const Selected: Story = {
  args: { selected: true },
};

/** The bar marks the active program or the open effect, the fill the selection. */
export const Place: Story = {
  args: { isPlace: true },
};

/** With the name selected. */
export const Renaming: Story = {
  args: { renaming: true },
};

/** The second of two siblings with the same name. */
export const SiblingNumber: Story = {
  args: { label: 'Pub Stage', labelNumber: 2 },
};

/** A fixture with a patch problem. */
export const Warning: Story = {
  args: { label: 'RGBW PAR', figure: 3, warning: 'Shares channels from 1.12 with 2 RGBW PAR' },
};

/** The fixture check found everything in order. */
export const CheckedOk: Story = {
  args: { label: 'Moving Head Wash', figure: 7, checkMark: 'ok' },
};

/** The fixture check found a problem; the tooltip names it. */
export const CheckedNotInOrder: Story = {
  args: {
    label: 'Moving Head Wash',
    figure: 8,
    checkMark: 'notInOrder',
    title: 'Dim: does not light',
  },
};

export const WithMenu: Story = {
  play: ({ canvasElement }) => rightClick(canvasElement, 'button'),
};

/** An effect that needs a wire before it gives light. */
export const Missing: Story = {
  args: { label: 'Wave', leading: <TypeSymbol type="dim" />, missing: 'Sine: Phase needs a wire' },
};

/** A search hit with its folder. */
export const WithFolder: Story = {
  args: { label: 'Slow Wave', where: 'Ballads' },
};

/** A zone with the colors of the groups that hold it. */
export const WithGroupColors: Story = {
  args: {
    label: 'Center',
    trailing: ['orange', 'yellow'].map((color) => (
      <ColorSwatch key={color} className="group-color-bar" color={`var(--ui-accent-${color})`} />
    )),
  },
};
