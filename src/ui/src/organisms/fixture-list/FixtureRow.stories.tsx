import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { CLUB_STAGE } from '../../../.storybook/example/stage';
import { ownFrame } from '../../../.storybook/ownFrame';
import type { CheckAnswer } from '../../show/checkAnswers';
import { fixtureTypeOf } from '../../show/fixtureDisplay';
import { pickTreeOf } from '../../show/lampPick';
import { NO_CHECK } from '../../state/uiSlices/checkSlice';
import { FixtureRow } from './FixtureRow';
import type { RowPicking } from './listPick';

function rowOf(fixtureId: string) {
  const fixture = CLUB_STAGE.fixtures.find((item) => item.id === fixtureId);
  if (!fixture) throw new Error(`Club Stage has no fixture "${fixtureId}".`);
  return { fixture, fixtureType: fixtureTypeOf(CLUB_STAGE.fixtureTypes, fixture) };
}

const checkedAs = (answer: CheckAnswer) => ({
  ...NO_CHECK,
  answers: { [CLUB_STAGE.id]: { 'spot-7': answer } },
});

const NOTHING_PICKED: RowPicking = {
  isPicked: () => false,
  isFixtureTouched: () => false,
  isPickedHere: () => false,
  click: () => {},
  press: () => {},
  menuItems: () => [],
};

const FITTING = new Set(['par-3/par-color', 'par-3/par-dim']);

const meta = {
  title: 'Organisms/Patch/FixtureRow',
  component: FixtureRow,
  parameters: { layout: 'centered', ...ownFrame(180) },
  args: {
    scope: { use: 'build', stage: CLUB_STAGE, fill: null, tree: pickTreeOf(CLUB_STAGE) },
    row: rowOf('spot-7'),
    picking: NOTHING_PICKED,
  },
  render: (args) => (
    <ul style={{ width: 264, margin: 0, padding: 0, listStyle: 'none' }}>
      <FixtureRow {...args} />
    </ul>
  ),
} satisfies Meta<typeof FixtureRow>;
export default meta;
type Story = StoryObj<typeof meta>;

export const InPatch: Story = { decorators: [inExampleShow({ ui: { workspace: 'patch' } })] };

export const Selected: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'patch' } })],
  args: { picking: { ...NOTHING_PICKED, isPicked: () => true } },
};

export const Open: Story = {
  decorators: [
    inExampleShow({ ui: { workspace: 'patch', browserExpandedRows: new Set(['spot-7']) } }),
  ],
};

/** It shares channels with another fixture. */
export const PatchProblem: Story = {
  decorators: [
    inExampleShow({
      ui: { workspace: 'patch' },
      show: (message) => ({
        ...message,
        fixturePatches: message.fixturePatches.map((patch) =>
          patch.fixtureId === 'spot-7'
            ? {
                ...patch,
                problem: { kind: 'overlap', firstAddress: 105, fixtureIds: ['spot-8'] },
              }
            : patch,
        ),
      }),
    }),
  ],
};

export const CheckedOk: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'patch', check: checkedAs('asOnStage') } })],
};

/** The tooltip names the problem. */
export const CheckedNotInOrder: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'patch', check: checkedAs('none') } })],
};

/** In `assign`: colored what the group holds, white what it could take. */
export const FillsAGroup: Story = {
  decorators: [
    inExampleShow({ ui: { workspace: 'assign', browserExpandedRows: new Set(['par-3']) } }),
  ],
  args: {
    row: rowOf('par-3'),
    scope: {
      use: 'fill',
      stage: CLUB_STAGE,
      fill: {
        none: 'No Color on Club Stage',
        color: 'var(--ui-accent-red)',
        held: new Set(['par-3/par-color']),
        fitting: FITTING,
      },
      tree: pickTreeOf(CLUB_STAGE, FITTING),
    },
  },
};
