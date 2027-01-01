import type { Meta, StoryObj } from '@storybook/react-vite';
import { inExampleShow } from '../../../.storybook/example/inExampleShow';
import {
  BACK_COLOR,
  DEEP_HOUSE,
  FRONT_DIM,
  HEADS_LOOK,
  SHOW_MESSAGE,
  trackOf,
} from '../../../.storybook/example/show';
import { ownFrame } from '../../../.storybook/ownFrame';
import { CLIP_GAP, ROW_H, UNFOLDED_ROWS } from '../../lib/rowGeometry';
import type { Group } from '../../protocol/wireTypes';
import { tempoMapOf } from '../../show/tempoMap';
import { ClipBlock, type ClipLaneLook } from './ClipBlock';

const BEAT_PX = 14;

/** At the left edge of the track. */
function blockOf(group: Group, clipId: string, look: Partial<ClipLaneLook> = {}) {
  const track = trackOf(group);
  const placed = track.arrangementClips.find((item) => item.clip.id === clipId);
  if (!placed) throw new Error(`The example program has no clip "${clipId}".`);
  const rows = look.unfolded ? UNFOLDED_ROWS.standard : 1;
  return {
    placed: { ...placed, start: 0 },
    look: {
      trackId: track.id,
      group,
      beatPx: BEAT_PX,
      map: tempoMapOf(SHOW_MESSAGE.tempoMaps, DEEP_HOUSE),
      blockHeight: rows * ROW_H - CLIP_GAP,
      unfolded: false,
      silent: false,
      overridden: false,
      ...look,
    },
  };
}

const meta = {
  title: 'Organisms/Arrange/ClipBlock',
  component: ClipBlock,
  parameters: { layout: 'centered', ...ownFrame(160) },
  args: {
    ...blockOf(FRONT_DIM, 'pump'),
    selected: false,
    isDropTarget: false,
    onPress: () => {},
    dragHandlers: { onPointerMove: () => {}, onPointerUp: () => {}, onPointerCancel: () => {} },
    onMenu: () => {},
  },
  render: (args) => (
    <div
      style={{
        position: 'relative',
        width: args.placed.clip.length * args.look.beatPx,
        height: args.look.blockHeight + CLIP_GAP,
      }}
    >
      <ClipBlock {...args} />
    </div>
  ),
} satisfies Meta<typeof ClipBlock>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Folded: Story = { decorators: [inExampleShow()] };

/** The key beside the name picks the curve. */
export const WithCurve: Story = {
  decorators: [inExampleShow()],
  args: blockOf(FRONT_DIM, 'pump', { unfolded: true }),
};

/** The keys of the curve can be moved. */
export const Selected: Story = {
  decorators: [inExampleShow()],
  args: { ...blockOf(FRONT_DIM, 'pump', { unfolded: true }), selected: true },
};

export const WithoutCurve: Story = {
  decorators: [inExampleShow()],
  args: blockOf(BACK_COLOR, 'cyan-to-magenta', { unfolded: true }),
};

export const FadeIn: Story = {
  decorators: [inExampleShow()],
  args: blockOf(FRONT_DIM, 'front-glow'),
};

/** The track is muted. */
export const Silent: Story = {
  decorators: [inExampleShow()],
  args: blockOf(FRONT_DIM, 'pump', { unfolded: true, silent: true }),
};

/** A pad plays on the track instead. */
export const Overridden: Story = {
  decorators: [inExampleShow()],
  args: blockOf(FRONT_DIM, 'pump', { unfolded: true, overridden: true }),
};

export const Scene: Story = {
  decorators: [inExampleShow()],
  args: blockOf(HEADS_LOOK, 'look-open'),
};

/** A dragged effect would replace the content. */
export const DropTarget: Story = { decorators: [inExampleShow()], args: { isDropTarget: true } };
