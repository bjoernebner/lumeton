//! The Place node, exactly one per effect. It holds the form of the effect and gives each light its
//! place and its index along the axes of that form. Which axis of the stage each one runs along is
//! the choice of the clip.

use crate::model::mode::Form;

pub(super) const PLACE_NODE: &str = "Place";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PlaceNode {
    form: Form,
}

impl PlaceNode {
    pub(crate) fn new(form: Form) -> Self {
        Self { form }
    }

    /// The form of the whole effect.
    pub(crate) fn form(&self) -> Form {
        self.form
    }
}
