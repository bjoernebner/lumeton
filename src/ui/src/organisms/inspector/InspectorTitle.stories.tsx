import type { Meta, StoryObj } from '@storybook/react-vite';
import { PULSE } from '../../../.storybook/example/effects';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import { BACK_DIM, FRONT_DIM, trackOf } from '../../../.storybook/example/show';
import { CLUB_STAGE, SPOT } from '../../../.storybook/example/stage';
import { ownFrame } from '../../../.storybook/ownFrame';
import { inspectorNameId } from '../../lib/inspectorNameId';
import { WorkspaceBar } from '../../molecules/WorkspaceBar';
import { trackClips } from '../../show/trackClips';
import type { InspectorSubject } from './inspectorSubject';
import { InspectorTitle } from './InspectorTitle';

function pumpClip(): InspectorSubject {
  const track = trackOf(FRONT_DIM);
  const clip = trackClips(track).find((item) => item.id === 'pump');
  if (!clip) throw new Error('The example program has no clip "pump".');
  return { kind: 'clip', track, group: FRONT_DIM, clip };
}

const meta = {
  title: 'Organisms/Inspector/InspectorTitle',
  component: InspectorTitle,
  parameters: { layout: 'centered', ...ownFrame(80) },
  args: { subject: null },
  render: (args) => (
    <div style={{ width: 272 }}>
      <WorkspaceBar dock={{ side: 'right', label: 'inspector', onFold: () => {} }}>
        <InspectorTitle {...args} />
      </WorkspaceBar>
    </div>
  ),
} satisfies Meta<typeof InspectorTitle>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Clip: Story = { decorators: [inExampleShow()], args: { subject: pumpClip() } };

/** Outside of `assign` the name is a link. */
export const Group: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'arrange' } })],
  args: { subject: { kind: 'group', group: BACK_DIM } },
};

export const Effect: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'effect' } })],
  args: { subject: { kind: 'effect', effect: PULSE, nodeIds: [], fromLibrary: false } },
};

/** Read-only. */
export const LibraryEffect: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'effect' } })],
  args: { subject: { kind: 'effect', effect: PULSE, nodeIds: [], fromLibrary: true } },
};

export const Renaming: Story = {
  decorators: [
    inExampleShow({ ui: { workspace: 'effect', inlineRenameId: inspectorNameId(PULSE.id) } }),
  ],
  args: { subject: { kind: 'effect', effect: PULSE, nodeIds: [], fromLibrary: false } },
};

export const FixtureType: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'patch', patchMode: 'type' } })],
  args: {
    subject: { kind: 'fixtureType', fixtureType: SPOT, inside: null, fromLibrary: false },
  },
};

export const Stage: Story = {
  decorators: [inExampleShow({ ui: { workspace: 'patch' } })],
  args: {
    subject: { kind: 'stage', id: CLUB_STAGE.id, name: CLUB_STAGE.name, fromLibrary: false },
  },
};

export const Nothing: Story = { decorators: [inExampleShow()] };
