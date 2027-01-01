use super::{
    Capability, CapabilityBody, ChannelRange, Channels, FixtureType, FixtureTypeError,
    for_each_part, for_each_part_mut, rekey_capabilities, remove_part_from, siblings_of_mut,
};
use crate::dmx::MixerColor;
use crate::model::NewId;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use ts_rs::TS;
use uuid::Uuid;

/// Edits of a fixture type that follow rules of the engine, so every client gets the same result.
/// New capabilities move to the first channels that no capability writes, and the type grows when
/// none is free.
#[derive(Clone, Debug, PartialEq, Deserialize, TS)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum FixtureTypeEdit {
    /// New capabilities, with channels counted from 1 as if they were alone on the type. Each
    /// channel moves to a free one.
    AddCapabilities(Vec<Capability>),
    /// Another color for the color mixer, 8 bit over the full range on a free channel.
    AddMixerColor {
        capability_id: Uuid,
        mixer_color: MixerColor,
    },
    /// A copy of the part with its nested parts and capabilities, after the last of its siblings.
    /// New channels rest where the copied ones do.
    DuplicatePart(Uuid),
    /// Removes the part with its nested parts and capabilities. The channels stay, because the user
    /// decides what a fixture listens on.
    RemovePart(Uuid),
    /// The channels stay. A color takes its virtual dimmer along, unless that has another color of
    /// its part to dim.
    RemoveCapability(Uuid),
}

impl FixtureType {
    pub(crate) fn apply(
        &mut self,
        edit: FixtureTypeEdit,
        new_id: NewId,
    ) -> Result<(), FixtureTypeError> {
        match edit {
            FixtureTypeEdit::AddCapabilities(capabilities) => {
                self.add_on_free_channels(capabilities, |_| 0);
                Ok(())
            }
            FixtureTypeEdit::AddMixerColor {
                capability_id,
                mixer_color,
            } => self.add_mixer_color(capability_id, mixer_color),
            FixtureTypeEdit::DuplicatePart(part_id) => self.duplicate_part(part_id, new_id),
            FixtureTypeEdit::RemovePart(part_id) => self.remove_part(part_id),
            FixtureTypeEdit::RemoveCapability(capability_id) => {
                self.remove_capability(capability_id)
            }
        }
    }

    /// Adds `capabilities` on free channels. `default_of` gives the resting value of a channel the
    /// type gets for it.
    fn add_on_free_channels(
        &mut self,
        mut capabilities: Vec<Capability>,
        default_of: impl Fn(u16) -> u8,
    ) {
        let wanted = capabilities
            .iter()
            .flat_map(|capability| capability.body.channels());
        let moves = self.free_channels_for(wanted, default_of);
        for capability in &mut capabilities {
            capability
                .body
                .move_channels(&|channel| moves.get(&channel).copied().unwrap_or(channel));
        }
        self.capabilities.extend(capabilities);
    }

    /// The free channel for each of the `wanted` ones, from the lowest.
    fn free_channels_for(
        &mut self,
        wanted: impl Iterator<Item = u16>,
        default_of: impl Fn(u16) -> u8,
    ) -> HashMap<u16, u16> {
        let taken: HashSet<u16> = self
            .capabilities
            .iter()
            .flat_map(|capability| capability.body.channels())
            .collect();
        let mut wanted: Vec<u16> = wanted.collect();
        wanted.sort_unstable();
        wanted.dedup();
        let free = (1..=u16::MAX).filter(|channel| !taken.contains(channel));
        let moves: HashMap<u16, u16> = wanted.into_iter().zip(free).collect();
        let channels_before = self.defaults.len();
        for (from, to) in &moves {
            let to = usize::from(*to);
            if to > channels_before {
                self.defaults.resize(self.defaults.len().max(to), 0);
                self.defaults[to - 1] = default_of(*from);
            }
        }
        moves
    }

    fn add_mixer_color(
        &mut self,
        capability_id: Uuid,
        mixer_color: MixerColor,
    ) -> Result<(), FixtureTypeError> {
        let index = self
            .capabilities
            .iter()
            .position(|capability| capability.id == capability_id)
            .ok_or(FixtureTypeError::CapabilityNotFound(capability_id))?;
        match &self.capabilities[index].body {
            CapabilityBody::ColorMixer { ranges, .. } if ranges.contains_key(&mixer_color) => {
                return Err(FixtureTypeError::MixerColorTaken {
                    capability_id,
                    mixer_color: <&str>::from(mixer_color),
                });
            }
            CapabilityBody::ColorMixer { .. } => {}
            _ => return Err(FixtureTypeError::NoColorMixer(capability_id)),
        }
        let moves = self.free_channels_for(std::iter::once(1), |_| 0);
        let channel = moves.get(&1).copied().unwrap_or(1);
        if let Some(capability) = self.capabilities.get_mut(index)
            && let CapabilityBody::ColorMixer { ranges, .. } = &mut capability.body
        {
            let ch = Channels::of_8_bit(channel);
            ranges.insert(mixer_color, ChannelRange::new(ch, 0, ch.full()));
        }
        Ok(())
    }

    fn duplicate_part(&mut self, part_id: Uuid, new_id: NewId) -> Result<(), FixtureTypeError> {
        let mut copy = self
            .part(part_id)
            .ok_or(FixtureTypeError::PartNotFound(part_id))?
            .clone();
        let mut ids = HashMap::new();
        for_each_part_mut(std::slice::from_mut(&mut copy), &mut |part| {
            let id = new_id();
            ids.insert(part.id, id);
            part.id = id;
        });
        let mut copied: Vec<Capability> = self
            .capabilities
            .iter()
            .filter(|capability| capability.part_id.is_some_and(|id| ids.contains_key(&id)))
            .cloned()
            .collect();
        rekey_capabilities(copied.iter_mut(), &mut ids, new_id);
        let siblings = siblings_of_mut(&mut self.parts, part_id)
            .ok_or(FixtureTypeError::PartNotFound(part_id))?;
        siblings.push_back(copy);
        let defaults = self.defaults.clone();
        self.add_on_free_channels(copied, |channel| {
            let at = usize::from(channel).checked_sub(1);
            at.and_then(|at| defaults.get(at)).copied().unwrap_or(0)
        });
        Ok(())
    }

    fn remove_part(&mut self, part_id: Uuid) -> Result<(), FixtureTypeError> {
        let part = remove_part_from(&mut self.parts, part_id)
            .ok_or(FixtureTypeError::PartNotFound(part_id))?;
        let mut subtree = HashSet::new();
        for_each_part(std::slice::from_ref(&part), &mut |part| {
            subtree.insert(part.id);
        });
        self.capabilities
            .retain(|capability| !capability.part_id.is_some_and(|id| subtree.contains(&id)));
        Ok(())
    }

    fn remove_capability(&mut self, capability_id: Uuid) -> Result<(), FixtureTypeError> {
        if self.capability(capability_id).is_none() {
            return Err(FixtureTypeError::CapabilityNotFound(capability_id));
        }
        let dimmed_colors = |fixture_type: &Self| {
            let dimmers = fixture_type.virtual_dimmers().into_iter();
            dimmers.filter(|(_, color_id)| color_id.is_some()).count()
        };
        let dimmed_before = dimmed_colors(self);
        let virtual_dimmer = self
            .virtual_dimmers()
            .into_iter()
            .find(|(_, color_id)| *color_id == Some(capability_id))
            .map(|(dimmer_id, _)| dimmer_id);
        self.capabilities
            .retain(|capability| capability.id != capability_id);
        if let Some(virtual_dimmer) = virtual_dimmer
            && dimmed_colors(self) < dimmed_before
        {
            self.capabilities
                .retain(|capability| capability.id != virtual_dimmer);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_types::*;
    use super::super::tests::{TYPE, add_wheel_in, bar_with_cell, check_of, id, off};
    use super::*;
    use crate::dmx::ColorSpace;
    use crate::model::MotionAxis;
    use std::collections::BTreeMap;

    fn kinds(fixture_type: &FixtureType) -> Vec<&'static str> {
        let capabilities = fixture_type.capabilities.iter();
        capabilities.map(|item| item.body.kind_name()).collect()
    }

    fn channels(fixture_type: &FixtureType) -> Vec<Vec<u16>> {
        let capabilities = fixture_type.capabilities.iter();
        capabilities.map(|item| item.body.channels()).collect()
    }

    #[test]
    fn a_capability_that_goes_leaves_its_channels_and_takes_the_virtual_dimmer_on_it_along() {
        let mut fixture_type = rgb_type(TYPE, "RGB");
        add_custom(&mut fixture_type, id(0x60), "Gobo");
        assert_eq!(
            kinds(&fixture_type),
            ["Color Mixer", "Virtual Dimmer", "Custom"]
        );
        let remove = FixtureTypeEdit::RemoveCapability(color_of(TYPE));
        fixture_type
            .apply(remove.clone(), &mut Uuid::new_v4)
            .unwrap();
        assert_eq!(kinds(&fixture_type), ["Custom"]);
        assert_eq!(fixture_type.channel_count(), 4);
        // With a wheel that can go dark beside the mixer, the virtual dimmer stays for the wheel
        // and goes with that.
        let mut both = rgb_type(TYPE, "RGB and wheel");
        add_wheel_in(&mut both, None, id(0x61), off().dark());
        both.apply(remove.clone(), &mut Uuid::new_v4).unwrap();
        assert_eq!(kinds(&both), ["Virtual Dimmer", "Color Wheel"]);
        let remove_wheel = FixtureTypeEdit::RemoveCapability(id(0x61));
        both.apply(remove_wheel, &mut Uuid::new_v4).unwrap();
        assert_eq!(kinds(&both), Vec::<&str>::new());
        assert_eq!(check_of(&fixture_type), Ok(()));
        assert_eq!(
            fixture_type.apply(remove, &mut Uuid::new_v4),
            Err(FixtureTypeError::CapabilityNotFound(color_of(TYPE)))
        );
    }

    #[test]
    fn a_part_that_goes_takes_its_capabilities_and_leaves_the_channels() {
        let (mut bar, carrier, _) = bar_with_cell();
        add_dimmer(&mut bar);
        bar.apply(FixtureTypeEdit::RemovePart(carrier), &mut Uuid::new_v4)
            .unwrap();
        assert!(bar.parts.is_empty());
        assert_eq!(kinds(&bar), ["Dim"]);
        assert_eq!(bar.channel_count(), 2);
        assert_eq!(check_of(&bar), Ok(()));
        assert_eq!(
            bar.apply(FixtureTypeEdit::RemovePart(carrier), &mut Uuid::new_v4),
            Err(FixtureTypeError::PartNotFound(carrier))
        );
    }

    #[test]
    fn new_capabilities_land_on_the_first_free_channels_and_the_type_grows_without_one() {
        // A dimmer on channel 1, nothing on 2, a macro on 3.
        let mut fixture_type = dimmer_type(TYPE, "Lamp");
        fixture_type.defaults.push(7);
        add_custom(&mut fixture_type, id(0x60), "Macro");
        let mixer = CapabilityBody::ColorMixer {
            color_space: ColorSpace::Rgb,
            ranges: BTreeMap::from([
                (MixerColor::Red, whole(Channels::of_8_bit(1))),
                (MixerColor::Green, whole(Channels::of_8_bit(2))),
            ]),
        };
        let pan = MotionAxis {
            range: ChannelRange::new(Channels::of_channels(&[3, 4]).unwrap(), 0, 0xffff),
            from_deg: None,
            to_deg: None,
        };
        let motion = CapabilityBody::Motion {
            pan: Some(pan),
            tilt: None,
        };
        let added = vec![
            Capability::new(id(0x70), mixer),
            Capability::new(id(0x71), CapabilityBody::VirtualDimmer {}),
            Capability::new(id(0x72), motion),
        ];
        fixture_type
            .apply(FixtureTypeEdit::AddCapabilities(added), &mut Uuid::new_v4)
            .unwrap();
        assert_eq!(
            channels(&fixture_type),
            [vec![1], vec![3], vec![2, 4], vec![], vec![5, 6]]
        );
        assert_eq!(fixture_type.defaults, [0, 7, 0, 0, 0, 0]);
        assert_eq!(check_of(&fixture_type), Ok(()));
    }

    #[test]
    fn a_new_mixer_color_lands_on_the_first_free_channel_and_only_a_mixer_takes_one_it_lacks() {
        // Red, green and blue on 1 to 3, nothing on 4, a macro on 5.
        let mut fixture_type = rgb_type(TYPE, "RGB");
        add_channel(&mut fixture_type);
        add_custom(&mut fixture_type, id(0x60), "Macro");
        let mut add = |capability_id, mixer_color| {
            let edit = FixtureTypeEdit::AddMixerColor {
                capability_id,
                mixer_color,
            };
            fixture_type.apply(edit, &mut Uuid::new_v4)
        };
        add(color_of(TYPE), MixerColor::White).unwrap();
        add(color_of(TYPE), MixerColor::Amber).unwrap();
        assert_eq!(
            add(color_of(TYPE), MixerColor::White),
            Err(FixtureTypeError::MixerColorTaken {
                capability_id: color_of(TYPE),
                mixer_color: "white",
            })
        );
        add(id(0x60), MixerColor::Lime).unwrap_err();
        assert_eq!(channels(&fixture_type)[0], [1, 2, 3, 4, 6]);
        assert_eq!(fixture_type.channel_count(), 6);
        assert_eq!(check_of(&fixture_type), Ok(()));
    }

    #[test]
    fn a_copied_part_brings_copies_of_its_capabilities_on_free_channels() {
        let (mut bar, carrier, cell) = bar_with_cell();
        bar.defaults[0] = 9;
        bar.apply(FixtureTypeEdit::DuplicatePart(cell), &mut Uuid::new_v4)
            .unwrap();
        assert_eq!(check_of(&bar), Ok(()));
        let cells = &bar.part(carrier).unwrap().parts;
        assert_eq!(cells.len(), 2);
        assert_ne!(cells[1].id, cell);
        assert_eq!(
            kinds(&bar),
            [
                "Color Mixer",
                "Virtual Dimmer",
                "Color Mixer",
                "Virtual Dimmer"
            ]
        );
        assert_eq!(channels(&bar), [vec![1], vec![], vec![2], vec![]]);
        assert_eq!(bar.defaults, [9, 9]);
        let copy = &bar.capabilities[2];
        assert_eq!(copy.part_id, Some(cells[1].id));
        // The copied virtual dimmer dims the copied color.
        assert_eq!(
            bar.dimmed_color(bar.capabilities[3].id)
                .map(|color| color.id),
            Some(copy.id)
        );
    }
}
