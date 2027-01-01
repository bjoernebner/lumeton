//! What an import does not create, or creates in doubt, and why. The user reads it as short lines
//! in the Log, the tool of the factory types makes its list of it.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(test, derive(serde::Serialize), serde(rename_all = "camelCase"))]
pub(crate) enum Reason {
    /// No fixed word of the file says something Lumeton plays.
    Unread,
    /// Lumeton knows what it does, but creates it only when the user asks for it.
    OnlyOffered,
    /// The part has several mixers, and the file does not say which colors belong together.
    SeveralMixers,
    /// Another Dim on the same part. It is created.
    SeveralDims,
    /// Another Pan or Tilt on the same part.
    SeveralAxes,
    /// The shutter has no closed position, so it cannot dim a mode without any Dim.
    NeverCloses,
    /// The shutter rests closed, so the light stays off.
    RestsClosed,
    /// Two functions of the channel start at the same DMX value.
    SharedStart,
    /// Two functions of the channel lie on the same DMX values. The first is read.
    SharedValues,
    /// A channel set lies outside its function or before the set ahead of it.
    SetOutOfPlace,
    /// The channel sits on a part the mode does not have.
    ForeignPart,
    /// A value of the channel is not of its form, or a link of it leads nowhere.
    BrokenValue,
    /// With it, the mode has more functions and sets than any real one.
    TooLarge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Remark {
    pub reason: Reason,
    /// The coarse address.
    pub channel: u16,
}

/// One line for each reason the user has to know. What an import only offers, and a second Dim it
/// creates, need none.
pub(crate) fn log_lines(remarks: &[Remark]) -> Vec<String> {
    let said = [
        (
            Reason::SeveralMixers,
            "Color",
            "the file does not say which of these colors belong together",
        ),
        (
            Reason::SeveralAxes,
            "Motion",
            "the same part has another Pan or Tilt",
        ),
        (
            Reason::NeverCloses,
            "Dim",
            "the file gives the shutter no closed position",
        ),
        (
            Reason::RestsClosed,
            "light at rest",
            "the file closes the shutter",
        ),
        (
            Reason::SharedStart,
            "function",
            "the file starts two functions at the same DMX value",
        ),
        (
            Reason::SharedValues,
            "second function",
            "the file puts two on the same DMX values",
        ),
        (
            Reason::SetOutOfPlace,
            "function",
            "the file puts a label outside its function",
        ),
        (
            Reason::ForeignPart,
            "function",
            "the file puts it on a part this mode does not have",
        ),
        (
            Reason::BrokenValue,
            "function",
            "the file holds a broken value or link there",
        ),
        (
            Reason::TooLarge,
            "function",
            "the file lists far more there than any real fixture has",
        ),
        (
            Reason::Unread,
            "function",
            "Lumeton cannot tell from the file what is there",
        ),
    ];
    let lines = said.into_iter().filter_map(|(reason, missing, why)| {
        let of_reason = remarks.iter().filter(|remark| remark.reason == reason);
        let channels: Vec<String> = of_reason.map(|remark| remark.channel.to_string()).collect();
        let place = match channels.as_slice() {
            [] => return None,
            [only] => format!("channel {only}"),
            several => format!("channels {}", several.join(", ")),
        };
        Some(format!("no {missing} on {place}: {why}"))
    });
    lines.collect()
}
