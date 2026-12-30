use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::hotkey_chord_resolver::conflict;
use crate::hotkey_chord_resolver::error::HotkeyChordError;
use crate::hotkey_chord_resolver::model::{
    ChordConflict, DEFAULT_CHORD_TIMEOUT_MS, GLOBAL_SCOPE, HOTKEY_CHORD_SCHEMA_VERSION,
    HotkeyBinding, KeyStroke, MAX_BINDINGS, MAX_CHORD_LEN, ResolveResult, normalize_scope,
};
use crate::hotkey_chord_resolver::persistence;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeyChordResolver {
    pub schema_version: u32,
    pub timeout_ms: u32,
    bindings: BTreeMap<String, HotkeyBinding>,
    #[serde(skip)]
    buffer: Vec<KeyStroke>,
    #[serde(skip)]
    last_stroke_ms: Option<u64>,
}

impl Default for HotkeyChordResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl HotkeyChordResolver {
    pub fn new() -> Self {
        Self {
            schema_version: HOTKEY_CHORD_SCHEMA_VERSION,
            timeout_ms: DEFAULT_CHORD_TIMEOUT_MS,
            bindings: BTreeMap::new(),
            buffer: Vec::new(),
            last_stroke_ms: None,
        }
    }

    pub fn with_timeout_ms(timeout_ms: u32) -> Result<Self, HotkeyChordError> {
        if timeout_ms == 0 {
            return Err(HotkeyChordError::InvalidTimeoutMs);
        }
        Ok(Self {
            schema_version: HOTKEY_CHORD_SCHEMA_VERSION,
            timeout_ms,
            bindings: BTreeMap::new(),
            buffer: Vec::new(),
            last_stroke_ms: None,
        })
    }

    pub fn from_parts(
        timeout_ms: u32,
        bindings: BTreeMap<String, HotkeyBinding>,
    ) -> Result<Self, HotkeyChordError> {
        if timeout_ms == 0 {
            return Err(HotkeyChordError::InvalidTimeoutMs);
        }
        if bindings.len() > MAX_BINDINGS {
            return Err(HotkeyChordError::TooManyBindings { max: MAX_BINDINGS });
        }
        Ok(Self {
            schema_version: HOTKEY_CHORD_SCHEMA_VERSION,
            timeout_ms,
            bindings,
            buffer: Vec::new(),
            last_stroke_ms: None,
        })
    }

    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    pub fn bindings(&self) -> &BTreeMap<String, HotkeyBinding> {
        &self.bindings
    }

    pub fn get_binding(&self, binding_id: &str) -> Option<&HotkeyBinding> {
        self.bindings.get(binding_id.trim())
    }

    pub fn insert_binding(&mut self, binding: HotkeyBinding) -> Result<(), HotkeyChordError> {
        let normalized = binding.normalized()?;
        if !self.bindings.contains_key(&normalized.id) && self.bindings.len() >= MAX_BINDINGS {
            return Err(HotkeyChordError::TooManyBindings { max: MAX_BINDINGS });
        }
        self.bindings.insert(normalized.id.clone(), normalized);
        Ok(())
    }

    pub fn remove_binding(&mut self, binding_id: &str) -> bool {
        self.bindings.remove(binding_id.trim()).is_some()
    }

    pub fn reset_buffer(&mut self) {
        self.buffer.clear();
        self.last_stroke_ms = None;
    }

    pub fn pending_buffer(&self) -> &[KeyStroke] {
        &self.buffer
    }

    pub fn feed_stroke(
        &mut self,
        scope: &str,
        stroke: KeyStroke,
        now_ms: u64,
    ) -> Result<ResolveResult, HotkeyChordError> {
        let active_scope = normalize_scope(scope)?;
        let normalized_stroke = stroke.normalized()?;

        if let Some(last_ms) = self.last_stroke_ms
            && now_ms.saturating_sub(last_ms) > u64::from(self.timeout_ms)
        {
            self.reset_buffer();
            return Ok(ResolveResult::TimedOut);
        }

        self.buffer.push(normalized_stroke);
        if self.buffer.len() > MAX_CHORD_LEN {
            self.reset_buffer();
            return Ok(ResolveResult::NoMatch);
        }

        let mut exact_matches: Vec<(bool, i32, &HotkeyBinding)> = Vec::new();
        let mut prefix_matches: Vec<(bool, i32, &HotkeyBinding)> = Vec::new();

        for binding in self.bindings.values() {
            if !binding.enabled {
                continue;
            }
            let exact_scope = binding.scope == active_scope;
            let global_scope = active_scope != GLOBAL_SCOPE && binding.scope == GLOBAL_SCOPE;
            if !exact_scope && !global_scope {
                continue;
            }

            if binding.chord.strokes.as_slice() == self.buffer.as_slice() {
                exact_matches.push((exact_scope, binding.priority, binding));
            } else if binding.chord.matches_prefix(self.buffer.as_slice()) {
                prefix_matches.push((exact_scope, binding.priority, binding));
            }
        }

        exact_matches.sort_by(compare_ranked_binding);
        prefix_matches.sort_by(compare_ranked_binding);

        if let Some(&(exact_scope, exact_priority, exact_binding)) = exact_matches.first() {
            if let Some(&(prefix_scope, prefix_priority, _)) = prefix_matches.first() {
                let exact_rank = (exact_scope, exact_priority);
                let prefix_rank = (prefix_scope, prefix_priority);
                if exact_rank > prefix_rank {
                    let result = ResolveResult::Matched {
                        binding_id: exact_binding.id.clone(),
                        target: exact_binding.target.clone(),
                    };
                    self.reset_buffer();
                    return Ok(result);
                }
                self.last_stroke_ms = Some(now_ms);
                let candidates = prefix_matches
                    .into_iter()
                    .map(|(_, _, b)| b.id.clone())
                    .collect();
                return Ok(ResolveResult::PendingPrefix { candidates });
            }

            let result = ResolveResult::Matched {
                binding_id: exact_binding.id.clone(),
                target: exact_binding.target.clone(),
            };
            self.reset_buffer();
            return Ok(result);
        }

        if !prefix_matches.is_empty() {
            self.last_stroke_ms = Some(now_ms);
            let candidates = prefix_matches
                .into_iter()
                .map(|(_, _, b)| b.id.clone())
                .collect();
            return Ok(ResolveResult::PendingPrefix { candidates });
        }

        self.reset_buffer();
        Ok(ResolveResult::NoMatch)
    }

    pub fn detect_conflicts(&self) -> Vec<ChordConflict> {
        conflict::detect_conflicts(&self.bindings)
    }

    pub fn to_json(&self) -> Result<String, HotkeyChordError> {
        persistence::to_json(self)
    }

    pub fn from_json(json: &str) -> Result<Self, HotkeyChordError> {
        persistence::from_json(json)
    }
}

fn compare_ranked_binding(
    lhs: &(bool, i32, &HotkeyBinding),
    rhs: &(bool, i32, &HotkeyBinding),
) -> Ordering {
    rhs.0
        .cmp(&lhs.0)
        .then_with(|| rhs.1.cmp(&lhs.1))
        .then_with(|| lhs.2.id.cmp(&rhs.2.id))
}
