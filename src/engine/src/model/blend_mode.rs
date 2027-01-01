use super::group::GroupType;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How a clip combines with the mix of the tracks below. The blends of the group and the clip and
/// the fade of the clip say how far the result moves toward it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum BlendMode {
    /// Replaces the mix below. Hues take the shorter way around the circle.
    Override,
    /// The brighter of the two, per light (HTP).
    Lighten,
    /// The darker of the two, per light.
    Darken,
    /// Lightens softly, never past full.
    Screen,
    /// The light of both adds up.
    Additive,
    /// Moves the mix below by how far the clip points away from its center.
    Relative,
}

impl BlendMode {
    /// The name in messages.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Override => "Override",
            Self::Lighten => "Lighten",
            Self::Darken => "Darken",
            Self::Screen => "Screen",
            Self::Additive => "Additive",
            Self::Relative => "Relative",
        }
    }

    /// As a sentence names them: `Override, Lighten or Screen`.
    pub(crate) fn list_labels(modes: &[Self]) -> String {
        match modes.split_last() {
            None => String::new(),
            Some((last, [])) => last.label().to_owned(),
            Some((last, rest)) => {
                let rest: Vec<&str> = rest.iter().map(|mode| mode.label()).collect();
                format!("{} or {}", rest.join(", "), last.label())
            }
        }
    }
}

/// The blend modes per type of group, published in the catalog for the UI.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub(crate) struct BlendModeRules {
    pub dim: Vec<BlendMode>,
    pub color: Vec<BlendMode>,
    pub motion: Vec<BlendMode>,
    pub scene: Vec<BlendMode>,
    pub generic: Vec<BlendMode>,
}

impl BlendModeRules {
    pub(crate) fn allowed() -> Self {
        let of = |group_type: GroupType| group_type.blend_modes().to_vec();
        Self {
            dim: of(GroupType::Dim),
            color: of(GroupType::Color),
            motion: of(GroupType::Motion),
            scene: of(GroupType::Scene),
            generic: of(GroupType::Generic),
        }
    }
}
