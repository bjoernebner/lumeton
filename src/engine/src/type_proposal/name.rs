//! What an imported fixture type is called.

/// The device, its number of channels and the DMX mode: `Robin 600 LEDWash 37ch Mode 1`.
pub(crate) fn type_name(device: &str, channel_count: usize, mode: &str) -> String {
    let count = format!("{channel_count}ch");
    match without_own_count(mode.trim(), channel_count) {
        "" => format!("{} {count}", device.trim()),
        rest => format!("{} {count} {rest}", device.trim()),
    }
}

/// `14-channel`, `14ch` and `14 Channel Mode` of 14 channels say nothing beside the count.
fn without_own_count(mode: &str, channel_count: usize) -> &str {
    let Some(rest) = mode.strip_prefix(&channel_count.to_string()) else {
        return mode;
    };
    let rest = rest.trim_start_matches([' ', '-']);
    let word_end = rest.find(|letter: char| !letter.is_alphabetic());
    let (word, rest) = rest.split_at(word_end.unwrap_or(rest.len()));
    if !["ch", "chan", "channel", "channels"].contains(&word.to_lowercase().as_str()) {
        return mode;
    }
    let rest = rest.trim_start_matches([' ', '-', '.', ',', ':']);
    if ["mode", "dmx mode"].contains(&rest.to_lowercase().as_str()) {
        return "";
    }
    rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_type_name_says_its_channel_count_once() {
        for (channel_count, mode, expected) in [
            (4, "DRGB", "Bar 4ch DRGB"),
            (14, "14-channel", "Bar 14ch"),
            (6, "6 Channel Mode", "Bar 6ch"),
            (6, "6-channel 2", "Bar 6ch 2"),
            (6, "6CH-RGBW", "Bar 6ch RGBW"),
            // The count of another mode, or none at all.
            (14, "16-channel", "Bar 14ch 16-channel"),
            (1, "14ch", "Bar 1ch 14ch"),
            (8, "8 bit", "Bar 8ch 8 bit"),
        ] {
            assert_eq!(type_name("Bar", channel_count, mode), expected, "{mode}");
        }
    }
}
