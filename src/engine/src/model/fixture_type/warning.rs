//! Warnings at a fixture type, computed and never stored. Some are contradictions that keep a
//! capability from playing until they are solved ([`TypeProblem::stops_play`]); the others mean the
//! type plays differently than expected.

use super::{Capability, CapabilityBody, FixturePart, FixtureType, HeldBy, UsedSpan};
use imbl::Vector;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FixtureTypeWarning {
    pub fixture_type_id: Uuid,
    pub problem: TypeProblem,
    /// Whether the capability does not play because of it ([`TypeProblem::stops_play`]).
    pub stops_play: bool,
}

/// Without a capability the warning is about the type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TypeProblem {
    /// The capability and `other_id` both use `channel`, either for the same DMX values or for
    /// different bytes. Neither plays, because a value could mean both.
    ChannelShared {
        capability_id: Uuid,
        other_id: Uuid,
        channel: u16,
    },
    /// The capability uses `channel` for two bytes, e.g. pan fine and tilt coarse.
    ChannelTwice { capability_id: Uuid, channel: u16 },
    /// The type does not have `channel`.
    ChannelBeyondType { capability_id: Uuid, channel: u16 },
    /// Two settings share the values `dmx_from` to `dmx_to`.
    SettingsOverlap {
        capability_id: Uuid,
        dmx_from: u32,
        dmx_to: u32,
    },
    /// The setting at `index` starts above its end.
    SettingBackward { capability_id: Uuid, index: usize },
    /// An On/Off needs one dark setting and one that is not.
    OnOffWithoutBoth { capability_id: Uuid },
    /// A virtual dimmer without a color of its own to dim in its part: a color mixer, or a color
    /// wheel with a dark setting.
    VirtualDimmerWithoutColor { capability_id: Uuid },
    /// No setting of the color wheel names a color, so the wheel never moves.
    WheelWithoutColors { capability_id: Uuid },
    /// Nothing dims the Color, so the light cannot go dark, not even under Blackout.
    ColorWithoutDim { capability_id: Uuid },
}

impl TypeProblem {
    /// The capability that does not play because of the problem.
    pub(crate) fn stops_play(&self) -> Option<Uuid> {
        match self {
            Self::ChannelShared { capability_id, .. }
            | Self::ChannelTwice { capability_id, .. }
            | Self::ChannelBeyondType { capability_id, .. }
            | Self::SettingsOverlap { capability_id, .. }
            | Self::SettingBackward { capability_id, .. }
            | Self::OnOffWithoutBoth { capability_id }
            | Self::VirtualDimmerWithoutColor { capability_id } => Some(*capability_id),
            Self::WheelWithoutColors { .. } | Self::ColorWithoutDim { .. } => None,
        }
    }
}

impl FixtureType {
    pub(crate) fn warnings(&self) -> Vec<FixtureTypeWarning> {
        let mut problems = self.contradictions();
        problems.extend(self.unexpected());
        let fixture_type_id = self.id;
        let warning = |problem: TypeProblem| FixtureTypeWarning {
            fixture_type_id,
            stops_play: problem.stops_play().is_some(),
            problem,
        };
        problems.into_iter().map(warning).collect()
    }

    /// The capabilities that do not play because of a contradiction.
    pub(crate) fn silent_capabilities(&self) -> HashSet<Uuid> {
        self.contradictions()
            .iter()
            .filter_map(TypeProblem::stops_play)
            .collect()
    }

    /// The problems that keep a capability from playing.
    fn contradictions(&self) -> Vec<TypeProblem> {
        let spans: Vec<Vec<UsedSpan>> = self
            .capabilities
            .iter()
            .map(|capability| capability.body.used_spans())
            .collect();
        // Only what shares a channel can collide.
        let mut on_channel: HashMap<u16, Vec<usize>> = HashMap::new();
        for (index, capability) in self.capabilities.iter().enumerate() {
            for channel in capability.body.channels() {
                on_channel.entry(channel).or_default().push(index);
            }
        }
        let virtual_dimmers = self.virtual_dimmers();
        let mut warnings = Vec::new();
        for (index, capability) in self.capabilities.iter().enumerate() {
            let capability_id = capability.id;
            let channels = capability.body.channels();
            let addresses = capability.body.addresses();
            let within = addresses.iter().filter_map(|ch| ch.repeated_channel());
            let across = addresses.iter().enumerate().filter_map(|(place, ch)| {
                let before = addresses[..place].iter();
                before.filter_map(|other| ch.shares_channel(*other)).min()
            });
            let twice = within.chain(across).min();
            if let Some(channel) = twice {
                warnings.push(TypeProblem::ChannelTwice {
                    capability_id,
                    channel,
                });
            }
            let beyond = channels
                .iter()
                .find(|channel| usize::from(**channel) > self.channel_count());
            if let Some(channel) = beyond {
                warnings.push(TypeProblem::ChannelBeyondType {
                    capability_id,
                    channel: *channel,
                });
            }
            let mut neighbors: Vec<usize> = channels
                .iter()
                .filter_map(|channel| on_channel.get(channel))
                .flatten()
                .copied()
                .filter(|other| *other != index)
                .collect();
            neighbors.sort_unstable();
            neighbors.dedup();
            let shared = neighbors.into_iter().find_map(|other| {
                let channel = collision(&spans[index], &spans[other])?;
                Some((self.capabilities.get(other)?.id, channel))
            });
            if let Some((other_id, channel)) = shared {
                warnings.push(TypeProblem::ChannelShared {
                    capability_id,
                    other_id,
                    channel,
                });
            }
            let settings = capability.body.settings();
            if let Some(index) = settings
                .iter()
                .position(|setting| setting.dmx_from > setting.dmx_to)
            {
                warnings.push(TypeProblem::SettingBackward {
                    capability_id,
                    index,
                });
            }
            let overlap = settings.iter().enumerate().find_map(|(place, setting)| {
                let other = settings[..place]
                    .iter()
                    .find(|other| other.overlaps(setting))?;
                Some((
                    setting.dmx_from.max(other.dmx_from),
                    setting.dmx_to.min(other.dmx_to),
                ))
            });
            if let Some((dmx_from, dmx_to)) = overlap {
                warnings.push(TypeProblem::SettingsOverlap {
                    capability_id,
                    dmx_from,
                    dmx_to,
                });
            }
            match &capability.body {
                CapabilityBody::OnOff { settings, .. } => {
                    let has = |dark: bool| settings.iter().any(|setting| setting.dark == dark);
                    if !(has(true) && has(false)) {
                        warnings.push(TypeProblem::OnOffWithoutBoth { capability_id });
                    }
                }
                CapabilityBody::VirtualDimmer {}
                    if virtual_dimmers.contains(&(capability_id, None)) =>
                {
                    warnings.push(TypeProblem::VirtualDimmerWithoutColor { capability_id });
                }
                _ => {}
            }
        }
        warnings
    }

    /// The problems of a type that plays, but not as expected.
    fn unexpected(&self) -> Vec<TypeProblem> {
        let undimmed = self.undimmed_colors();
        let mut warnings = Vec::new();
        for capability in &self.capabilities {
            let capability_id = capability.id;
            if let CapabilityBody::ColorWheel { settings, .. } = &capability.body
                && settings.iter().all(|setting| setting.color.is_none())
            {
                warnings.push(TypeProblem::WheelWithoutColors { capability_id });
            }
            if undimmed.contains(&capability_id) {
                warnings.push(TypeProblem::ColorWithoutDim { capability_id });
            }
        }
        warnings
    }

    /// The mixers and wheels that nothing dims, in the order of the type. A Dim reaches a color when
    /// it is its virtual dimmer, or when every lamp the color acts on has a dimmer in its part or
    /// above. A wheel also counts as dimmed by the virtual dimmer of a mixer in its lamp, because the
    /// lamp multiplies its colors. A second mixer or a second wheel does not: it can be a light of its
    /// own, which needs its own virtual dimmer.
    pub(crate) fn undimmed_colors(&self) -> Vec<Uuid> {
        // Collected once, because a lamp with many pixels has hundreds of colors.
        let lamps = self.lamps();
        let has_own: HashSet<Uuid> = (self.virtual_dimmers().into_iter())
            .filter_map(|(_, color_id)| color_id)
            .collect();
        let is_mixer = |body: &CapabilityBody| matches!(body, CapabilityBody::ColorMixer { .. });
        let mut dims_at = HashSet::new();
        let mut dims_mixer_at = HashSet::new();
        for capability in &self.capabilities {
            if capability.body.dims_lights() {
                dims_at.insert(capability.part_id);
            } else if is_mixer(&capability.body) && has_own.contains(&capability.id) {
                dims_mixer_at.insert(capability.part_id);
            }
        }
        let is_dimmed = |color: &Capability| {
            let dims = |part: &Option<Uuid>| {
                dims_at.contains(part) || !is_mixer(&color.body) && dims_mixer_at.contains(part)
            };
            let mut own_lamps = lamps.iter().filter(|lamp| lamp.contains(&color.part_id));
            has_own.contains(&color.id) || own_lamps.all(|lamp| lamp.iter().any(dims))
        };
        // A Kelvin channel changes the tint, not the brightness, so it needs no Dim.
        let needs_dim = |body: &CapabilityBody| {
            is_mixer(body) || matches!(body, CapabilityBody::ColorWheel { .. })
        };
        let colors = self.capabilities.iter().filter(|one| needs_dim(&one.body));
        let undimmed = colors.filter(|color| !is_dimmed(color));
        undimmed.map(|color| color.id).collect()
    }

    /// The lowest parts with a Dim or a Color, each with every part above it. `None` is the type
    /// itself.
    fn lamps(&self) -> Vec<Vec<Option<Uuid>>> {
        let parents = part_parents(&self.parts);
        let lit = self
            .capabilities
            .iter()
            .filter(|capability| matches!(capability.body.held_by(), HeldBy::Dim | HeldBy::Color));
        let lit: HashSet<Option<Uuid>> = lit.map(|capability| capability.part_id).collect();
        let chains = lit.into_iter().map(|part| chain_up(part, &parents));
        let mut chains: Vec<Vec<Option<Uuid>>> = chains.collect();
        let above: HashSet<Option<Uuid>> = (chains.iter())
            .flat_map(|chain| chain.iter().skip(1).copied())
            .collect();
        chains.retain(|chain| chain.first().is_some_and(|part| !above.contains(part)));
        chains
    }
}

/// The lowest channel on which the two collide.
fn collision(own: &[UsedSpan], other: &[UsedSpan]) -> Option<u16> {
    own.iter()
        .flat_map(|span| other.iter().filter_map(|theirs| span.collides(*theirs)))
        .min()
}

/// The part and every part above it, up to the type itself (`None`).
fn chain_up(part_id: Option<Uuid>, parents: &HashMap<Uuid, Option<Uuid>>) -> Vec<Option<Uuid>> {
    let mut chain = vec![part_id];
    let mut part = part_id;
    while let Some(id) = part {
        part = parents.get(&id).copied().flatten();
        chain.push(part);
    }
    chain
}

/// The parent of every part; `None` is the type itself.
fn part_parents(parts: &Vector<FixturePart>) -> HashMap<Uuid, Option<Uuid>> {
    fn collect(
        parts: &Vector<FixturePart>,
        parent: Option<Uuid>,
        parents: &mut HashMap<Uuid, Option<Uuid>>,
    ) {
        for part in parts {
            parents.insert(part.id, parent);
            collect(&part.parts, Some(part.id), parents);
        }
    }
    let mut parents = HashMap::new();
    collect(parts, None, &mut parents);
    parents
}

#[cfg(test)]
mod tests {
    use super::super::test_types::*;
    use super::super::tests::{add_wheel_in, off};
    use super::super::{AxisLengths, ChannelRange, Channels, MotionAxis, Setting};
    use super::*;
    use crate::dmx::{ColorSpace, MixerColor};
    use crate::model::LevelPlay;
    use crate::model::rotation::AxisDegrees;
    use crate::value::{Color, Percent};

    const TYPE: Uuid = Uuid::from_u128(1);
    const PART: Uuid = Uuid::from_u128(2);
    const WHEEL: Uuid = Uuid::from_u128(3);
    const STROBE: Uuid = Uuid::from_u128(4);

    fn problems(fixture_type: &FixtureType) -> Vec<TypeProblem> {
        fixture_type
            .warnings()
            .into_iter()
            .map(|warning| warning.problem)
            .collect()
    }

    fn with_capability(mut fixture_type: FixtureType, capability: Capability) -> FixtureType {
        fixture_type.capabilities.push_back(capability);
        fixture_type
    }

    /// A color wheel with a setting of ten values per name. Only `Red` names its color.
    fn color_wheel(fixture_type: &mut FixtureType, names: &[&str]) -> Capability {
        let ch = add_channel(fixture_type);
        let settings = (0..).zip(names).map(|(place, name)| {
            let setting = Setting::new(name, place * 10, place * 10 + 9);
            match *name {
                "Red" => setting.with_color(Color::new(Percent::ZERO, Percent::ONE)),
                _ => setting,
            }
        });
        let settings = settings.collect();
        Capability::new(WHEEL, CapabilityBody::ColorWheel { ch, settings })
    }

    fn strobe(id: Uuid, ch: Channels, dmx_from: u32, dmx_to: u32) -> Capability {
        let body = CapabilityBody::Strobe(LevelPlay {
            range: ChannelRange::new(ch, dmx_from, dmx_to),
            settings: Vec::new(),
        });
        Capability::new(id, body)
    }

    #[test]
    fn a_color_that_nothing_dims_stays_lit_even_under_blackout() {
        let rgb = rgb_type(TYPE, "RGB");
        assert_eq!(problems(&rgb), [], "the virtual dimmer dims it");
        let mut without = rgb;
        without
            .capabilities
            .retain(|capability| capability.id != dim_of(TYPE));
        assert_eq!(
            problems(&without),
            [TypeProblem::ColorWithoutDim {
                capability_id: color_of(TYPE)
            }]
        );
        assert!(without.silent_capabilities().is_empty(), "it plays");
        // A dimmer of the whole fixture dims the color of a cell.
        let mut cell = blank_type(TYPE, "Cell");
        cell.parts.push_back(FixturePart {
            id: PART,
            name: "Cell".into(),
            offset: AxisLengths::ZERO,
            rotation: AxisDegrees::ZERO,
            parts: Vector::new(),
        });
        add_dimmer(&mut cell);
        add_mixer_in(&mut cell, Some(PART), &[MixerColor::Red]);
        cell.capabilities
            .retain(|capability| capability.id != dim_of(PART));
        assert_eq!(problems(&cell), []);
        // The virtual dimmer of a mixer also darkens a wheel in the same lamp.
        let mut wheel = rgb_type(TYPE, "Wheel");
        let wheel_capability = color_wheel(&mut wheel, &["Red"]);
        let wheel = with_capability(wheel, wheel_capability);
        assert_eq!(problems(&wheel), []);
        // Not so that of another wheel, because two wheels can be two lights.
        let mut wheels = blank_type(TYPE, "Two wheels");
        let first = Uuid::from_u128(0x14);
        add_wheel_in(&mut wheels, None, first, off().dark());
        wheels.capabilities.push_back(Capability::new(
            dim_of(TYPE),
            CapabilityBody::VirtualDimmer {},
        ));
        assert_eq!(problems(&wheels), []);
        add_wheel_in(&mut wheels, None, WHEEL, off().dark());
        assert_eq!(
            problems(&wheels),
            [TypeProblem::ColorWithoutDim {
                capability_id: WHEEL
            }]
        );
        // With two mixers in one place, one virtual dimmer only dims the first.
        let mut mixers = rgb_type(TYPE, "Two mixers");
        let second = Uuid::from_u128(0x13);
        let white = [(MixerColor::White, whole(add_channel(&mut mixers)))];
        let body = CapabilityBody::ColorMixer {
            color_space: ColorSpace::Rgb,
            ranges: white.into(),
        };
        let mixers = with_capability(mixers, Capability::new(second, body));
        assert_eq!(
            problems(&mixers),
            [TypeProblem::ColorWithoutDim {
                capability_id: second
            }]
        );
        let own = Capability::new(STROBE, CapabilityBody::VirtualDimmer {});
        assert_eq!(problems(&with_capability(mixers.clone(), own)), []);
        let mut dimmed = mixers;
        let range = whole(add_channel(&mut dimmed));
        let settings = Vec::new();
        let dim = Capability::new(STROBE, CapabilityBody::Dim(LevelPlay { range, settings }));
        assert_eq!(problems(&with_capability(dimmed, dim)), []);
        let mut cells = blank_type(TYPE, "Cells");
        cells.parts.push_back(FixturePart {
            id: PART,
            name: "Cell".into(),
            offset: AxisLengths::ZERO,
            rotation: AxisDegrees::ZERO,
            parts: Vector::new(),
        });
        add_mixer_in(&mut cells, Some(PART), &[MixerColor::Red]);
        let cells_wheel = color_wheel(&mut cells, &["Red"]);
        let cells = with_capability(cells, cells_wheel);
        assert_eq!(problems(&cells), []);
        let mut kelvin = blank_type(TYPE, "Kelvin");
        let range = whole(add_channel(&mut kelvin));
        let body = CapabilityBody::ColorTemperature(LevelPlay {
            range,
            settings: Vec::new(),
        });
        let kelvin = with_capability(kelvin, Capability::new(color_of(TYPE), body));
        assert_eq!(problems(&kelvin), []);
    }

    #[test]
    fn a_color_wheel_without_a_single_color_sends_nothing() {
        let mut fixture_type = dimmer_type(TYPE, "Wheel");
        let wheel = color_wheel(&mut fixture_type, &["1", "2"]);
        let without = with_capability(fixture_type.clone(), wheel);
        assert_eq!(
            problems(&without),
            [TypeProblem::WheelWithoutColors {
                capability_id: WHEEL
            }]
        );
        let mut fixture_type = fixture_type;
        let wheel = color_wheel(&mut fixture_type, &["Open", "Red"]);
        assert_eq!(problems(&with_capability(fixture_type, wheel)), []);
    }

    /// The type keeps what the user typed, but neither capability plays.
    #[test]
    fn two_capabilities_that_share_dmx_values_of_a_channel_both_carry_a_warning_and_do_not_play() {
        // One shutter channel: Dim up to 127, strobe from 128.
        let mut apart = blank_type(TYPE, "PAR");
        let ch = add_channel(&mut apart);
        let dim = CapabilityBody::Dim(LevelPlay {
            range: ChannelRange::new(ch, 0, 127),
            settings: Vec::new(),
        });
        apart
            .capabilities
            .push_back(Capability::new(dim_of(TYPE), dim));
        let fine = with_capability(apart.clone(), strobe(STROBE, ch, 128, 255));
        assert_eq!(fine.check(), Ok(()));
        assert_eq!(problems(&fine), []);
        assert!(fine.silent_capabilities().is_empty());
        // A range that runs backward uses the same values, so 100 to 127 are shared.
        let shared = with_capability(apart.clone(), strobe(STROBE, ch, 255, 100));
        assert_eq!(shared.check(), Ok(()), "the type keeps it");
        assert_eq!(
            problems(&shared),
            [
                TypeProblem::ChannelShared {
                    capability_id: dim_of(TYPE),
                    other_id: STROBE,
                    channel: 1,
                },
                TypeProblem::ChannelShared {
                    capability_id: STROBE,
                    other_id: dim_of(TYPE),
                    channel: 1,
                },
            ]
        );
        assert_eq!(
            shared.silent_capabilities(),
            HashSet::from([dim_of(TYPE), STROBE])
        );
        // Settings count too.
        let mut closed = strobe(STROBE, ch, 200, 255);
        if let CapabilityBody::Strobe(LevelPlay { settings, .. }) = &mut closed.body {
            settings.push(Setting::new("Closed", 0, 7).dark());
        }
        let into_dim = with_capability(apart, closed);
        assert_eq!(into_dim.silent_capabilities().len(), 2);
    }

    #[test]
    fn addresses_that_cross_on_a_channel_do_not_play() {
        // A 16 bit dimmer on 1+2 and a strobe on 1 cross on channel 1, whatever their values.
        let mut fixture_type = blank_type(TYPE, "Lamp");
        fixture_type.defaults = vec![0; 3];
        let wide = Channels::of_channels(&[1, 2]).unwrap();
        let dim = CapabilityBody::Dim(LevelPlay {
            range: ChannelRange::new(wide, 0, 100),
            settings: Vec::new(),
        });
        fixture_type
            .capabilities
            .push_back(Capability::new(dim_of(TYPE), dim));
        let crossed = |ch: Channels| {
            let crossed = with_capability(fixture_type.clone(), strobe(STROBE, ch, 200, 255));
            problems(&crossed)
        };
        let shared = |channel: u16| {
            [
                TypeProblem::ChannelShared {
                    capability_id: dim_of(TYPE),
                    other_id: STROBE,
                    channel,
                },
                TypeProblem::ChannelShared {
                    capability_id: STROBE,
                    other_id: dim_of(TYPE),
                    channel,
                },
            ]
        };
        assert_eq!(crossed(Channels::of_8_bit(1)), shared(1));
        // The fine byte of one is the coarse byte of the other.
        assert_eq!(crossed(Channels::of_8_bit(2)), shared(2));
        assert_eq!(crossed(Channels::of_8_bit(3)), []);
        let once = Channels {
            coarse: 1,
            fine: Some(1),
            micro: None,
        };
        let mut twice = blank_type(TYPE, "Lamp");
        twice.defaults = vec![0; 1];
        let twice = with_capability(twice, strobe(STROBE, once, 0, 0xffff));
        assert_eq!(twice.check(), Ok(()), "the type keeps it");
        assert_eq!(
            problems(&twice),
            [TypeProblem::ChannelTwice {
                capability_id: STROBE,
                channel: 1,
            }]
        );
        assert!(twice.silent_capabilities().contains(&STROBE));
        // Pan fine on tilt coarse. Pan and tilt on the same address are allowed.
        let axis = |channels: &[u16]| {
            Some(MotionAxis {
                range: ChannelRange::new(Channels::of_channels(channels).unwrap(), 0, 0xffff),
                from_deg: None,
                to_deg: None,
            })
        };
        let motion = |pan: &[u16], tilt: &[u16]| {
            let body = CapabilityBody::Motion {
                pan: axis(pan),
                tilt: axis(tilt),
            };
            let mut head = blank_type(TYPE, "Head");
            head.defaults = vec![0; 4];
            problems(&with_capability(head, Capability::new(STROBE, body)))
        };
        assert_eq!(motion(&[1, 2], &[3, 4]), []);
        assert_eq!(motion(&[1, 2], &[1, 2]), []);
        assert_eq!(
            motion(&[1, 2], &[2, 3]),
            [TypeProblem::ChannelTwice {
                capability_id: STROBE,
                channel: 2,
            }]
        );
    }

    #[test]
    fn a_capability_on_a_channel_the_type_does_not_have_does_not_play() {
        let mut fixture_type = dimmer_type(TYPE, "Lamp");
        fixture_type
            .capabilities
            .push_back(strobe(STROBE, Channels::of_8_bit(3), 0, 255));
        assert_eq!(fixture_type.check(), Ok(()));
        assert_eq!(
            problems(&fixture_type),
            [TypeProblem::ChannelBeyondType {
                capability_id: STROBE,
                channel: 3,
            }]
        );
        assert_eq!(fixture_type.silent_capabilities(), HashSet::from([STROBE]));
        fixture_type.defaults = vec![0; 3];
        assert_eq!(problems(&fixture_type), []);
    }

    #[test]
    fn settings_that_overlap_or_run_backward_and_an_on_off_without_both_do_not_play() {
        let on_off = |settings: Vec<Setting>| {
            let mut fixture_type = blank_type(TYPE, "Spot");
            let ch = add_channel(&mut fixture_type);
            let body = CapabilityBody::OnOff { ch, settings };
            let fixture_type = with_capability(fixture_type, Capability::new(dim_of(TYPE), body));
            assert_eq!(fixture_type.check(), Ok(()), "the type keeps it");
            assert_eq!(
                fixture_type.silent_capabilities().is_empty(),
                problems(&fixture_type).is_empty()
            );
            problems(&fixture_type)
        };
        let capability_id = dim_of(TYPE);
        let off = || Setting::new("Off", 0, 7).dark();
        assert_eq!(on_off(vec![off(), Setting::new("On", 8, 255)]), []);
        for settings in [vec![off()], vec![Setting::new("On", 8, 255)], Vec::new()] {
            assert_eq!(
                on_off(settings),
                [TypeProblem::OnOffWithoutBoth { capability_id }]
            );
        }
        assert_eq!(
            on_off(vec![off(), Setting::new("On", 5, 255)]),
            [TypeProblem::SettingsOverlap {
                capability_id,
                dmx_from: 5,
                dmx_to: 7,
            }]
        );
        assert_eq!(
            on_off(vec![off(), Setting::new("On", 255, 8)]),
            [TypeProblem::SettingBackward {
                capability_id,
                index: 1,
            }]
        );
    }

    #[test]
    fn a_virtual_dimmer_dims_a_wheel_only_with_a_dark_setting_and_nothing_without_a_color() {
        let mut wheel = blank_type(TYPE, "Wheel");
        let body = color_wheel(&mut wheel, &["Off", "Red"]);
        let dimmer = Capability::new(STROBE, CapabilityBody::VirtualDimmer {});
        let mut wheel = with_capability(with_capability(wheel, body), dimmer);
        assert_eq!(
            problems(&wheel),
            [
                TypeProblem::VirtualDimmerWithoutColor {
                    capability_id: STROBE
                },
                TypeProblem::ColorWithoutDim {
                    capability_id: WHEEL
                },
            ]
        );
        if let CapabilityBody::ColorWheel { settings, .. } = &mut wheel.capabilities[0].body {
            settings[0].dark = true;
        }
        assert_eq!(problems(&wheel), []);
        let mut fixture_type = rgb_type(TYPE, "RGB");
        assert_eq!(problems(&fixture_type), []);
        let second = Capability::new(STROBE, CapabilityBody::VirtualDimmer {});
        fixture_type.capabilities.push_back(second);
        assert_eq!(
            problems(&fixture_type),
            [TypeProblem::VirtualDimmerWithoutColor {
                capability_id: STROBE
            }]
        );
        assert_eq!(fixture_type.silent_capabilities(), HashSet::from([STROBE]));
    }
}
