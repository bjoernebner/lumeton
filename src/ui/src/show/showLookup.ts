import type {
  Effect,
  FixtureType,
  Group,
  GroupGrid,
  GroupsOnStage,
  SessionState,
  Show,
  Program,
  Stage,
  Track,
} from '../protocol/wireTypes';

/** The published show always has it. */
export function activeProgram(show: Show, session: SessionState): Program {
  const program = show.programs.find((item) => item.id === session.activeProgramId);
  if (!program) throw new Error(`The show has no active program ${session.activeProgramId}.`);
  return program;
}

/** The published show always has it. */
export function activeStage(show: Show, session: SessionState): Stage {
  const stage = show.stages.find((item) => item.id === session.activeStageId);
  if (!stage) throw new Error(`The show has no active stage ${session.activeStageId}.`);
  return stage;
}

export function effectOrFirst(
  show: Pick<Show, 'effects'>,
  effectId: string | null,
): Effect | undefined {
  return show.effects.find((item) => item.id === effectId) ?? show.effects[0];
}

export function fixtureTypeOrFirst(
  stage: Pick<Stage, 'fixtureTypes'>,
  fixtureTypeId: string | null,
): FixtureType | undefined {
  return stage.fixtureTypes.find((item) => item.id === fixtureTypeId) ?? stage.fixtureTypes[0];
}

/** In the order of the tracks: the Scene groups, which have a list of their own, come last. */
export function allGroups(show: Pick<Show, 'groups' | 'sceneGroups'>): Group[] {
  return [...show.groups, ...show.sceneGroups];
}

export function groupById(
  show: Pick<Show, 'groups' | 'sceneGroups'>,
  groupId: string | null,
): Group | undefined {
  return (
    show.groups.find((item) => item.id === groupId) ??
    show.sceneGroups.find((item) => item.id === groupId)
  );
}

export function groupOrFirst(
  show: Pick<Show, 'groups' | 'sceneGroups'>,
  groupId: string | null,
): Group | undefined {
  return groupById(show, groupId) ?? allGroups(show)[0];
}

/** Undefined for an empty group and for one with a zone. */
export function groupGridOf(stage: Stage, groupId: string): GroupGrid | undefined {
  const assignment = stage.showSetup.groupAssignments.find((item) => item.groupId === groupId);
  return assignment?.holds === 'grid' ? assignment : undefined;
}

/**
 * The instances a group holds on the stage: those in its grid, or those in its zone without the excluded
 * ones.
 */
export function heldOnStage(
  groupsOnStages: readonly GroupsOnStage[],
  stage: Stage,
  group: Pick<Group, 'id' | 'holds'>,
): string[] {
  const assignment = stage.showSetup.groupAssignments.find((item) => item.groupId === group.id);
  if (group.holds.kind === 'grid') {
    return assignment?.holds === 'grid' ? assignment.cells.filter((cell) => cell !== null) : [];
  }
  const inZone = groupsOnStages
    .find((item) => item.stageId === stage.id)
    ?.zoneGroups.find((item) => item.groupId === group.id);
  const excluded = (assignment?.holds === 'zone' ? assignment.excluded : undefined) ?? [];
  return inZone?.instanceIds.filter((id) => !excluded.includes(id)) ?? [];
}

/** Their ids are unique across the stages. */
export function allFixtureTypes(show: Pick<Show, 'stages'>): FixtureType[] {
  return show.stages.flatMap((stage) => stage.fixtureTypes);
}

export function stageOfFixtureType(
  show: Pick<Show, 'stages'>,
  fixtureTypeId: string,
): Stage | undefined {
  return show.stages.find((stage) => stage.fixtureTypes.some((item) => item.id === fixtureTypeId));
}

export function groupOfTrack(
  show: Pick<Show, 'groups' | 'sceneGroups'>,
  track: Pick<Track, 'groupId'> | undefined,
): Group | undefined {
  return track && groupById(show, track.groupId);
}
