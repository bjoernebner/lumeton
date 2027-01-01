//! Turns the model into the form the frame computes with, for the active program on the active
//! stage. Everything that depends only on show and stage is worked out here, once per edit.

mod clips;
mod effect;
mod fixture_check;
mod groups;
mod instances;
mod places;
mod preview_plans;
mod tracks;

pub(crate) use fixture_check::{
    ChannelTestError, TestedChannel, highlight_bytes, tested_channel_bytes,
};
pub(crate) use instances::fixture_targets;

use crate::dmx::DmxUniverses;
use crate::model::{Effect, EffectError, Mode, Show, ShowError};
use crate::runtime::{
    CompiledEffectPreview, CompiledShow, EffectPreviewSource, FxChain, LiveProgram, Mix, Mixes,
};
use crate::value::Value;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum CompileError {
    /// A show that passed [`Show::check`] has every object it refers to, so this reports a broken
    /// rule of the model.
    #[error(transparent)]
    Show(#[from] ShowError),
    #[error("Effect {effect_id}: {error}")]
    Effect { effect_id: Uuid, error: EffectError },
}

/// One effect for the preview. `mode` must have its form, and there is one value per parameter, in
/// their order.
pub(crate) fn effect_preview(
    effect: &Effect,
    mode: Mode,
    parameter_values: &[Value],
    source: EffectPreviewSource,
) -> Result<CompiledEffectPreview, CompileError> {
    let compiled = effect::compile_effect(effect).map_err(|error| CompileError::Effect {
        effect_id: effect.id,
        error,
    })?;
    Ok(CompiledEffectPreview::new(
        source,
        effect.effect_type(),
        mode,
        compiled,
        parameter_values.to_vec(),
    ))
}

/// A compiled program in its two halves, which only work together: their tracks match by index.
pub(crate) struct Compiled {
    /// Owned by the frame thread, which writes it in every frame.
    pub show: CompiledShow,
    /// Shared between the frame thread and the session, whose knobs change it while it plays.
    pub live: LiveProgram,
}

/// Only the active program and stage are compiled.
pub(crate) fn compile(
    show: &Show,
    active_program: Uuid,
    active_stage: Uuid,
) -> Result<Compiled, CompileError> {
    let program = show.program(active_program)?;
    let stage = show.stage(active_stage)?;
    let instances::PatchedStage {
        instances,
        indices,
        default_bytes,
        pack_order,
        pack_fixtures,
    } = instances::patched_stage(show, stage)?;
    let effects = effect::effects(show, program)?;
    let groups = groups::groups(show, stage, &indices)?;
    let tracks = tracks::tracks(program, show, &instances, &groups)?;
    let preview_plans = preview_plans::preview_plans(show, stage)?;
    let mut pack_rank = vec![0; instances.len()];
    for (rank, index) in pack_order.iter().enumerate() {
        if let Some(slot) = pack_rank.get_mut(*index) {
            *slot = rank;
        }
    }
    let live = clips::live_program(show, program)?;
    let program_end = program
        .tracks
        .iter()
        .flat_map(|track| &track.arrangement_clips)
        .map(|placed| placed.end())
        .fold(0.0, f64::max);
    let dmx = DmxUniverses::new(&stage.universes);
    let mix = |full_dims| Mix {
        dmx: dmx.clone(),
        fx_chain: FxChain::new(),
        pack_order: pack_order.clone(),
        full_dims,
    };
    let mixes = Mixes {
        output: mix(Vec::new()),
        blind: mix(vec![false; instances.len()]),
    };
    let compiled_show = CompiledShow {
        default_bytes,
        mixes,
        show_dmx: dmx,
        base_pack_order: pack_order,
        pack_fixtures,
        pack_rank,
        groups,
        effects,
        tracks,
        program_end,
        instances,
        preview_plans: preview_plans.into(),
        fx_chain_scratch: crate::dmx::DmxUniverse::new(),
        tempo_map: crate::runtime::TempoMap::of(program).map_err(|error| ShowError::Program {
            program_id: program.id,
            error,
        })?,
    };
    Ok(Compiled {
        show: compiled_show,
        live,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dmx::{DmxAddress, PatchAddress, UniverseNumber};
    use crate::model::{
        CapabilityInstance, Effect, EffectType, Fixture, FixtureNumber, Group, GroupHolds,
        GroupType, History, Show, test_types,
    };
    use crate::model::{ShowEdit, StagePoint};
    use uuid::Uuid;

    #[test]
    fn a_group_of_the_zone_all_holds_every_capability_of_its_kind_in_fixture_order() {
        let program_id = Uuid::from_u128(5);
        let type_id = Uuid::from_u128(8);
        let capability_id = test_types::dim_of(type_id);
        let capability_a = Uuid::from_u128(10);
        let capability_b = Uuid::from_u128(11);
        let effect_id = Uuid::from_u128(12);
        let fixture_type = test_types::dimmer_type(type_id, "Dimmer");
        let fixture = |id: Uuid, instance_id: Uuid, start: i32| Fixture {
            id,
            capability_instances: imbl::Vector::unit(CapabilityInstance {
                id: instance_id,
                capability_id,
            }),
            ..Fixture::new(
                Uuid::new_v4(),
                type_id,
                FixtureNumber::try_from(start).unwrap(),
                PatchAddress {
                    universe: UniverseNumber::FIRST,
                    address: DmxAddress::try_from(start).unwrap(),
                },
                StagePoint::new(0.0, 0.0, 0.0),
            )
        };
        let stage_id = Uuid::from_u128(6);
        let show = Show::blank(Uuid::from_u128(4), program_id, stage_id, &mut Uuid::new_v4)
            .with_type(stage_id, fixture_type)
            .with_fixture(stage_id, fixture(Uuid::from_u128(21), capability_a, 1))
            .with_fixture(stage_id, fixture(Uuid::from_u128(22), capability_b, 2))
            .edited(ShowEdit::PutEffect(Effect::new(
                effect_id,
                "Look".into(),
                EffectType::Dim,
            )))
            .expect("effect");
        let compiled = compile(History::new(show.clone()).present(), program_id, stage_id)
            .expect("compile")
            .show;
        let all_of = |group_type| -> &Group {
            show.groups()
                .iter()
                .find(|group| group.holds == GroupHolds::ALL && group.group_type() == group_type)
                .expect("group that holds the zone All")
        };
        let all_dim = all_of(GroupType::Dim);
        assert_eq!(compiled.tracks.len(), 3);
        assert_eq!(compiled.tracks[0].group_id, all_dim.id);
        let all = &compiled.groups[&all_dim.id];
        // Each fixture has its Dim.
        assert_eq!(all.members.len(), 2);
        assert_eq!(all.members[0].instance_index, 0);
        assert_eq!(all.members[1].instance_index, 1);
        assert_eq!(compiled.mixes.output.pack_order, [0, 1]);
        let all_color = all_of(GroupType::Color);
        assert!(compiled.groups[&all_color.id].members.is_empty());
    }
}
