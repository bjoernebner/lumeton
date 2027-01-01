import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { pressFirstButton } from '../../.storybook/play';
import { DirectionGlyph } from '../atoms/DirectionGlyph';
import { PlayModeGlyph } from '../atoms/PlayModeGlyph';
import { blendModeLabel } from '../lib/blendModeLabel';
import { SelectInput, type SelectOption } from './SelectInput';

const BLEND_MODES: SelectOption[] = (
  ['override', 'lighten', 'darken', 'screen', 'additive', 'relative'] as const
).map((mode) => ({ value: mode, label: blendModeLabel(mode) }));

const meta = {
  title: 'Molecules/Controls/SelectInput',
  component: SelectInput,
  args: {
    value: 'override',
    options: BLEND_MODES,
    onChange: () => {},
    ariaLabel: 'Blend mode of Wave',
  },
  decorators: [
    (Story) => (
      <div style={{ width: 200 }}>
        <Story />
      </div>
    ),
  ],
  render: function Render(args) {
    const [value, setValue] = useState(args.value);
    return <SelectInput {...args} value={value} onChange={setValue} />;
  },
} satisfies Meta<typeof SelectInput>;
export default meta;
type Story = StoryObj<typeof meta>;

/** For Inspector, Settings and dialogs. */
export const Default: Story = {};

export const Open: Story = { play: pressFirstButton };

/** Told apart by a number. */
export const SameNames: Story = {
  args: {
    value: 'b',
    options: [
      { value: 'a', label: 'Front Dim' },
      { value: 'b', label: 'Front Dim', number: 2 },
      { value: 'c', label: 'Back Dim' },
    ],
  },
  play: pressFirstButton,
};

export const WithIcons: Story = {
  args: {
    value: 'loop',
    options: (['once', 'loop', 'next', 'previous'] as const).map((play) => ({
      value: play,
      label: play,
      icon: <PlayModeGlyph play={play} />,
    })),
  },
  play: pressFirstButton,
};

/** With a line and a faint word per part. */
export const Parts: Story = {
  args: {
    value: 'width',
    options: [
      { value: 'column', label: 'column', hint: 'group' },
      { value: 'row', label: 'row', hint: 'group' },
      { value: 'width', label: 'width', hint: 'stage', startsPart: true },
      { value: 'depth', label: 'depth', hint: 'stage' },
      { value: 'height', label: 'height', hint: 'stage' },
    ],
  },
  play: pressFirstButton,
};

/** It says why the list has nothing more. */
export const InactiveOption: Story = {
  args: {
    value: 'off',
    options: [
      { value: 'off', label: 'off' },
      { value: 'none', label: 'no MIDI input found', inactive: true },
    ],
  },
  play: pressFirstButton,
};

/** The name opens the object, the `▾` the list. */
export const Linked: Story = {
  args: {
    value: 'wash',
    options: [
      { value: 'wash', label: 'Moving Head Wash' },
      { value: 'par', label: 'RGBW PAR' },
      { value: 'bar', label: '16-Cell RGB Pixel Bar' },
    ],
    ariaLabel: 'Fixture type',
    link: { title: 'Open Moving Head Wash in type', onOpen: () => {} },
  },
};

/** The value follows a curve. */
export const Locked: Story = { args: { value: 'screen', locked: true } };

export const Disabled: Story = { args: { disabled: true } };

/** As wide as its widest option. */
export const Key: Story = {
  args: { form: 'key', steadyWidth: true, value: 'screen' },
  decorators: [
    (Story) => (
      <div style={{ display: 'flex' }}>
        <Story />
      </div>
    ),
  ],
};

/** Shows only the icon and lights up for an unusual option. */
export const Cap: Story = {
  args: {
    form: 'cap',
    lit: true,
    value: 'reverse',
    ariaLabel: 'Direction of x',
    options: [
      { value: 'forward', label: 'forward', icon: <DirectionGlyph direction="forward" /> },
      { value: 'reverse', label: 'reverse', icon: <DirectionGlyph direction="reverse" /> },
      { value: 'centerOut', label: 'center out', icon: <DirectionGlyph direction="centerOut" /> },
      { value: 'edgesIn', label: 'edges in', icon: <DirectionGlyph direction="edgesIn" /> },
    ],
  },
  decorators: [
    (Story) => (
      <div style={{ display: 'flex' }}>
        <Story />
      </div>
    ),
  ],
};
