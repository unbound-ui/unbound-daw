use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_ui::math::{Rect, Vec2};

pub const fn copilot_studio_key(tag: &str) -> u64 {
    let bytes = tag.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const fn indexed_copilot_key(base: u64, index: usize) -> u64 {
    base.wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .wrapping_add((index as u64).wrapping_add(1))
}

pub const KEY_COPILOT_ROOT: u64 = copilot_studio_key("daw_copilot_studio_root");
pub const KEY_TAB_BTN_BASE: u64 = copilot_studio_key("daw_copilot_studio_tab_btn");
pub const KEY_AUDITION_BAR: u64 = copilot_studio_key("daw_copilot_studio_audition_bar");
pub const KEY_AUDITION_SLOT_BTN_BASE: u64 = copilot_studio_key("daw_copilot_studio_audition_slot");
pub const KEY_PROMPT_INPUT: u64 = copilot_studio_key("daw_copilot_studio_prompt_input");
pub const KEY_PROMPT_SUBMIT_BTN: u64 = copilot_studio_key("daw_copilot_studio_prompt_submit");
pub const KEY_PROMPT_CLEAR_BTN: u64 = copilot_studio_key("daw_copilot_studio_prompt_clear");
pub const KEY_PROMPT_PRESET_BTN_BASE: u64 = copilot_studio_key("daw_copilot_studio_prompt_preset");
pub const KEY_DIFF_PREVIEW_CARD: u64 = copilot_studio_key("daw_copilot_studio_diff_preview_card");
pub const KEY_RISK_METER_CANVAS: u64 = copilot_studio_key("daw_copilot_studio_risk_meter_canvas");
pub const KEY_DIFF_SCROLL: u64 = copilot_studio_key("daw_copilot_studio_diff_scroll");
pub const KEY_TRACK_TOGGLE_BTN_BASE: u64 = copilot_studio_key("daw_copilot_studio_track_toggle");
pub const KEY_DIFF_ITEM_BTN_BASE: u64 = copilot_studio_key("daw_copilot_studio_diff_item_btn");
pub const KEY_SOFT_WARNING_ACK_BTN: u64 = copilot_studio_key("daw_copilot_studio_soft_warn_ack");
pub const KEY_MIX_DOCTOR_PANEL: u64 = copilot_studio_key("daw_copilot_studio_mix_doctor_panel");
pub const KEY_MIX_DOCTOR_CATEGORY_BTN_BASE: u64 =
    copilot_studio_key("daw_copilot_studio_mix_doctor_cat_btn");
pub const KEY_MIX_DOCTOR_ITEM_BTN_BASE: u64 =
    copilot_studio_key("daw_copilot_studio_mix_doctor_item_btn");
pub const KEY_MIX_DOCTOR_STAGE_BTN: u64 =
    copilot_studio_key("daw_copilot_studio_mix_doctor_stage_btn");
pub const KEY_ACCOMP_PANEL: u64 = copilot_studio_key("daw_copilot_studio_accomp_panel");
pub const KEY_ACCOMP_GENERATE_BTN: u64 =
    copilot_studio_key("daw_copilot_studio_accomp_generate_btn");
pub const KEY_FOOTER_BAR: u64 = copilot_studio_key("daw_copilot_studio_footer_bar");
pub const KEY_SELECT_ALL_BTN: u64 = copilot_studio_key("daw_copilot_studio_select_all");
pub const KEY_SELECT_NONE_BTN: u64 = copilot_studio_key("daw_copilot_studio_select_none");
pub const KEY_CONFIRM_ARM_BTN: u64 = copilot_studio_key("daw_copilot_studio_confirm_arm");
pub const KEY_CONFIRM_COMMIT_BTN: u64 = copilot_studio_key("daw_copilot_studio_confirm_commit");
pub const KEY_CONFIRM_CANCEL_BTN: u64 = copilot_studio_key("daw_copilot_studio_confirm_cancel");
pub const KEY_ROLLBACK_BTN: u64 = copilot_studio_key("daw_copilot_studio_rollback");
pub const KEY_STATUS_LINE: u64 = copilot_studio_key("daw_copilot_studio_status_line");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CopilotStudioTab {
    Workspace,
    MixDoctor,
    SymbolicAccomp,
}

impl CopilotStudioTab {
    pub const ALL: [Self; 3] = [Self::Workspace, Self::MixDoctor, Self::SymbolicAccomp];

    pub const fn index(self) -> usize {
        match self {
            Self::Workspace => 0,
            Self::MixDoctor => 1,
            Self::SymbolicAccomp => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AuditionSlot {
    Baseline,
    ProposalA,
    ProposalB,
    ProposalC,
}

impl AuditionSlot {
    pub const ALL: [Self; 4] = [
        Self::Baseline,
        Self::ProposalA,
        Self::ProposalB,
        Self::ProposalC,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Baseline => 0,
            Self::ProposalA => 1,
            Self::ProposalB => 2,
            Self::ProposalC => 3,
        }
    }

    pub const fn from_shortcut_digit(digit: u8) -> Option<Self> {
        match digit {
            1 => Some(Self::Baseline),
            2 => Some(Self::ProposalA),
            3 => Some(Self::ProposalB),
            4 => Some(Self::ProposalC),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RiskLevel {
    Low,
    Moderate,
    High,
    Blocked,
}

impl RiskLevel {
    pub const fn severity_score(self) -> u8 {
        match self {
            Self::Low => 1,
            Self::Moderate => 2,
            Self::High => 3,
            Self::Blocked => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SafetyGateStatus {
    Clear,
    SoftWarning { reason: String, acknowledged: bool },
    HardBlocked { reason: String },
}

impl SafetyGateStatus {
    pub const fn is_hard_blocked(&self) -> bool {
        matches!(self, Self::HardBlocked { .. })
    }

    pub const fn requires_warning_ack(&self) -> bool {
        matches!(
            self,
            Self::SoftWarning {
                acknowledged: false,
                ..
            }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ConfirmationStage {
    Idle,
    PreviewReady,
    StepConfirmArmed,
    Committed,
    RolledBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ChangeTargetKind {
    InsertEffectNode,
    TrackParameter,
    VolumeAndPan,
    MidiClipNotes,
    ArrangementStructure,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcousticMetricsDelta {
    pub integrated_lufs_before: f32,
    pub integrated_lufs_after: f32,
    pub true_peak_dbtp_before: f32,
    pub true_peak_dbtp_after: f32,
    pub masking_score_before: f32,
    pub masking_score_after: f32,
    pub stereo_correlation_before: f32,
    pub stereo_correlation_after: f32,
}

impl AcousticMetricsDelta {
    pub fn lufs_delta(&self) -> f32 {
        self.integrated_lufs_after - self.integrated_lufs_before
    }

    pub fn masking_reduction_pct(&self) -> f32 {
        if self.masking_score_before <= 0.001 {
            return 0.0;
        }
        ((self.masking_score_before - self.masking_score_after) / self.masking_score_before * 100.0)
            .clamp(-100.0, 100.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AffectedChangeItem {
    pub item_id: String,
    pub track_id: u32,
    pub track_name: String,
    pub target_kind: ChangeTargetKind,
    pub parameter_name: String,
    pub before_value: String,
    pub after_value: String,
    pub summary: String,
    pub risk_level: RiskLevel,
    pub depends_on: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DryRunProposal {
    pub proposal_id: String,
    pub slot: AuditionSlot,
    pub title: String,
    pub summary: String,
    pub source_prompt: String,
    pub overall_risk: RiskLevel,
    pub safety_gate: SafetyGateStatus,
    pub acoustic_delta: AcousticMetricsDelta,
    pub changes: Vec<AffectedChangeItem>,
}

impl DryRunProposal {
    pub fn track_ids(&self) -> BTreeSet<u32> {
        self.changes.iter().map(|item| item.track_id).collect()
    }

    pub fn effective_risk_for_selection(&self, selected: &BTreeSet<String>) -> RiskLevel {
        if self.safety_gate.is_hard_blocked() {
            return RiskLevel::Blocked;
        }
        let mut highest = RiskLevel::Low;
        for item in &self.changes {
            if selected.contains(&item.item_id) && item.risk_level > highest {
                highest = item.risk_level;
            }
        }
        if selected.is_empty() {
            self.overall_risk
        } else {
            highest
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MixDoctorCategory {
    All,
    SpectralMasking,
    LoudnessBalance,
    StereoAndPhase,
    DynamicsControl,
}

impl MixDoctorCategory {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::SpectralMasking,
        Self::LoudnessBalance,
        Self::StereoAndPhase,
        Self::DynamicsControl,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::All => 0,
            Self::SpectralMasking => 1,
            Self::LoudnessBalance => 2,
            Self::StereoAndPhase => 3,
            Self::DynamicsControl => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MixDoctorSuggestion {
    pub prescription_id: String,
    pub category: MixDoctorCategory,
    pub severity: RiskLevel,
    pub title: String,
    pub explanation: String,
    pub affected_tracks: Vec<String>,
    pub expected_improvement: String,
    pub parameter_preview: String,
    pub selected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AccompStyle {
    Pop,
    LoFi,
    Edm,
    Funk,
    Jazz,
    Cinematic,
    Trap,
    OddMeter,
}

impl AccompStyle {
    pub const ALL: [Self; 8] = [
        Self::Pop,
        Self::LoFi,
        Self::Edm,
        Self::Funk,
        Self::Jazz,
        Self::Cinematic,
        Self::Trap,
        Self::OddMeter,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Pop => 0,
            Self::LoFi => 1,
            Self::Edm => 2,
            Self::Funk => 3,
            Self::Jazz => 4,
            Self::Cinematic => 5,
            Self::Trap => 6,
            Self::OddMeter => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HarmonyTexture {
    BlockChords,
    ArpeggioUpDown,
    SyncopatedComping,
    SustainedPad,
}

impl HarmonyTexture {
    pub const ALL: [Self; 4] = [
        Self::BlockChords,
        Self::ArpeggioUpDown,
        Self::SyncopatedComping,
        Self::SustainedPad,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::BlockChords => 0,
            Self::ArpeggioUpDown => 1,
            Self::SyncopatedComping => 2,
            Self::SustainedPad => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BassPocketMode {
    RootOctave,
    WalkingPassing,
    SyncopatedFunk,
    SubPedal,
}

impl BassPocketMode {
    pub const ALL: [Self; 4] = [
        Self::RootOctave,
        Self::WalkingPassing,
        Self::SyncopatedFunk,
        Self::SubPedal,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::RootOctave => 0,
            Self::WalkingPassing => 1,
            Self::SyncopatedFunk => 2,
            Self::SubPedal => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MusicalKeyRoot {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl MusicalKeyRoot {
    pub const ALL: [Self; 7] = [
        Self::C,
        Self::D,
        Self::E,
        Self::F,
        Self::G,
        Self::A,
        Self::B,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::C => 0,
            Self::D => 1,
            Self::E => 2,
            Self::F => 3,
            Self::G => 4,
            Self::A => 5,
            Self::B => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MusicalScaleMode {
    Major,
    NaturalMinor,
    Dorian,
    Mixolydian,
    HarmonicMinor,
}

impl MusicalScaleMode {
    pub const ALL: [Self; 5] = [
        Self::Major,
        Self::NaturalMinor,
        Self::Dorian,
        Self::Mixolydian,
        Self::HarmonicMinor,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Major => 0,
            Self::NaturalMinor => 1,
            Self::Dorian => 2,
            Self::Mixolydian => 3,
            Self::HarmonicMinor => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TimeSignaturePreset {
    FourFour,
    ThreeFour,
    SixEight,
    FiveFour,
    SevenEight,
}

impl TimeSignaturePreset {
    pub const ALL: [Self; 5] = [
        Self::FourFour,
        Self::ThreeFour,
        Self::SixEight,
        Self::FiveFour,
        Self::SevenEight,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::FourFour => 0,
            Self::ThreeFour => 1,
            Self::SixEight => 2,
            Self::FiveFour => 3,
            Self::SevenEight => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ChordProgressionPreset {
    PopAxis,
    JazzTurnaround,
    EpicMinor,
    LoFiNostalgia,
    FunkVamp,
}

impl ChordProgressionPreset {
    pub const ALL: [Self; 5] = [
        Self::PopAxis,
        Self::JazzTurnaround,
        Self::EpicMinor,
        Self::LoFiNostalgia,
        Self::FunkVamp,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::PopAxis => 0,
            Self::JazzTurnaround => 1,
            Self::EpicMinor => 2,
            Self::LoFiNostalgia => 3,
            Self::FunkVamp => 4,
        }
    }

    pub const fn roman_numerals(self) -> &'static str {
        match self {
            Self::PopAxis => "I - V - vi - IV",
            Self::JazzTurnaround => "ii7 - V7 - Imaj7 - vi7",
            Self::EpicMinor => "i - VI - III - VII",
            Self::LoFiNostalgia => "IVmaj7 - iii7 - ii7 - Imaj7",
            Self::FunkVamp => "i7 - IV7 - i7 - bVII7",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolicAccompConfig {
    pub style: AccompStyle,
    pub texture: HarmonyTexture,
    pub bass_mode: BassPocketMode,
    pub key_root: MusicalKeyRoot,
    pub scale_mode: MusicalScaleMode,
    pub time_signature: TimeSignaturePreset,
    pub chord_preset: ChordProgressionPreset,
    pub custom_progression: String,
    pub bar_count: u8,
    pub seed: u64,
}

impl Default for SymbolicAccompConfig {
    fn default() -> Self {
        Self {
            style: AccompStyle::Pop,
            texture: HarmonyTexture::SyncopatedComping,
            bass_mode: BassPocketMode::RootOctave,
            key_root: MusicalKeyRoot::C,
            scale_mode: MusicalScaleMode::Major,
            time_signature: TimeSignaturePreset::FourFour,
            chord_preset: ChordProgressionPreset::PopAxis,
            custom_progression: String::from(ChordProgressionPreset::PopAxis.roman_numerals()),
            bar_count: 8,
            seed: 42,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PromptPreset {
    CleanLowEndMasking,
    BalanceVocalAndBacking,
    GeneratePopEnsemble,
    MasteringLoudnessCheck,
}

impl PromptPreset {
    pub const ALL: [Self; 4] = [
        Self::CleanLowEndMasking,
        Self::BalanceVocalAndBacking,
        Self::GeneratePopEnsemble,
        Self::MasteringLoudnessCheck,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::CleanLowEndMasking => 0,
            Self::BalanceVocalAndBacking => 1,
            Self::GeneratePopEnsemble => 2,
            Self::MasteringLoudnessCheck => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CopilotStudioAction {
    SelectTab(CopilotStudioTab),
    UpdatePromptDraft(String),
    ApplyPromptPreset(PromptPreset),
    ClearPromptDraft,
    SubmitPromptDryRun,
    SwitchAuditionSlot(AuditionSlot),
    HandleShortcutDigit(u8),
    ToggleChangeItem(String),
    ToggleTrackChanges(u32),
    SelectAllChanges,
    ClearAllChanges,
    AcknowledgeSoftWarning(bool),
    ArmStepConfirmation,
    CancelStepConfirmation,
    ConfirmCommitSelected,
    TriggerOneClickRollback,
    FilterMixDoctorCategory(MixDoctorCategory),
    ToggleMixDoctorSuggestion(String),
    StageSelectedMixDoctorPrescriptions,
    SetAccompStyle(AccompStyle),
    SetHarmonyTexture(HarmonyTexture),
    SetBassPocketMode(BassPocketMode),
    SetMusicalKeyRoot(MusicalKeyRoot),
    SetMusicalScaleMode(MusicalScaleMode),
    SetTimeSignature(TimeSignaturePreset),
    SetChordPreset(ChordProgressionPreset),
    SetCustomProgression(String),
    SetAccompBars(u8),
    StepAccompSeed,
    GenerateAccompProposals,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CopilotStudioEvent {
    TabChanged(CopilotStudioTab),
    DryRunPrepared {
        proposal_id: String,
        slot: AuditionSlot,
        change_count: usize,
    },
    AuditionSwitched(AuditionSlot),
    DependenciesAutoLinked {
        trigger_item_id: String,
        linked_item_ids: Vec<String>,
    },
    StepConfirmationArmed {
        proposal_id: String,
        selected_count: usize,
    },
    ChangesCommitted {
        proposal_id: String,
        committed_item_ids: Vec<String>,
        snapshot_id: u64,
    },
    RolledBack {
        reverted_commit: bool,
        restored_snapshot_id: u64,
    },
    MixDoctorStaged {
        prescription_count: usize,
    },
    AccompProposalsGenerated {
        variant_count: usize,
        style: AccompStyle,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CopilotStudioError {
    #[error("empty_prompt")]
    EmptyPrompt,
    #[error("slot_unavailable")]
    SlotUnavailable(AuditionSlot),
    #[error("no_active_proposal")]
    NoActiveProposal,
    #[error("no_selected_changes")]
    NoSelectedChanges,
    #[error("hard_safety_blocked")]
    HardSafetyBlocked(String),
    #[error("soft_warning_unacknowledged")]
    SoftWarningUnacknowledged(String),
    #[error("step_confirmation_required")]
    StepConfirmationRequired,
    #[error("rollback_unavailable")]
    RollbackUnavailable,
    #[error("no_mix_doctor_selected")]
    NoMixDoctorSelected,
    #[error("item_not_found")]
    ItemNotFound(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CopilotStudioViewportMetrics {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub narrow: bool,
    pub two_column_body: bool,
    pub risk_meter_size: Vec2,
    pub delta_bar_size: Vec2,
}

impl CopilotStudioViewportMetrics {
    pub fn from_viewport(width: f32, height: f32, scale: f32) -> Self {
        let clamped_w = width.max(360.0);
        let clamped_h = height.max(320.0);
        let clamped_scale = scale.clamp(1.0, 3.0);
        let narrow = clamped_w < 1024.0;
        Self {
            width: clamped_w,
            height: clamped_h,
            scale: clamped_scale,
            narrow,
            two_column_body: !narrow,
            risk_meter_size: Vec2::new(if narrow { 132.0 } else { 180.0 }, 16.0),
            delta_bar_size: Vec2::new(if narrow { 112.0 } else { 152.0 }, 14.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CopilotStudioLayoutRects {
    pub root: Rect,
    pub header_bar: Rect,
    pub prompt_bar: Rect,
    pub left_column: Rect,
    pub right_column: Rect,
    pub footer_bar: Rect,
}
