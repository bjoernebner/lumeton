import { useMemo } from 'react';
import type { FixtureOrientation } from '../../lib/beamDirection';
import {
  fixtureLabel,
  findCapabilityInstance,
  fixtureDisplayKind,
  fixtureTypeOf,
  type FixtureDisplayKind,
} from '../../show/fixtureDisplay';
import {
  type FixtureDrawing,
  type GoboPictures,
  goboPicturesOf,
  fixtureDrawing,
} from '../../show/fixtureDrawing';
import { groupGridOf } from '../../show/showLookup';
import type { FixtureType, SourceFileState, Stage } from '../../protocol/wireTypes';
import { useEngineStore } from '../../state/connectedStores';
import { useActiveStage, useSelection } from '../../state/useShowViews';

/**
 * A `moving` fixture aims its beam by pan and tilt, a `fixed` one beams along its mounting, and an `untyped`
 * one is drawn as a ghost.
 */
export type FixtureBodyKind = 'moving' | 'fixed' | 'untyped';

/** Positions are in meters in stage coordinates. */
export interface StageFixture extends FixtureOrientation {
  readonly id: string;
  readonly label: string;
  /** Shown where the full label has no room. Null for a fixture type on its own. */
  readonly number: number | null;
  readonly body: FixtureBodyKind;
  /** Null for an untyped fixture. */
  readonly drawing: FixtureDrawing | null;
  readonly x: number;
  readonly y: number;
  readonly z: number;
}

export interface StageContent {
  readonly width: number;
  readonly depth: number;
  /** 0 for a fixture type alone, which has a line grid through the origin instead of a floor and a volume. */
  readonly height: number;
  readonly fixtures: readonly StageFixture[];
}

/** A moving fixture throws a spot, every other one a wash. */
export const BEAM_HALF_ANGLE_DEG: Record<FixtureBodyKind, number> = {
  moving: 7,
  fixed: 13,
  untyped: 0,
};

function bodyKind(kind: FixtureDisplayKind): FixtureBodyKind {
  if (kind === 'untyped') return 'untyped';
  return kind === 'motion' ? 'moving' : 'fixed';
}

/** In meters. */
const GRID_AROUND_TYPE_M = 0.2;

/** The last result, so the next call can reuse what did not change. */
interface ContentMemory {
  readonly stage: Stage;
  readonly sourceFiles: readonly SourceFileState[];
  readonly factoryGobos: GoboPictures;
  readonly content: StageContent;
}

/**
 * By fixture type, together with the pictures they were drawn with. An unchanged type keeps its objects when
 * the show is published again.
 */
const drawings = new WeakMap<FixtureType, { pictures: GoboPictures; drawing: FixtureDrawing }>();

function drawingOf(fixtureType: FixtureType, pictures: GoboPictures): FixtureDrawing {
  const known = drawings.get(fixtureType);
  if (known && known.pictures === pictures) return known.drawing;
  const drawing = fixtureDrawing(fixtureType, pictures);
  drawings.set(fixtureType, { pictures, drawing });
  return drawing;
}

/**
 * The type at its own coordinates, unrotated and hanging, with its origin on 0/0/0. `pictures` come from
 * `goboPicturesOf`.
 */
export function fixtureTypeContent(fixtureType: FixtureType, pictures: GoboPictures): StageContent {
  const drawing = drawingOf(fixtureType, pictures);
  const { min, max } = drawing.box;
  const side = 2 * Math.ceil(Math.max(-min.x, max.x, -min.y, max.y) + GRID_AROUND_TYPE_M);
  return {
    width: side,
    depth: side,
    height: 0,
    fixtures: [
      {
        id: fixtureType.id,
        label: fixtureType.name,
        number: null,
        body: 'fixed',
        drawing,
        x: 0,
        y: 0,
        z: 0,
        rotationXDeg: 0,
        rotationYDeg: 0,
        rotationZDeg: 0,
      },
    ],
  };
}

/**
 * Both stages ask for the same content, so it is computed once. An unchanged fixture keeps its object, so the
 * 3D stage rebuilds only what changed.
 */
let memory: ContentMemory | null = null;

function sameFixture(a: StageFixture, b: StageFixture): boolean {
  return (
    a.id === b.id &&
    a.label === b.label &&
    a.number === b.number &&
    a.body === b.body &&
    a.drawing === b.drawing &&
    a.x === b.x &&
    a.y === b.y &&
    a.z === b.z &&
    a.rotationXDeg === b.rotationXDeg &&
    a.rotationYDeg === b.rotationYDeg &&
    a.rotationZDeg === b.rotationZDeg
  );
}

function stageContent(
  stage: Stage,
  sourceFiles: readonly SourceFileState[],
  factoryGobos: GoboPictures,
): StageContent {
  const last = memory;
  if (
    last &&
    last.stage === stage &&
    last.sourceFiles === sourceFiles &&
    last.factoryGobos === factoryGobos
  )
    return last.content;
  const fixtureTypes = stage.fixtureTypes;
  const lastFixtures = new Map(last?.content.fixtures.map((fixture) => [fixture.id, fixture]));
  const fixtures: StageFixture[] = [];
  for (const fixture of stage.fixtures) {
    const fixtureType = fixtureTypeOf(fixtureTypes, fixture);
    const kind = fixtureDisplayKind(fixture, fixtureType);
    const body = bodyKind(kind);
    const drawn: StageFixture = {
      id: fixture.id,
      label: fixtureLabel(fixture, fixtureTypes),
      number: fixture.number,
      body,
      drawing:
        fixtureType && body !== 'untyped'
          ? drawingOf(fixtureType, goboPicturesOf(fixtureType, sourceFiles, factoryGobos))
          : null,
      x: fixture.x,
      y: fixture.y,
      z: fixture.z,
      rotationXDeg: fixture.rotationXDeg,
      rotationYDeg: fixture.rotationYDeg,
      rotationZDeg: fixture.rotationZDeg,
    };
    const kept = lastFixtures.get(fixture.id);
    fixtures.push(kept && sameFixture(kept, drawn) ? kept : drawn);
  }
  const content = {
    width: stage.width,
    depth: stage.depth,
    height: stage.height,
    fixtures,
  };
  memory = { stage, sourceFiles, factoryGobos, content };
  return content;
}

/**
 * The stage of the show or a library stage. Computed again only when the stage or the pictures of its
 * types change.
 */
export function useStageContent(stage: Stage): StageContent {
  const sourceFiles = useEngineStore((s) => s.sourceFiles);
  const factoryGobos = useEngineStore((s) => s.factoryGobos);
  return useMemo(
    () => stageContent(stage, sourceFiles, factoryGobos),
    [stage, sourceFiles, factoryGobos],
  );
}

/** The fixture of the selected cell in a group grid. */
export function useMarkedFixtureIds(): ReadonlySet<string> {
  const selection = useSelection();
  const cell = selection?.kind === 'cell' ? selection : null;
  const stage = useActiveStage();
  return useMemo(() => {
    const instanceId = cell && groupGridOf(stage, cell.groupId)?.cells[cell.cell];
    const inCell = instanceId ? findCapabilityInstance(stage.fixtures, instanceId) : null;
    return new Set(inCell ? [inCell.fixture.id] : []);
  }, [cell, stage]);
}
