use super::super::{Show, ShowError, find_mut, position, upsert};
use crate::model::program::Program;
use uuid::Uuid;

impl Show {
    /// The tracks follow the groups of the show; a new program gets an empty track per group.
    pub(super) fn put_program(mut self, program: Program) -> Result<Self, ShowError> {
        upsert(&mut self.programs, program);
        Ok(self)
    }

    pub(super) fn move_program(
        mut self,
        program_id: Uuid,
        index: usize,
    ) -> Result<Self, ShowError> {
        let from = position(&self.programs, program_id)?;
        if index >= self.programs.len() {
            return Err(ShowError::NoProgramPlace {
                index,
                count: self.programs.len(),
            });
        }
        let program = self.programs.remove(from);
        self.programs.insert(index, program);
        Ok(self)
    }

    pub(super) fn remove_program(mut self, program_id: Uuid) -> Result<Self, ShowError> {
        let index = position(&self.programs, program_id)?;
        self.programs.remove(index);
        Ok(self)
    }

    /// The show stays checked, because it has no rule for these paths.
    pub(crate) fn with_audio_paths(
        mut self,
        paths: impl IntoIterator<Item = (Uuid, String)>,
    ) -> Result<Self, ShowError> {
        for (program_id, path) in paths {
            find_mut(&mut self.programs, program_id)?.audio_path = Some(path);
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::test_shows::*;

    #[test]
    fn the_tracks_of_a_program_are_the_groups_of_the_show_in_their_order() {
        let show = show();
        let mut missing = program_of(&show);
        missing.tracks.pop_back();
        let unlike = Err(ShowError::TracksUnlikeGroups {
            program_id: PROGRAM,
        });
        assert_eq!(show.clone().edited(ShowEdit::PutProgram(missing)), unlike);
        let mut swapped = program_of(&show);
        swapped.tracks.swap(0, 1);
        assert_eq!(show.clone().edited(ShowEdit::PutProgram(swapped)), unlike);
        let mut twice = program_of(&show);
        let copy = Track::empty(Uuid::from_u128(77), twice.tracks[0].group_id);
        twice.tracks.push_back(copy);
        assert_eq!(show.edited(ShowEdit::PutProgram(twice)), unlike);
    }

    #[test]
    fn a_program_takes_its_place_among_the_programs() {
        let show = show();
        let first = program_of(&show).id;
        let second = Program::blank(
            Uuid::from_u128(5),
            program_of(&show).tracks.iter().map(|track| track.group_id),
            &mut Uuid::new_v4,
        );
        let second_id = second.id;
        let show = show
            .edited(ShowEdit::PutProgram(second))
            .expect("second program");
        let order = |show: &Show| {
            show.programs()
                .iter()
                .map(|program| program.id)
                .collect::<Vec<_>>()
        };
        let moved = show
            .clone()
            .edited(ShowEdit::MoveProgram {
                id: second_id,
                index: 0,
            })
            .expect("moved");
        assert_eq!(order(&moved), [second_id, first]);
        assert_eq!(
            show.edited(ShowEdit::MoveProgram {
                id: first,
                index: 2
            }),
            Err(ShowError::NoProgramPlace { index: 2, count: 2 })
        );
    }

    #[test]
    fn cue_names_end_with_a_name_and_stay_within_the_rows() {
        let put = |names: Vec<Option<&str>>| {
            let show = show();
            let mut program = program_of(&show);
            program.cue_names = names
                .into_iter()
                .map(|name| name.map(String::from))
                .collect();
            show.edited(ShowEdit::PutProgram(program))
        };
        let program_id = PROGRAM;
        assert!(put(vec![None, Some("Drop")]).is_ok());
        assert_eq!(
            put(vec![Some("Intro"), None]),
            Err(ShowError::TrailingUnnamedCue { program_id })
        );
        assert_eq!(
            put(vec![Some(" "), Some("Drop")]),
            Err(ShowError::EmptyCueName { program_id, row: 0 })
        );
        assert_eq!(
            put(vec![Some("Drop"); Track::MAX_PERFORM_ROWS + 1]),
            Err(ShowError::TooManyCueNames { program_id })
        );
    }
}
