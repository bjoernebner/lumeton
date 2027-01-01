use crate::model::Automation;
use crate::value::{AutomationKey, Interpolate, sample_keys};

/// The curve of a clip as a frame reads it. It always has at least one key.
#[derive(Clone, Debug)]
pub(crate) struct CompiledAutomation<T> {
    first: AutomationKey<T>,
    later: Vec<AutomationKey<T>>,
}

/// The model already keeps the keys sorted by beat.
impl<T: Copy> From<&Automation<T>> for CompiledAutomation<T> {
    fn from(automation: &Automation<T>) -> Self {
        Self {
            first: automation.first(),
            later: automation.later().collect(),
        }
    }
}

impl<T: Interpolate> CompiledAutomation<T> {
    pub(crate) fn sample(&self, beat: f64) -> T {
        sample_keys(self.first, self.later.iter().copied(), beat)
    }
}
