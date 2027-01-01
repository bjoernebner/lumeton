//! Converts the DMX values of an OFL channel to the number of bytes in a mode.

use super::definition::{Capability, ChannelSpec};
use crate::model::Channels;
use crate::type_proposal::stretch::Measure;

/// The first and the last DMX value on a channel of `bytes` bytes.
pub(super) fn stretch_of(spec: &ChannelSpec, capability: &Capability, bytes: usize) -> (u32, u32) {
    let given = spec.value_bytes();
    let Some((from, to)) = capability.dmx_range() else {
        return (0, Channels::full_of(bytes));
    };
    if bytes <= given {
        // A coarse step that two capabilities share belongs to the first.
        let step = steps_of(given - bytes);
        let (first, last) = (from / step, to / step);
        let shared = from % step > 0 && first < last;
        return (first + u32::from(shared), last);
    }
    // A fine byte runs through all its values within each coarse step.
    let step = steps_of(bytes - given);
    let from = from.saturating_mul(step);
    (from, to.saturating_mul(step).saturating_add(step - 1))
}

/// `None` when the file names no default.
pub(super) fn default_in(spec: &ChannelSpec, bytes: usize) -> Option<u32> {
    let given = spec.value_bytes();
    let full = Channels::full_of(given);
    let measure = Measure::of(spec.default_value.as_ref()?)?;
    let value = match measure.unit {
        "%" => measure.value / 100.0 * f64::from(full),
        _ => measure.value,
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a value from 0 to at most 24 bit"
    )]
    let value = value.clamp(0.0, f64::from(full)) as u32;
    if bytes <= given {
        return Some(value / steps_of(given - bytes));
    }
    // Full stays full: 128 of 255 is 32896 of 65535.
    let scaled = u64::from(value) * u64::from(Channels::full_of(bytes)) / u64::from(full);
    u32::try_from(scaled).ok()
}

/// How many values this many bytes have.
fn steps_of(bytes: usize) -> u32 {
    Channels::full_of(bytes).saturating_add(1)
}
