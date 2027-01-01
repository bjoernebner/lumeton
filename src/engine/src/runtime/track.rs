use crate::model::{BlendMode, Mode};
use crate::node::{LightPlace, NodeContext};
use crate::runtime::effect::{CompiledEffect, PlayedValue};
use crate::runtime::group::CompiledGroup;
use crate::runtime::instance::CompiledInstance;
use crate::runtime::mixer_knobs::PlaceScale;
use crate::runtime::target::Target;
use crate::runtime::{at, at_mut};
use crate::value::Percent;
use uuid::Uuid;

pub(crate) struct CompiledTrack {
    pub id: Uuid,
    pub group_id: Uuid,
    /// What the mask lets through at each instance of the show. `None` without a mask.
    pub mask: Option<Vec<Percent>>,
    /// Per mode of its clips: the place of each member of the group.
    pub places: Vec<(Mode, Vec<LightPlace>)>,
}

/// How the playing clip mixes into its group.
#[derive(Clone, Copy)]
pub(crate) struct ClipMix {
    /// A later track lies above.
    pub track_index: usize,
    pub blend: Percent,
    pub blend_mode: BlendMode,
}

/// The place of each member for the mode of the playing clip, and the knob `scale`.
#[derive(Clone, Copy)]
pub(crate) struct ClipPlaces<'a> {
    pub places: &'a [LightPlace],
    pub scale: PlaceScale,
}

impl CompiledTrack {
    pub(crate) fn mask_at(&self, instance_index: usize) -> Option<Percent> {
        match &self.mask {
            None => Some(Percent::ONE),
            Some(mask) => at(mask, instance_index).copied(),
        }
    }

    /// Every mode of a clip of the track has an entry.
    pub(crate) fn places(&self, mode: Mode) -> Option<&[LightPlace]> {
        self.places
            .iter()
            .find(|(found, _)| *found == mode)
            .map(|(_, places)| places.as_slice())
    }

    /// Mixes the playing clip into every member of the group. `clip_context` holds what they share;
    /// the place comes from `places`.
    ///
    /// A member counts the track as its layer even at a strength of 0, because the topmost layer
    /// gets a shared channel. The effect is only computed when it changes something. A scene sends
    /// its value at any strength.
    pub(crate) fn apply(
        &self,
        effect: &mut CompiledEffect,
        instances: &mut [CompiledInstance],
        group: &CompiledGroup,
        ClipPlaces { places, scale }: ClipPlaces,
        ClipMix {
            track_index,
            blend,
            blend_mode,
        }: ClipMix,
        clip_context: NodeContext,
    ) {
        for (member_index, (member, place)) in group.members.iter().zip(places).enumerate() {
            let Some(instance) = at_mut(instances, member.instance_index) else {
                continue;
            };
            let Some(mask) = self.mask_at(member.instance_index) else {
                continue;
            };
            let blend = blend.multiply_with(mask);
            let target = &mut instance.target;
            let scene = group.scene_dmx.is_some();
            match target {
                Target::Generic(_) if scene => {}
                Target::Generic(target) => {
                    target.take();
                    instance.top_track_index = Some(track_index);
                }
                Target::Dim(_) | Target::Color(_) | Target::Motion(_) => {
                    instance.top_track_index = Some(track_index);
                }
            }
            if blend <= Percent::ZERO && !scene {
                continue;
            }
            let context = NodeContext {
                place: scale.place(*place),
                ..clip_context
            };
            let Some(value) = self.played_value(effect, target, group, member_index, &context)
            else {
                continue;
            };
            match (target, value) {
                (Target::Dim(target), PlayedValue::Dim(value)) => {
                    target.mix(value, blend, blend_mode);
                }
                (Target::Color(target), PlayedValue::Color(value)) => {
                    target.mix(value, blend, blend_mode);
                }
                (Target::Motion(target), PlayedValue::Motion(value)) => {
                    target.mix(value, blend, group.motion_stretch, blend_mode);
                }
                (Target::Generic(target), PlayedValue::Level(level)) => {
                    target.mix(level, blend);
                }
                (Target::Generic(target), PlayedValue::Scene(value)) => {
                    target.set_scene(value);
                    instance.top_track_index = Some(track_index);
                }
                // `played_value` answers in the kind of the target.
                _ => {}
            }
        }
    }

    /// What the effect gives the instance before the mask and the blend, for the FX Chain. `None`
    /// if the group does not hold it.
    pub(crate) fn played_at(
        &self,
        effect: &mut CompiledEffect,
        instances: &[CompiledInstance],
        group: &CompiledGroup,
        ClipPlaces { places, scale }: ClipPlaces,
        clip_context: NodeContext,
        instance_index: usize,
    ) -> Option<PlayedValue> {
        let (member_index, (_, place)) = group
            .members
            .iter()
            .zip(places)
            .enumerate()
            .find(|(_, (member, _))| member.instance_index == instance_index)?;
        let target = &at(instances, instance_index)?.target;
        let context = NodeContext {
            place: scale.place(*place),
            ..clip_context
        };
        self.played_value(effect, target, group, member_index, &context)
    }

    /// What the effect gives one member. A scene without a value for it leaves the capability
    /// alone.
    fn played_value(
        &self,
        effect: &mut CompiledEffect,
        target: &Target,
        group: &CompiledGroup,
        member_index: usize,
        context: &NodeContext,
    ) -> Option<PlayedValue> {
        match target {
            Target::Dim(_) => effect.dim(context).map(PlayedValue::Dim),
            Target::Color(_) => effect.color(context).map(PlayedValue::Color),
            Target::Motion(_) => effect.motion(context).map(PlayedValue::Motion),
            Target::Generic(_) => match &group.scene_dmx {
                Some(scene_dmx) => effect
                    .scene(context)
                    .and_then(|scene| scene_dmx.value(member_index, scene))
                    .map(PlayedValue::Scene),
                None => effect.level(context).map(PlayedValue::Level),
            },
        }
    }
}
