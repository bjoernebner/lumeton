//! The attributes of GDTF, and which capability the import proposes for each. An unknown one
//! becomes a Custom capability.

use crate::dmx::{ColorSpace, MixerColor};
use std::collections::HashSet;

/// What a function does to the beam. GDTF numbers repeated features (`Gobo1`, `Gobo2`) and adds an
/// ending for each way to drive them (`Shutter1Strobe`); every number counts the same here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BeamAttribute {
    Zoom,
    Focus,
    /// A position of the gobo wheel.
    Gobo,
    /// The gobo turns in its place, to an angle or endlessly.
    GoboRotation,
    Frost,
    Iris,
    Prism,
    /// Any kind of strobe.
    Strobe,
    /// Open or closed.
    Shutter,
    Fog,
    Haze,
}

pub(crate) const DIMMER: &str = "Dimmer";
pub(crate) const PAN: &str = "Pan";
pub(crate) const TILT: &str = "Tilt";
pub(crate) const ULTRAVIOLET: &str = "ColorAdd_UV";
/// A Kelvin channel from warm to cold white.
pub(crate) const CTC: &str = "CTC";
/// A DMX range without a function.
pub(crate) const NO_FEATURE: &str = "NoFeature";

/// The attributes Lumeton looks for or renames, in the spelling of GDTF 1.2 (DIN SPEC 15800, annex
/// A and B), with their labels. Numbered ones stand here with the number 1.
const NAMED: &[(&str, &str)] = &[
    ("Dimmer", "Dimmer"),
    ("ColorAdd_R", "Red"),
    ("ColorAdd_G", "Green"),
    ("ColorAdd_B", "Blue"),
    ("ColorAdd_W", "White"),
    ("ColorAdd_WW", "Warm White"),
    ("ColorAdd_CW", "Cold White"),
    ("ColorAdd_RY", "Amber"),
    ("ColorAdd_GY", "Lime"),
    ("ColorAdd_UV", "UV"),
    ("ColorAdd_C", "Cyan"),
    ("ColorAdd_M", "Magenta"),
    ("ColorAdd_Y", "Yellow"),
    ("ColorAdd_BM", "Indigo"),
    ("ColorAdd_GC", "Blue-Green"),
    ("ColorAdd_RM", "Pink"),
    ("ColorSub_C", "Cyan Filter"),
    ("ColorSub_M", "Magenta Filter"),
    ("ColorSub_Y", "Yellow Filter"),
    ("Color1", "Color Wheel"),
    ("Color1WheelSpin", "Color Wheel Spin"),
    ("ColorMacro1", "Color Macro"),
    ("CTC", "CTC"),
    ("ColorAdd_BC", "Light Blue"),
    ("ColorRGB_Red", "Color RGB Red"),
    ("ColorRGB_Green", "Color RGB Green"),
    ("ColorRGB_Blue", "Color RGB Blue"),
    ("Pan", "Pan"),
    ("Tilt", "Tilt"),
    ("Shutter1", "Shutter"),
    ("Shutter1Strobe", "Strobe"),
    ("Shutter1StrobePulse", "Pulse Strobe"),
    ("Shutter1StrobeRandom", "Random Strobe"),
    ("Iris", "Iris"),
    ("Frost1", "Frost"),
    ("Prism1", "Prism"),
    ("Prism1Pos", "Prism Index"),
    ("Prism1PosRotate", "Prism Rotation"),
    ("Effects1", "Effect"),
    ("Effects1Rate", "Effect Rate"),
    ("StrobeRate", "Strobe Rate"),
    ("StrobeFrequency", "Strobe Frequency"),
    ("StrobeModeShutter", "Strobe Mode Shutter"),
    ("StrobeModeStrobe", "Strobe Mode Strobe"),
    ("StrobeModePulse", "Strobe Mode Pulse"),
    ("StrobeModePulseOpen", "Strobe Mode Pulse Open"),
    ("StrobeModePulseClose", "Strobe Mode Pulse Close"),
    ("StrobeModeRandom", "Strobe Mode Random"),
    ("StrobeModeRandomPulse", "Strobe Mode Random Pulse"),
    ("StrobeModeRandomPulseOpen", "Strobe Mode Random Pulse Open"),
    (
        "StrobeModeRandomPulseClose",
        "Strobe Mode Random Pulse Close",
    ),
    ("StrobeModeEffect", "Strobe Mode Effect"),
    ("Shutter1StrobePulseClose", "Shutter 1 Strobe Pulse Close"),
    ("Shutter1StrobePulseOpen", "Shutter 1 Strobe Pulse Open"),
    ("Shutter1StrobeRandomPulse", "Shutter 1 Strobe Random Pulse"),
    (
        "Shutter1StrobeRandomPulseClose",
        "Shutter 1 Strobe Random Pulse Close",
    ),
    (
        "Shutter1StrobeRandomPulseOpen",
        "Shutter 1 Strobe Random Pulse Open",
    ),
    ("Shutter1StrobeEffect", "Shutter 1 Strobe Effect"),
    ("Gobo1", "Gobo Wheel"),
    ("Gobo1SelectShake", "Gobo Shake"),
    ("Gobo1WheelSpin", "Gobo Wheel Spin"),
    ("Gobo1Pos", "Gobo Index"),
    ("Gobo1PosRotate", "Gobo Rotation"),
    ("Zoom", "Zoom"),
    ("Focus1", "Focus"),
    ("KeyStone1A", "Keystone 1 A"),
    ("KeyStone1B", "Keystone 1 B"),
    ("PositionMSpeed", "Pan/Tilt Speed"),
    ("Control1", "Control"),
    ("FixtureGlobalReset", "Reset"),
    ("Haze1", "Haze"),
    ("Fan1", "Fan"),
    ("NoFeature", "No Feature"),
    ("IntensityMSpeed", "Intensity Speed"),
    ("ColorMixMSpeed", "Color Mix Speed"),
    ("ColorWheelSelectMSpeed", "Color Wheel Speed"),
    ("GoboWheel1MSpeed", "Gobo Wheel 1 Speed"),
    ("IrisMSpeed", "Iris Speed"),
    ("Prism1MSpeed", "Prism 1 Speed"),
    ("FocusMSpeed", "Focus Speed"),
    ("Frost1MSpeed", "Frost 1 Speed"),
    ("ZoomMSpeed", "Zoom Speed"),
    ("FrameMSpeed", "Frame Speed"),
    ("GlobalMSpeed", "Global Speed"),
    ("Fog1", "Fog 1"),
];

/// GDTF ignores the case of attribute names, Lumeton does not.
pub(crate) fn standard_spelling(name: &str) -> Option<&'static str> {
    NAMED
        .iter()
        .map(|(named, _)| *named)
        .find(|named| named.eq_ignore_ascii_case(name))
}

/// `None` for an attribute without a capability of its own, e.g. `Gobo1WheelSpin` or
/// `StrobeDuration`.
pub(crate) fn beam_attribute(name: &str) -> Option<BeamAttribute> {
    match name {
        "Zoom" => return Some(BeamAttribute::Zoom),
        "Iris" => return Some(BeamAttribute::Iris),
        "StrobeRate" | "StrobeFrequency" => return Some(BeamAttribute::Strobe),
        _ => {}
    }
    if name.starts_with("StrobeMode") {
        return Some(BeamAttribute::Strobe);
    }
    if let Some(ending) = ending_after_number(name, "Gobo") {
        return match ending {
            "" => Some(BeamAttribute::Gobo),
            "Pos" | "PosRotate" => Some(BeamAttribute::GoboRotation),
            _ => None,
        };
    }
    if let Some(ending) = ending_after_number(name, "Shutter") {
        return match ending {
            "" => Some(BeamAttribute::Shutter),
            _ if ending.starts_with("Strobe") => Some(BeamAttribute::Strobe),
            _ => None,
        };
    }
    [
        ("Frost", BeamAttribute::Frost),
        ("Prism", BeamAttribute::Prism),
        ("Focus", BeamAttribute::Focus),
        ("Fog", BeamAttribute::Fog),
        ("Haze", BeamAttribute::Haze),
    ]
    .into_iter()
    .find(|(feature, _)| ending_after_number(name, feature) == Some(""))
    .map(|(_, drawn)| drawn)
}

/// The mixer color and color space for an added light (`ColorAdd_R`, `ColorRGB_Red`) or a filter
/// (`ColorSub_C`). `None` for anything else, including `ColorAdd_UV`, which Lumeton does not mix.
pub(crate) fn mixer_color(name: &str) -> Option<(ColorSpace, MixerColor)> {
    let added = |mixer_color| Some((ColorSpace::Rgb, mixer_color));
    let filtered = |mixer_color| Some((ColorSpace::Cmy, mixer_color));
    match name {
        "ColorAdd_R" | "ColorRGB_Red" => added(MixerColor::Red),
        "ColorAdd_G" | "ColorRGB_Green" => added(MixerColor::Green),
        "ColorAdd_B" | "ColorRGB_Blue" => added(MixerColor::Blue),
        "ColorAdd_C" => added(MixerColor::Cyan),
        "ColorAdd_M" => added(MixerColor::Magenta),
        "ColorAdd_Y" => added(MixerColor::Yellow),
        "ColorAdd_RY" => added(MixerColor::Amber),
        "ColorAdd_GY" => added(MixerColor::Lime),
        "ColorAdd_BM" => added(MixerColor::Indigo),
        "ColorAdd_GC" => added(MixerColor::BlueGreen),
        "ColorAdd_RM" => added(MixerColor::Pink),
        "ColorAdd_W" => added(MixerColor::White),
        "ColorAdd_WW" => added(MixerColor::WarmWhite),
        "ColorAdd_CW" => added(MixerColor::ColdWhite),
        "ColorSub_C" => filtered(MixerColor::Cyan),
        "ColorSub_M" => filtered(MixerColor::Magenta),
        "ColorSub_Y" => filtered(MixerColor::Yellow),
        _ => None,
    }
}

/// The attribute of an added light by the word for its color. `None` for a color Lumeton does not
/// mix.
pub(crate) fn added_color(color: &str) -> Option<&'static str> {
    Some(match color {
        "Red" => "ColorAdd_R",
        "Green" => "ColorAdd_G",
        "Blue" => "ColorAdd_B",
        "Cyan" => "ColorAdd_C",
        "Magenta" => "ColorAdd_M",
        "Yellow" => "ColorAdd_Y",
        "Amber" => "ColorAdd_RY",
        "White" => "ColorAdd_W",
        "Warm White" => "ColorAdd_WW",
        "Cold White" => "ColorAdd_CW",
        "Lime" => "ColorAdd_GY",
        "Indigo" => "ColorAdd_BM",
        _ => return None,
    })
}

/// The attribute of a color filter by the word for its color.
pub(crate) fn filter_color(color: &str) -> Option<&'static str> {
    Some(match color {
        "Cyan" => "ColorSub_C",
        "Magenta" => "ColorSub_M",
        "Yellow" => "ColorSub_Y",
        _ => return None,
    })
}

/// Whether these colors of one lamp are filters. Formats that do not tell a cyan light from a cyan
/// filter leave only this: a lamp with nothing but several of them filters its white light.
pub(crate) fn are_filters(colors: &HashSet<&str>) -> bool {
    colors.len() > 1 && colors.iter().all(|color| filter_color(color).is_some())
}

/// Whether the attribute picks a slot (`Color1`) and does not turn the wheel (`Color1WheelSpin`).
pub(crate) fn picks_color_wheel_slot(name: &str) -> bool {
    ending_after_number(name, "Color") == Some("")
}

/// Whether it is a strobe with a rate (`Shutter1Strobe`, `StrobeRate`), not a pulse, random or
/// effect strobe.
pub(crate) fn strobes_plainly(name: &str) -> bool {
    matches!(name, "StrobeRate" | "StrobeFrequency")
        || ending_after_number(name, "Shutter") == Some("Strobe")
}

/// Lumeton's own label (`Red` for `ColorAdd_R`), else the words of the GDTF name.
pub(crate) fn label_of(name: &str) -> String {
    let named = NAMED.iter().find(|(named, _)| *named == name);
    named.map_or_else(|| words_of(name), |(_, label)| (*label).to_owned())
}

/// `Gobo 1 Select Spin` for `Gobo1SelectSpin`, `Color Sub B` for `ColorSub_B`, `CTO Reset` for
/// `CTOReset`.
fn words_of(name: &str) -> String {
    let letters: Vec<char> = name.chars().collect();
    let mut words = String::new();
    for (index, &letter) in letters.iter().enumerate() {
        if letter == '_' {
            words.push(' ');
            continue;
        }
        let before = index
            .checked_sub(1)
            .and_then(|before| letters.get(before))
            .copied();
        let after = letters.get(index + 1).copied();
        let starts_word = before.is_some_and(|before| {
            let capital = letter.is_ascii_uppercase();
            (capital && (before.is_ascii_lowercase() || before.is_ascii_digit()))
                || (capital
                    && before.is_ascii_uppercase()
                    && after.is_some_and(|after| after.is_ascii_lowercase()))
                || (letter.is_ascii_digit() && before.is_ascii_alphabetic())
        });
        if starts_word {
            words.push(' ');
        }
        words.push(letter);
    }
    words
}

/// What follows `feature` and its number, e.g. `Strobe` in `Shutter1Strobe`. `None` if the name
/// does not match.
fn ending_after_number<'a>(name: &'a str, feature: &str) -> Option<&'a str> {
    let numbered = name.strip_prefix(feature)?;
    let ending = numbered.trim_start_matches(|letter: char| letter.is_ascii_digit());
    (ending.len() < numbered.len()).then_some(ending)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_number_and_every_kind_of_strobe_shapes_the_beam_alike() {
        let shaped = beam_attribute;
        assert_eq!(shaped("Zoom"), Some(BeamAttribute::Zoom));
        assert_eq!(shaped("Iris"), Some(BeamAttribute::Iris));
        assert_eq!(shaped("Frost2"), Some(BeamAttribute::Frost));
        assert_eq!(shaped("Focus1"), Some(BeamAttribute::Focus));
        assert_eq!(shaped("Focus1Distance"), None);
        assert_eq!(shaped("Prism1"), Some(BeamAttribute::Prism));
        assert_eq!(shaped("Prism1PosRotate"), None);
        assert_eq!(shaped("Gobo2"), Some(BeamAttribute::Gobo));
        for moving in ["Gobo1SelectShake", "Gobo1WheelSpin", "Gobo1WheelIndex"] {
            assert_eq!(shaped(moving), None);
        }
        assert_eq!(shaped("Gobo1Pos"), Some(BeamAttribute::GoboRotation));
        assert_eq!(shaped("Gobo1PosRotate"), Some(BeamAttribute::GoboRotation));
        assert_eq!(shaped("Shutter1"), Some(BeamAttribute::Shutter));
        for strobe in [
            "Shutter1Strobe",
            "Shutter1StrobePulse",
            "Shutter2StrobeRandom",
            "StrobeRate",
            "StrobeFrequency",
            "StrobeModeShutter",
        ] {
            assert_eq!(shaped(strobe), Some(BeamAttribute::Strobe));
        }
        assert_eq!(shaped("StrobeDuration"), None);
        assert_eq!(shaped("Dimmer"), None);
        assert_eq!(shaped("Haze1"), Some(BeamAttribute::Haze));
        assert_eq!(shaped("Fog1"), Some(BeamAttribute::Fog));
        assert_eq!(shaped("Fan1"), None);
        assert_eq!(shaped("Color1"), None);
    }

    #[test]
    fn color_attributes_name_their_mixer_color_and_color_wheels_their_slot() {
        assert_eq!(
            mixer_color("ColorAdd_RY"),
            Some((ColorSpace::Rgb, MixerColor::Amber))
        );
        assert_eq!(mixer_color("ColorRGB_Red"), mixer_color("ColorAdd_R"));
        assert_eq!(
            mixer_color("ColorAdd_RM"),
            Some((ColorSpace::Rgb, MixerColor::Pink))
        );
        assert_eq!(
            mixer_color("ColorSub_C"),
            Some((ColorSpace::Cmy, MixerColor::Cyan))
        );
        assert_eq!(mixer_color("ColorAdd_UV"), None);
        assert_eq!(mixer_color("CTO"), None);
        assert!(picks_color_wheel_slot("Color1"));
        assert!(picks_color_wheel_slot("Color2"));
        assert!(!picks_color_wheel_slot("Color1WheelSpin"));
        assert!(!picks_color_wheel_slot("ColorMacro1"));
    }

    #[test]
    fn the_name_to_read_is_made_of_the_words_of_the_gdtf_name() {
        for (name, words) in [
            ("PanRotate", "Pan Rotate"),
            ("Gobo1SelectSpin", "Gobo 1 Select Spin"),
            ("ColorSub_B", "Color Sub B"),
            ("ColorRGB_Red", "Color RGB Red"),
            ("HSB_Hue", "HSB Hue"),
            ("CIE_X", "CIE X"),
            ("CTOReset", "CTO Reset"),
            ("LEDFrequency", "LED Frequency"),
            ("Scale_XYZ", "Scale XYZ"),
            ("Blade1A", "Blade 1 A"),
            ("Effects1Adjust12", "Effects 1 Adjust 12"),
            ("Playmode", "Playmode"),
        ] {
            assert_eq!(words_of(name), words, "{name}");
        }
        assert_eq!(label_of("Gobo1PosRotate"), "Gobo Rotation");
        assert_eq!(label_of("CTB"), "CTB");
        // Not in the standard, so read by its words.
        assert_eq!(label_of("BubbleMachine1"), "Bubble Machine 1");
    }

    #[test]
    fn a_name_in_another_case_is_spelled_as_the_standard_does() {
        assert_eq!(standard_spelling("colorAdd_r"), Some("ColorAdd_R"));
        assert_eq!(standard_spelling("DIMMER"), Some("Dimmer"));
        assert_eq!(standard_spelling("BubbleMachine1"), None);
    }
}
