/** The data types of all drags in the app. */
export const EFFECT_MIME = 'application/x-lumeton-effect-id';
/** Sent along with an effect, followed by its type (`dim`, `color`, `motion`, `generic`). */
export const SOURCE_TYPE_MIME_PREFIX = 'application/x-lumeton-source-';
export const PROGRAM_MIME = 'application/x-lumeton-program-id';
export const TRACK_MIME = 'application/x-lumeton-track-id';
/** Sent along with `TRACK_MIME` for the track of a Scene group, which can only move among its own kind. */
export const SCENE_TRACK_MIME = 'application/x-lumeton-scene-track';
/** `groupId\tcell` */
export const GROUP_CELL_MIME = 'application/x-lumeton-group-cell';
/** The id of a capability instance, for the FX Chain or a group. */
export const INSTANCE_MIME = 'application/x-lumeton-instance-id';
export const TYPE_CAPABILITY_MIME = 'application/x-lumeton-fixture-type-capability';
/** For the DMX map. The data itself is in `patchDrag`. */
export const PATCH_MIME = 'application/x-lumeton-patch';
/** The id of an entry that moves between folders of the user library. */
export const LIBRARY_ENTRY_MIME = 'application/x-lumeton-library-entry-id';
