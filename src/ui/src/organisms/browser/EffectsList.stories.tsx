import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { PULSE } from '../../../.storybook/example/effects';
import { selectedIn } from '../../../.storybook/example/selectedIn';
import { SHOW_MESSAGE } from '../../../.storybook/example/show';
import { ownFrame } from '../../../.storybook/ownFrame';
import { effectForm } from '../../show/effectGraph';
import type { ShowEffectRow } from './effectRows';
import { EffectsList } from './EffectsList';

const ROWS: ShowEffectRow[] = SHOW_MESSAGE.show.effects.map((effect) => ({
  id: effect.id,
  name: effect.name,
  kind: effect.type,
  form: effectForm(effect) ?? 'point',
  effect,
}));

const meta = {
  title: 'Organisms/Browser/EffectsList',
  component: EffectsList,
  parameters: { layout: 'centered', ...ownFrame(200) },
  args: { rows: ROWS, numbers: new Map(), onHover: () => {} },
  decorators: [
    (Story) => (
      <div style={{ width: 216 }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof EffectsList>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = { decorators: [inExampleShow()] };

export const Selected: Story = {
  decorators: [
    inExampleShow({
      ui: selectedIn('arrange', { kind: 'effect', effectId: PULSE.id }),
    }),
  ],
};

/** The bar marks the open effect. */
export const OpenInEffect: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'effect', openEffectId: PULSE.id } })],
};

/** An input needs a wire. */
export const Missing: Story = {
  decorators: [
    inExampleShow({
      show: (message) => ({
        ...message,
        missingPins: [
          { effectId: PULSE.id, pin: { node: { nodeId: 'pulse-sine', pin: 'phase' } } },
        ],
      }),
    }),
  ],
};

export const Renaming: Story = {
  decorators: [inExampleShow({ ui: { inlineRenameId: PULSE.id } })],
};
