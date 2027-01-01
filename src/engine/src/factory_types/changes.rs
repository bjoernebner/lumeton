//! What is new, changed and gone in the library after a run.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// The paths of the types.
pub(super) struct Changes {
    new: BTreeSet<String>,
    changed: BTreeSet<String>,
    gone: BTreeSet<String>,
}

impl Changes {
    /// Both hold the texts of the types by path.
    pub(super) fn between(
        before: &BTreeMap<String, String>,
        after: &BTreeMap<String, String>,
    ) -> Self {
        let without = |some: &BTreeMap<String, String>, others: &BTreeMap<String, String>| {
            let paths = some.keys().filter(|path| !others.contains_key(*path));
            paths.cloned().collect()
        };
        let changed = after
            .iter()
            .filter(|(path, text)| before.get(*path).is_some_and(|old| old != *text));
        Self {
            new: without(after, before),
            changed: changed.map(|(path, _)| path.clone()).collect(),
            gone: without(before, after),
        }
    }
}

impl fmt::Display for Changes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (kind, paths) in [
            ("New", &self.new),
            ("Changed", &self.changed),
            ("Gone", &self.gone),
        ] {
            writeln!(formatter, "{kind}: {}", paths.len())?;
            for path in paths {
                writeln!(formatter, "  {path}")?;
            }
        }
        Ok(())
    }
}
