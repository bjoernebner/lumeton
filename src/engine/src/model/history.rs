use crate::model::Show;
use std::collections::VecDeque;

/// The show and its undo history. Every state has its own revision number, never used twice, so the
/// show counts as saved only while the present state is the one on disk.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct History {
    /// Oldest first.
    past: VecDeque<Revision>,
    present: Revision,
    future: Vec<Revision>,
    last_number: u64,
    saved_number: u64,
}

#[derive(Clone, Debug, PartialEq)]
struct Revision {
    number: u64,
    show: Show,
}

impl History {
    pub(crate) const MAX_UNDO_STEPS: usize = 64;

    /// A history whose only state counts as saved.
    pub(crate) fn new(present: Show) -> Self {
        Self {
            past: VecDeque::new(),
            present: Revision {
                number: 0,
                show: present,
            },
            future: Vec::new(),
            last_number: 0,
            saved_number: 0,
        }
    }

    pub(crate) fn present(&self) -> &Show {
        &self.present.show
    }

    pub(crate) fn previous(&self) -> Option<&Show> {
        self.past.back().map(|revision| &revision.show)
    }

    pub(crate) fn next(&self) -> Option<&Show> {
        self.future.last().map(|revision| &revision.show)
    }

    /// Whether the present differs from the saved state. Only undo and redo lead back to it;
    /// setting a value back by hand does not.
    pub(crate) fn dirty(&self) -> bool {
        self.present.number != self.saved_number
    }

    pub(crate) fn mark_saved(&mut self) {
        self.saved_number = self.present.number;
    }

    /// Adds an undo step and drops the redo steps. A show equal to the present is no step and
    /// returns false.
    pub(crate) fn push(&mut self, show: Show) -> bool {
        if show == self.present.show {
            return false;
        }
        self.last_number += 1;
        let next = Revision {
            number: self.last_number,
            show,
        };
        self.past
            .push_back(std::mem::replace(&mut self.present, next));
        if self.past.len() > Self::MAX_UNDO_STEPS {
            self.past.pop_front();
        }
        self.future.clear();
        true
    }

    pub(crate) fn undo(&mut self) -> bool {
        let Some(previous) = self.past.pop_back() else {
            return false;
        };
        self.future
            .push(std::mem::replace(&mut self.present, previous));
        true
    }

    pub(crate) fn redo(&mut self) -> bool {
        let Some(next) = self.future.pop() else {
            return false;
        };
        self.past
            .push_back(std::mem::replace(&mut self.present, next));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::History;
    use crate::model::Show;
    use crate::model::ShowEdit;
    use crate::model::effect::{Effect, EffectType};
    use uuid::Uuid;

    const EFFECT: Uuid = Uuid::from_u128(2);

    fn show_with_effect() -> Show {
        Show::blank(
            Uuid::from_u128(4),
            Uuid::from_u128(5),
            Uuid::from_u128(6),
            &mut Uuid::new_v4,
        )
        .edited(ShowEdit::PutEffect(Effect::new(
            EFFECT,
            "New Effect".to_string(),
            EffectType::Dim,
        )))
        .expect("effect")
    }

    fn muted(show: &Show) -> bool {
        show.groups()[0].muted
    }

    fn push_muted(history: &mut History, on: bool) {
        let group_id = history.present().groups()[0].id;
        let show = history
            .present()
            .clone()
            .set_mute(group_id, on)
            .expect("edit");
        history.push(show);
    }

    #[test]
    fn muting_a_group_shares_effects_and_undo_restores_it() {
        let mut history = History::new(show_with_effect());
        let effects_before = history.present().effects().clone();
        push_muted(&mut history, true);
        assert!(history.present().effects().ptr_eq(&effects_before));
        assert!(muted(history.present()));
        assert!(history.undo());
        assert!(!muted(history.present()));
        assert!(history.present().effects().ptr_eq(&effects_before));
        assert!(history.redo());
        assert!(muted(history.present()));
        assert!(history.next().is_none());
        history.undo();
        push_muted(&mut history, false);
        assert!(history.next().is_some());
        push_muted(&mut history, true);
        assert!(history.next().is_none());
    }

    #[test]
    fn the_oldest_steps_fall_out_and_the_lost_saved_state_stays_dirty() {
        let mut history = History::new(show_with_effect());
        for step in 0..=History::MAX_UNDO_STEPS {
            push_muted(&mut history, step % 2 == 0);
        }
        let mut undone = 0;
        while history.undo() {
            undone += 1;
        }
        assert_eq!(undone, History::MAX_UNDO_STEPS);
        assert!(
            history.dirty(),
            "the opened show fell out, so no reachable state is the saved one"
        );
        while history.redo() {}
        assert!(history.dirty());
    }
}
