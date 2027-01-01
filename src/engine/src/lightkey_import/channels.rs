//! Puts the capabilities of a mode on its channels: what each channel does at rest, which one is the
//! fine byte of another, and to which beams it belongs.

use super::LightkeyModeRejection;
use super::archive::Unreadable;
use super::beams::{BeamLayout, Beams, UnknownBeam};
use super::definition::{Capability, Condition, Content, Mode};
use crate::model::{Channels, FixtureType};
use crate::type_proposal::Reason;
use crate::type_proposal::attribute::label_of;
use std::collections::BTreeMap;

/// Ends the class or the color of a fine byte: `PanFine`, `RedFine`.
const FINE: &str = "Fine";

/// The channel that switches what other channels do.
const SWITCH: &str = "Mode";

pub(super) struct PlacedChannel<'a> {
    pub ch: Channels,
    /// Its name if it stays unread.
    pub label: String,
    pub at_rest: Result<AtRest<'a>, Reason>,
}

/// What a channel does while every other channel rests.
pub(super) struct AtRest<'a> {
    /// By kind, because the file lists them in no order. Never empty.
    pub held: Vec<Held<'a>>,
    /// `None` for the whole fixture.
    pub beams: Option<Beams>,
}

#[derive(Clone, Copy)]
pub(super) struct Held<'a> {
    pub kind: &'a str,
    pub content: &'a Content,
}

impl From<Unreadable> for Reason {
    fn from(_: Unreadable) -> Self {
        Self::BrokenValue
    }
}

impl From<UnknownBeam> for Reason {
    fn from(_: UnknownBeam) -> Self {
        Self::ForeignPart
    }
}

impl<'a> Held<'a> {
    fn of(capability: &'a Capability) -> Option<Self> {
        Some(Self {
            kind: capability.kind.as_deref()?,
            content: capability.content.as_ref().ok()?,
        })
    }

    /// The color a color channel mixes: `Red` or `CoolWhite`.
    pub(super) fn component(&self) -> Option<&'a str> {
        let setting = self.content.settings.first()?;
        let component = setting.text("componentName").ok().flatten();
        component.filter(|_| self.kind == "ColorComponent")
    }

    pub(super) fn label(&self) -> String {
        let name = self.content.name.clone();
        name.unwrap_or_else(|| label_of(self.what()))
    }

    fn what(&self) -> &'a str {
        self.component().unwrap_or(self.kind)
    }

    /// Whether `fine` is the fine byte of this.
    fn takes(&self, fine: &Self) -> bool {
        fine.what().strip_suffix(FINE) == Some(self.what())
            && fine.content.wheel == self.content.wheel
    }
}

/// The channels sorted by address, and the size of the mode.
pub(super) fn placed_channels<'a>(
    mode: &'a Mode,
    layout: &BeamLayout,
) -> Result<(Vec<PlacedChannel<'a>>, usize), LightkeyModeRejection> {
    let footprint = mode.footprint;
    let footprint = footprint.map_err(|Unreadable| LightkeyModeRejection::NoFootprint)?;
    let footprint = usize::try_from(footprint).unwrap_or(0);
    if footprint > FixtureType::MAX_CHANNELS {
        return Err(LightkeyModeRejection::TooManyChannels { footprint });
    }
    let mut on_address: BTreeMap<u16, Vec<&Capability>> = BTreeMap::new();
    for capability in &mode.capabilities {
        let channel = capability.channel;
        let channel = channel.map_err(|Unreadable| LightkeyModeRejection::UnknownChannel)?;
        let address = usize::try_from(channel).ok();
        let address = address.filter(|channel| *channel < footprint);
        let address = address.and_then(|channel| u16::try_from(channel + 1).ok());
        let address = address.ok_or(LightkeyModeRejection::ChannelOutside {
            channel: channel.saturating_add(1),
            footprint,
        })?;
        on_address.entry(address).or_default().push(capability);
    }
    if on_address.is_empty() {
        return Err(LightkeyModeRejection::NoChannel);
    }
    let switches: Vec<Held<'_>> = (on_address.values().flatten())
        .filter_map(|capability| Held::of(capability))
        .filter(|held| held.kind == SWITCH)
        .collect();
    let placed = on_address.into_iter().map(|(address, capabilities)| {
        let labels = capabilities
            .iter()
            .filter_map(|capability| match Held::of(capability) {
                Some(held) => Some(held.label()),
                None => capability.kind.as_deref().map(label_of),
            });
        let label = labels.min();
        PlacedChannel {
            ch: Channels::of_8_bit(address),
            label: label.unwrap_or_else(|| "Unknown".to_owned()),
            at_rest: at_rest(&capabilities, &switches, layout),
        }
    });
    Ok((with_fine_bytes(placed.collect()), footprint))
}

fn at_rest<'a>(
    capabilities: &[&'a Capability],
    switches: &[Held<'_>],
    layout: &BeamLayout,
) -> Result<AtRest<'a>, Reason> {
    let mut held = Vec::new();
    for capability in capabilities {
        let one = Held::of(capability).ok_or(Unreadable)?;
        let holds = match &one.content.condition {
            Some(condition) => holds_at_rest(condition, switches).ok_or(Unreadable)?,
            None => true,
        };
        if holds {
            held.push(one);
        }
    }
    if held.is_empty() {
        return Err(Reason::Unread);
    }
    held.sort_by_key(|one| one.kind);
    // A wheel or a function with a free name never says to which beams it belongs, so it follows the
    // others on its channel.
    let mut beams = None;
    for set in held.iter().filter_map(|one| one.content.beams.as_ref()) {
        if let Some(part) = layout.part(set)?
            && beams
                .replace(part.clone())
                .is_some_and(|other| other != part)
        {
            return Err(Reason::BrokenValue);
        }
    }
    Ok(AtRest { held, beams })
}

/// `None` if the condition names no switch.
fn holds_at_rest(condition: &Condition, switches: &[Held<'_>]) -> Option<bool> {
    let switch = usize::try_from(condition.switch).ok()?;
    let settings = &switches.get(switch)?.content.settings;
    let marked = settings.iter().position(|setting| setting.is_default());
    let resting = marked.or_else(|| settings.iter().position(|setting| setting.from == 0));
    Some(resting.is_some_and(|place| condition.settings.holds(place)))
}

/// Every fine byte joins the first channel of its kind, beams and wheel that has none yet. One
/// without such a channel stays on its own.
fn with_fine_bytes(channels: Vec<PlacedChannel<'_>>) -> Vec<PlacedChannel<'_>> {
    let (fine, mut coarse): (Vec<_>, Vec<_>) = channels
        .into_iter()
        .partition(|channel| channel.fine_byte().is_some());
    let mut alone = Vec::new();
    for channel in fine {
        let whole = coarse.iter_mut().find(|whole| whole.takes(&channel));
        match whole {
            Some(whole) => whole.ch.fine = Some(channel.ch.coarse),
            None => alone.push(channel),
        }
    }
    coarse.append(&mut alone);
    coarse.sort_by_key(|channel| channel.ch.coarse);
    coarse
}

impl<'a> PlacedChannel<'a> {
    /// What the channel does, if it only is a fine byte.
    fn fine_byte(&self) -> Option<&Held<'a>> {
        match self.at_rest.as_ref().ok()?.held.as_slice() {
            [only] => Some(only).filter(|only| only.what().ends_with(FINE)),
            _ => None,
        }
    }

    fn takes(&self, fine: &Self) -> bool {
        let (Ok(at_rest), Ok(fine_at_rest)) = (&self.at_rest, &fine.at_rest) else {
            return false;
        };
        let fits = |byte| at_rest.held.iter().any(|one| one.takes(byte));
        self.ch.fine.is_none()
            && at_rest.beams == fine_at_rest.beams
            && fine.fine_byte().is_some_and(fits)
    }
}
