use super::super::{Show, ShowError, remove, upsert};
use crate::model::clip::ClipContent;
use crate::model::effect::{Effect, EffectEdit};
use crate::model::mode::{HoldsKind, Mode};
use std::collections::HashMap;
use uuid::Uuid;

impl Show {
    /// Clips that play the effect keep the parameters that still exist with the same kind. With
    /// another form they get its start mode.
    pub(super) fn put_effect(mut self, effect: Effect) -> Result<Self, ShowError> {
        let fresh = effect.clip_parameters();
        let form_changed = self
            .effects
            .iter()
            .any(|before| before.id == effect.id && before.form() != effect.form());
        let held: HashMap<Uuid, HoldsKind> = self
            .all_groups()
            .map(|group| (group.id, group.holds.source()))
            .collect();
        for track in self.tracks_mut() {
            let held = held.get(&track.group_id).copied();
            for clip in track.clips_mut() {
                let ClipContent::Effect(played) = &mut clip.content else {
                    continue;
                };
                if played.effect_id != effect.id {
                    continue;
                }
                if let (true, Some(held)) = (form_changed, held) {
                    played.mode = Mode::start_of(effect.form(), held);
                }
                played.parameters = fresh
                    .iter()
                    .map(|(id, fresh)| {
                        let parameter = match played.parameters.get(id) {
                            Some(kept) if kept.same_kind(fresh) => kept.clone(),
                            _ => fresh.clone(),
                        };
                        (*id, parameter)
                    })
                    .collect();
            }
        }
        upsert(&mut self.effects, effect);
        Ok(self)
    }

    /// The clips follow as after a put.
    pub(super) fn edit_effect(self, effect_id: Uuid, edit: EffectEdit) -> Result<Self, ShowError> {
        let mut effect = self.effect(effect_id)?.clone();
        effect
            .apply(edit)
            .map_err(|error| ShowError::Effect { effect_id, error })?;
        self.put_effect(effect)
    }

    pub(super) fn remove_effect(mut self, effect_id: Uuid) -> Result<Self, ShowError> {
        let in_use = self.effect_removal_blocker(effect_id).is_some();
        remove(&mut self.effects, effect_id, in_use)?;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::test_shows::*;

    #[test]
    fn a_clip_has_the_mode_of_its_effects_form_and_takes_the_start_mode_when_the_form_changes() {
        let rows = Mode::Line {
            x: ModeAxis {
                axis: Axis::Depth,
                direction: Direction::Reverse,
            },
        };
        let along_rows = |track: &mut Track| {
            let ClipContent::Effect(played) = &mut track.arrangement_clips[0].clip.content else {
                panic!("effect");
            };
            played.mode = rows;
        };
        let (point, track_id) = show_with_clip();
        assert_eq!(
            put_track(point.clone(), track_id, along_rows),
            Err(ShowError::ClipModeForm {
                clip_id: CLIP,
                mode: rows,
                form: Form::Point,
            })
        );
        let line = point
            .edited(ShowEdit::EditEffect {
                effect_id: EFFECT,
                edit: EffectEdit::SetForm { form: Form::Line },
            })
            .expect("line");
        assert_eq!(
            mode_of(&line, CLIP),
            Mode::start_of(Form::Line, HoldsKind::Zone)
        );
        let line = put_track(line, track_id, along_rows).expect("own mode");
        assert_eq!(mode_of(&line, CLIP), rows);

        // The same form keeps the axes of the clip.
        let same = line
            .clone()
            .edited(ShowEdit::EditEffect {
                effect_id: EFFECT,
                edit: EffectEdit::SetForm { form: Form::Line },
            })
            .expect("same form");
        assert_eq!(mode_of(&same, CLIP), rows);
        let area = line
            .edited(ShowEdit::EditEffect {
                effect_id: EFFECT,
                edit: EffectEdit::SetForm { form: Form::Area },
            })
            .expect("area");
        assert_eq!(
            mode_of(&area, CLIP),
            Mode::start_of(Form::Area, HoldsKind::Zone)
        );
    }

    #[test]
    fn putting_an_effect_keeps_a_matching_curve_and_drops_a_removed_parameter() {
        let parameter_id = Uuid::from_u128(2);
        let effect = Effect::new(EFFECT, "Look".into(), EffectType::Dim).with_output_control(
            parameter_id,
            "Level",
            PinValue::Percent(Percent::ZERO),
        );
        let curve = ClipParameter::Percent(ParameterSetting::Curve(
            Automation::new(vec![AutomationKey {
                beat: 1.0,
                value: Percent::ONE,
                out_segment: Segment::Hold,
            }])
            .expect("curve"),
        ));
        let show = show()
            .edited(ShowEdit::PutEffect(effect.clone()))
            .expect("effect");
        let track_id = dim_track(&show);
        let show = show
            .edited(ShowEdit::AddClip {
                track_id,
                clip: AddedClip {
                    clip_id: CLIP,
                    place: ClipPlace::Start(0.0),
                    length: 16.0,
                    content: NewClipContent::Effect(EFFECT),
                },
            })
            .expect("clip");
        let show = put_track(show, track_id, |track| {
            let ClipContent::Effect(played) = &mut track.arrangement_clips[0].clip.content else {
                panic!("effect");
            };
            played.parameters.insert(parameter_id, curve.clone());
        })
        .and_then(|show| show.edited(ShowEdit::PutEffect(effect)))
        .expect("again");
        assert_eq!(
            parameters_of(clip_of(&show, CLIP)).get(&parameter_id),
            Some(&curve)
        );
        let show = show
            .edited(ShowEdit::PutEffect(Effect::new(
                EFFECT,
                "Look".into(),
                EffectType::Dim,
            )))
            .expect("cleared");
        assert!(parameters_of(clip_of(&show, CLIP)).is_empty());
    }

    #[test]
    fn a_clip_has_exactly_the_controls_of_its_effect() {
        let parameter_id = Uuid::from_u128(2);
        let (show, track_id) = show_with_clip();
        let stray = put_track(show.clone(), track_id, |track| {
            let ClipContent::Effect(played) = &mut track.arrangement_clips[0].clip.content else {
                panic!("effect");
            };
            played.parameters.insert(
                parameter_id,
                ClipParameter::Percent(ParameterSetting::Value(Percent::ONE)),
            );
        });
        assert_eq!(
            stray,
            Err(ShowError::ParameterMismatch {
                clip_id: CLIP,
                parameter_id,
            })
        );
        // The engine only fills in parameters when it creates the clip or the effect changes.
        let with_parameter = Effect::new(EFFECT, "Look".into(), EffectType::Dim)
            .with_output_control(parameter_id, "Level", PinValue::Percent(Percent::HALF));
        let show = show
            .edited(ShowEdit::PutEffect(with_parameter))
            .expect("effect");
        assert_eq!(
            parameters_of(clip_of(&show, CLIP)).get(&parameter_id),
            Some(&ClipParameter::Percent(ParameterSetting::Value(
                Percent::HALF
            )))
        );
        let missing = put_track(show, track_id, |track| {
            let ClipContent::Effect(played) = &mut track.arrangement_clips[0].clip.content else {
                panic!("effect");
            };
            played.parameters.clear();
        });
        assert_eq!(
            missing,
            Err(ShowError::ParameterMissing {
                clip_id: CLIP,
                parameter_id,
            })
        );
    }
}
