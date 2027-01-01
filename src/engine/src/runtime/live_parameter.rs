use crate::model::FixedValue;
use crate::runtime::automation::CompiledAutomation;
use crate::value::{Hue, Interpolate, Milliseconds, NoteValue, Percent, Step, Value};
use std::marker::PhantomData;
use std::sync::atomic::{AtomicU32, Ordering};
use uuid::Uuid;

pub(crate) trait LivePacked: Copy + Send + Sync + 'static {
    fn pack(self) -> u32;
    fn unpack(bits: u32) -> Self;
}

pub(crate) struct LiveCell<T: LivePacked> {
    packed: AtomicU32,
    marker: PhantomData<T>,
}

impl<T: LivePacked> LiveCell<T> {
    pub(crate) fn new(value: T) -> Self {
        Self {
            packed: AtomicU32::new(value.pack()),
            marker: PhantomData,
        }
    }

    pub(crate) fn value(&self) -> T {
        T::unpack(self.packed.load(Ordering::Relaxed))
    }

    pub(crate) fn store(&self, value: T) {
        self.packed.store(value.pack(), Ordering::Relaxed);
    }
}

/// A clip parameter as it plays: a fixed value that a knob can turn, or a curve. Switching between
/// the two needs a compile.
pub(crate) enum LiveParameter<T: LivePacked> {
    Value(LiveCell<T>),
    Curve(CompiledAutomation<T>),
}

impl<T: LivePacked + Interpolate> LiveParameter<T> {
    pub(crate) fn value(&self, content_beat: f64) -> T {
        match self {
            Self::Value(cell) => cell.value(),
            Self::Curve(curve) => curve.sample(content_beat),
        }
    }

    /// The session keeps fixed values off a curve. If one arrives anyway, it changes nothing.
    pub(crate) fn set_value(&self, value: T) {
        if let Self::Value(cell) = self {
            cell.store(value);
        }
    }
}

pub(crate) enum LiveParameterKind {
    Percent(LiveParameter<Percent>),
    /// Its curve glides the shorter way around the color circle.
    Hue(LiveParameter<Hue>),
    NoteValue(LiveParameter<NoteValue>),
    Step(LiveParameter<Step>),
    Milliseconds(LiveParameter<Milliseconds>),
    /// The index of the scene in `scene_ids`, the scenes of the group.
    Scene {
        picked: LiveParameter<Step>,
        scene_ids: Vec<Uuid>,
    },
}

impl LiveParameterKind {
    pub(crate) fn value(&self, content_beat: f64) -> Value {
        match self {
            Self::Percent(parameter) => Value::Percent(parameter.value(content_beat)),
            Self::Hue(parameter) => Value::Percent(parameter.value(content_beat).0),
            Self::NoteValue(parameter) => Value::NoteValue(parameter.value(content_beat)),
            Self::Step(parameter) => Value::Step(parameter.value(content_beat)),
            Self::Milliseconds(parameter) => Value::Milliseconds(parameter.value(content_beat)),
            Self::Scene { picked, .. } => Value::Step(picked.value(content_beat)),
        }
    }

    /// The value as one number. A note value counts in beats (`1` for 1/4), a scene by its index in
    /// the group.
    pub(crate) fn number(&self, content_beat: f64) -> f64 {
        match self {
            Self::Percent(parameter) => f64::from(parameter.value(content_beat).fraction()),
            Self::Hue(parameter) => f64::from(parameter.value(content_beat).0.fraction()),
            Self::NoteValue(parameter) => parameter.value(content_beat).beats(),
            Self::Step(parameter) => f64::from(parameter.value(content_beat).value()),
            Self::Milliseconds(parameter) => f64::from(parameter.value(content_beat).value()),
            Self::Scene { picked, .. } => f64::from(picked.value(content_beat).value()),
        }
    }

    /// Sets a fixed value. The session has checked it
    /// ([`ClipParameter::set_value`](crate::model::ClipParameter::set_value)), so one that does not
    /// fit never arrives; if it does, it changes nothing.
    pub(crate) fn set_value(&self, value: FixedValue) {
        match (self, value) {
            (Self::Percent(parameter), FixedValue::Percent(value)) => parameter.set_value(value),
            (Self::Hue(parameter), FixedValue::Percent(value)) => parameter.set_value(Hue(value)),
            (Self::Milliseconds(parameter), FixedValue::Milliseconds(value)) => {
                parameter.set_value(value);
            }
            (Self::Step(parameter), FixedValue::Step(value)) => parameter.set_value(value),
            (Self::NoteValue(parameter), FixedValue::NoteValue(value)) => {
                parameter.set_value(value)
            }
            (Self::Scene { picked, scene_ids }, FixedValue::SceneId(scene_id)) => {
                let index = scene_ids.iter().position(|id| *id == scene_id);
                if let Some(index) = index.and_then(|index| i32::try_from(index).ok()) {
                    picked.set_value(Step::new(index));
                }
            }
            // The show took the value first, so it is of the right kind.
            _ => debug_assert!(false, "a live value of another kind than its parameter"),
        }
    }
}

impl LivePacked for Percent {
    fn pack(self) -> u32 {
        self.fraction().to_bits()
    }

    fn unpack(bits: u32) -> Self {
        Percent::from_fraction(f32::from_bits(bits))
    }
}

impl LivePacked for Hue {
    fn pack(self) -> u32 {
        self.0.pack()
    }

    fn unpack(bits: u32) -> Self {
        Self(Percent::unpack(bits))
    }
}

impl LivePacked for Milliseconds {
    fn pack(self) -> u32 {
        self.value() as u32
    }

    fn unpack(bits: u32) -> Self {
        Milliseconds::new(bits as i32)
    }
}

impl LivePacked for Step {
    fn pack(self) -> u32 {
        self.value() as u32
    }

    fn unpack(bits: u32) -> Self {
        Step::new(bits as i32)
    }
}

impl LivePacked for NoteValue {
    fn pack(self) -> u32 {
        let numerator = self.numerator() as u32;
        let denominator = self.denominator() as u32;
        numerator | (denominator << 8)
    }

    fn unpack(bits: u32) -> Self {
        NoteValue::new((bits & 0xff) as i32, ((bits >> 8) & 0xff) as i32)
    }
}

impl LivePacked for bool {
    fn pack(self) -> u32 {
        u32::from(self)
    }

    fn unpack(bits: u32) -> Self {
        bits != 0
    }
}
