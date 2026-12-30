pub mod copy;
pub mod panel;
pub mod state;
pub mod types;

#[cfg(test)]
mod tests;

pub use panel::{
    build_acoustic_delta_bar_commands, build_copilot_studio_panel, build_risk_meter_commands,
};
pub use state::{
    CopilotStudioUiState, apply_copilot_studio_action, compute_studio_layout_rects,
    sample_copilot_studio_state,
};
pub use types::{
    AccompStyle, AcousticMetricsDelta, AffectedChangeItem, AuditionSlot, BassPocketMode,
    ChangeTargetKind, ChordProgressionPreset, ConfirmationStage, CopilotStudioAction,
    CopilotStudioError, CopilotStudioEvent, CopilotStudioLayoutRects, CopilotStudioTab,
    CopilotStudioViewportMetrics, DryRunProposal, HarmonyTexture, KEY_ACCOMP_GENERATE_BTN,
    KEY_ACCOMP_PANEL, KEY_AUDITION_BAR, KEY_AUDITION_SLOT_BTN_BASE, KEY_CONFIRM_ARM_BTN,
    KEY_CONFIRM_CANCEL_BTN, KEY_CONFIRM_COMMIT_BTN, KEY_COPILOT_ROOT, KEY_DIFF_ITEM_BTN_BASE,
    KEY_DIFF_PREVIEW_CARD, KEY_DIFF_SCROLL, KEY_FOOTER_BAR, KEY_MIX_DOCTOR_CATEGORY_BTN_BASE,
    KEY_MIX_DOCTOR_ITEM_BTN_BASE, KEY_MIX_DOCTOR_PANEL, KEY_MIX_DOCTOR_STAGE_BTN,
    KEY_PROMPT_CLEAR_BTN, KEY_PROMPT_INPUT, KEY_PROMPT_PRESET_BTN_BASE, KEY_PROMPT_SUBMIT_BTN,
    KEY_RISK_METER_CANVAS, KEY_ROLLBACK_BTN, KEY_SELECT_ALL_BTN, KEY_SELECT_NONE_BTN,
    KEY_SOFT_WARNING_ACK_BTN, KEY_STATUS_LINE, KEY_TAB_BTN_BASE, KEY_TRACK_TOGGLE_BTN_BASE,
    MixDoctorCategory, MixDoctorSuggestion, MusicalKeyRoot, MusicalScaleMode, PromptPreset,
    RiskLevel, SafetyGateStatus, SymbolicAccompConfig, TimeSignaturePreset, copilot_studio_key,
    indexed_copilot_key,
};
