use std::collections::BTreeMap;

use crate::keymap_matrix::presets::build_preset_matrix;
use crate::keymap_matrix::types::{
    ConflictKind, ConflictResolutionStrategy, ConflictSeverity, DeltaOverrideAction,
    KeymapMatrixError, MatrixBindingEntry, MatrixCommandId, MatrixConflict, MatrixKeyChord,
    MatrixKeyCode, MatrixModifiers, MatrixPresetId, MatrixScope, ReservedKeyKind,
};

pub fn check_reserved_accessibility_key(
    scope: MatrixScope,
    command: MatrixCommandId,
    chord: MatrixKeyChord,
) -> Option<ReservedKeyKind> {
    match (chord.key, chord.modifiers) {
        (MatrixKeyCode::Tab, MatrixModifiers::NONE) => Some(ReservedKeyKind::FocusTraverseForward),
        (MatrixKeyCode::Tab, MatrixModifiers::SHIFT) => {
            Some(ReservedKeyKind::FocusTraverseBackward)
        }
        (MatrixKeyCode::F6, MatrixModifiers::NONE) => Some(ReservedKeyKind::RegionJumpForward),
        (MatrixKeyCode::F6, MatrixModifiers::SHIFT) => Some(ReservedKeyKind::RegionJumpBackward),
        (MatrixKeyCode::Escape, MatrixModifiers::NONE) => {
            if scope.is_modal() && command.allows_modal_escape() {
                None
            } else {
                Some(ReservedKeyKind::ModalEscape)
            }
        }
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixAuditReport {
    pub same_scope_conflicts: Vec<MatrixConflict>,
    pub reserved_key_violations: Vec<MatrixConflict>,
    pub shadowing_findings: Vec<MatrixConflict>,
}

impl MatrixAuditReport {
    pub fn is_clean(&self) -> bool {
        self.same_scope_conflicts.is_empty()
            && self.reserved_key_violations.is_empty()
            && self.shadowing_findings.is_empty()
    }

    pub fn is_zero_blocking(&self) -> bool {
        let has_blocking_shadow = self
            .shadowing_findings
            .iter()
            .any(|finding| finding.severity == ConflictSeverity::Blocking);
        self.same_scope_conflicts.is_empty()
            && self.reserved_key_violations.is_empty()
            && !has_blocking_shadow
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebindOutcome {
    pub applied_command: MatrixCommandId,
    pub strategy_used: Option<ConflictResolutionStrategy>,
    pub affected_commands: Vec<MatrixCommandId>,
    pub remaining_warnings: Vec<MatrixConflict>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetSwitchReport {
    pub active_preset: MatrixPresetId,
    pub preserved_overrides: Vec<MatrixCommandId>,
    pub dropped_overrides: Vec<MatrixCommandId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapMatrix {
    active_preset: MatrixPresetId,
    base_bindings: BTreeMap<MatrixCommandId, MatrixBindingEntry>,
    overrides: BTreeMap<MatrixCommandId, DeltaOverrideAction>,
    effective_bindings: BTreeMap<MatrixCommandId, MatrixBindingEntry>,
}

impl Default for KeymapMatrix {
    fn default() -> Self {
        Self::from_preset(MatrixPresetId::Standard)
    }
}

impl KeymapMatrix {
    pub fn from_preset(preset: MatrixPresetId) -> Self {
        let base_bindings = build_preset_matrix(preset);
        let effective_bindings = base_bindings.clone();
        Self {
            active_preset: preset,
            base_bindings,
            overrides: BTreeMap::new(),
            effective_bindings,
        }
    }

    pub fn active_preset(&self) -> MatrixPresetId {
        self.active_preset
    }

    pub fn overrides(&self) -> &BTreeMap<MatrixCommandId, DeltaOverrideAction> {
        &self.overrides
    }

    pub fn base_bindings(&self) -> &BTreeMap<MatrixCommandId, MatrixBindingEntry> {
        &self.base_bindings
    }

    pub fn effective_bindings(&self) -> &BTreeMap<MatrixCommandId, MatrixBindingEntry> {
        &self.effective_bindings
    }

    pub fn binding_for(&self, command: MatrixCommandId) -> Option<&MatrixBindingEntry> {
        self.effective_bindings.get(&command)
    }

    pub fn is_customized(&self, command: MatrixCommandId) -> bool {
        self.overrides.contains_key(&command)
    }

    pub fn resolve_chord(
        &self,
        active_scope: MatrixScope,
        chord: MatrixKeyChord,
    ) -> Option<MatrixCommandId> {
        if let Some(entry) = self
            .effective_bindings
            .values()
            .find(|entry| entry.scope == active_scope && entry.chord == Some(chord))
        {
            return Some(entry.command);
        }
        if !active_scope.is_global()
            && let Some(entry) = self
                .effective_bindings
                .values()
                .find(|entry| entry.scope.is_global() && entry.chord == Some(chord))
        {
            return Some(entry.command);
        }
        None
    }

    pub fn detect_conflicts_for(
        &self,
        command: MatrixCommandId,
        scope: MatrixScope,
        chord: MatrixKeyChord,
    ) -> Vec<MatrixConflict> {
        let mut conflicts = Vec::new();

        if let Some(reserved_kind) = check_reserved_accessibility_key(scope, command, chord) {
            conflicts.push(MatrixConflict {
                kind: ConflictKind::ReservedAccessibilityKey(reserved_kind),
                severity: ConflictSeverity::Blocking,
                incoming_command: command,
                incoming_scope: scope,
                existing_command: None,
                existing_scope: None,
                chord,
                message_zh: format!(
                    "{}属于系统无障碍保留键：{}",
                    reserved_kind.label_zh(),
                    reserved_kind.guidance_zh()
                ),
            });
        }

        for entry in self.effective_bindings.values() {
            if entry.command == command {
                continue;
            }
            if entry.chord != Some(chord) {
                continue;
            }
            if entry.scope == scope {
                conflicts.push(MatrixConflict {
                    kind: ConflictKind::SameScopeDuplicate,
                    severity: ConflictSeverity::Blocking,
                    incoming_command: command,
                    incoming_scope: scope,
                    existing_command: Some(entry.command),
                    existing_scope: Some(entry.scope),
                    chord,
                    message_zh: format!(
                        "在「{}」作用域内与「{}」重复占用按键 {}",
                        scope.label_zh(),
                        entry.command.title_zh(),
                        chord
                    ),
                });
            } else if entry.scope.is_global() || scope.is_global() {
                let severity = if scope.is_global() {
                    ConflictSeverity::Blocking
                } else {
                    ConflictSeverity::Warning
                };
                conflicts.push(MatrixConflict {
                    kind: ConflictKind::GlobalLocalShadowing,
                    severity,
                    incoming_command: command,
                    incoming_scope: scope,
                    existing_command: Some(entry.command),
                    existing_scope: Some(entry.scope),
                    chord,
                    message_zh: format!(
                        "按键 {} 在「{}」与「{}」的「{}」之间存在全局遮蔽风险",
                        chord,
                        scope.label_zh(),
                        entry.scope.label_zh(),
                        entry.command.title_zh()
                    ),
                });
            }
        }

        conflicts
    }

    pub fn audit_matrix(&self) -> MatrixAuditReport {
        let mut same_scope_conflicts = Vec::new();
        let mut reserved_key_violations = Vec::new();
        let mut shadowing_findings = Vec::new();

        let entries: Vec<&MatrixBindingEntry> = self.effective_bindings.values().collect();

        for entry in &entries {
            let Some(chord) = entry.chord else {
                continue;
            };
            if let Some(reserved_kind) =
                check_reserved_accessibility_key(entry.scope, entry.command, chord)
            {
                reserved_key_violations.push(MatrixConflict {
                    kind: ConflictKind::ReservedAccessibilityKey(reserved_kind),
                    severity: ConflictSeverity::Blocking,
                    incoming_command: entry.command,
                    incoming_scope: entry.scope,
                    existing_command: None,
                    existing_scope: None,
                    chord,
                    message_zh: format!(
                        "命令「{}」非法占用了{}：{}",
                        entry.command.title_zh(),
                        reserved_kind.label_zh(),
                        reserved_kind.guidance_zh()
                    ),
                });
            }
        }

        for (i, left) in entries.iter().enumerate() {
            let Some(left_chord) = left.chord else {
                continue;
            };
            for right in entries.iter().skip(i + 1) {
                if right.chord != Some(left_chord) {
                    continue;
                }
                if left.scope == right.scope {
                    same_scope_conflicts.push(MatrixConflict {
                        kind: ConflictKind::SameScopeDuplicate,
                        severity: ConflictSeverity::Blocking,
                        incoming_command: left.command,
                        incoming_scope: left.scope,
                        existing_command: Some(right.command),
                        existing_scope: Some(right.scope),
                        chord: left_chord,
                        message_zh: format!(
                            "在「{}」作用域内，「{}」与「{}」重复绑定了 {}",
                            left.scope.label_zh(),
                            left.command.title_zh(),
                            right.command.title_zh(),
                            left_chord
                        ),
                    });
                } else if left.scope.is_global() || right.scope.is_global() {
                    shadowing_findings.push(MatrixConflict {
                        kind: ConflictKind::GlobalLocalShadowing,
                        severity: ConflictSeverity::Warning,
                        incoming_command: left.command,
                        incoming_scope: left.scope,
                        existing_command: Some(right.command),
                        existing_scope: Some(right.scope),
                        chord: left_chord,
                        message_zh: format!(
                            "全局与局部命令「{}」和「{}」共享按键 {}",
                            left.command.title_zh(),
                            right.command.title_zh(),
                            left_chord
                        ),
                    });
                }
            }
        }

        MatrixAuditReport {
            same_scope_conflicts,
            reserved_key_violations,
            shadowing_findings,
        }
    }

    pub fn rebind(
        &mut self,
        command: MatrixCommandId,
        scope: MatrixScope,
        chord: MatrixKeyChord,
        strategy: Option<ConflictResolutionStrategy>,
    ) -> Result<RebindOutcome, KeymapMatrixError> {
        let conflicts = self.detect_conflicts_for(command, scope, chord);

        if let Some(reserved) = conflicts
            .iter()
            .find(|c| matches!(c.kind, ConflictKind::ReservedAccessibilityKey(_)))
        {
            return Err(KeymapMatrixError::ReservedKeyBlocked {
                chord: chord.display_text(),
                reason: reserved.message_zh.clone(),
            });
        }

        if conflicts.is_empty() {
            self.set_effective_binding(command, scope, Some(chord));
            return Ok(RebindOutcome {
                applied_command: command,
                strategy_used: strategy,
                affected_commands: Vec::new(),
                remaining_warnings: Vec::new(),
            });
        }

        let Some(chosen) = strategy else {
            return Err(KeymapMatrixError::ConflictRequiresResolution {
                chord: chord.display_text(),
                count: conflicts.len(),
            });
        };

        let same_scope_targets: Vec<MatrixCommandId> = conflicts
            .iter()
            .filter(|c| c.kind == ConflictKind::SameScopeDuplicate)
            .filter_map(|c| c.existing_command)
            .collect();

        match chosen {
            ConflictResolutionStrategy::RejectReserved => {
                Err(KeymapMatrixError::ConflictRequiresResolution {
                    chord: chord.display_text(),
                    count: conflicts.len(),
                })
            }
            ConflictResolutionStrategy::Replace => {
                let mut affected = Vec::new();
                for conflict in &conflicts {
                    if let (Some(existing_cmd), Some(existing_scope)) =
                        (conflict.existing_command, conflict.existing_scope)
                    {
                        self.set_effective_binding(existing_cmd, existing_scope, None);
                        if !affected.contains(&existing_cmd) {
                            affected.push(existing_cmd);
                        }
                    }
                }
                self.set_effective_binding(command, scope, Some(chord));
                Ok(RebindOutcome {
                    applied_command: command,
                    strategy_used: Some(chosen),
                    affected_commands: affected,
                    remaining_warnings: Vec::new(),
                })
            }
            ConflictResolutionStrategy::Swap => {
                let Some(&swap_target) = same_scope_targets.first() else {
                    return Err(KeymapMatrixError::SwapRequiresSameScopeTarget {
                        command: command.title_zh().to_string(),
                    });
                };
                let previous_chord = self
                    .effective_bindings
                    .get(&command)
                    .filter(|entry| entry.scope == scope)
                    .and_then(|entry| entry.chord);
                self.set_effective_binding(swap_target, scope, previous_chord);
                self.set_effective_binding(command, scope, Some(chord));
                let remaining_warnings = self
                    .detect_conflicts_for(command, scope, chord)
                    .into_iter()
                    .filter(|c| c.kind == ConflictKind::GlobalLocalShadowing)
                    .collect();
                Ok(RebindOutcome {
                    applied_command: command,
                    strategy_used: Some(chosen),
                    affected_commands: vec![swap_target],
                    remaining_warnings,
                })
            }
            ConflictResolutionStrategy::CoexistScoped => {
                if !same_scope_targets.is_empty() {
                    return Err(KeymapMatrixError::CoexistNotApplicable {
                        chord: chord.display_text(),
                    });
                }
                self.set_effective_binding(command, scope, Some(chord));
                Ok(RebindOutcome {
                    applied_command: command,
                    strategy_used: Some(chosen),
                    affected_commands: Vec::new(),
                    remaining_warnings: conflicts,
                })
            }
        }
    }

    pub fn unbind(&mut self, command: MatrixCommandId) {
        let scope = self
            .effective_bindings
            .get(&command)
            .map(|entry| entry.scope)
            .unwrap_or_else(|| command.default_scope());
        self.set_effective_binding(command, scope, None);
    }

    pub fn reset_command(&mut self, command: MatrixCommandId) {
        self.overrides.remove(&command);
        if let Some(base_entry) = self.base_bindings.get(&command).cloned() {
            self.effective_bindings.insert(command, base_entry);
        } else {
            self.effective_bindings.remove(&command);
        }
    }

    pub fn reset_all(&mut self) {
        self.overrides.clear();
        self.effective_bindings = self.base_bindings.clone();
    }

    pub fn switch_preset(
        &mut self,
        preset: MatrixPresetId,
        preserve_overrides: bool,
    ) -> PresetSwitchReport {
        let prior_overrides = if preserve_overrides {
            self.overrides.clone()
        } else {
            BTreeMap::new()
        };

        self.active_preset = preset;
        self.base_bindings = build_preset_matrix(preset);
        self.overrides.clear();
        self.effective_bindings = self.base_bindings.clone();

        let mut preserved_overrides = Vec::new();
        let mut dropped_overrides = Vec::new();

        for (command, action) in prior_overrides {
            match action {
                DeltaOverrideAction::Unbind { scope } => {
                    self.set_effective_binding(command, scope, None);
                    if self.is_customized(command) {
                        preserved_overrides.push(command);
                    }
                }
                DeltaOverrideAction::Rebind { scope, chord } => {
                    let conflicts = self.detect_conflicts_for(command, scope, chord);
                    let has_blocking = conflicts
                        .iter()
                        .any(|c| c.severity == ConflictSeverity::Blocking);
                    if has_blocking {
                        dropped_overrides.push(command);
                    } else {
                        self.set_effective_binding(command, scope, Some(chord));
                        if self.is_customized(command) {
                            preserved_overrides.push(command);
                        }
                    }
                }
            }
        }

        PresetSwitchReport {
            active_preset: preset,
            preserved_overrides,
            dropped_overrides,
        }
    }

    pub(crate) fn apply_delta_overrides_checked(
        &mut self,
        overrides: BTreeMap<MatrixCommandId, DeltaOverrideAction>,
    ) -> Result<(), KeymapMatrixError> {
        for (command, action) in overrides {
            match action {
                DeltaOverrideAction::Unbind { scope } => {
                    self.set_effective_binding(command, scope, None);
                }
                DeltaOverrideAction::Rebind { scope, chord } => {
                    if let Some(reserved) = check_reserved_accessibility_key(scope, command, chord)
                    {
                        return Err(KeymapMatrixError::ReservedKeyBlocked {
                            chord: chord.display_text(),
                            reason: format!(
                                "{}属于系统无障碍保留键：{}",
                                reserved.label_zh(),
                                reserved.guidance_zh()
                            ),
                        });
                    }
                    self.set_effective_binding(command, scope, Some(chord));
                }
            }
        }
        Ok(())
    }

    fn set_effective_binding(
        &mut self,
        command: MatrixCommandId,
        scope: MatrixScope,
        chord: Option<MatrixKeyChord>,
    ) {
        let entry = MatrixBindingEntry {
            command,
            scope,
            chord,
        };
        let matches_base = self
            .base_bindings
            .get(&command)
            .is_some_and(|base| base == &entry);
        self.effective_bindings.insert(command, entry);
        if matches_base {
            self.overrides.remove(&command);
        } else {
            let delta = match chord {
                Some(ch) => DeltaOverrideAction::Rebind { scope, chord: ch },
                None => DeltaOverrideAction::Unbind { scope },
            };
            self.overrides.insert(command, delta);
        }
    }
}
