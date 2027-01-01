//! Finds the address of every channel of an OFL mode, including those repeated per pixel, fine
//! bytes and switching channels.

use super::OflModeRejection;
use super::definition::{
    Capability, ChannelOrder, ChannelSpec, Fixture, ModeChannel, ModeSpec, RepeatFor,
};
use super::matrix::Matrix;
use super::values::{default_in, stretch_of};
use crate::dmx::UNIVERSE_SIZE;
use crate::model::Channels;
use std::collections::HashMap;

/// Stands for the name of a pixel or group.
const PIXEL_KEY: &str = "$pixelKey";

/// How often a text can name its pixel. Real ones do it twice, and without a limit a short text could
/// stand for a very long one.
const MOST_PIXEL_KEYS: usize = 8;

/// A longer chain of switching channels counts as unused.
const MOST_SWITCHES: usize = 4;

/// Channels made of templates, with their fine and switching ones. Each template stands for one per
/// pixel and group, together 741 for the largest real device.
const MOST_FROM_TEMPLATES: usize = 16_384;

/// A channel of the device; a template channel has one per pixel or group.
#[derive(Clone, Debug)]
struct Known<'a> {
    /// The key of its coarse byte.
    key: String,
    spec: &'a ChannelSpec,
    /// The pixel or group it sits in.
    pixel: Option<String>,
}

/// Its addresses come coarse byte first.
#[derive(Clone, Debug)]
pub(super) struct PlacedChannel<'a> {
    pub spec: &'a ChannelSpec,
    pub pixel: Option<String>,
    /// The name to show.
    pub name: String,
    pub offsets: Vec<u16>,
}

/// Every channel a mode of the device can name.
#[derive(Debug)]
pub(super) struct DeviceChannels<'a> {
    known: Vec<Known<'a>>,
    /// The channel for a key, and which of its bytes, 0 for coarse.
    by_key: HashMap<String, (usize, usize)>,
    /// The channel that decides what a switching channel is, by the key of the latter.
    triggers: HashMap<String, usize>,
}

/// Replaces the pixel key in `text`.
pub(super) fn filled(text: &str, pixel: Option<&str>) -> String {
    match pixel {
        Some(pixel) => text.replacen(PIXEL_KEY, pixel, MOST_PIXEL_KEYS),
        None => text.to_owned(),
    }
}

impl<'a> DeviceChannels<'a> {
    pub(super) fn of(
        fixture: &'a Fixture,
        matrix: Option<&Matrix>,
    ) -> Result<Self, OflModeRejection> {
        let names = matrix.map_or(0, |matrix| matrix.names().count());
        let of_template = |spec: &ChannelSpec| {
            let switching = spec.capabilities().flat_map(Capability::switches);
            1 + spec.fine_channel_aliases.len() + switching.count()
        };
        let templates: usize = fixture.template_channels.values().map(of_template).sum();
        if templates.saturating_mul(names) > MOST_FROM_TEMPLATES {
            return Err(OflModeRejection::TooManyPixels);
        }
        let mut channels = Self {
            known: Vec::new(),
            by_key: HashMap::new(),
            triggers: HashMap::new(),
        };
        for (key, spec) in &fixture.template_channels {
            for pixel in matrix.into_iter().flat_map(Matrix::names) {
                channels.learn(filled(key, Some(pixel)), spec, Some(pixel.to_owned()));
            }
        }
        // A channel written for one pixel replaces its template.
        for (key, spec) in &fixture.available_channels {
            let replaced = channels
                .by_key
                .get(key)
                .and_then(|(at, _)| channels.known.get(*at));
            let pixel = replaced.and_then(|known| known.pixel.clone());
            channels.learn(key.clone(), spec, pixel);
        }
        Ok(channels)
    }

    fn learn(&mut self, key: String, spec: &'a ChannelSpec, pixel: Option<String>) {
        let at = self.known.len();
        for (byte, alias) in (1..).zip(&spec.fine_channel_aliases) {
            self.by_key
                .insert(filled(alias, pixel.as_deref()), (at, byte));
        }
        for alias in spec.capabilities().flat_map(Capability::switches) {
            self.triggers.insert(filled(alias, pixel.as_deref()), at);
        }
        self.by_key.insert(key.clone(), (at, 0));
        self.known.push(Known { key, spec, pixel });
    }

    /// The channels sorted by address, and the size of the mode. Unused addresses count too.
    pub(super) fn of_mode(
        &self,
        mode: &ModeSpec,
        matrix: Option<&Matrix>,
    ) -> Result<(Vec<PlacedChannel<'a>>, usize), OflModeRejection> {
        let keys = keys_of(mode, matrix)?;
        // The address of each byte of each channel.
        let mut places: HashMap<usize, HashMap<usize, u16>> = HashMap::new();
        for (address, key) in (1..).zip(&keys) {
            let Some(key) = key else {
                continue;
            };
            let Some(at_rest) = self.at_rest(key) else {
                continue;
            };
            let Some((at, byte)) = self.by_key.get(&at_rest).copied() else {
                return Err(OflModeRejection::ChannelNotFound(at_rest));
            };
            if places
                .entry(at)
                .or_default()
                .insert(byte, address)
                .is_some()
            {
                return Err(OflModeRejection::ChannelTwice(at_rest));
            }
        }
        let mut placed = Vec::new();
        for (at, bytes) in places {
            // A fine byte without its coarse one drives nothing.
            let offsets: Vec<u16> = (0..).map_while(|byte| bytes.get(&byte).copied()).collect();
            let Some(known) = self.known.get(at).filter(|_| !offsets.is_empty()) else {
                continue;
            };
            if offsets.len() > Channels::MAX_BYTES {
                return Err(OflModeRejection::TooManyBytes(known.key.clone()));
            }
            let pixel = known.pixel.as_deref();
            let name = known.spec.name.as_deref();
            placed.push(PlacedChannel {
                spec: known.spec,
                name: name.map_or_else(|| known.key.clone(), |name| filled(name, pixel)),
                pixel: known.pixel.clone(),
                offsets,
            });
        }
        placed.sort_by(|a, b| a.offsets.cmp(&b.offsets));
        Ok((placed, keys.len()))
    }

    /// The channel behind a key at rest. A switching channel gives the one its trigger picks by
    /// default, or `None` if it is unused then.
    fn at_rest(&self, key: &str) -> Option<String> {
        let mut key = key.to_owned();
        for _ in 0..MOST_SWITCHES {
            if self.by_key.contains_key(&key) {
                return Some(key);
            }
            let Some(trigger) = self.triggers.get(&key).and_then(|at| self.known.get(*at)) else {
                return Some(key);
            };
            let pixel = trigger.pixel.as_deref();
            let bytes = 1 + trigger.spec.fine_channel_aliases.len();
            let default = default_in(trigger.spec, bytes).unwrap_or(0);
            let there = trigger.spec.capabilities().find(|capability| {
                let (from, to) = stretch_of(trigger.spec, capability, bytes);
                (from..=to).contains(&default)
            })?;
            let written = there.switches().find(|alias| filled(alias, pixel) == key)?;
            key = filled(there.switched_to(written)?, pixel);
        }
        None
    }
}

/// By address, `None` for an unused one.
fn keys_of(
    mode: &ModeSpec,
    matrix: Option<&Matrix>,
) -> Result<Vec<Option<String>>, OflModeRejection> {
    let mut keys = Vec::new();
    for channel in &mode.channels {
        match channel {
            ModeChannel::Unused(()) => keys.push(None),
            ModeChannel::Key(key) => keys.push(Some(key.clone())),
            ModeChannel::PerPixel {
                repeat_for,
                channel_order,
                template_channels,
            } => {
                let pixels: Vec<&str> = match repeat_for {
                    RepeatFor::Keys(names) => names.iter().map(String::as_str).collect(),
                    RepeatFor::Each(order) => matrix
                        .and_then(|matrix| matrix.each(order))
                        .ok_or_else(|| OflModeRejection::PixelNotFound(order.clone()))?,
                };
                if pixels.len().saturating_mul(template_channels.len()) > UNIVERSE_SIZE {
                    return Err(OflModeRejection::TooManyChannels);
                }
                let key = |template: &Option<String>, pixel: &str| {
                    template.as_ref().map(|text| filled(text, Some(pixel)))
                };
                match channel_order {
                    ChannelOrder::PerPixel => keys.extend(pixels.iter().flat_map(|pixel| {
                        template_channels
                            .iter()
                            .map(move |template| key(template, pixel))
                    })),
                    ChannelOrder::PerChannel => {
                        keys.extend(template_channels.iter().flat_map(|template| {
                            pixels.iter().map(move |pixel| key(template, pixel))
                        }));
                    }
                }
            }
        }
        if keys.len() > UNIVERSE_SIZE {
            return Err(OflModeRejection::TooManyChannels);
        }
    }
    Ok(keys)
}
