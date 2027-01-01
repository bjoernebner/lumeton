use super::{Show, ShowError, find_mut};
use crate::model::group::Group;
use crate::model::mixer::{GroupMix, HueShift, Scale, Speed};
use crate::value::Percent;
use uuid::Uuid;

/// The values a console sets. They arrive at the rate of the controller, so no setter checks the
/// whole show: strip values are safe by their type, and clip parameters run `check_clip_values`.
impl Show {
    pub(crate) fn set_mute(mut self, group_id: Uuid, on: bool) -> Result<Self, ShowError> {
        self.group_mut(group_id)?.muted = on;
        Ok(self)
    }

    pub(crate) fn set_solo(mut self, group_id: Uuid, on: bool) -> Result<Self, ShowError> {
        self.group_mut(group_id)?.soloed = on;
        Ok(self)
    }

    pub(crate) fn set_blend(mut self, group_id: Uuid, value: Percent) -> Result<Self, ShowError> {
        self.group_mix_mut(group_id)?.blend = value;
        Ok(self)
    }

    pub(crate) fn set_speed(mut self, group_id: Uuid, speed: Speed) -> Result<Self, ShowError> {
        self.group_mix_mut(group_id)?.speed = speed;
        Ok(self)
    }

    pub(crate) fn set_scale(mut self, group_id: Uuid, scale: Scale) -> Result<Self, ShowError> {
        self.group_mix_mut(group_id)?.scale = scale;
        Ok(self)
    }

    pub(crate) fn set_master_dim(mut self, value: Percent) -> Self {
        self.master.master_dim = value;
        self
    }

    pub(crate) fn set_master_speed(mut self, speed: Speed) -> Self {
        self.master.speed = speed;
        self
    }

    pub(crate) fn set_master_hue(mut self, hue: HueShift) -> Self {
        self.master.hue = hue;
        self
    }

    fn group_mut(&mut self, group_id: Uuid) -> Result<&mut Group, ShowError> {
        let group_type = self.group(group_id)?.group_type();
        find_mut(self.groups_of_type_mut(group_type), group_id)
    }

    /// Fails for a Scene group, which has no knobs.
    fn group_mix_mut(&mut self, group_id: Uuid) -> Result<&mut GroupMix, ShowError> {
        self.group_mut(group_id)?
            .content
            .mix_mut()
            .ok_or(ShowError::NoMixInSceneGroup { group_id })
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_shows::*;
    use super::*;
    use crate::model::group::GroupContent;

    #[test]
    fn a_scene_group_has_mute_and_solo_but_no_blend_speed_or_scale() {
        let group_id = Uuid::from_u128(77);
        let scenes = GroupContent::Scene { scenes: Vec::new() };
        let show = show()
            .edited(ShowEdit::PutGroup(Group {
                content: scenes,
                ..group(group_id)
            }))
            .unwrap();
        let refusals = [
            show.clone().set_blend(group_id, Percent::ZERO),
            show.clone().set_speed(group_id, Speed::Half),
            show.clone()
                .set_scale(group_id, Scale::try_from(0.5).unwrap()),
        ];
        for refused in refusals {
            assert_eq!(
                refused.unwrap_err(),
                ShowError::NoMixInSceneGroup { group_id }
            );
        }
        let muted = show.set_mute(group_id, true).unwrap();
        assert!(muted.group(group_id).unwrap().muted);
    }
}
