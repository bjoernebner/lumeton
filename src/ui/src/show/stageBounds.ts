import type { Fixture, Stage, StagePoint } from '../protocol/wireTypes';
import { clamp } from '../lib/clamp';

type StageSides = Pick<Stage, 'width' | 'depth' | 'height'>;

/** In m: x and y from the stage center, z from the floor. The engine rejects a fixture outside. */
export function stageReach({ width, depth, height }: StageSides) {
  return {
    x: { min: -width / 2, max: width / 2 },
    y: { min: -depth / 2, max: depth / 2 },
    z: { min: 0, max: height },
  };
}

export function heldInStage(point: StagePoint, size: StageSides): StagePoint {
  const reach = stageReach(size);
  return {
    x: clamp(point.x, reach.x.min, reach.x.max),
    y: clamp(point.y, reach.y.min, reach.y.max),
    z: clamp(point.z, reach.z.min, reach.z.max),
  };
}

/** For a fixture that was not dropped on the stage itself. */
export function topMiddle({ height }: StageSides): StagePoint {
  return { x: 0, y: 0, z: height };
}

/** How small a side can get, and the fixtures that limit it. */
export interface SideMinimum {
  meters: number;
  /** Empty when only the general minimum counts. */
  fixtureNumbers: number[];
}

export function stageMinimum(stage: Stage, minStageSize: number) {
  const side = (need: (fixture: Fixture) => number): SideMinimum => {
    const needs = stage.fixtures.map((fixture) => ({ fixture, meters: need(fixture) }));
    const meters = Math.max(minStageSize, ...needs.map((item) => item.meters));
    const fixtureNumbers = needs
      .filter((item) => item.meters === meters)
      .map((item) => item.fixture.number)
      .sort((a, b) => a - b);
    return { meters, fixtureNumbers };
  };
  return {
    width: side((fixture) => Math.abs(fixture.x) * 2),
    depth: side((fixture) => Math.abs(fixture.y) * 2),
    height: side((fixture) => fixture.z),
  };
}
