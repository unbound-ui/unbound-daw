use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::keymap::macros::{
    ActionMacro, MAX_MACRO_EXPANSION_STEPS, MacroExecutionPlan, default_sample_macros,
    expand_macro, validate_macro,
};
use crate::keymap::presets::build_preset_bindings;
use crate::keymap::types::{
    BindingTarget, BuiltinCommandId, ConflictResolution, KEYMAP_SCHEMA_VERSION_V1, KeyBindingEntry,
    KeyChord, KeyConflict, KeyScope, KeymapError, KeymapPresetId, MacroId,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeymapProfile {
    pub schema_version: u32,
    pub active_preset: KeymapPresetId,
    pub bindings: Vec<KeyBindingEntry>,
    #[serde(default)]
    pub macros: Vec<ActionMacro>,
}

impl Default for KeymapProfile {
    fn default() -> Self {
        Self::from_preset(KeymapPresetId::Default)
    }
}

impl KeymapProfile {
    pub fn from_preset(preset: KeymapPresetId) -> Self {
        Self {
            schema_version: KEYMAP_SCHEMA_VERSION_V1,
            active_preset: preset,
            bindings: build_preset_bindings(preset),
            macros: default_sample_macros(),
        }
    }

    pub fn switch_preset(&mut self, preset: KeymapPresetId) {
        self.active_preset = preset;
        let macro_bindings: Vec<KeyBindingEntry> = self
            .bindings
            .iter()
            .filter(|b| matches!(b.target, BindingTarget::Macro(_)))
            .cloned()
            .collect();
        self.bindings = build_preset_bindings(preset);
        for mb in macro_bindings {
            if let Some(chord) = mb.chord {
                let has_same_scope = self
                    .detect_conflicts(&mb.target, mb.scope, chord)
                    .iter()
                    .any(|c| c.same_scope);
                if has_same_scope {
                    self.bindings.push(KeyBindingEntry {
                        target: mb.target,
                        scope: mb.scope,
                        chord: None,
                    });
                } else {
                    self.bindings.push(mb);
                }
            } else {
                self.bindings.push(mb);
            }
        }
    }

    pub fn binding_for(&self, target: &BindingTarget) -> Option<&KeyBindingEntry> {
        self.bindings.iter().find(|b| &b.target == target)
    }

    pub fn detect_conflicts(
        &self,
        target: &BindingTarget,
        scope: KeyScope,
        chord: KeyChord,
    ) -> Vec<KeyConflict> {
        let mut conflicts = Vec::new();
        for entry in &self.bindings {
            if &entry.target == target {
                continue;
            }
            if entry.chord != Some(chord) {
                continue;
            }
            let same_scope = entry.scope == scope;
            let overlaps =
                same_scope || entry.scope == KeyScope::Global || scope == KeyScope::Global;
            if overlaps {
                conflicts.push(KeyConflict {
                    existing_target: entry.target.clone(),
                    existing_scope: entry.scope,
                    chord,
                    same_scope,
                });
            }
        }
        conflicts
    }

    pub fn bind_chord(
        &mut self,
        target: BindingTarget,
        scope: KeyScope,
        chord: KeyChord,
        resolution: Option<ConflictResolution>,
    ) -> Result<(), KeymapError> {
        let conflicts = self.detect_conflicts(&target, scope, chord);
        let has_same_scope = conflicts.iter().any(|c| c.same_scope);

        if !conflicts.is_empty() {
            match resolution {
                None => {
                    if has_same_scope {
                        return Err(KeymapError::SameScopeConflict {
                            chord: chord.display_text(),
                            scope: scope.label_zh().to_string(),
                        });
                    }
                }
                Some(ConflictResolution::CoexistDifferentScope) => {
                    if has_same_scope {
                        return Err(KeymapError::SameScopeConflict {
                            chord: chord.display_text(),
                            scope: scope.label_zh().to_string(),
                        });
                    }
                }
                Some(ConflictResolution::ReplaceExisting) => {
                    for conflict in &conflicts {
                        if let Some(existing) = self
                            .bindings
                            .iter_mut()
                            .find(|b| b.target == conflict.existing_target)
                        {
                            existing.chord = None;
                        }
                    }
                }
                Some(ConflictResolution::SwapBindings) => {
                    let previous_chord = self
                        .bindings
                        .iter()
                        .find(|b| b.target == target)
                        .and_then(|b| b.chord);
                    let primary_conflict = conflicts
                        .iter()
                        .find(|c| c.same_scope)
                        .or_else(|| conflicts.first())
                        .cloned();
                    if let Some(conflict) = primary_conflict {
                        if let Some(existing) = self
                            .bindings
                            .iter_mut()
                            .find(|b| b.target == conflict.existing_target)
                        {
                            existing.chord = previous_chord;
                        }
                        for other in conflicts
                            .iter()
                            .filter(|c| c.existing_target != conflict.existing_target)
                        {
                            if let Some(existing) = self
                                .bindings
                                .iter_mut()
                                .find(|b| b.target == other.existing_target)
                            {
                                existing.chord = None;
                            }
                        }
                    }
                }
            }
        }

        if let Some(existing) = self.bindings.iter_mut().find(|b| b.target == target) {
            existing.scope = scope;
            existing.chord = Some(chord);
        } else {
            self.bindings.push(KeyBindingEntry {
                target,
                scope,
                chord: Some(chord),
            });
        }
        Ok(())
    }

    pub fn unbind(&mut self, target: &BindingTarget) -> bool {
        if let Some(entry) = self.bindings.iter_mut().find(|b| &b.target == target) {
            let had = entry.chord.is_some();
            entry.chord = None;
            had
        } else {
            false
        }
    }

    pub fn reset_single_binding(&mut self, target: &BindingTarget) -> bool {
        match target {
            BindingTarget::Builtin(cmd) => {
                let defaults = build_preset_bindings(self.active_preset);
                let Some(default_entry) = defaults
                    .into_iter()
                    .find(|e| e.target == BindingTarget::Builtin(*cmd))
                else {
                    return false;
                };
                if let Some(chord) = default_entry.chord {
                    let _ = self.bind_chord(
                        default_entry.target,
                        default_entry.scope,
                        chord,
                        Some(ConflictResolution::ReplaceExisting),
                    );
                } else {
                    self.unbind(target);
                }
                true
            }
            BindingTarget::Macro(_) => self.unbind(target),
        }
    }

    pub fn resolve_chord(&self, active_scope: KeyScope, chord: KeyChord) -> Option<&BindingTarget> {
        if active_scope != KeyScope::Global
            && let Some(entry) = self
                .bindings
                .iter()
                .find(|b| b.scope == active_scope && b.chord == Some(chord))
        {
            return Some(&entry.target);
        }
        self.bindings
            .iter()
            .find(|b| b.scope == KeyScope::Global && b.chord == Some(chord))
            .map(|b| &b.target)
    }

    pub fn validate_zero_same_scope_conflicts(&self) -> Result<(), Vec<KeyConflict>> {
        let mut seen: BTreeMap<(KeyScope, KeyChord), BindingTarget> = BTreeMap::new();
        let mut conflicts = Vec::new();
        for entry in &self.bindings {
            let Some(chord) = entry.chord else {
                continue;
            };
            if let Some(existing) = seen.get(&(entry.scope, chord)) {
                conflicts.push(KeyConflict {
                    existing_target: existing.clone(),
                    existing_scope: entry.scope,
                    chord,
                    same_scope: true,
                });
            } else {
                seen.insert((entry.scope, chord), entry.target.clone());
            }
        }
        if conflicts.is_empty() {
            Ok(())
        } else {
            Err(conflicts)
        }
    }

    pub fn upsert_macro(&mut self, macro_def: ActionMacro) -> Result<(), KeymapError> {
        validate_macro(&macro_def)?;
        let mut trial = self.macros.clone();
        if let Some(existing) = trial.iter_mut().find(|m| m.id == macro_def.id) {
            *existing = macro_def.clone();
        } else {
            trial.push(macro_def.clone());
        }
        let _ = expand_macro(&macro_def.id, &trial, MAX_MACRO_EXPANSION_STEPS)?;
        self.macros = trial;
        if !self
            .bindings
            .iter()
            .any(|b| b.target == BindingTarget::Macro(macro_def.id.clone()))
        {
            self.bindings.push(KeyBindingEntry {
                target: BindingTarget::Macro(macro_def.id),
                scope: KeyScope::Global,
                chord: None,
            });
        }
        Ok(())
    }

    pub fn remove_macro(&mut self, macro_id: &MacroId) -> bool {
        let prev_len = self.macros.len();
        self.macros.retain(|m| &m.id != macro_id);
        self.bindings
            .retain(|b| b.target != BindingTarget::Macro(macro_id.clone()));
        self.macros.len() != prev_len
    }

    pub fn execute_macro(&self, macro_id: &MacroId) -> Result<MacroExecutionPlan, KeymapError> {
        expand_macro(macro_id, &self.macros, MAX_MACRO_EXPANSION_STEPS)
    }

    pub fn builtin_binding(&self, cmd: BuiltinCommandId) -> Option<&KeyBindingEntry> {
        self.binding_for(&BindingTarget::Builtin(cmd))
    }

    pub fn export_json(&self) -> Result<String, KeymapError> {
        serde_json::to_string_pretty(self).map_err(|e| KeymapError::Serialization(e.to_string()))
    }

    pub fn import_json(raw: &str) -> Result<Self, KeymapError> {
        let profile: Self =
            serde_json::from_str(raw).map_err(|e| KeymapError::Serialization(e.to_string()))?;
        if profile.schema_version != KEYMAP_SCHEMA_VERSION_V1 {
            return Err(KeymapError::UnsupportedSchemaVersion(
                profile.schema_version,
            ));
        }
        if let Err(conflicts) = profile.validate_zero_same_scope_conflicts()
            && let Some(first) = conflicts.first()
        {
            return Err(KeymapError::SameScopeConflict {
                chord: first.chord.display_text(),
                scope: first.existing_scope.label_zh().to_string(),
            });
        }
        for macro_def in &profile.macros {
            validate_macro(macro_def)?;
            let _ = expand_macro(&macro_def.id, &profile.macros, MAX_MACRO_EXPANSION_STEPS)?;
        }
        Ok(profile)
    }

    pub fn save_atomic(&self, path: &Path) -> Result<(), KeymapError> {
        let payload = self.export_json()?;
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| KeymapError::Io(e.to_string()))?;
        }
        let tmp_path = temp_path_for(path);
        let write_result = (|| -> Result<(), KeymapError> {
            let mut file = File::create(&tmp_path).map_err(|e| KeymapError::Io(e.to_string()))?;
            file.write_all(payload.as_bytes())
                .map_err(|e| KeymapError::Io(e.to_string()))?;
            file.sync_all()
                .map_err(|e| KeymapError::Io(e.to_string()))?;
            fs::rename(&tmp_path, path).map_err(|e| KeymapError::Io(e.to_string()))?;
            Ok(())
        })();
        if write_result.is_err() {
            let _ = fs::remove_file(&tmp_path);
        }
        write_result
    }

    pub fn load_file(path: &Path) -> Result<Self, KeymapError> {
        let raw = fs::read_to_string(path).map_err(|e| KeymapError::Io(e.to_string()))?;
        Self::import_json(&raw)
    }
}

fn temp_path_for(path: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("keymap.json");
    path.with_file_name(format!(".{file_name}.tmp.{}.{nanos}", std::process::id()))
}
