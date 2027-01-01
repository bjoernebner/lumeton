use super::blend_mode::BlendMode;
use super::clip_parameter::{ClipParameter, FixedValue, ParameterError, ParameterSetting};
use super::mode::Mode;
use super::scene::ClipScene;
use crate::model::NewId;
use crate::value::{AutomationKey, Interpolate, Percent, Segment, sample_keys, sorted_keys};
use imbl::{HashMap, Vector};
use serde::{Deserialize, Serialize, Serializer};
use std::collections::BTreeMap;
use std::fmt;
use ts_rs::TS;
use uuid::Uuid;

/// A curve of a clip: its keys, sorted by beat, two on one beat where it jumps. There is always at
/// least one.
#[derive(Clone, Debug, PartialEq, Deserialize, TS)]
#[serde(
    try_from = "AutomationKeys<T>",
    bound(deserialize = "T: Deserialize<'de> + Copy")
)]
#[ts(as = "AutomationKeys<T>")]
pub(crate) struct Automation<T> {
    first: AutomationKey<T>,
    later: Vector<AutomationKey<T>>,
}

/// The stored form, before the keys are checked.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
struct AutomationKeys<T> {
    keys: Vec<AutomationKey<T>>,
}

/// Written as one list of keys.
impl<T: Serialize> Serialize for Automation<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Keys<'a, T> {
            keys: Vec<&'a AutomationKey<T>>,
        }
        Keys {
            keys: std::iter::once(&self.first).chain(&self.later).collect(),
        }
        .serialize(serializer)
    }
}

impl<T: Copy> TryFrom<AutomationKeys<T>> for Automation<T> {
    type Error = &'static str;

    fn try_from(stored: AutomationKeys<T>) -> Result<Self, &'static str> {
        Self::new(stored.keys).ok_or("a curve needs at least one key and at most two on one beat")
    }
}

impl<T: Copy> Automation<T> {
    pub(crate) fn new(keys: Vec<AutomationKey<T>>) -> Option<Self> {
        let mut keys = sorted_keys(keys)?.into_iter();
        let first = keys.next()?;
        Some(Self {
            first,
            later: keys.collect(),
        })
    }

    /// One key at the content start.
    pub(super) fn holding(value: T) -> Self {
        Self {
            first: AutomationKey {
                beat: 0.0,
                value,
                out_segment: Segment::Hold,
            },
            later: Vector::new(),
        }
    }

    pub(crate) fn first(&self) -> AutomationKey<T> {
        self.first
    }

    /// Sorted by beat.
    pub(crate) fn later(&self) -> impl Iterator<Item = AutomationKey<T>> + '_ {
        self.later.iter().copied()
    }

    /// Sorted by beat.
    pub(crate) fn keys(&self) -> impl Iterator<Item = AutomationKey<T>> + '_ {
        std::iter::once(self.first).chain(self.later())
    }

    pub(crate) fn map_values<U: Copy>(&self, map: impl Fn(T) -> U) -> Automation<U> {
        let mapped = self.try_map_values(|value| Ok::<U, std::convert::Infallible>(map(value)));
        match mapped {
            Ok(mapped) => mapped,
            Err(never) => match never {},
        }
    }

    /// [`Automation::map_values`] with a `map` that can fail.
    pub(crate) fn try_map_values<U: Copy, E>(
        &self,
        map: impl Fn(T) -> Result<U, E>,
    ) -> Result<Automation<U>, E> {
        let mapped = |key: AutomationKey<T>| {
            Ok(AutomationKey {
                beat: key.beat,
                value: map(key.value)?,
                out_segment: key.out_segment,
            })
        };
        Ok(Automation {
            first: mapped(self.first)?,
            later: self
                .later
                .iter()
                .copied()
                .map(mapped)
                .collect::<Result<_, E>>()?,
        })
    }
}

impl<T: Interpolate> Automation<T> {
    /// `beat` counts from the content start.
    pub(super) fn value_at(&self, beat: f64) -> T {
        sample_keys(self.first, self.later(), beat)
    }
}

/// A stretch of light on a track: what it plays, with which values and how it mixes. Its time
/// counts from its own start, so a copy elsewhere plays the same. After the last key of a curve the
/// value holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Clip {
    pub id: Uuid,
    /// A new clip takes the name of its effect, or of its group on a Scene group. After that only
    /// the user renames it.
    pub name: String,
    /// In beats.
    pub length: f64,
    /// Where in its content the clip begins, in beats. Dragging the left edge moves this, so the
    /// content stays in place. Below 0 the clip begins before its content.
    pub offset: f64,
    /// In beats from the start of the clip.
    pub fade_in: f64,
    /// In beats before the end of the clip.
    pub fade_out: f64,
    pub blend_mode: BlendMode,
    pub content: ClipContent,
}

/// An effect, or on the track of a Scene group one of its scenes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ClipContent {
    Effect(ClipEffect),
    Scene(ClipScene),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ClipEffect {
    pub effect_id: Uuid,
    /// Must have the form of the effect. A new clip takes the start mode of the form.
    pub mode: Mode,
    /// How strongly the clip covers the tracks below, scaled by the blend of its group and its
    /// fades.
    pub blend: ParameterSetting<Percent>,
    /// By the id of the parameter in the effect.
    #[serde(serialize_with = "sorted_by_id")]
    #[ts(as = "BTreeMap<Uuid, ClipParameter>")]
    pub parameters: HashMap<Uuid, ClipParameter>,
}

/// A clip in the arrangement. Without one the track is dark.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ArrangedClip {
    /// In beats of the program.
    pub start: f64,
    pub clip: Clip,
}

/// A clip in a perform row, launched by hand. The play mode belongs to the row, so a copy in the
/// arrangement has none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PerformClip {
    pub play: PlayMode,
    pub clip: Clip,
}

/// What happens when a launched clip ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PlayMode {
    /// Then the track follows the arrangement again.
    Once,
    Loop,
    /// The next clip below plays, with its own play mode. Empty rows are skipped, and after the
    /// last clip it goes on from the top.
    Next,
    /// Like `Next` with the clip above, and after the first clip it goes on from the bottom.
    Previous,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ClipError {
    #[error("A time is not a finite number.")]
    NotFinite,
    #[error("It starts before beat 0.")]
    BeforeProgramStart,
    #[error("Its length is not above 0.")]
    LengthNotAboveZero,
    #[error("A fade is below 0 or off the quarter-beat grid.")]
    FadeOffGrid,
    #[error("Its fades are longer than the clip.")]
    FadesTooLong,
}

impl Clip {
    /// In beats.
    pub(crate) const FADE_GRID: f64 = 0.25;

    pub(crate) fn check(&self) -> Result<(), ClipError> {
        let times = [self.length, self.offset, self.fade_in, self.fade_out];
        if !times.iter().all(|time| time.is_finite()) {
            return Err(ClipError::NotFinite);
        }
        if self.length <= 0.0 {
            return Err(ClipError::LengthNotAboveZero);
        }
        let on_grid = |fade: f64| fade >= 0.0 && (fade / Self::FADE_GRID).fract() == 0.0;
        if !on_grid(self.fade_in) || !on_grid(self.fade_out) {
            return Err(ClipError::FadeOffGrid);
        }
        if self.fade_in + self.fade_out > self.length {
            return Err(ClipError::FadesTooLong);
        }
        Ok(())
    }

    /// Shortens the fades to fit a clip that was cut. The fade-out takes the room first, the
    /// fade-in what is left.
    fn fit_fades(&mut self) {
        let room = (self.length / Self::FADE_GRID).floor() * Self::FADE_GRID;
        self.fade_out = self.fade_out.min(room);
        self.fade_in = self.fade_in.min(room - self.fade_out);
    }

    /// `None` for a Scene clip.
    pub(crate) fn effect_id(&self) -> Option<Uuid> {
        match &self.content {
            ClipContent::Effect(played) => Some(played.effect_id),
            ClipContent::Scene(_) => None,
        }
    }

    /// A Scene clip reads nothing from the lights, so its mode is a point.
    pub(crate) fn mode(&self) -> Mode {
        match &self.content {
            ClipContent::Effect(played) => played.mode,
            ClipContent::Scene(_) => Mode::Point {},
        }
    }

    /// `None` for a Scene clip, which plays fully.
    pub(crate) fn blend(&self) -> Option<&ParameterSetting<Percent>> {
        match &self.content {
            ClipContent::Effect(played) => Some(&played.blend),
            ClipContent::Scene(_) => None,
        }
    }

    pub(crate) fn set_parameter_value(
        &mut self,
        parameter: ClipParameterRef,
        value: FixedValue,
    ) -> Result<(), ClipParameterError> {
        match (parameter, &mut self.content) {
            (ClipParameterRef::Blend, ClipContent::Effect(played)) => match value {
                FixedValue::Percent(value) => played.blend.set_value(value),
                _ => Err(ParameterError::KindMismatch),
            },
            (ClipParameterRef::Parameter(id), ClipContent::Effect(played)) => played
                .parameters
                .get_mut(&id)
                .ok_or(ClipParameterError::NotFound)?
                .set_value(value),
            (ClipParameterRef::Scene, ClipContent::Scene(clip_scene)) => {
                clip_scene.set_value(value)
            }
            _ => return Err(ClipParameterError::NotFound),
        }
        .map_err(ClipParameterError::Parameter)
    }

    pub(crate) fn set_parameter_follows_curve(
        &mut self,
        parameter: ClipParameterRef,
        follows_curve: bool,
    ) -> Result<(), ClipParameterError> {
        match (parameter, &mut self.content) {
            (ClipParameterRef::Blend, ClipContent::Effect(played)) => {
                played.blend.set_follows_curve(follows_curve);
            }
            (ClipParameterRef::Parameter(id), ClipContent::Effect(played)) => played
                .parameters
                .get_mut(&id)
                .ok_or(ClipParameterError::NotFound)?
                .set_follows_curve(follows_curve),
            (ClipParameterRef::Scene, ClipContent::Scene(clip_scene)) => {
                clip_scene.set_follows_curve(follows_curve);
            }
            _ => return Err(ClipParameterError::NotFound),
        }
        Ok(())
    }
}

/// A value of a clip that a console sets and a curve can drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ClipParameterRef {
    /// A Scene clip has none.
    Blend,
    /// The one parameter of a Scene clip.
    Scene,
    Parameter(Uuid),
}

impl fmt::Display for ClipParameterRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blend => formatter.write_str("blend"),
            Self::Scene => formatter.write_str("scene"),
            Self::Parameter(id) => write!(formatter, "parameter {id}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClipParameterError {
    NotFound,
    Parameter(ParameterError),
}

impl ArrangedClip {
    /// In beats of the program.
    pub(crate) fn end(&self) -> f64 {
        self.start + self.clip.length
    }

    pub(crate) fn check(&self) -> Result<(), ClipError> {
        if !self.start.is_finite() {
            return Err(ClipError::NotFinite);
        }
        if self.start < 0.0 {
            return Err(ClipError::BeforeProgramStart);
        }
        self.clip.check()
    }

    /// What is left of the clip outside `start..end`. The part before keeps the id, the part after
    /// gets a new one if both remain. A cut edge loses its fade, and the content stays where it was
    /// in the program.
    pub(crate) fn outside(&self, start: f64, end: f64, new_id: NewId) -> [Option<ArrangedClip>; 2] {
        let before = (self.start < start).then(|| {
            let mut part = self.clone();
            if part.end() > start {
                part.clip.length = start - part.start;
                part.clip.fade_out = 0.0;
            }
            part.clip.fit_fades();
            part
        });
        let after = (self.end() > end).then(|| {
            let mut part = self.clone();
            if part.start < end {
                let cut = end - part.start;
                part.clip.offset += cut;
                part.clip.length -= cut;
                part.start = end;
                part.clip.fade_in = 0.0;
            }
            if before.is_some() {
                part.clip.id = new_id();
            }
            part.clip.fit_fades();
            part
        });
        [before, after]
    }
}

/// Sorted, so saving the same show twice gives the same file.
fn sorted_by_id<S: Serializer, V: Serialize>(
    map: &HashMap<Uuid, V>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_map(map.iter().collect::<BTreeMap<_, _>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::clip_parameter::ParameterSetting;
    use crate::persistence::from_json;
    use crate::value::Percent;
    use serde_json::json;

    const PARAMETER: Uuid = Uuid::from_u128(1);
    const EFFECT: Uuid = Uuid::from_u128(2);

    fn clip() -> Clip {
        Clip {
            id: Uuid::from_u128(9),
            name: "Look".to_owned(),
            length: 16.0,
            offset: 0.0,
            fade_in: 0.0,
            fade_out: 0.0,
            blend_mode: BlendMode::Override,
            content: ClipContent::Effect(ClipEffect {
                effect_id: EFFECT,
                mode: Mode::Point {},
                blend: ParameterSetting::Value(Percent::ONE),
                parameters: HashMap::new(),
            }),
        }
    }

    fn arranged(clip: Clip) -> ArrangedClip {
        ArrangedClip { start: 8.0, clip }
    }

    fn set_parameter(clip: &mut Clip, parameter: ClipParameter) {
        let ClipContent::Effect(played) = &mut clip.content else {
            panic!("effect");
        };
        played.parameters.insert(PARAMETER, parameter);
    }

    fn parameter(clip: &Clip) -> Option<&ClipParameter> {
        let ClipContent::Effect(played) = &clip.content else {
            panic!("effect");
        };
        played.parameters.get(&PARAMETER)
    }

    #[test]
    fn a_value_switched_to_a_curve_starts_one_that_holds_it() {
        let mut clip = clip();
        let level = Percent::from_fraction(0.3);
        set_parameter(
            &mut clip,
            ClipParameter::Percent(ParameterSetting::Value(level)),
        );
        clip.set_parameter_follows_curve(ClipParameterRef::Parameter(PARAMETER), true)
            .unwrap();
        let Some(ClipParameter::Percent(ParameterSetting::Curve(curve))) = parameter(&clip) else {
            panic!("percent curve");
        };
        assert_eq!(
            curve.keys().collect::<Vec<_>>(),
            vec![AutomationKey {
                beat: 0.0,
                value: level,
                out_segment: Segment::Hold,
            }]
        );
        assert_eq!(
            clip.set_parameter_value(
                ClipParameterRef::Parameter(PARAMETER),
                FixedValue::Percent(Percent::ONE)
            ),
            Err(ClipParameterError::Parameter(ParameterError::FollowsCurve))
        );
        assert_eq!(
            clip.set_parameter_value(
                ClipParameterRef::Parameter(EFFECT),
                FixedValue::Percent(Percent::ONE)
            ),
            Err(ClipParameterError::NotFound)
        );
        clip.set_parameter_follows_curve(ClipParameterRef::Parameter(PARAMETER), false)
            .unwrap();
        let held = ClipParameter::Percent(ParameterSetting::Value(level));
        assert_eq!(parameter(&clip), Some(&held), "switched back it holds it");
    }

    #[test]
    fn the_scene_a_clip_picks_is_its_scene_parameter_and_no_parameter_of_an_effect() {
        let mut clip = clip();
        clip.content = ClipContent::Scene(ClipScene::holding(EFFECT));
        assert_eq!(clip.effect_id(), None);
        assert_eq!(clip.mode(), Mode::Point {});
        clip.set_parameter_value(ClipParameterRef::Scene, FixedValue::SceneId(PARAMETER))
            .unwrap();
        assert_eq!(
            clip.content,
            ClipContent::Scene(ClipScene::holding(PARAMETER))
        );
        assert_eq!(
            clip.set_parameter_value(
                ClipParameterRef::Parameter(PARAMETER),
                FixedValue::SceneId(PARAMETER)
            ),
            Err(ClipParameterError::NotFound)
        );
    }

    #[test]
    fn an_effect_clip_has_its_blend_and_a_scene_clip_none() {
        let mut clip = clip();
        assert_eq!(clip.blend(), Some(&ParameterSetting::Value(Percent::ONE)));
        let half = FixedValue::Percent(Percent::HALF);
        clip.set_parameter_value(ClipParameterRef::Blend, half)
            .unwrap();
        assert_eq!(clip.blend(), Some(&ParameterSetting::Value(Percent::HALF)));
        assert_eq!(
            clip.set_parameter_value(ClipParameterRef::Blend, FixedValue::SceneId(EFFECT)),
            Err(ClipParameterError::Parameter(ParameterError::KindMismatch))
        );
        let stored = serde_json::to_value(&clip).unwrap();
        assert_eq!(stored["content"]["effect"]["blend"], json!({"value": 0.5}));
        clip.set_parameter_follows_curve(ClipParameterRef::Blend, true)
            .unwrap();
        assert_eq!(
            clip.set_parameter_value(ClipParameterRef::Blend, half),
            Err(ClipParameterError::Parameter(ParameterError::FollowsCurve))
        );
        let stored = serde_json::to_value(&clip).unwrap();
        assert_eq!(
            stored["content"]["effect"]["blend"],
            json!({"curve": {"keys": [{"beat": 0.0, "value": 0.5, "outSegment": "hold"}]}})
        );
        assert_eq!(from_json::<Clip>(stored).unwrap(), clip);

        // A scene plays fully, so it has no blend.
        let mut scene = clip.clone();
        scene.content = ClipContent::Scene(ClipScene::holding(EFFECT));
        assert_eq!(scene.blend(), None);
        assert_eq!(
            scene.set_parameter_value(ClipParameterRef::Blend, half),
            Err(ClipParameterError::NotFound)
        );
        assert_eq!(
            scene.set_parameter_follows_curve(ClipParameterRef::Blend, true),
            Err(ClipParameterError::NotFound)
        );
        let mut stored = serde_json::to_value(&scene).unwrap();
        assert!(
            stored["content"]["scene"].get("blend").is_none(),
            "{stored}"
        );
        assert!(stored.get("blend").is_none(), "{stored}");
        stored["content"]["scene"]["blend"] = json!({"value": 0.5});
        assert!(from_json::<Clip>(stored).is_err());
    }

    #[test]
    fn a_curve_needs_a_key() {
        assert!(Automation::<Percent>::new(Vec::new()).is_none());
    }

    #[test]
    fn fades_sit_on_the_quarter_beat_grid_and_fit_the_clip() {
        let mut faded = clip();
        faded.fade_in = 0.3;
        assert_eq!(faded.check(), Err(ClipError::FadeOffGrid));
        faded.fade_in = 8.25;
        faded.fade_out = 8.0;
        assert_eq!(faded.check(), Err(ClipError::FadesTooLong));
        faded.fade_in = 8.0;
        assert_eq!(faded.check(), Ok(()));
    }

    #[test]
    fn a_clip_needs_a_length_and_its_arrangement_place_lies_in_the_program() {
        let mut empty = clip();
        empty.length = 0.0;
        assert_eq!(empty.check(), Err(ClipError::LengthNotAboveZero));
        let mut early = arranged(clip());
        early.start = -1.0;
        assert_eq!(early.check(), Err(ClipError::BeforeProgramStart));
    }

    #[test]
    fn cutting_the_head_of_a_clip_keeps_its_content_in_place_and_drops_the_cut_fade() {
        let mut cut = arranged(clip());
        cut.clip.fade_in = 1.0;
        cut.clip.fade_out = 2.0;
        let [before, after] = cut.outside(0.0, 15.0, &mut Uuid::new_v4);
        assert!(before.is_none());
        let after = after.unwrap();
        assert_eq!(
            (after.start, after.end(), after.clip.offset),
            (15.0, 24.0, 7.0)
        );
        assert_eq!((after.clip.fade_in, after.clip.fade_out), (0.0, 2.0));
        assert_eq!(after.clip.id, cut.clip.id);
    }

    #[test]
    fn a_fade_shortens_to_fit_what_is_left_after_a_cut() {
        let mut faded = arranged(clip());
        faded.clip.fade_in = 4.0;
        let [before, after] = faded.outside(10.5, 30.0, &mut Uuid::new_v4);
        let before = before.unwrap();
        assert_eq!(
            (before.end(), before.clip.fade_in, before.clip.fade_out),
            (10.5, 2.5, 0.0)
        );
        assert_eq!(before.check(), Ok(()));
        assert!(after.is_none());
    }

    #[test]
    fn a_fade_out_longer_than_the_tail_left_after_a_cut_shortens_to_the_tail() {
        let mut faded = arranged(clip());
        faded.clip.fade_in = 8.0;
        faded.clip.fade_out = 8.0;
        let [before, after] = faded.outside(0.0, faded.end() - 4.0, &mut Uuid::new_v4);
        assert!(before.is_none());
        let after = after.unwrap();
        assert_eq!(
            (after.clip.length, after.clip.fade_in, after.clip.fade_out),
            (4.0, 0.0, 4.0)
        );
        assert_eq!(after.check(), Ok(()));
    }

    #[test]
    fn a_clip_clear_of_the_cut_stays_whole() {
        let whole = arranged(clip());
        assert_eq!(
            whole.outside(30.0, 40.0, &mut Uuid::new_v4),
            [Some(whole.clone()), None]
        );
        assert_eq!(
            whole.outside(0.0, 4.0, &mut Uuid::new_v4),
            [None, Some(whole)]
        );
    }

    #[test]
    fn a_clip_stores_what_it_plays_with_mode_blend_mode_and_parameters() {
        let mut clip = clip();
        set_parameter(
            &mut clip,
            ClipParameter::Percent(ParameterSetting::Value(Percent::ONE)),
        );
        let stored = serde_json::to_value(&clip).unwrap();
        assert_eq!(stored["name"], "Look");
        assert_eq!(stored["blendMode"], "override");
        assert_eq!(
            stored["content"],
            json!({ "effect": {
                "effectId": EFFECT,
                "mode": { "form": "point" },
                "blend": { "value": 1.0 },
                "parameters": { PARAMETER.to_string(): { "kind": "percent", "value": 1.0 } },
            }})
        );
        assert_eq!(from_json::<Clip>(stored).unwrap(), clip);
    }
}
