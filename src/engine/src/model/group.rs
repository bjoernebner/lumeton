use crate::model::AccentColor;
use crate::model::NewId;
use crate::model::blend_mode::BlendMode;
use crate::model::effect::EffectType;
use crate::model::fixture_type::HeldBy;
use crate::model::mask::Mask;
use crate::model::mixer::GroupMix;
use crate::model::mode::HoldsKind;
use crate::model::scene::Scene;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// What a group holds and what its clips play. Dim, Color and Motion hold capabilities of that
/// kind. Generic and Scene both hold Generic capabilities: a Generic clip plays an effect over the
/// range of each, a Scene clip picks a scene that sends a DMX value to each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GroupType {
    Dim,
    Color,
    Motion,
    Scene,
    Generic,
}

impl GroupType {
    pub(crate) fn holds_kind(self) -> HeldBy {
        match self {
            Self::Dim => HeldBy::Dim,
            Self::Color => HeldBy::Color,
            Self::Motion => HeldBy::Motion,
            Self::Generic | Self::Scene => HeldBy::Generic,
        }
    }

    /// Whether a group of this type may hold a zone. Generic and Scene groups pick single
    /// capabilities, so they need a grid.
    pub(crate) fn may_hold_zone(self) -> bool {
        match self {
            Self::Dim | Self::Color | Self::Motion => true,
            Self::Scene | Self::Generic => false,
        }
    }

    pub(crate) fn blend_modes(self) -> &'static [BlendMode] {
        match self {
            Self::Dim => &[
                BlendMode::Override,
                BlendMode::Lighten,
                BlendMode::Darken,
                BlendMode::Screen,
            ],
            Self::Color => &[BlendMode::Override, BlendMode::Additive],
            Self::Motion => &[BlendMode::Override, BlendMode::Relative],
            Self::Scene | Self::Generic => &[BlendMode::Override],
        }
    }

    /// The name in messages.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Dim => "Dim",
            Self::Color => "Color",
            Self::Motion => "Motion",
            Self::Scene => "Scene",
            Self::Generic => "Generic",
        }
    }

    /// The type of group that plays effects of this type.
    pub(crate) fn of_effect(effect_type: EffectType) -> Self {
        match effect_type {
            EffectType::Dim => Self::Dim,
            EffectType::Color => Self::Color,
            EffectType::Motion => Self::Motion,
            EffectType::Generic => Self::Generic,
        }
    }
}

/// How the motion of an effect maps onto the travel of each head.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum MotionMapping {
    /// Pan and tilt are -180 to +180 degrees, as an unrotated, hanging head counts them. Every head
    /// corrects for its mounting, so all point the same way in the room.
    RealDegrees,
    /// 0 to 1 spans the whole travel of the head.
    FullTravel,
}

/// A named selection of capabilities of one type. It is a track in every program, and carries the
/// track's name, color and mixer strip.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Group {
    pub id: Uuid,
    pub name: String,
    pub color: AccentColor,
    pub muted: bool,
    pub soloed: bool,
    pub holds: GroupHolds,
    pub content: GroupContent,
}

/// How a group is filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum GroupHolds {
    /// Every stage fills the cells of the grid by hand. The clips run over its columns and rows.
    // With braces serde refuses a zone or a mask here; without them it would ignore the fields.
    Grid {},
    /// The group holds every capability of its kind inside the box of the zone, except those the
    /// stage excludes. The clips run through the box in meters.
    Zone {
        /// `None` for the zone `All`, the whole stage.
        // Named, because serde would read a missing `Option` as the zone `All`.
        #[serde(deserialize_with = "Option::deserialize")]
        zone_id: Option<Uuid>,
        /// How strongly the track comes through across the box; fully without one.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        mask: Option<Mask>,
    },
}

impl GroupHolds {
    /// The start value of a new zone group.
    pub(crate) const ALL: Self = Self::Zone {
        zone_id: None,
        mask: None,
    };

    /// What the axes of the clips refer to.
    pub(crate) const fn source(self) -> HoldsKind {
        match self {
            Self::Grid {} => HoldsKind::Grid,
            Self::Zone { .. } => HoldsKind::Zone,
        }
    }

    pub(crate) fn holds_zone(self, zone_id: Uuid) -> bool {
        matches!(self, Self::Zone { zone_id: Some(held), .. } if held == zone_id)
    }

    pub(crate) const fn mask(self) -> Option<Mask> {
        match self {
            Self::Grid {} => None,
            Self::Zone { mask, .. } => mask,
        }
    }
}

/// The type of a group with the settings of that type.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum GroupContent {
    Dim {
        mix: GroupMix,
    },
    Color {
        mix: GroupMix,
    },
    Motion {
        motion_mapping: MotionMapping,
        mix: GroupMix,
    },
    Generic {
        mix: GroupMix,
    },
    Scene {
        /// In the order of the UI.
        scenes: Vec<Scene>,
    },
}

impl GroupContent {
    pub(crate) fn group_type(&self) -> GroupType {
        match self {
            Self::Dim { .. } => GroupType::Dim,
            Self::Color { .. } => GroupType::Color,
            Self::Motion { .. } => GroupType::Motion,
            Self::Generic { .. } => GroupType::Generic,
            Self::Scene { .. } => GroupType::Scene,
        }
    }

    /// `None` for a Scene group.
    pub(crate) fn mix(&self) -> Option<GroupMix> {
        match self {
            Self::Dim { mix }
            | Self::Color { mix }
            | Self::Motion { mix, .. }
            | Self::Generic { mix } => Some(*mix),
            Self::Scene { .. } => None,
        }
    }

    pub(crate) fn mix_mut(&mut self) -> Option<&mut GroupMix> {
        match self {
            Self::Dim { mix }
            | Self::Color { mix }
            | Self::Motion { mix, .. }
            | Self::Generic { mix } => Some(mix),
            Self::Scene { .. } => None,
        }
    }

    /// `None` for any type but Motion.
    pub(crate) fn motion_mapping(&self) -> Option<MotionMapping> {
        match self {
            Self::Motion { motion_mapping, .. } => Some(*motion_mapping),
            _ => None,
        }
    }
}

impl Group {
    pub(crate) fn group_type(&self) -> GroupType {
        self.content.group_type()
    }

    /// `None` for a Scene group.
    pub(crate) fn mix(&self) -> Option<GroupMix> {
        self.content.mix()
    }

    /// The groups of a new show: `All Dim`, `All Color` and `All Motion`, each with the zone `All`,
    /// so a new show plays every light. Motion uses real degrees, because every stage hangs its
    /// heads differently.
    pub(crate) fn all_of_a_new_show(new_id: NewId) -> [Self; 3] {
        let mix = GroupMix::NEUTRAL;
        let real_degrees = GroupContent::Motion {
            motion_mapping: MotionMapping::RealDegrees,
            mix,
        };
        [
            ("All Dim", AccentColor::Amber, GroupContent::Dim { mix }),
            ("All Color", AccentColor::Pink, GroupContent::Color { mix }),
            ("All Motion", AccentColor::Cyan, real_degrees),
        ]
        .map(|(name, color, content)| Self {
            id: new_id(),
            name: name.to_owned(),
            color,
            muted: false,
            soloed: false,
            holds: GroupHolds::ALL,
            content,
        })
    }

    /// Empty for any type but Scene.
    pub(crate) fn scenes(&self) -> &[Scene] {
        match &self.content {
            GroupContent::Scene { scenes } => scenes,
            _ => &[],
        }
    }

    /// Adds a scene at the end. Any type but Scene stays as it is.
    pub(crate) fn with_scene(mut self, scene: Scene) -> Self {
        if let GroupContent::Scene { scenes } = &mut self.content {
            scenes.push(scene);
        }
        self
    }

    /// A Scene group without scenes with a first one. `None` when it has scenes or is of another
    /// type.
    pub(crate) fn with_first_scene(&self, scene_id: Uuid) -> Option<Self> {
        (self.group_type() == GroupType::Scene && self.scenes().is_empty()).then(|| {
            self.clone().with_scene(Scene {
                id: scene_id,
                name: Scene::NEW_NAME.to_owned(),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::persistence::from_json;
    use serde_json::{Value, json};

    const ZONE: Uuid = Uuid::from_u128(9);

    fn read(holds: &Value, content: &Value) -> Result<Group, String> {
        from_json(json!({
            "id": Uuid::from_u128(1), "name": "G", "color": "cyan", "muted": false,
            "soloed": false, "holds": holds, "content": content,
        }))
        .map_err(|error| error.to_string())
    }

    fn mix() -> Value {
        json!({ "blend": 1.0, "speed": 1.0, "scale": 1.0 })
    }

    #[test]
    fn a_group_names_only_what_its_type_sets() {
        let grid = json!({ "kind": "grid" });
        let scenes = json!([{ "id": Uuid::from_u128(7), "name": "stars" }]);
        for content in [
            json!({ "type": "generic", "mix": mix() }),
            json!({ "type": "motion", "motionMapping": "fullTravel", "mix": mix() }),
            json!({ "type": "scene", "scenes": scenes }),
        ] {
            let group = read(&grid, &content).unwrap();
            assert_eq!(serde_json::to_value(&group.content).unwrap(), content);
        }
        for content in [
            json!({ "type": "generic", "mix": mix(), "motionMapping": "fullTravel" }),
            json!({ "type": "motion", "mix": mix() }),
            json!({ "mix": mix() }),
            json!({ "type": "generic", "mix": mix(), "scenes": [] }),
            json!({ "type": "scene", "scenes": [], "mix": mix() }),
            json!({ "type": "scene" }),
            json!({ "type": "dim" }),
            json!({ "type": "dim", "mix": { "blend": 1.0, "speed": 1.0 } }),
            json!({ "type": "dim", "mix": { "blend": 1.0, "speed": 1.0, "scale": 1.0, "hue": 0.0 } }),
        ] {
            assert!(read(&grid, &content).is_err(), "{content}");
        }
    }

    #[test]
    fn a_group_says_how_it_is_filled_and_only_a_zone_group_names_a_zone_and_a_mask() {
        let content = json!({ "type": "dim", "mix": mix() });
        let mask = json!({ "axis": "width", "shape": "linear", "reverse": false });
        for (holds, filled) in [
            (json!({ "kind": "grid" }), Some(GroupHolds::Grid {})),
            (
                json!({ "kind": "zone", "zoneId": null }),
                Some(GroupHolds::ALL),
            ),
            (
                json!({ "kind": "zone", "zoneId": ZONE, "mask": mask }),
                None,
            ),
        ] {
            let group = read(&holds, &content).unwrap();
            assert!(filled.is_none_or(|filled| group.holds == filled), "{holds}");
            assert_eq!(serde_json::to_value(group.holds).unwrap(), holds);
        }
        let unnamed = read(&json!({ "kind": "zone" }), &content).unwrap_err();
        assert!(unnamed.contains("missing field `zoneId`"), "{unnamed}");
        for holds in [
            json!({ "kind": "grid", "zoneId": null }),
            json!({ "kind": "grid", "mask": mask }),
            json!({ "kind": "zone", "zoneId": null, "cells": [] }),
            json!({ "kind": "all" }),
            json!({ "zoneId": null }),
        ] {
            assert!(read(&holds, &content).is_err(), "{holds}");
        }
    }
}
