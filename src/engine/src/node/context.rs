use crate::value::{LightIndex, Percent, Value};

/// How far a clock has run since its start.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ClockPosition {
    pub beat: f64,
    pub seconds: f64,
}

/// What the mode of the playing clip gives a light: its place along `x` and `y`, each 0 to 1, and
/// its index along each. A form without an axis leaves 0 and the only light.
#[derive(Clone, Copy, Default)]
pub(crate) struct LightPlace {
    pub x: Percent,
    pub y: Percent,
    pub x_index: LightIndex,
    pub y_index: LightIndex,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct NodeContext<'a> {
    /// In an arranged clip it runs from the start of the clip's content.
    pub clock: ClockPosition,
    pub place: LightPlace,
    pub parameter_values: &'a [Value],
}

impl Default for ClockPosition {
    fn default() -> Self {
        Self {
            beat: 0.0,
            seconds: 0.0,
        }
    }
}
