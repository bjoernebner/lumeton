const WORKSPACES = [
  'arrange',
  'perform',
  'monitor',
  'effect',
  'patch',
  'assign',
  'settings',
] as const;
export type Workspace = (typeof WORKSPACES)[number];
/** Each has a selection of its own. */
export type SelectingWorkspace = Exclude<Workspace, 'settings'>;
/** In the order of Ctrl+1 to Ctrl+6: first what runs during the show, then what is built before it. */
export const WORKSPACE_TABS = [
  ['arrange', 'perform', 'monitor'],
  ['effect', 'patch', 'assign'],
] as const satisfies readonly (readonly SelectingWorkspace[])[];
export interface StageOverlays {
  names: boolean;
  outlines: boolean;
}
/**
 * `monitor` shows the light, `assign` the groups, `patch` the fixtures and addresses, `type` a fixture type.
 */
export type StageMode = 'monitor' | 'assign' | PatchMode;
/** The stage with its fixtures, or a fixture type. */
export type PatchMode = 'patch' | 'type';
export type WorkspaceWithStage = Extract<Workspace, 'monitor' | 'patch' | 'assign'>;

/** Null for a workspace without a stage. */
export function stageModeOf({
  workspace,
  patchMode,
}: {
  workspace: Workspace;
  patchMode: PatchMode;
}): StageMode | null {
  switch (workspace) {
    case 'monitor':
    case 'assign':
      return workspace;
    case 'patch':
      return patchMode;
    default:
      return null;
  }
}
const STAGE_VIEWS = ['perspective', 'top', 'front', 'side'] as const;
export type StageView = (typeof STAGE_VIEWS)[number];
export type BigStageMode = Exclude<StageMode, 'type'>;
/** The list of fixtures beside the Browser. `standard` applies after a double-click on its edge. */
export const SIDE_LIST_PX = { min: 140, max: 480, standard: 264 } as const;
/** `standard` applies after a double-click on its edge. */
export const TYPE_TREE_PX = { min: 240, max: 1600, standard: 300 } as const;

/** The same in every workspace. */
interface Docks {
  browser: boolean;
  inspector: boolean;
}

/**
 * The Log exists in every workspace, `curves` in Arrange and Perform, `dmx` in `patch`, and `holds` in
 * `assign`.
 */
export type FieldContent = 'log' | 'curves' | 'dmx' | 'holds';
/** Arrange and Perform share one. */
type FieldPlace = 'program' | Exclude<Workspace, 'arrange' | 'perform'>;
export const fieldPlaceOf = (workspace: Workspace): FieldPlace =>
  workspace === 'arrange' || workspace === 'perform' ? 'program' : workspace;

/** In the order of the status bar. */
export function fieldContentsOf(workspace: Workspace): readonly FieldContent[] {
  switch (fieldPlaceOf(workspace)) {
    case 'program':
      return ['log', 'curves'];
    case 'patch':
      return ['log', 'dmx'];
    case 'assign':
      return ['log', 'holds'];
    default:
      return ['log'];
  }
}

/** The same height in every workspace. The minimum fits the bar and three rows of the DMX map. */
export const FIELD_PX = { min: 118, max: 680, standard: 176 } as const;

/** The corner under the Inspector in Arrange and Perform. */
export type PreviewCornerView = 'monitor' | 'effect';

/** The ghost track counts too. */
export const trackPlaces = (tracks: number) => tracks + 1;

export interface UiLayout {
  workspace: Workspace;
  /** The same in every workspace. */
  docks: Docks;
  /** Null while the field is closed. */
  fields: Readonly<Record<FieldPlace, FieldContent | null>>;
  /** The same in every workspace. */
  fieldPx: number;
  previewCornerView: PreviewCornerView;
  stageOverlays: StageOverlays;
  patchMode: PatchMode;
  sideListPx: number;
  /** Null means `TYPE_TREE_PX.standard`. */
  typeTreePx: number | null;
  arrangementZoomPct: number;
  /**
   * Keeps the playhead in the middle. Scrolling by hand suspends it until the next Play (`followSuspended`).
   */
  followPlayhead: boolean;
  graphZoomPct: number;
  /** The full or the compact mixer, the same in every workspace with a mixer. */
  mixerFull: boolean;
}

/** Open at the start where the field is needed to patch or to fill groups. */
const DEFAULT_FIELDS: UiLayout['fields'] = {
  program: null,
  monitor: null,
  effect: null,
  patch: 'dmx',
  assign: 'holds',
  settings: null,
};

const DEFAULT_UI_LAYOUT: UiLayout = {
  workspace: 'arrange',
  docks: { browser: true, inspector: true },
  fields: DEFAULT_FIELDS,
  fieldPx: FIELD_PX.standard,
  previewCornerView: 'monitor',
  stageOverlays: { names: false, outlines: true },
  patchMode: 'patch',
  sideListPx: SIDE_LIST_PX.standard,
  typeTreePx: null,
  arrangementZoomPct: 100,
  followPlayhead: true,
  graphZoomPct: 100,
  mixerFull: true,
};

/** The defaults, on the workspace that the address of the window names (`?workspace=perform`). */
export function startLayout(): UiLayout {
  const named = new URLSearchParams(window.location.search).get('workspace');
  const workspace = WORKSPACES.find((known) => known === named);
  return { ...DEFAULT_UI_LAYOUT, ...(workspace && { workspace }) };
}

/** Null while it is closed, or if its content does not exist in this workspace. */
export function shownFieldContent(s: Pick<UiLayout, 'workspace' | 'fields'>): FieldContent | null {
  const content = s.fields[fieldPlaceOf(s.workspace)];
  return content !== null && fieldContentsOf(s.workspace).includes(content) ? content : null;
}
