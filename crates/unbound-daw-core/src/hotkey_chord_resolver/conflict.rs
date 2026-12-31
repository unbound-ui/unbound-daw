use std::collections::BTreeMap;

use crate::hotkey_chord_resolver::model::{ChordConflict, ConflictKind, HotkeyBinding};

pub fn detect_conflicts(bindings: &BTreeMap<String, HotkeyBinding>) -> Vec<ChordConflict> {
    let mut grouped: BTreeMap<&str, Vec<&HotkeyBinding>> = BTreeMap::new();
    for binding in bindings.values() {
        if binding.enabled {
            grouped
                .entry(binding.scope.as_str())
                .or_default()
                .push(binding);
        }
    }

    let mut conflicts = Vec::new();
    for (scope, mut items) in grouped {
        items.sort_by(|a, b| a.id.cmp(&b.id));
        for i in 0..items.len() {
            for j in (i + 1)..items.len() {
                let lhs = items[i];
                let rhs = items[j];
                if lhs.chord == rhs.chord {
                    conflicts.push(ChordConflict {
                        kind: ConflictKind::Exact,
                        scope: scope.to_string(),
                        lhs_id: lhs.id.clone(),
                        rhs_id: rhs.id.clone(),
                    });
                } else if lhs.chord.is_strict_prefix_of(&rhs.chord) {
                    conflicts.push(ChordConflict {
                        kind: ConflictKind::PrefixShadow,
                        scope: scope.to_string(),
                        lhs_id: lhs.id.clone(),
                        rhs_id: rhs.id.clone(),
                    });
                } else if rhs.chord.is_strict_prefix_of(&lhs.chord) {
                    conflicts.push(ChordConflict {
                        kind: ConflictKind::PrefixShadow,
                        scope: scope.to_string(),
                        lhs_id: rhs.id.clone(),
                        rhs_id: lhs.id.clone(),
                    });
                }
            }
        }
    }

    conflicts.sort();
    conflicts
}
