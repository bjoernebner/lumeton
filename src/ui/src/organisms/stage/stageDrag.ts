import type { StageBox } from '../../protocol/wireTypes';
import type { StageContent } from './stageContent';
import type { PartPose, PlacedFixture } from './stageInteraction';

/**
 * The change a drag would make. Only the scene draws it, until the engine publishes the show with it or
 * refuses it.
 */
export type StageDraft =
  | { readonly kind: 'fixtures'; readonly placed: readonly PlacedFixture[] }
  | { readonly kind: 'part'; readonly partId: string; readonly pose: PartPose }
  | {
      readonly kind: 'zoneBox';
      /** Kept because another zone may be shown when the drag ends. */
      readonly zoneId: string;
      readonly grabbed: StageBox;
      readonly box: StageBox;
    };

/**
 * A function begins the drag at the press (`fixtureDrag`, `gizmoDrag`, `zoneBoxDrag`), `draftAt` follows the
 * pointer, and the scene ends every drag with one put.
 */
export interface StageDrag {
  /** Null where the pointer aims at no possible place. */
  draftAt(event: PointerEvent, content: StageContent): StageDraft | null;
}
