import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { ENGINE_CATALOG } from '../../.storybook/engineCatalog';
import type { ModeAxis } from '../protocol/wireTypes';
import { axisOptions, directionOptions } from '../lib/modeAxes';
import { ModeAxisRow } from './ModeAxisRow';

const AXES = axisOptions(ENGINE_CATALOG, 'grid');
const DIRECTIONS = directionOptions(ENGINE_CATALOG);

const meta = {
  title: 'Molecules/Controls/ModeAxisRow',
  component: ModeAxisRow,
  args: {
    number: 'x',
    value: { axis: 'column', direction: 'forward' },
    axes: AXES,
    directions: DIRECTIONS,
    onChange: () => {},
  },
  render: function Render(args) {
    const [value, setValue] = useState<ModeAxis>(args.value);
    return (
      <div style={{ width: 272, background: 'var(--ui-panel)' }}>
        <ModeAxisRow
          {...args}
          value={value}
          onChange={(axis, direction) => {
            const picked = AXES.find((item) => item.value === axis);
            const way = DIRECTIONS.find((item) => item.value === direction);
            if (picked && way) {
              setValue({
                axis: picked.value as ModeAxis['axis'],
                direction: way.value as ModeAxis['direction'],
              });
            }
          }}
        />
      </div>
    );
  },
} satisfies Meta<typeof ModeAxisRow>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

/** The middle reads 0, both ends 1. */
export const CenterOut: Story = {
  args: { number: 'y', value: { axis: 'height', direction: 'centerOut' } },
};
