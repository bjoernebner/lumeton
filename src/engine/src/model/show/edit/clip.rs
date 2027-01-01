use super::super::{Show, ShowError};
use super::{ClipPlace, NewClipContent};
use crate::model::NewId;
use crate::model::ObjectKind;
use crate::model::blend_mode::BlendMode;
use crate::model::clip::{ArrangedClip, Clip, ClipContent, ClipEffect, PerformClip, PlayMode};
use crate::model::clip::{ClipParameterError, ClipParameterRef};
use crate::model::clip_parameter::FixedValue;
use crate::model::clip_parameter::ParameterSetting;
use crate::model::group::Group;
use crate::model::mode::Mode;
use crate::model::scene::{ClipScene, Scene};
use crate::model::track::Track;
use crate::value::Percent;
use serde::Deserialize;
use ts_rs::TS;
use uuid::Uuid;

/// A clip as an edit asks for it.
#[derive(Clone, Debug, PartialEq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AddedClip {
    pub clip_id: Uuid,
    pub place: ClipPlace,
    pub length: f64,
    pub content: NewClipContent,
}

impl Show {
    /// The start values of the content and the name a new clip takes from it. `check` finds out
    /// whether it fits the group.
    fn start_content(
        &self,
        group: &Group,
        content: NewClipContent,
    ) -> Result<(ClipContent, String), ShowError> {
        match content {
            NewClipContent::Scene {} => {
                let first = group
                    .scenes()
                    .first()
                    .ok_or(ShowError::NoSceneToPick(group.id))?;
                let clip_scene = ClipScene::holding(first.id);
                Ok((ClipContent::Scene(clip_scene), group.name.clone()))
            }
            NewClipContent::Effect(effect_id) => {
                let effect = self.effect(effect_id)?;
                let played = ClipEffect {
                    effect_id,
                    mode: Mode::start_of(effect.form(), group.holds.source()),
                    blend: ParameterSetting::Value(Percent::ONE),
                    parameters: effect.clip_parameters().into_iter().collect(),
                };
                Ok((ClipContent::Effect(played), effect.name.clone()))
            }
        }
    }

    pub(super) fn add_clip(
        mut self,
        track_id: Uuid,
        new_clip: AddedClip,
        new_id: NewId,
    ) -> Result<Self, ShowError> {
        let AddedClip {
            clip_id,
            place,
            length,
            content,
        } = new_clip;
        let group = self.group(self.track(track_id)?.group_id)?;
        if content == (NewClipContent::Scene {})
            && let Some(with_scene) = group.with_first_scene(new_id())
        {
            self = self.put_group(with_scene, new_id)?;
        }
        let group = self.group(self.track(track_id)?.group_id)?;
        let (content, name) = self.start_content(group, content)?;
        let clip = Clip {
            id: clip_id,
            name,
            length,
            offset: 0.0,
            fade_in: 0.0,
            fade_out: 0.0,
            blend_mode: BlendMode::Override,
            content,
        };
        let track = self.track_mut(track_id)?;
        match place {
            ClipPlace::Start(start) => {
                let placed = ArrangedClip { start, clip };
                if let Some(other) = track
                    .arrangement_clips
                    .iter()
                    .find(|other| other.start < placed.end() && placed.start < other.end())
                {
                    return Err(ShowError::NewClipOverlaps {
                        track_id,
                        clip_id,
                        other: other.clip.id,
                    });
                }
                track.place_clip(placed, new_id);
            }
            ClipPlace::Row(row) if row >= Track::MAX_PERFORM_ROWS => {
                return Err(ShowError::PerformRowOutOfRange { track_id, row });
            }
            ClipPlace::Row(row) if track.perform_clips.get(row).is_some_and(Option::is_some) => {
                return Err(ShowError::PerformRowTaken { track_id, row });
            }
            ClipPlace::Row(row) => track.place_perform_clip(
                row,
                PerformClip {
                    play: PlayMode::Loop,
                    clip,
                },
            ),
        }
        Ok(self)
    }

    /// One edit for scene and clip, so one undo takes back both. A clip with a curve holds the new
    /// scene instead.
    pub(super) fn add_scene_for_clip(
        self,
        track_id: Uuid,
        clip_id: Uuid,
        scene_id: Uuid,
        new_id: NewId,
    ) -> Result<Self, ShowError> {
        let group = self.group(self.track(track_id)?.group_id)?;
        let group = group.clone().with_scene(Scene {
            id: scene_id,
            name: Scene::NEW_NAME.to_owned(),
        });
        let mut show = self.put_group(group, new_id)?;
        show.clip_mut(track_id, clip_id)?.content =
            ClipContent::Scene(ClipScene::holding(scene_id));
        Ok(show)
    }

    /// The mode stays if the new effect has the same form, otherwise the clip gets the start mode.
    /// The name stays.
    pub(super) fn set_clip_content(
        mut self,
        track_id: Uuid,
        clip_id: Uuid,
        content: NewClipContent,
    ) -> Result<Self, ShowError> {
        let group = self.group(self.track(track_id)?.group_id)?;
        let (mut content, _) = self.start_content(group, content)?;
        let clip = self.clip_mut(track_id, clip_id)?;
        if let (ClipContent::Effect(played), ClipContent::Effect(before)) =
            (&mut content, &clip.content)
            && played.mode.form() == before.mode.form()
        {
            played.mode = before.mode;
        }
        clip.content = content;
        Ok(self)
    }

    pub(super) fn place_clip(
        mut self,
        track_id: Uuid,
        placed: ArrangedClip,
        new_id: NewId,
    ) -> Result<Self, ShowError> {
        self.track_mut(track_id)?.place_clip(placed, new_id);
        Ok(self)
    }

    /// A new curve gets one key with the fixed value, so the light does not change.
    pub(crate) fn set_parameter_follows_curve(
        self,
        track_id: Uuid,
        clip_id: Uuid,
        parameter: ClipParameterRef,
        follows_curve: bool,
    ) -> Result<Self, ShowError> {
        self.with_clip_parameter(track_id, clip_id, parameter, |clip| {
            clip.set_parameter_follows_curve(parameter, follows_curve)
        })
    }

    pub(crate) fn set_parameter_value(
        self,
        track_id: Uuid,
        clip_id: Uuid,
        parameter: ClipParameterRef,
        value: FixedValue,
    ) -> Result<Self, ShowError> {
        self.with_clip_parameter(track_id, clip_id, parameter, |clip| {
            clip.set_parameter_value(parameter, value)
        })
    }

    fn with_clip_parameter(
        mut self,
        track_id: Uuid,
        clip_id: Uuid,
        parameter: ClipParameterRef,
        update: impl FnOnce(&mut Clip) -> Result<(), ClipParameterError>,
    ) -> Result<Self, ShowError> {
        let clip = self.clip_mut(track_id, clip_id)?;
        update(clip).map_err(|error| match (error, parameter) {
            (ClipParameterError::NotFound, ClipParameterRef::Parameter(id)) => {
                ShowError::NotFound {
                    kind: ObjectKind::Parameter,
                    id,
                }
            }
            (ClipParameterError::NotFound, _) => ShowError::ClipWithout { clip_id, parameter },
            (ClipParameterError::Parameter(error), _) => ShowError::ClipParameter {
                clip_id,
                parameter,
                error,
            },
        })?;
        let clip = clip.clone();
        let group = self.group(self.track(track_id)?.group_id)?;
        self.check_clip_values(&clip, group)?;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::test_shows::*;
    use crate::model::ClipParameterRef;

    #[test]
    fn an_effect_onto_a_track_adds_a_clip_with_the_start_values_of_the_effect() {
        let parameter_id = Uuid::from_u128(2);
        let effect = Effect::new(EFFECT, "Look".into(), EffectType::Dim).with_output_control(
            parameter_id,
            "Level",
            PinValue::Percent(Percent::HALF),
        );
        let show = show()
            .edited(ShowEdit::PutEffect(effect))
            .and_then(|show| {
                show.edited(ShowEdit::EditEffect {
                    effect_id: EFFECT,
                    edit: EffectEdit::SetForm { form: Form::Line },
                })
            })
            .expect("effect");
        let track_id = dim_track(&show);
        let content = NewClipContent::Effect(EFFECT);
        let show = show
            .edited(ShowEdit::AddClip {
                track_id,
                clip: AddedClip {
                    clip_id: CLIP,
                    place: ClipPlace::Start(8.0),
                    length: 4.0,
                    content,
                },
            })
            .expect("clip");
        let track = track_of(&show, track_id);
        let placed = &track.arrangement_clips[0];
        assert_eq!((placed.start, placed.clip.length), (8.0, 4.0));
        assert_eq!(placed.clip.blend_mode, BlendMode::Override);
        assert_eq!(
            placed.clip.mode(),
            Mode::start_of(Form::Line, HoldsKind::Zone)
        );
        assert_eq!(
            parameters_of(&placed.clip).get(&parameter_id),
            Some(&ClipParameter::Percent(ParameterSetting::Value(
                Percent::HALF
            )))
        );

        // A new perform clip loops, and a row that is taken refuses it.
        let pad = Uuid::from_u128(7);
        let show = show
            .edited(ShowEdit::AddClip {
                track_id,
                clip: AddedClip {
                    clip_id: pad,
                    place: ClipPlace::Row(2),
                    length: 4.0,
                    content,
                },
            })
            .expect("pad");
        let rows = &track_of(&show, track_id).perform_clips;
        assert_eq!(rows.len(), 3);
        assert!(rows[0].is_none() && rows[1].is_none());
        assert_eq!(
            rows[2].as_ref().map(|placed| placed.play),
            Some(PlayMode::Loop)
        );
        assert_eq!(
            show.edited(ShowEdit::AddClip {
                track_id,
                clip: AddedClip {
                    clip_id: Uuid::from_u128(8),
                    place: ClipPlace::Row(2),
                    length: 4.0,
                    content,
                },
            }),
            Err(ShowError::PerformRowTaken { track_id, row: 2 })
        );
    }

    #[test]
    fn a_new_clip_takes_only_free_beats_and_never_cuts_a_neighbour() {
        let other = Uuid::from_u128(2);
        let (show, track_id) = show_with_clip();
        let show = show
            .edited(ShowEdit::PutEffect(Effect::new(
                other,
                "Other".into(),
                EffectType::Dim,
            )))
            .expect("effect");
        let add = |show: &Show, start: f64| {
            show.clone().edited(ShowEdit::AddClip {
                track_id,
                clip: AddedClip {
                    clip_id: Uuid::from_u128(7),
                    place: ClipPlace::Start(start),
                    length: 4.0,
                    content: NewClipContent::Effect(other),
                },
            })
        };
        assert_eq!(
            add(&show, 14.0),
            Err(ShowError::NewClipOverlaps {
                track_id,
                clip_id: Uuid::from_u128(7),
                other: CLIP,
            })
        );
        let show = add(&show, 16.0).expect("right after");
        let times: Vec<(f64, f64)> = track_of(&show, track_id)
            .arrangement_clips
            .iter()
            .map(|placed| (placed.start, placed.end()))
            .collect();
        assert_eq!(times, vec![(0.0, 16.0), (16.0, 20.0)]);
    }

    #[test]
    fn a_track_takes_only_effects_of_the_type_of_its_group() {
        let color = Uuid::from_u128(2);
        let show = show()
            .edited(ShowEdit::PutEffect(Effect::new(
                color,
                "Wash".into(),
                EffectType::Color,
            )))
            .expect("effect");
        let track_id = dim_track(&show);
        let rejected = |content, named: WrongContent| {
            assert_eq!(
                show.clone().edited(ShowEdit::AddClip {
                    track_id,
                    clip: AddedClip {
                        clip_id: CLIP,
                        place: ClipPlace::Start(0.0),
                        length: 4.0,
                        content,
                    },
                }),
                Err(ShowError::ClipContentType {
                    clip_id: CLIP,
                    content: named,
                    group_type: GroupType::Dim,
                })
            );
        };
        rejected(
            NewClipContent::Effect(color),
            WrongContent::EffectOfAnotherType,
        );
        let all_dim = all_group(&show, GroupType::Dim).id;
        assert_eq!(
            show.clone().edited(ShowEdit::AddClip {
                track_id,
                clip: AddedClip {
                    clip_id: CLIP,
                    place: ClipPlace::Start(0.0),
                    length: 4.0,
                    content: NewClipContent::Scene {},
                },
            }),
            Err(ShowError::NoSceneToPick(all_dim))
        );
    }

    #[test]
    fn an_effect_onto_a_clip_replaces_what_it_plays_and_keeps_its_place() {
        let other = Uuid::from_u128(2);
        let parameter_id = Uuid::from_u128(4);
        let (show, track_id) = show_with_clip();
        let show = show
            .edited(ShowEdit::PutEffect(
                Effect::new(other, "Other".into(), EffectType::Dim).with_output_control(
                    parameter_id,
                    "Level",
                    PinValue::Percent(Percent::ONE),
                ),
            ))
            .expect("other");
        let before = clip_of(&show, CLIP).clone();
        let replaced = show
            .edited(ShowEdit::SetClipContent {
                track_id,
                clip_id: CLIP,
                content: NewClipContent::Effect(other),
            })
            .expect("replaced");
        let placed = &track_of(&replaced, track_id).arrangement_clips[0];
        assert_eq!((placed.start, placed.clip.length), (0.0, 16.0));
        assert_eq!(placed.clip.effect_id(), Some(other));
        assert!(parameters_of(&placed.clip).contains_key(&parameter_id));
        // Everything but the content stays.
        let with_old_content = Clip {
            content: before.content.clone(),
            ..placed.clip.clone()
        };
        assert_eq!(with_old_content, before);
    }

    #[test]
    fn a_clip_keeps_its_mode_when_its_new_effect_has_the_same_form() {
        let other = Uuid::from_u128(2);
        let rows = Mode::Line {
            x: ModeAxis {
                axis: Axis::Depth,
                direction: Direction::Reverse,
            },
        };
        let line = |id, name: &str| {
            let mut effect = Effect::new(id, name.into(), EffectType::Dim);
            effect
                .apply(EffectEdit::SetForm { form: Form::Line })
                .expect("line");
            effect
        };
        let show = show()
            .edited(ShowEdit::PutEffect(line(EFFECT, "Look")))
            .and_then(|show| show.edited(ShowEdit::PutEffect(line(other, "Other"))))
            .expect("effects");
        let track_id = dim_track(&show);
        let show = show
            .edited(ShowEdit::AddClip {
                track_id,
                clip: AddedClip {
                    clip_id: CLIP,
                    place: ClipPlace::Start(0.0),
                    length: 4.0,
                    content: NewClipContent::Effect(EFFECT),
                },
            })
            .expect("clip");
        let show = put_track(show, track_id, |track| {
            let ClipContent::Effect(played) = &mut track.arrangement_clips[0].clip.content else {
                panic!("effect");
            };
            played.mode = rows;
        })
        .expect("own mode");
        let same_form = show
            .clone()
            .edited(ShowEdit::SetClipContent {
                track_id,
                clip_id: CLIP,
                content: NewClipContent::Effect(other),
            })
            .expect("same form");
        assert_eq!(mode_of(&same_form, CLIP), rows);
        let area = show
            .edited(ShowEdit::EditEffect {
                effect_id: other,
                edit: EffectEdit::SetForm { form: Form::Area },
            })
            .and_then(|show| {
                show.edited(ShowEdit::SetClipContent {
                    track_id,
                    clip_id: CLIP,
                    content: NewClipContent::Effect(other),
                })
            })
            .expect("area");
        assert_eq!(
            mode_of(&area, CLIP),
            Mode::start_of(Form::Area, HoldsKind::Zone)
        );
    }

    #[test]
    fn a_new_clip_takes_the_name_of_its_effect_and_keeps_it_when_its_effect_changes() {
        let other = Uuid::from_u128(2);
        let show = show()
            .edited(ShowEdit::PutEffect(Effect::new(
                other,
                "Other".into(),
                EffectType::Dim,
            )))
            .expect("other");
        let track_id = dim_track(&show);
        let show = show
            .edited(ShowEdit::AddClip {
                track_id,
                clip: AddedClip {
                    clip_id: CLIP,
                    place: ClipPlace::Start(0.0),
                    length: 4.0,
                    content: NewClipContent::Effect(EFFECT),
                },
            })
            .expect("clip");
        assert_eq!(clip_of(&show, CLIP).name, "Look");
        let replaced = show
            .clone()
            .edited(ShowEdit::SetClipContent {
                track_id,
                clip_id: CLIP,
                content: NewClipContent::Effect(other),
            })
            .expect("replaced");
        assert_eq!(clip_of(&replaced, CLIP).name, "Look");
        // Renaming the effect renames no clip.
        let mut renamed = show.effect(EFFECT).expect("effect").clone();
        renamed.name = "Glow".into();
        let show = show.edited(ShowEdit::PutEffect(renamed)).expect("renamed");
        assert_eq!(clip_of(&show, CLIP).name, "Look");
        let unnamed = put_track(show, track_id, |track| {
            track.arrangement_clips[0].clip.name = " ".into();
        });
        assert_eq!(
            unnamed,
            Err(ShowError::EmptyName {
                kind: ObjectKind::Clip,
                id: CLIP,
            })
        );
    }

    #[test]
    fn a_clip_on_a_scene_group_picks_its_first_scene_and_is_named_like_the_group() {
        let (show, track_id) = show_with_scene_group();
        let show = add_scene(show, track_id, CLIP).expect("clip");
        let clip = clip_of(&show, CLIP);
        assert_eq!(clip.name, "Gobo");
        assert_eq!(clip.content, ClipContent::Scene(ClipScene::holding(STARS)));
        assert_eq!(
            show.clone().edited(ShowEdit::SetClipContent {
                track_id,
                clip_id: CLIP,
                content: NewClipContent::Effect(EFFECT)
            }),
            Err(ShowError::ClipContentType {
                clip_id: CLIP,
                content: WrongContent::Effect,
                group_type: GroupType::Scene,
            })
        );
        let calm = show
            .clone()
            .set_parameter_value(
                track_id,
                CLIP,
                ClipParameterRef::Scene,
                FixedValue::SceneId(CALM),
            )
            .expect("calm");
        assert_eq!(
            clip_of(&calm, CLIP).content,
            ClipContent::Scene(ClipScene::holding(CALM))
        );
        assert_eq!(
            show.set_parameter_value(
                track_id,
                CLIP,
                ClipParameterRef::Scene,
                FixedValue::SceneId(EFFECT)
            ),
            Err(ShowError::SceneOfAnotherGroup {
                clip_id: CLIP,
                scene_id: EFFECT,
                group_id: GOBO,
            })
        );
    }

    #[test]
    fn a_scene_comes_with_the_first_clip_of_a_scene_group_or_for_a_clip_in_the_same_step() {
        let show = show()
            .edited(ShowEdit::PutGroup(scene_group(GOBO, &[])))
            .expect("group");
        let track_id = track_of_group(&show, GOBO).id;
        let with_clip = add_scene(show, track_id, CLIP).expect("first clip");
        let scenes = with_clip.group(GOBO).expect("group").scenes().to_vec();
        assert_eq!(scenes.len(), 1);
        assert_eq!(scenes[0].name, "Scene");
        assert_eq!(
            clip_of(&with_clip, CLIP).content,
            ClipContent::Scene(ClipScene::holding(scenes[0].id))
        );
        let second = Uuid::from_u128(74);
        let with_second = with_clip
            .edited(ShowEdit::AddSceneForClip {
                track_id,
                clip_id: CLIP,
                scene_id: second,
            })
            .expect("second scene");
        let names: Vec<(Uuid, &str)> = with_second
            .group(GOBO)
            .expect("group")
            .scenes()
            .iter()
            .map(|scene| (scene.id, scene.name.as_str()))
            .collect();
        assert_eq!(names, [(scenes[0].id, "Scene"), (second, "Scene")]);
        assert_eq!(
            clip_of(&with_second, CLIP).content,
            ClipContent::Scene(ClipScene::holding(second))
        );
    }

    #[test]
    fn a_scene_clip_plays_only_on_the_group_whose_scenes_it_picks() {
        let prism = Uuid::from_u128(4);
        let (show, track_id) = show_with_scene_group();
        let show = add_scene(show, track_id, CLIP)
            .and_then(|show| {
                show.edited(ShowEdit::PutGroup(scene_group(
                    prism,
                    &[(Uuid::from_u128(73), "on")],
                )))
            })
            .expect("second group");
        let pasted = Clip {
            id: Uuid::from_u128(8),
            ..clip_of(&show, CLIP).clone()
        };
        let prism_track = track_of_group(&show, prism).id;
        let error = show
            .edited(ShowEdit::PlaceClip {
                track_id: prism_track,
                placed: ArrangedClip {
                    start: 0.0,
                    clip: pasted,
                },
            })
            .unwrap_err();
        assert_eq!(
            error,
            ShowError::SceneOfAnotherGroup {
                clip_id: Uuid::from_u128(8),
                scene_id: STARS,
                group_id: prism,
            }
        );
    }

    #[test]
    fn a_curve_of_scenes_only_holds() {
        let (show, track_id) = show_with_scene_group();
        let show = add_scene(show, track_id, CLIP).expect("clip");
        let with_curve = |out_segment| {
            let key = |beat, scene_id| AutomationKey {
                beat,
                value: scene_id,
                out_segment,
            };
            let curve = Automation::new(vec![key(0.0, STARS), key(2.0, CALM)]).expect("curve");
            put_track(show.clone(), track_id, |track| {
                track.arrangement_clips[0].clip.content = ClipContent::Scene(ClipScene {
                    scene_id: ParameterSetting::Curve(curve),
                });
            })
        };
        assert!(with_curve(Segment::Hold).is_ok());
        assert_eq!(
            with_curve(Segment::Linear),
            Err(ShowError::SceneCurveNotHeld { clip_id: CLIP })
        );
    }

    #[test]
    fn a_placed_clip_cuts_the_clips_beneath_it_and_splits_one_it_lands_inside() {
        let (show, track_id) = show_with_clip();
        let show = show
            .edited(ShowEdit::PlaceClip {
                track_id,
                placed: arranged(Uuid::from_u128(7), 20.0, 8.0),
            })
            .expect("second");
        let drop = arranged(Uuid::from_u128(8), 6.0, 4.0);
        let show = show
            .edited(ShowEdit::PlaceClip {
                track_id,
                placed: drop,
            })
            .expect("placed");
        let times: Vec<(f64, f64, f64)> = track_of(&show, track_id)
            .arrangement_clips
            .iter()
            .map(|placed| (placed.start, placed.end(), placed.clip.offset))
            .collect();
        assert_eq!(
            times,
            vec![
                (0.0, 6.0, 0.0),
                (6.0, 10.0, 0.0),
                (10.0, 16.0, 10.0),
                (20.0, 28.0, 0.0)
            ]
        );
        let ids: Vec<Uuid> = track_of(&show, track_id)
            .arrangement_clips
            .iter()
            .map(|placed| placed.clip.id)
            .collect();
        assert_eq!(&ids[..2], &[CLIP, Uuid::from_u128(8)]);
        assert!(!ids[2..3].contains(&CLIP));

        let cover = arranged(Uuid::from_u128(8), 0.0, 22.0);
        let show = show
            .edited(ShowEdit::PlaceClip {
                track_id,
                placed: cover,
            })
            .expect("moved");
        let times: Vec<(f64, f64)> = track_of(&show, track_id)
            .arrangement_clips
            .iter()
            .map(|placed| (placed.start, placed.end()))
            .collect();
        assert_eq!(times, vec![(0.0, 22.0), (22.0, 28.0)]);
    }

    #[test]
    fn perform_rows_end_with_a_clip_and_stay_within_the_limit() {
        let show = show();
        let track_id = dim_track(&show);
        let with_rows = |rows: Vector<Option<PerformClip>>| {
            put_track(show.clone(), track_id, |track| track.perform_clips = rows)
        };
        let pad = || Some(looping(clip(CLIP)));
        assert_eq!(
            with_rows(Vector::from(vec![None, pad(), None])),
            Err(ShowError::TrailingEmptyPerformRow { track_id })
        );
        assert!(with_rows(Vector::from(vec![None, pad()])).is_ok());
        let too_many = (0..=Track::MAX_PERFORM_ROWS)
            .map(|row| Some(looping(clip(Uuid::from_u128(100 + row as u128)))))
            .collect();
        assert_eq!(
            with_rows(too_many),
            Err(ShowError::TooManyPerformRows { track_id })
        );
    }

    #[test]
    fn a_clip_is_placed_only_on_a_track_that_exists() {
        let missing = Uuid::from_u128(5);
        assert_eq!(
            show().edited(ShowEdit::PlaceClip {
                track_id: missing,
                placed: arranged(CLIP, 0.0, 16.0)
            }),
            Err(ShowError::NotFound {
                kind: ObjectKind::Track,
                id: missing,
            })
        );
    }
}
