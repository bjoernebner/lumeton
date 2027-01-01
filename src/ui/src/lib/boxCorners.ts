type Point = { readonly x: number; readonly y: number; readonly z: number };

export function boxCorners(lowest: Point, highest: Point): Point[] {
  return [lowest.x, highest.x].flatMap((x) =>
    [lowest.y, highest.y].flatMap((y) => [lowest.z, highest.z].map((z) => ({ x, y, z }))),
  );
}

/** Pairs of indices into `boxCorners`. */
export const BOX_EDGES: readonly (readonly [number, number])[] = [
  [0, 1],
  [2, 3],
  [4, 5],
  [6, 7],
  [0, 2],
  [1, 3],
  [4, 6],
  [5, 7],
  [0, 4],
  [1, 5],
  [2, 6],
  [3, 7],
];
