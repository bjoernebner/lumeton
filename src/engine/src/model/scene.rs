//! The scenes of a Scene group ("stars", "calm"). A clip picks one, and the group's grid holds per
//! stage which DMX value each capability sends for it. So the scenes belong to the show and the DMX
//! values to the stage.

use super::clip_parameter::{FixedValue, ParameterError, ParameterSetting};
use crate::value::{Interpolate, Percent};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Two scenes may have the same name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scene {
    pub id: Uuid,
    pub name: String,
}

impl Scene {
    /// The name of a scene that Lumeton adds for a clip.
    pub(crate) const NEW_NAME: &'static str = "Scene";
}

/// Nothing lies between two scenes, so each key holds until the next.
impl Interpolate for Uuid {
    fn interpolate_toward(self, toward: Self, weight: Percent) -> Self {
        if weight >= Percent::ONE { toward } else { self }
    }
}

/// What a clip of a Scene group plays: one scene, or a curve that steps from scene to scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ClipScene {
    pub scene_id: ParameterSetting<Uuid>,
}

impl ClipScene {
    /// `scene_id` for the whole clip.
    pub(crate) fn holding(scene_id: Uuid) -> Self {
        Self {
            scene_id: ParameterSetting::Value(scene_id),
        }
    }

    /// The fixed scene, or that of each key.
    pub(crate) fn scene_ids(&self) -> Vec<Uuid> {
        self.scene_id.values()
    }

    pub(super) fn set_follows_curve(&mut self, follows_curve: bool) {
        self.scene_id.set_follows_curve(follows_curve);
    }

    pub(super) fn set_value(&mut self, value: FixedValue) -> Result<(), ParameterError> {
        match value {
            FixedValue::SceneId(scene_id) => self.scene_id.set_value(scene_id),
            _ => Err(ParameterError::KindMismatch),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::clip::Automation;

    use crate::value::{AutomationKey, Segment};

    const STARS: Uuid = Uuid::from_u128(1);
    const CALM: Uuid = Uuid::from_u128(2);

    #[test]
    fn a_fixed_scene_becomes_a_curve_that_holds_it_and_takes_only_scenes() {
        let mut clip_scene = ClipScene::holding(STARS);
        assert_eq!(
            clip_scene.set_value(FixedValue::Percent(Percent::ONE)),
            Err(ParameterError::KindMismatch)
        );
        clip_scene.set_value(FixedValue::SceneId(CALM)).unwrap();
        clip_scene.set_follows_curve(true);
        assert_eq!(clip_scene.scene_ids(), vec![CALM]);
        assert_eq!(
            clip_scene.set_value(FixedValue::SceneId(STARS)),
            Err(ParameterError::FollowsCurve)
        );
    }

    #[test]
    fn a_curve_of_scenes_holds_each_scene_until_the_next_key() {
        let key = |beat, scene_id, out_segment| AutomationKey {
            beat,
            value: scene_id,
            out_segment,
        };
        let curve = Automation::new(vec![
            key(0.0, STARS, Segment::Linear),
            key(4.0, CALM, Segment::Hold),
        ])
        .unwrap();
        let mut clip_scene = ClipScene {
            scene_id: ParameterSetting::Curve(curve),
        };
        assert_eq!(clip_scene.scene_ids(), vec![STARS, CALM]);
        clip_scene.set_follows_curve(false);
        assert_eq!(clip_scene.scene_ids(), vec![STARS]);
    }
}
