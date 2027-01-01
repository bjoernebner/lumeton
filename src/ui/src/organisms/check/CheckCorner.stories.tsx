import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { DMX_INTERFACE } from '../../../.storybook/example/live';
import { CLUB_STAGE } from '../../../.storybook/example/stage';
import { ownFrame } from '../../../.storybook/ownFrame';
import { checkedFixtures, type CheckAnswers } from '../../show/checkAnswers';
import { NO_CHECK, type FixtureCheck } from '../../state/uiSlices/checkSlice';
import { CheckCorner } from './CheckCorner';

/** The check of Club Stage with these answers. */
const withAnswers = (answers: CheckAnswers, check: Partial<FixtureCheck> = {}) =>
  inExampleShow({
    ui: {
      workspace: 'patch',
      check: { ...NO_CHECK, answers: { [CLUB_STAGE.id]: answers }, ...check },
    },
  });

const ALL_AS_ON_STAGE: CheckAnswers = Object.fromEntries(
  checkedFixtures(CLUB_STAGE).map(({ fixture }) => [fixture.id, 'asOnStage']),
);

const meta = {
  title: 'Organisms/Patch/CheckCorner',
  component: CheckCorner,
  parameters: { layout: 'centered', ...ownFrame(400) },
  render: () => (
    <div style={{ width: 272 }}>
      <CheckCorner />
    </div>
  ),
} satisfies Meta<typeof CheckCorner>;
export default meta;
type Story = StoryObj<typeof meta>;

export const BeforeTheStart: Story = { decorators: [withAnswers({})] };

/** Does the real fixture light up as the stage shows it? */
export const Light: Story = {
  decorators: [
    withAnswers({ 'dimmer-1': 'asOnStage' }, { fixtureId: 'dimmer-2', back: ['dimmer-1'] }),
  ],
};

/** The fixes offer the next address with room. */
export const AnotherOneLights: Story = {
  decorators: [withAnswers({ 'par-4': 'anotherOne' }, { fixtureId: 'par-4' })],
};

export const Head: Story = { decorators: [withAnswers({}, { fixtureId: 'spot-7' })] };

/** Three questions find how it hangs, and `apply` writes the rotation. */
export const HeadMovesOtherwise: Story = {
  decorators: [
    withAnswers(
      { 'spot-7': 'movesOtherwise' },
      {
        fixtureId: 'spot-7',
        mounting: { home: 'up', tilted: 'toAudience', pansAsTyped: true },
      },
    ),
  ],
};

/** No output sends the universe of the fixture. */
export const NoOutput: Story = {
  decorators: [
    inExampleShow({
      ui: { workspace: 'patch', check: { ...NO_CHECK, fixtureId: 'dimmer-1' } },
      live: { dmxOutputs: [{ ...DMX_INTERFACE, status: { state: 'notConnected' } }] },
    }),
  ],
};

/** After the end. */
export const NotInOrder: Story = {
  decorators: [withAnswers({ ...ALL_AS_ON_STAGE, 'par-4': 'none', 'spot-7': 'movesOtherwise' })],
};

export const AllInOrder: Story = { decorators: [withAnswers(ALL_AS_ON_STAGE)] };
