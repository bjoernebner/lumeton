import type { FixtureOrientation } from '../../lib/beamDirection';
import type { AxisDegrees, AxisLengths, StageBox, StagePoint } from '../../protocol/wireTypes';
import type { LightFill } from '../../show/groupFill';
import type { Picked } from '../../show/lampPick';
import type { StageView } from '../../state/uiLayout';

/**
 * What the pointer does on the stage. On the big stages a click picks a whole fixture, a frame drawn with the
 * left button picks the lamps whose middle is inside, and Ctrl adds or takes out. The right and the middle
 * button move the camera.
 */
export type StageInteraction =
  | {
      readonly kind: 'moveFixtures';
      pickView(view: StageView): void;
      selectFixture(fixtureId: string): void;
      /** By a frame or Ctrl, which `toggles`; empty when a frame caught nothing. */
      pickLamps(reached: readonly Picked[], toggles: boolean): void;
      openFixtureType(fixtureId: string): void;
      /** At the end of a drag. `refused` drops the draft when the engine rejects the put. */
      placeFixtures(placed: readonly PlacedFixture[], refused: () => void): void;
    }
  | {
      /**
       * Picks up fixtures and lamps to carry them into the open group. The stage shows what the group holds,
       * without light. The zone's box can be selected at its edge and sized by its handles.
       */
      readonly kind: 'fillGroup';
      pickView(view: StageView): void;
      /** Empty for a click on free stage. */
      pickLamps(reached: readonly Picked[], toggles: boolean): void;
      /** At the start of a drag on a fixture. */
      carryFixture(fixtureId: string): void;
      /** Null for `All`. */
      selectZone(zoneId: string | null): void;
      /** In window coordinates. */
      openFixtureMenu(fixtureId: string, at: { x: number; y: number }): void;
      /** In window coordinates. */
      openZoneMenu(zoneId: string | null, at: { x: number; y: number }): void;
      /** At the end of a drag; `refused` as in `placeFixtures`. */
      placeZoneBox(zoneId: string, box: StageBox, refused: () => void): void;
    }
  | {
      /** Shows the light and changes nothing. A click or the menu picks what the FX Chain explains. */
      readonly kind: 'showLight';
      /** False on a library stage, which has no light. */
      readonly playsShow: boolean;
      pickView(view: StageView): void;
      pickFixture(fixtureId: string): void;
      /** By a frame or Ctrl, which `toggles`; empty when a frame caught nothing. */
      pickLamps(reached: readonly Picked[], toggles: boolean): void;
      /** In window coordinates. */
      openFixtureMenu(fixtureId: string, at: { x: number; y: number }): void;
    }
  | {
      /** Only the light, without pointer, camera, names or axis cross. */
      readonly kind: 'watch';
    }
  | {
      /** Picks parts of the one fixture on the stage, whose lenses are all bright. */
      readonly kind: 'pickParts';
      pickView(view: StageView): void;
      /** `partId` is null for the fixture itself. */
      selectPart(fixtureId: string, partId: string | null): void;
      /** At the end of a gizmo drag; `refused` as in `placeFixtures`. Without it there is no gizmo. */
      placePart?(fixtureId: string, partId: string, pose: PartPose, refused: () => void): void;
    };

/** Drawn with a strong box. */
export interface StageSelection {
  readonly fixtureId: string | null;
  /** Whole fixtures, or parts of them. The gizmo of `patch` stands on the whole fixtures. */
  readonly lamps: readonly Picked[];
  /** Null for the fixture itself. */
  readonly partId: string | null;
  /** The fixtures that listen on the DMX address held in the map. */
  readonly markedFixtureIds: ReadonlySet<string>;
}

export interface StageFill {
  /** By fixture id, with one entry per light in the order of the Live preview. */
  readonly lights: ReadonlyMap<string, readonly LightFill[]>;
  /** As `normalizedPicks`. */
  readonly grabbed: readonly Picked[];
  /** The color of the open group. */
  readonly color: string | null;
}

export type FixturePose = StagePoint & FixtureOrientation;

/** At the end of a drag. */
export interface PlacedFixture {
  readonly fixtureId: string;
  readonly pose: FixturePose;
}

/** In the axes of the parent. */
export interface PartPose {
  readonly offset: AxisLengths;
  readonly rotation: AxisDegrees;
}
