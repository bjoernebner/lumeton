/** How a beam looks on the 3D stage. */

/** The length in meters of a beam that never meets the floor. */
export const OPEN_BEAM_M = 7;
/** Below this level a light has no cone and no spot. */
export const DARK_LEVEL = 0.02;
/** The strength of the cone of a full light at the lens, where it is strongest. */
export const CONE_STRENGTH = 0.95;
/** The cone falls evenly to this share of its strength towards its end. */
export const CONE_END_SHARE = 0.5;
/** Over this last share of its length the cone fades out to nothing. */
export const CONE_FADE_OUT = 0.3;
export const SPOT_STRENGTH = 1;
/**
 * How far a full light turns to white at the lens and in the core of its cone. It starts at half the level.
 */
export const HOT_CORE = 0.5;
/** The strength of a full light on its lens. The glow around it starts at `GLOW_RING_SHARE`. */
export const GLOW_STRENGTH = 0.95;
export const GLOW_RING_SHARE = 0.6;
/** In lens diameters from the middle of the lens, for a faint and for a full light. */
export const GLOW_DIAMETERS = { faint: 1.2, full: 2.6 };
/** In pixels from the middle, so a far lens can still be seen. */
export const GLOW_MIN_PX = 7;

/** The half opening angle at both ends of a zoom, the same for every fixture. */
export const ZOOM_HALF_ANGLE_DEG = { narrow: 3, wide: 23 };
/** The share of the beam's width that a closed iris leaves. */
export const IRIS_CLOSED_WIDTH = 0.2;
/** A prism makes the beam wider, so its three spots stay apart. */
export const PRISM_WIDTH = 1.6;
/** The share of the cone's strength that full frost takes away. */
export const FROST_FADE = 0.65;
/** Blinks per second. */
export const STROBE_HZ = { slow: 1, fast: 10 };
