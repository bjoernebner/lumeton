#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
#[error("{kind} {value} is outside {min} to {max}.")]
pub struct OutOfRange {
    kind: &'static str,
    value: f64,
    min: f64,
    max: f64,
}

impl OutOfRange {
    pub fn check<N: Into<f64> + PartialOrd + Copy>(
        kind: &'static str,
        value: N,
        min: N,
        max: N,
    ) -> Result<N, Self> {
        if (min..=max).contains(&value) {
            return Ok(value);
        }
        Err(Self {
            kind,
            value: value.into(),
            min: min.into(),
            max: max.into(),
        })
    }
}
