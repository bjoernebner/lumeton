//! Ultraviolet light, which Lumeton does not mix with colors.

use super::attribute::{CTC, DIMMER, ULTRAVIOLET, mixer_color, picks_color_wheel_slot};
use super::functions::ReadChannel;

/// Beside other light it is played on its own and rests dark, because no Dim turns it off. As the
/// only light of the mode it is dimmed. Whether a dimmer beside it is that of a white lamp or only
/// of the ultraviolet one, no file says, so a dimmer does not count as other light.
pub(super) fn settle_ultraviolet(channels: &mut [ReadChannel]) {
    let mut functions = channels.iter().flat_map(|it| &it.functions);
    let has_other_light = functions.any(|function| {
        let attribute = function.attribute.as_str();
        attribute == CTC || mixer_color(attribute).is_some() || picks_color_wheel_slot(attribute)
    });
    if has_other_light {
        for channel in channels {
            if let Some(level) = channel.widest(ULTRAVIOLET) {
                channel.default = channel.level_range(level).dmx_from;
            }
        }
        return;
    }
    for function in channels.iter_mut().flat_map(|it| &mut it.functions) {
        if function.attribute == ULTRAVIOLET {
            function.attribute = DIMMER.to_owned();
        }
    }
}
