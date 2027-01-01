import type { PinValue } from '../protocol/wireTypes';

/** The fixed value of a pin, or the Seed of a node. */
export type NodeValue = PinValue | { seed: number };

export const formatPercent = (read: number) => `${Math.round(read)}%`;
