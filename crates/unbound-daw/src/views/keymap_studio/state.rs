use unbound_daw_core::keymap::{
    BindingTarget, ConflictResolution, EntityKind, EntitySearchHit, GlobalEntityIndex,
    KeyBindingEntry, KeyChord, KeyCode, KeyScope, KeymapPresetId, KeymapProfile,
    MacroExecutionPlan, MacroId,
};
use unbound_daw_core::model::Project;
use unbound_ui::theme::ThemeKind;

use crate::views::design_system::{HoverTooltipController, HoverTooltipDesc};
use crate::views::keymap_studio::copy::{
    COPY_CAPTURE_BOUND, COPY_CAPTURE_CANCELLED, COPY_CAPTURE_CLEARED, COPY_CAPTURE_COEXISTED,
    COPY_CAPTURE_HINT, COPY_CAPTURE_REPLACED, COPY_CAPTURE_SWAPPED,
    COPY_HINT_DOUBLE_CLICK_RESET_BINDING, COPY_STATUS_BINDING_RESET, COPY_STATUS_READY,
    format_conflict_summary, format_macro_plan_notice, format_preset_switched,
};
use crate::views::keymap_studio::types::{
    KeyCaptureOutcome, KeyCaptureState, KeymapStudioAction, KeymapStudioTab,
};

#[derive(Debug, Clone)]
pub struct KeymapStudioState {
    pub theme: ThemeKind,
    pub active_tab: KeymapStudioTab,
    pub profile: KeymapProfile,
    pub scope_filter: Option<KeyScope>,
    pub capture: KeyCaptureState,
    pub entity_index: GlobalEntityIndex,
    pub entity_query: String,
    pub entity_kind_filter: Option<EntityKind>,
    pub entity_results: Vec<EntitySearchHit>,
    pub selected_entity_id: Option<String>,
    pub last_macro_plan: Option<MacroExecutionPlan>,
    pub status_notice: String,
    pub tooltip: HoverTooltipController,
}

impl Default for KeymapStudioState {
    fn default() -> Self {
        Self::new(
            ThemeKind::Dark,
            KeymapProfile::default(),
            GlobalEntityIndex::new(),
        )
    }
}

impl KeymapStudioState {
    pub fn new(theme: ThemeKind, profile: KeymapProfile, entity_index: GlobalEntityIndex) -> Self {
        let entity_results = entity_index.search("", None, 50);
        Self {
            theme,
            active_tab: KeymapStudioTab::Bindings,
            profile,
            scope_filter: None,
            capture: KeyCaptureState::Idle,
            entity_index,
            entity_query: String::new(),
            entity_kind_filter: None,
            entity_results,
            selected_entity_id: None,
            last_macro_plan: None,
            status_notice: COPY_STATUS_READY.to_string(),
            tooltip: HoverTooltipController::new(),
        }
    }

    pub fn from_project(theme: ThemeKind, project: &Project) -> Self {
        Self::new(
            theme,
            KeymapProfile::default(),
            GlobalEntityIndex::from_project(project),
        )
    }

    pub fn visible_bindings(&self) -> Vec<&KeyBindingEntry> {
        self.profile
            .bindings
            .iter()
            .filter(|b| self.scope_filter.is_none_or(|scope| b.scope == scope))
            .collect()
    }

    pub fn begin_capture(&mut self, target: BindingTarget, scope: KeyScope) -> KeyCaptureOutcome {
        self.capture = KeyCaptureState::Listening { target, scope };
        self.status_notice = COPY_CAPTURE_HINT.to_string();
        KeyCaptureOutcome::Started
    }

    pub fn cancel_capture(&mut self) -> KeyCaptureOutcome {
        self.capture = KeyCaptureState::Idle;
        self.status_notice = COPY_CAPTURE_CANCELLED.to_string();
        KeyCaptureOutcome::Cancelled
    }

    pub fn handle_capture_key(&mut self, chord: KeyChord) -> KeyCaptureOutcome {
        let (target, scope) = match &self.capture {
            KeyCaptureState::Listening { target, scope }
            | KeyCaptureState::ConflictPrompt { target, scope, .. } => (target.clone(), *scope),
            KeyCaptureState::Idle => {
                return KeyCaptureOutcome::Error("当前未处于快捷键录制状态".to_string());
            }
        };

        if chord.key == KeyCode::Escape && chord.modifiers.is_empty() {
            return self.cancel_capture();
        }
        if chord.key == KeyCode::Backspace && chord.modifiers.is_empty() {
            let _ = self.profile.unbind(&target);
            self.capture = KeyCaptureState::Idle;
            self.status_notice = COPY_CAPTURE_CLEARED.to_string();
            return KeyCaptureOutcome::Cleared;
        }

        let conflicts = self.profile.detect_conflicts(&target, scope, chord);
        if conflicts.is_empty() {
            match self.profile.bind_chord(target, scope, chord, None) {
                Ok(()) => {
                    self.capture = KeyCaptureState::Idle;
                    self.status_notice = COPY_CAPTURE_BOUND.to_string();
                    KeyCaptureOutcome::Bound
                }
                Err(err) => {
                    let msg = err.to_string();
                    self.status_notice = msg.clone();
                    KeyCaptureOutcome::Error(msg)
                }
            }
        } else {
            if let Some(first) = conflicts.first() {
                let title = first.existing_target.display_title(&self.profile.macros);
                self.status_notice = format_conflict_summary(
                    &chord.display_text(),
                    &title,
                    first.existing_scope.label_zh(),
                );
            }
            self.capture = KeyCaptureState::ConflictPrompt {
                target,
                scope,
                chord,
                conflicts: conflicts.clone(),
            };
            KeyCaptureOutcome::NeedsConflictResolution(conflicts)
        }
    }

    pub fn resolve_capture_conflict(
        &mut self,
        resolution: ConflictResolution,
    ) -> KeyCaptureOutcome {
        let (target, scope, chord) = match &self.capture {
            KeyCaptureState::ConflictPrompt {
                target,
                scope,
                chord,
                ..
            } => (target.clone(), *scope, *chord),
            _ => {
                return KeyCaptureOutcome::Error("当前没有待处理的键位冲突".to_string());
            }
        };

        match self
            .profile
            .bind_chord(target, scope, chord, Some(resolution))
        {
            Ok(()) => {
                self.capture = KeyCaptureState::Idle;
                match resolution {
                    ConflictResolution::SwapBindings => {
                        self.status_notice = COPY_CAPTURE_SWAPPED.to_string();
                        KeyCaptureOutcome::Swapped
                    }
                    ConflictResolution::ReplaceExisting => {
                        self.status_notice = COPY_CAPTURE_REPLACED.to_string();
                        KeyCaptureOutcome::Replaced
                    }
                    ConflictResolution::CoexistDifferentScope => {
                        self.status_notice = COPY_CAPTURE_COEXISTED.to_string();
                        KeyCaptureOutcome::Coexisted
                    }
                }
            }
            Err(err) => {
                let msg = err.to_string();
                self.status_notice = msg.clone();
                KeyCaptureOutcome::Error(msg)
            }
        }
    }

    pub fn switch_preset(&mut self, preset: KeymapPresetId) {
        self.profile.switch_preset(preset);
        self.capture = KeyCaptureState::Idle;
        self.status_notice = format_preset_switched(preset.label_zh());
    }

    pub fn refresh_entity_results(&mut self) {
        self.entity_results =
            self.entity_index
                .search(&self.entity_query, self.entity_kind_filter, 50);
    }

    pub fn preview_macro(&mut self, macro_id: &MacroId) -> bool {
        let macro_name = self
            .profile
            .macros
            .iter()
            .find(|m| &m.id == macro_id)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| macro_id.as_str().to_string());
        match self.profile.execute_macro(macro_id) {
            Ok(plan) => {
                self.status_notice = format_macro_plan_notice(&macro_name, plan.steps.len());
                self.last_macro_plan = Some(plan);
                true
            }
            Err(err) => {
                self.status_notice = err.to_string();
                self.last_macro_plan = None;
                false
            }
        }
    }

    pub fn apply_action(&mut self, action: KeymapStudioAction) -> bool {
        match action {
            KeymapStudioAction::SwitchTab(tab) => {
                self.active_tab = tab;
                true
            }
            KeymapStudioAction::SwitchPreset(preset) => {
                self.switch_preset(preset);
                true
            }
            KeymapStudioAction::SetScopeFilter(scope) => {
                self.scope_filter = scope;
                true
            }
            KeymapStudioAction::BeginKeyCapture { target, scope } => {
                let _ = self.begin_capture(target, scope);
                true
            }
            KeymapStudioAction::FeedKeyCapture(chord) => {
                let _ = self.handle_capture_key(chord);
                true
            }
            KeymapStudioAction::ResolveConflict(resolution) => {
                let _ = self.resolve_capture_conflict(resolution);
                true
            }
            KeymapStudioAction::CancelKeyCapture => {
                let _ = self.cancel_capture();
                true
            }
            KeymapStudioAction::ResetSingleBinding(target)
            | KeymapStudioAction::DoubleClickResetBinding(target) => {
                let changed = self.profile.reset_single_binding(&target);
                if changed {
                    self.status_notice = COPY_STATUS_BINDING_RESET.to_string();
                }
                changed
            }
            KeymapStudioAction::RunMacroPreview(macro_id) => self.preview_macro(&macro_id),
            KeymapStudioAction::SetEntityQuery(query) => {
                self.entity_query = query;
                self.refresh_entity_results();
                true
            }
            KeymapStudioAction::SetEntityKindFilter(kind) => {
                self.entity_kind_filter = kind;
                self.refresh_entity_results();
                true
            }
            KeymapStudioAction::SelectEntity(entity_id) => {
                self.selected_entity_id = Some(entity_id);
                self.status_notice = "已选中目标工程实体".to_string();
                true
            }
            KeymapStudioAction::HoverControl {
                target_key,
                param_name,
                formatted_value,
                gesture_hint,
            } => {
                let hint = gesture_hint
                    .unwrap_or_else(|| COPY_HINT_DOUBLE_CLICK_RESET_BINDING.to_string());
                self.tooltip.on_pointer_enter(
                    target_key,
                    HoverTooltipDesc::new(param_name, formatted_value).with_gesture_hint(hint),
                );
                true
            }
            KeymapStudioAction::TickTooltip(delta_ms) => self.tooltip.tick(delta_ms),
            KeymapStudioAction::ClearHover => {
                self.tooltip.on_pointer_leave();
                true
            }
        }
    }
}
