import type { Meta, StoryObj } from '@storybook/react-vite';
import { COLOR_GRADIENT, FAN, PULSE } from '../../../.storybook/example/effects';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { ownFrame } from '../../../.storybook/ownFrame';
import { EFFECT_PREVIEW_COLUMNS, MOTION_PREVIEW_COLUMNS } from '../../protocol/wireTypes';
import { PreviewCorner } from './PreviewCorner';

const alongLine = <T,>(columns: number, valueAt: (share: number) => T): T[] =>
  Array.from({ length: columns }, (_, cell) => valueAt(cell / (columns - 1)));

const meta = {
  title: 'Organisms/Preview/PreviewCorner',
  component: PreviewCorner,
  parameters: { layout: 'centered', ...ownFrame(340) },
  render: () => (
    <div style={{ width: 272 }}>
      <PreviewCorner />
    </div>
  ),
} satisfies Meta<typeof PreviewCorner>;
export default meta;
type Story = StoryObj<typeof meta>;

/** With the switch between stage and effect. */
export const Monitor: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'arrange' } })],
};

export const Dim: Story = {
  decorators: [
    inExampleShow({
      ui: { workspace: 'effect', openEffectId: PULSE.id },
      live: {
        effectPreview: {
          effect: { show: PULSE.id },
          form: 'line',
          columns: EFFECT_PREVIEW_COLUMNS,
          cells: {
            dim: alongLine(EFFECT_PREVIEW_COLUMNS, (share) => (1 + Math.sin(6 * share)) / 2),
          },
        },
      },
    }),
  ],
};

export const Color: Story = {
  decorators: [
    inExampleShow({
      ui: { workspace: 'effect', openEffectId: COLOR_GRADIENT.id },
      live: {
        effectPreview: {
          effect: { show: COLOR_GRADIENT.id },
          form: 'line',
          columns: EFFECT_PREVIEW_COLUMNS,
          cells: {
            color: alongLine(EFFECT_PREVIEW_COLUMNS, (share) => ({ r: share, g: 1 - share, b: 1 })),
          },
        },
      },
    }),
  ],
};

export const Motion: Story = {
  decorators: [
    inExampleShow({
      ui: { workspace: 'effect', openEffectId: FAN.id },
      live: {
        effectPreview: {
          effect: { show: FAN.id },
          form: 'line',
          columns: MOTION_PREVIEW_COLUMNS,
          cells: {
            motion: alongLine(MOTION_PREVIEW_COLUMNS, (share) => ({
              pan: 0.2 + 0.6 * share,
              tilt: 0.4,
            })),
          },
        },
      },
    }),
  ],
};
