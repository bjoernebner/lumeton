//! Proposes the capabilities of a DMX mode. An import creates those a show plays; the rest stays in
//! the file until the user adds it.
//!
//! - Motion: pan and tilt together on the part of the lower axis. A pan without a tilt, or with
//!   several, turns its own part.
//! - Dim: every `Dimmer` channel of a part, else a virtual dimmer on its color mixer, else an
//!   On/Off on its shutter if the file has a closed and an open position. A color wheel with a black
//!   position that none of these dims gets a virtual dimmer of its own.
//! - Color: a mixer of the part's mixer colors, and one Color per color wheel and per Kelvin channel
//!   (`CTC`).
//! - UV: a Custom capability per ultraviolet channel, unless it is dimmed (`ultraviolet`).
//! - Beam: the plain Strobe, Gobo, Gobo Rotation, Prism, Focus, Zoom, Iris, Frost, Fog and Haze.
//! - Only offered: the mixers of a part with several, because their colors are only sorted by their
//!   order, and a Custom capability for every other function, including pulse, random and effect
//!   strobes.
//!
//! What is not created, or in doubt, gets a remark.
//!
//! Every named channel set becomes a setting, except on a mixer and a Motion. Gobo and Prism play
//! from their first set to the last, as far as no other function lies between them.

use super::ContentRejection;
use super::attribute::{self, BeamAttribute};
use super::functions::{Piece, ReadChannel, ReadFunction};
use super::remark::{Reason, Remark};
use super::stretch::LEFT_OVER;
use crate::dmx::{ColorSpace, MixerColor};
use crate::model::{
    Capability, CapabilityBody, ChannelRange, FixturePart, FixtureType, MotionAxis, Setting,
};
use crate::model::{LevelPlay, find_part};
use imbl::Vector;
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

type KindOfLevel = fn(LevelPlay) -> CapabilityBody;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Proposed {
    pub capability: Capability,
    /// Whether an import creates it.
    pub by_default: bool,
}

impl Proposed {
    fn created(capability: Capability) -> Self {
        Self {
            capability,
            by_default: true,
        }
    }

    fn offered(capability: Capability) -> Self {
        Self {
            capability,
            by_default: false,
        }
    }
}

/// The defaults of the channels byte by byte, coarse first, and 0 where there is no channel.
pub(super) fn default_of(channels: &[ReadChannel], footprint: usize) -> Vec<u8> {
    let mut rest = vec![0; footprint];
    for channel in channels {
        let bytes = channel.offsets.len();
        for (place, offset) in channel.offsets.iter().enumerate() {
            let shift = 8 * (bytes - 1 - place);
            if let Some(byte) = usize::from(*offset)
                .checked_sub(1)
                .and_then(|index| rest.get_mut(index))
            {
                *byte = ((channel.default >> shift) & 0xff) as u8;
            }
        }
    }
    rest
}

/// First Motion, Dim and Color of each part in tree order, then the rest channel by channel.
pub(super) fn proposed_capabilities(
    parts: &Vector<FixturePart>,
    channels: &[ReadChannel],
    new_id: fn() -> Uuid,
) -> Result<(Vec<Proposed>, Vec<Remark>), ContentRejection> {
    let mut parents = HashMap::new();
    let mut places = vec![None];
    collect_places(parts, None, &mut parents, &mut places);
    let mut proposal = Proposal {
        channels,
        taken: HashSet::new(),
        remarks: Vec::new(),
        new_id,
    };
    let mut motions = proposal.motions(parts, &parents, &places)?;
    let mut proposed = Vec::new();
    for place in &places {
        proposed.extend(motions.remove(place).map(Proposed::created));
        proposed.extend(proposal.dim_and_colors(*place));
    }
    let mut proposed = with_dimmed_wheels(parts, proposed, new_id);
    let dims = |body: &CapabilityBody| {
        body.dims_lights() || matches!(body, CapabilityBody::VirtualDimmer {})
    };
    let mut created = proposed.iter().filter(|one| one.by_default);
    if !created.any(|one| dims(&one.capability.body)) {
        proposal.remark_shutters_that_never_close();
    }
    for channel in channels {
        proposed.extend(proposal.others_on(channel));
    }
    Ok((proposed, proposal.remarks))
}

/// With a virtual dimmer after every created color wheel that has a black position and that nothing
/// dims.
fn with_dimmed_wheels(
    parts: &Vector<FixturePart>,
    proposed: Vec<Proposed>,
    new_id: fn() -> Uuid,
) -> Vec<Proposed> {
    let created = proposed.iter().filter(|one| one.by_default);
    let undimmed = FixtureType {
        id: new_id(),
        manufacturer: String::new(),
        name: String::new(),
        source: None,
        parts: parts.clone(),
        defaults: Vec::new(),
        capabilities: created.map(|one| one.capability.clone()).collect(),
    }
    .undimmed_colors();
    let with_dimmer = proposed.into_iter().flat_map(|one| {
        let color = &one.capability;
        let goes_dark = color.body.has_dark_setting() && undimmed.contains(&color.id);
        let dimmer = goes_dark.then(|| {
            let dimmer = Capability::new(new_id(), CapabilityBody::VirtualDimmer {});
            Proposed::created(dimmer.in_part(color.part_id))
        });
        [Some(one), dimmer].into_iter().flatten()
    });
    with_dimmer.collect()
}

/// Every part in tree order with its parent.
fn collect_places(
    parts: &Vector<FixturePart>,
    parent: Option<Uuid>,
    parents: &mut HashMap<Uuid, Option<Uuid>>,
    places: &mut Vec<Option<Uuid>>,
) {
    for part in parts {
        parents.insert(part.id, parent);
        places.push(Some(part.id));
        collect_places(&part.parts, Some(part.id), parents, places);
    }
}

struct Proposal<'a> {
    channels: &'a [ReadChannel],
    /// The ids of the functions a capability already plays.
    taken: HashSet<Uuid>,
    remarks: Vec<Remark>,
    new_id: fn() -> Uuid,
}

impl<'a> Proposal<'a> {
    /// In the order of the mode.
    fn functions_in(&self, place: Option<Uuid>) -> Vec<(&'a ReadChannel, &'a ReadFunction)> {
        self.channels
            .iter()
            .filter(|channel| channel.part_id == place)
            .flat_map(|channel| {
                channel
                    .functions
                    .iter()
                    .map(move |function| (channel, function))
            })
            .collect()
    }

    fn axis_in(
        &self,
        place: Option<Uuid>,
        attribute: &str,
    ) -> Option<(&'a ReadChannel, &'a ReadFunction)> {
        self.functions_in(place)
            .into_iter()
            .find(|(_, function)| function.attribute == attribute)
    }

    /// One Motion per part with a tilt. Its pan comes from the same part or the nearest one above.
    /// A pan without a tilt, or with several, turns its own part.
    fn motions(
        &mut self,
        parts: &Vector<FixturePart>,
        parents: &HashMap<Uuid, Option<Uuid>>,
        places: &[Option<Uuid>],
    ) -> Result<HashMap<Option<Uuid>, Capability>, ContentRejection> {
        let mut pans = HashMap::new();
        let mut tilts = HashMap::new();
        for place in places {
            if let Some(pan) = self.axis_in(*place, attribute::PAN) {
                pans.insert(*place, pan);
            }
            if let Some(tilt) = self.axis_in(*place, attribute::TILT) {
                tilts.insert(*place, tilt);
            }
        }
        let axis = |(channel, axis): (&'a ReadChannel, &'a ReadFunction)| {
            let travel = axis.travel();
            match travel {
                Some(travel) if !travel.is_travel() => Err(ContentRejection::Travel {
                    axis: axis.shown_name(),
                    part: channel
                        .part_id
                        .and_then(|id| find_part(parts, id))
                        .map(|part| part.name.clone()),
                    from: travel.from_deg,
                    to: travel.to_deg,
                }),
                _ => Ok(MotionAxis {
                    range: channel.travel_range(axis),
                    from_deg: travel.map(|travel| travel.from_deg),
                    to_deg: travel.map(|travel| travel.to_deg),
                }),
            }
        };
        let pan_of = |place: Option<Uuid>| {
            let above = std::iter::successors(Some(place), |at| {
                at.map(|id| parents.get(&id).copied().flatten())
            });
            above.into_iter().find_map(|at| pans.get(&at).copied())
        };
        let mut tilts_of: HashMap<Uuid, usize> = HashMap::new();
        for place in tilts.keys() {
            if let Some((_, pan)) = pan_of(*place) {
                *tilts_of.entry(pan.id).or_default() += 1;
            }
        }
        let mut motions = HashMap::new();
        let mut taken = Vec::new();
        for place in places {
            let Some(tilt) = tilts.get(place).copied() else {
                continue;
            };
            let pan = pan_of(*place).filter(|(_, pan)| tilts_of.get(&pan.id) == Some(&1));
            taken.extend(pan.map(|(_, pan)| pan.id));
            taken.push(tilt.1.id);
            let body = CapabilityBody::Motion {
                pan: pan.map(axis).transpose()?,
                tilt: Some(axis(tilt)?),
            };
            motions.insert(
                *place,
                Capability::new((self.new_id)(), body).in_part(*place),
            );
        }
        for place in places {
            let Some(pan) = pans.get(place).filter(|(_, pan)| !taken.contains(&pan.id)) else {
                continue;
            };
            taken.push(pan.1.id);
            let body = CapabilityBody::Motion {
                pan: Some(axis(*pan)?),
                tilt: None,
            };
            motions.insert(
                *place,
                Capability::new((self.new_id)(), body).in_part(*place),
            );
        }
        self.taken.extend(taken);
        Ok(motions)
    }

    /// Mixers that add light come first. A color the part has twice goes into a second mixer.
    fn mixers_in(
        &mut self,
        functions: &[(&'a ReadChannel, &'a ReadFunction)],
    ) -> Vec<CapabilityBody> {
        let mut mixers: Vec<(ColorSpace, BTreeMap<MixerColor, ChannelRange>)> = Vec::new();
        for (channel, function) in functions {
            let Some((color_space, mixer_color)) = attribute::mixer_color(&function.attribute)
            else {
                continue;
            };
            let of_space =
                |mixer: &&mut (ColorSpace, BTreeMap<_, ChannelRange>)| mixer.0 == color_space;
            let on_channel = mixers.iter().any(|(space, ranges)| {
                let range = ranges.get(&mixer_color);
                *space == color_space && range.is_some_and(|range| range.ch == channel.ch)
            });
            if on_channel {
                continue;
            }
            let Some(function) = channel.widest(&function.attribute) else {
                continue;
            };
            let range = channel.level_range(function);
            self.taken.insert(function.id);
            let free = mixers
                .iter_mut()
                .filter(of_space)
                .find(|(_, ranges)| !ranges.contains_key(&mixer_color));
            match free {
                Some((_, ranges)) => {
                    ranges.insert(mixer_color, range);
                }
                None => mixers.push((color_space, BTreeMap::from([(mixer_color, range)]))),
            }
        }
        mixers.sort_by_key(|(color_space, _)| *color_space == ColorSpace::Cmy);
        let mixers = mixers
            .into_iter()
            .map(|(color_space, ranges)| CapabilityBody::ColorMixer {
                color_space,
                ranges,
            });
        mixers.collect()
    }

    fn dim_and_colors(&mut self, place: Option<Uuid>) -> Vec<Proposed> {
        let functions = self.functions_in(place);
        let new_id = self.new_id;
        let new = |body: CapabilityBody| {
            Proposed::created(Capability::new(new_id(), body).in_part(place))
        };
        let mut mixers = self.mixers_in(&functions);
        let mixer = if mixers.len() == 1 {
            mixers.pop()
        } else {
            let colors = functions
                .iter()
                .filter(|(_, function)| attribute::mixer_color(&function.attribute).is_some());
            let colors = colors.map(|(channel, _)| channel.remark(Reason::SeveralMixers));
            self.remarks.extend(colors);
            None
        };
        let channels = self.channels.iter();
        let channels: Vec<&ReadChannel> = channels
            .filter(|channel| channel.part_id == place)
            .collect();
        let dimmers = channels.iter();
        let dimmers: Vec<(&ReadChannel, &ReadFunction)> = dimmers
            .filter_map(|channel| Some((*channel, channel.widest(attribute::DIMMER)?)))
            .collect();
        for (channel, _) in dimmers.iter().skip(1) {
            self.remarks.push(channel.remark(Reason::SeveralDims));
        }
        let mut made = Vec::new();
        for (channel, dimmer) in &dimmers {
            made.push(new(self.dim_on(channel, dimmer)));
        }
        let has_mixer = mixer.is_some();
        made.extend(mixer.map(new));
        if dimmers.is_empty() {
            let dim = if has_mixer {
                Some(CapabilityBody::VirtualDimmer {})
            } else {
                self.on_off_in(place)
            };
            made.extend(dim.map(new));
        }
        made.extend(
            mixers
                .into_iter()
                .map(|mixer| Proposed::offered(Capability::new(new_id(), mixer).in_part(place))),
        );
        // The positions of a color wheel share a channel; a part can have several wheels.
        for channel in &channels {
            let functions = self.wheel_on(channel, &|function| {
                attribute::picks_color_wheel_slot(&function.attribute)
            });
            let settings = positions_of(channel, &functions);
            if !settings.is_empty() {
                made.push(new(CapabilityBody::ColorWheel {
                    ch: channel.ch,
                    settings,
                }));
            }
        }
        // A Kelvin channel is warm at the smaller Kelvin value.
        for channel in &channels {
            let Some(kelvin) = channel.widest(attribute::CTC) else {
                continue;
            };
            self.taken.insert(kelvin.id);
            made.push(new(CapabilityBody::ColorTemperature(LevelPlay {
                range: channel.level_range(kelvin),
                settings: channel.named_settings(kelvin),
            })));
        }
        for channel in &channels {
            let Some(ultraviolet) = channel.widest(attribute::ULTRAVIOLET) else {
                continue;
            };
            self.taken.insert(ultraviolet.id);
            made.push(new(CapabilityBody::Custom {
                name: ultraviolet.label(),
                range: channel.level_range(ultraviolet),
                settings: Vec::new(),
            }));
        }
        made
    }

    fn dim_on(&mut self, channel: &ReadChannel, dimmer: &ReadFunction) -> CapabilityBody {
        self.taken.insert(dimmer.id);
        CapabilityBody::Dim(LevelPlay {
            range: channel.level_range(dimmer),
            settings: channel.named_settings(dimmer),
        })
    }

    /// The first shutter with a closed and an open position.
    fn on_off_in(&mut self, place: Option<Uuid>) -> Option<CapabilityBody> {
        let mut shutters = self.functions_in(place).into_iter().filter(is_shutter);
        shutters.find_map(|(channel, shutter)| {
            let functions = channel.functions.iter();
            let functions: Vec<&ReadFunction> = functions
                .filter(|function| function.attribute == shutter.attribute)
                .collect();
            let settings = on_off_settings(channel, &functions)?;
            self.taken
                .extend(functions.iter().map(|function| function.id));
            let ch = channel.ch;
            Some(CapabilityBody::OnOff { ch, settings })
        })
    }

    fn remark_shutters_that_never_close(&mut self) {
        let shutters = self.channels.iter().filter(|channel| {
            let mut functions = channel.functions.iter();
            functions.any(|function| is_shutter(&(*channel, function)))
        });
        let remarks = shutters.map(|channel| channel.remark(Reason::NeverCloses));
        self.remarks.extend(remarks);
    }

    /// The free functions that `picks` as a wheel. Marks them as taken.
    fn wheel_on(
        &mut self,
        channel: &'a ReadChannel,
        picks: &dyn Fn(&ReadFunction) -> bool,
    ) -> Vec<&'a ReadFunction> {
        let free = channel.functions.iter();
        let free = free.filter(|function| !self.taken.contains(&function.id) && picks(function));
        let functions: Vec<&ReadFunction> = free.collect();
        self.taken
            .extend(functions.iter().map(|function| function.id));
        functions
    }

    /// A wheel plays from its first position, across the values between two positions, where some
    /// fixtures turn it by hand. Turning it there is then no offer of its own.
    fn wheel_play(
        &mut self,
        channel: &'a ReadChannel,
        picks: &dyn Fn(&ReadFunction) -> bool,
    ) -> Option<LevelPlay> {
        let functions = self.wheel_on(channel, picks);
        let by_hand = format!("{}WheelIndex", functions.first()?.attribute);
        let turns = |function: &ReadFunction| function.attribute == by_hand;
        let range = *ranges_over(channel, &functions, turns).first()?;
        let crossed = channel.functions.iter().filter(|function| {
            turns(function) && range.dmx_from < function.dmx_from && function.dmx_to < range.dmx_to
        });
        self.taken.extend(crossed.map(|function| function.id));
        let settings = positions_of(channel, &functions);
        Some(LevelPlay { range, settings })
    }

    /// What the channel gives beyond Dim, Color and Motion.
    fn others_on(&mut self, channel: &'a ReadChannel) -> Vec<Proposed> {
        let part_id = channel.part_id;
        let new_id = self.new_id;
        let new = |body: CapabilityBody| {
            Proposed::created(Capability::new(new_id(), body).in_part(part_id))
        };
        let shaping = |function: &ReadFunction| attribute::beam_attribute(&function.attribute);
        let mut made = self.strobes_on(channel);
        let gobo = self.wheel_play(channel, &|function| {
            shaping(function) == Some(BeamAttribute::Gobo)
        });
        made.extend(gobo.map(|gobo| new(CapabilityBody::Gobo(gobo))));
        let prism = self.wheel_play(channel, &|function| {
            shaping(function) == Some(BeamAttribute::Prism)
        });
        made.extend(prism.map(|prism| new(CapabilityBody::Prism(prism))));
        // Only within the attribute of the first: `Gobo1Pos` is an angle, `Gobo1PosRotate` a speed.
        let free = |taken: &HashSet<Uuid>, shaped: BeamAttribute| {
            let first = channel.functions.iter().find(|function| {
                !taken.contains(&function.id) && shaping(function) == Some(shaped)
            })?;
            channel.widest(&first.attribute)
        };
        let ranged: [(BeamAttribute, KindOfLevel); 7] = [
            (BeamAttribute::Focus, CapabilityBody::Focus),
            (BeamAttribute::Iris, CapabilityBody::Iris),
            (BeamAttribute::Frost, CapabilityBody::Frost),
            (BeamAttribute::Fog, CapabilityBody::Fog),
            (BeamAttribute::Haze, CapabilityBody::Haze),
            (BeamAttribute::GoboRotation, CapabilityBody::GoboRotation),
            (BeamAttribute::Zoom, CapabilityBody::Zoom),
        ];
        for (shaped, body) in ranged {
            if let Some(function) = free(&self.taken, shaped) {
                self.taken.insert(function.id);
                made.push(new(body(LevelPlay {
                    range: channel.level_range(function),
                    settings: channel.named_settings(function),
                })));
            }
        }
        made.extend(self.customs_on(channel));
        made
    }

    /// Every way to strobe is a capability of its own. Plain ones become a Strobe, the others a
    /// Custom capability with the name from the file. The first gets the settings of the shutter.
    fn strobes_on(&mut self, channel: &ReadChannel) -> Vec<Proposed> {
        let shaping = |function: &ReadFunction| attribute::beam_attribute(&function.attribute);
        let is_plain = |function: &&ReadFunction| attribute::strobes_plainly(&function.attribute);
        let strobes: Vec<&ReadFunction> = channel
            .functions
            .iter()
            .filter(|function| {
                !self.taken.contains(&function.id)
                    && shaping(function) == Some(BeamAttribute::Strobe)
            })
            .collect();
        let with_shutter = strobes
            .iter()
            .copied()
            .find(is_plain)
            .or(strobes.first().copied());
        let Some(with_shutter) = with_shutter.map(|strobe| strobe.id) else {
            return Vec::new();
        };
        let mut shutter_settings = Vec::new();
        for shutter in &channel.functions {
            if self.taken.contains(&shutter.id) || shaping(shutter) != Some(BeamAttribute::Shutter)
            {
                continue;
            }
            self.taken.insert(shutter.id);
            shutter_settings.extend(channel.shutter_settings(shutter));
        }
        let mut made = Vec::new();
        for strobe in strobes {
            self.taken.insert(strobe.id);
            let mut settings = channel.named_settings(strobe);
            if strobe.id == with_shutter {
                settings.append(&mut shutter_settings);
            }
            let range = channel.level_range(strobe);
            let new = |body: CapabilityBody| {
                Capability::new((self.new_id)(), body).in_part(channel.part_id)
            };
            made.push(if is_plain(&strobe) {
                Proposed::created(new(CapabilityBody::Strobe(LevelPlay { range, settings })))
            } else {
                self.remarks.push(channel.remark(Reason::OnlyOffered));
                Proposed::offered(new(CapabilityBody::Custom {
                    name: strobe.shown_name(),
                    range,
                    settings,
                }))
            });
        }
        made
    }

    /// One Custom capability per attribute. Several functions with the same attribute are played as
    /// one range, with a setting each.
    fn customs_on(&mut self, channel: &ReadChannel) -> Vec<Proposed> {
        let mut attributes: Vec<&str> = Vec::new();
        for function in &channel.functions {
            let attribute = function.attribute.as_str();
            if !self.taken.contains(&function.id) && !attributes.contains(&attribute) {
                attributes.push(attribute);
            }
        }
        let mut made = Vec::new();
        for attribute in attributes {
            let of_attribute: Vec<&ReadFunction> = channel
                .functions
                .iter()
                .filter(|function| {
                    !self.taken.contains(&function.id) && function.attribute == attribute
                })
                .collect();
            let (name, range, settings) = match of_attribute.as_slice() {
                // The function is all of its channel, so it is called like the channel, and what the
                // file says about it is a setting.
                [only] if only.label.is_some() && channel.functions.len() == 1 => {
                    let said = only.own_name().map(|_| channel.list_settings(only));
                    (
                        only.label(),
                        Some(channel.level_range(only)),
                        said.unwrap_or_default(),
                    )
                }
                [only] => (
                    only.shown_name(),
                    Some(channel.level_range(only)),
                    channel.named_settings(only),
                ),
                several => {
                    let settings = several
                        .iter()
                        .flat_map(|function| channel.list_settings(function));
                    (
                        of_attribute
                            .first()
                            .map(|first| first.label())
                            .unwrap_or_default(),
                        widest(ranges_over(channel, several, |_| false)),
                        settings.collect(),
                    )
                }
            };
            let Some(range) = range else {
                continue;
            };
            let plays_it = |function: &ReadFunction| {
                function.attribute == attribute && self.taken.contains(&function.id)
            };
            let is_axis = [attribute::PAN, attribute::TILT].contains(&attribute);
            self.remarks.push(channel.remark(match attribute {
                LEFT_OVER => channel.problem.unwrap_or(Reason::Unread),
                _ if is_axis && !channel.functions.iter().any(plays_it) => Reason::SeveralAxes,
                _ => Reason::OnlyOffered,
            }));
            self.taken
                .extend(of_attribute.iter().map(|function| function.id));
            let body = CapabilityBody::Custom {
                name,
                range,
                settings,
            };
            made.push(Proposed::offered(
                Capability::new((self.new_id)(), body).in_part(channel.part_id),
            ));
        }
        made
    }
}

fn is_shutter((_, function): &(&ReadChannel, &ReadFunction)) -> bool {
    attribute::beam_attribute(&function.attribute) == Some(BeamAttribute::Shutter)
}

/// Every position of a wheel.
fn positions_of(channel: &ReadChannel, functions: &[&ReadFunction]) -> Vec<Setting> {
    let settings = functions.iter();
    settings
        .flat_map(|function| channel.wheel_settings(function))
        .collect()
}

/// Every stretch of the shutter as a setting. If the file does not split it into closed and open,
/// the DMX values with the smallest and greatest physical value become the two settings. `None`
/// for a shutter that never closes or never opens.
fn on_off_settings(channel: &ReadChannel, shutter: &[&ReadFunction]) -> Option<Vec<Setting>> {
    let settings: Vec<Setting> = (shutter.iter())
        .flat_map(|function| channel.shutter_settings(function))
        .collect();
    let has = |dark: bool| settings.iter().any(|setting| setting.dark == dark);
    if has(true) && has(false) {
        return Some(settings);
    }
    let pieces: Vec<Piece> = (shutter.iter())
        .flat_map(|function| channel.pieces(function))
        .collect();
    let closed = pieces.iter().map(|piece| piece.low());
    let closed = closed.min_by(|one, other| one.0.total_cmp(&other.0))?;
    let open = pieces.iter().rev().map(|piece| piece.high());
    let open = open.max_by(|one, other| one.0.total_cmp(&other.0))?;
    (closed.0 < 0.5 && open.0 >= 0.5 && closed.1 != open.1).then(|| {
        vec![
            Setting::new("Closed", closed.1, closed.1).dark(),
            Setting::new("Open", open.1, open.1),
        ]
    })
}

/// The ranges over these functions with no other function in them, because two capabilities must not
/// share DMX values. The file may say nothing about some of their values, and a range runs across
/// functions that `crosses` picks.
fn ranges_over(
    channel: &ReadChannel,
    functions: &[&ReadFunction],
    crosses: impl Fn(&ReadFunction) -> bool,
) -> Vec<ChannelRange> {
    let on_channel = channel.functions.iter();
    let mut in_order: Vec<&ReadFunction> = on_channel.filter(|one| !crosses(one)).collect();
    in_order.sort_unstable_by_key(|function| function.dmx_from);
    let ids: HashSet<Uuid> = functions.iter().map(|function| function.id).collect();
    let is_one = |function: &ReadFunction| ids.contains(&function.id);
    let runs = in_order.chunk_by(|one, next| is_one(one) == is_one(next));
    let ranges = runs.filter_map(|run| {
        let first = run.first().filter(|first| is_one(first))?;
        Some(ChannelRange::new(
            channel.ch,
            first.dmx_from,
            run.last()?.dmx_to,
        ))
    });
    ranges.collect()
}

/// Several equally wide ones leave the first.
fn widest(ranges: Vec<ChannelRange>) -> Option<ChannelRange> {
    let width = |range: &ChannelRange| range.dmx_to - range.dmx_from;
    ranges.into_iter().rev().max_by_key(width)
}
