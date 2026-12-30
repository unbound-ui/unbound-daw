use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutConflict {
    pub shortcut_normalized: String,
    pub action_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutConflictReport {
    pub total_bindings: usize,
    pub conflicts: Vec<ShortcutConflict>,
}

impl ShortcutConflictReport {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.conflicts.is_empty()
    }
}

#[must_use]
pub fn normalize_shortcut(raw: &str) -> String {
    raw.split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_ascii_uppercase)
        .collect::<Vec<_>>()
        .join("+")
}

#[must_use]
pub fn audit_shortcut_table<'a, I>(bindings: I) -> ShortcutConflictReport
where
    I: IntoIterator<Item = (&'a str, &'a str)>,
{
    let mut grouped: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut total_bindings = 0usize;

    for (action_id, shortcut) in bindings {
        let normalized = normalize_shortcut(shortcut);
        if normalized.is_empty() {
            continue;
        }
        total_bindings += 1;
        grouped
            .entry(normalized)
            .or_default()
            .push(action_id.to_owned());
    }

    let mut conflicts = Vec::new();
    for (shortcut_normalized, mut action_ids) in grouped {
        action_ids.sort();
        action_ids.dedup();
        if action_ids.len() > 1 {
            conflicts.push(ShortcutConflict {
                shortcut_normalized,
                action_ids,
            });
        }
    }

    ShortcutConflictReport {
        total_bindings,
        conflicts,
    }
}
