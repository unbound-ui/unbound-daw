use std::collections::BTreeMap;

use crate::views::studio_theme::ssot::DawThemeId;

pub const PRIMITIVE_BUDGET_CAP: usize = 950;
pub const PLATFORM_COUNT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum StreamingPlatformTarget {
    SpotifyStandard = 0,
    SpotifyLoud = 1,
    AppleMusicSoundCheck = 2,
    YouTubeMusic = 3,
    TidalHifi = 4,
    AmazonMusic = 5,
    EbuR128Broadcast = 6,
    AtscA85Broadcast = 7,
}

impl StreamingPlatformTarget {
    pub const ALL: [Self; PLATFORM_COUNT] = [
        Self::SpotifyStandard,
        Self::SpotifyLoud,
        Self::AppleMusicSoundCheck,
        Self::YouTubeMusic,
        Self::TidalHifi,
        Self::AmazonMusic,
        Self::EbuR128Broadcast,
        Self::AtscA85Broadcast,
    ];

    #[must_use]
    pub const fn index(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub const fn spec(self) -> PlatformTargetSpec {
        match self {
            Self::SpotifyStandard => PlatformTargetSpec {
                target_lufs: -14.0,
                max_true_peak_dbtp: -1.0,
                min_lra_lu: 4.0,
                max_lra_lu: 18.0,
                allow_positive_gain: true,
            },
            Self::SpotifyLoud => PlatformTargetSpec {
                target_lufs: -11.0,
                max_true_peak_dbtp: -2.0,
                min_lra_lu: 3.0,
                max_lra_lu: 16.0,
                allow_positive_gain: true,
            },
            Self::AppleMusicSoundCheck => PlatformTargetSpec {
                target_lufs: -16.0,
                max_true_peak_dbtp: -1.0,
                min_lra_lu: 4.0,
                max_lra_lu: 20.0,
                allow_positive_gain: false,
            },
            Self::YouTubeMusic => PlatformTargetSpec {
                target_lufs: -14.0,
                max_true_peak_dbtp: -1.0,
                min_lra_lu: 4.0,
                max_lra_lu: 20.0,
                allow_positive_gain: false,
            },
            Self::TidalHifi => PlatformTargetSpec {
                target_lufs: -14.0,
                max_true_peak_dbtp: -1.0,
                min_lra_lu: 4.0,
                max_lra_lu: 20.0,
                allow_positive_gain: false,
            },
            Self::AmazonMusic => PlatformTargetSpec {
                target_lufs: -14.0,
                max_true_peak_dbtp: -2.0,
                min_lra_lu: 4.0,
                max_lra_lu: 18.0,
                allow_positive_gain: false,
            },
            Self::EbuR128Broadcast => PlatformTargetSpec {
                target_lufs: -23.0,
                max_true_peak_dbtp: -1.0,
                min_lra_lu: 4.0,
                max_lra_lu: 15.0,
                allow_positive_gain: true,
            },
            Self::AtscA85Broadcast => PlatformTargetSpec {
                target_lufs: -24.0,
                max_true_peak_dbtp: -2.0,
                min_lra_lu: 4.0,
                max_lra_lu: 15.0,
                allow_positive_gain: true,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlatformTargetSpec {
    pub target_lufs: f32,
    pub max_true_peak_dbtp: f32,
    pub min_lra_lu: f32,
    pub max_lra_lu: f32,
    pub allow_positive_gain: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComplianceFilter {
    All,
    Passed,
    Warning,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudDensityMode {
    Compact,
    Expanded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComplianceVerdict {
    Passed,
    Warning,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessPreflightMetrics {
    pub integrated_lufs: f32,
    pub short_term_max_lufs: f32,
    pub momentary_max_lufs: f32,
    pub true_peak_dbtp: f32,
    pub lra_lu: f32,
    pub dc_offset_max_abs: f32,
    pub clipped_samples: u32,
    pub intersample_peak_events: u32,
    pub head_silence_ms: u32,
    pub tail_silence_ms: u32,
    pub sanitized_non_finite_count: u32,
}

impl Default for LoudnessPreflightMetrics {
    fn default() -> Self {
        Self {
            integrated_lufs: -13.6,
            short_term_max_lufs: -10.8,
            momentary_max_lufs: -9.4,
            true_peak_dbtp: -1.1,
            lra_lu: 7.4,
            dc_offset_max_abs: 0.00018,
            clipped_samples: 0,
            intersample_peak_events: 1,
            head_silence_ms: 420,
            tail_silence_ms: 1850,
            sanitized_non_finite_count: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlatformEvaluation {
    pub target: StreamingPlatformTarget,
    pub gain_adjustment_db: f32,
    pub projected_lufs: f32,
    pub projected_true_peak_dbtp: f32,
    pub passes_true_peak: bool,
    pub passes_lra: bool,
    pub dynamic_penalty_applied: bool,
    pub verdict: ComplianceVerdict,
}

#[must_use]
pub fn evaluate_platform(
    target: StreamingPlatformTarget,
    metrics: &LoudnessPreflightMetrics,
) -> PlatformEvaluation {
    let spec = target.spec();
    let safe_lufs = if metrics.integrated_lufs.is_finite() {
        metrics.integrated_lufs
    } else {
        -70.0
    };
    let safe_peak = if metrics.true_peak_dbtp.is_finite() {
        metrics.true_peak_dbtp
    } else {
        0.0
    };
    let safe_lra = if metrics.lra_lu.is_finite() {
        metrics.lra_lu
    } else {
        0.0
    };

    let raw_gain = spec.target_lufs - safe_lufs;
    let gain_adjustment_db = if spec.allow_positive_gain {
        raw_gain.clamp(-24.0, 12.0)
    } else {
        raw_gain.min(0.0).clamp(-24.0, 0.0)
    };

    let projected_lufs = safe_lufs + gain_adjustment_db;
    let projected_true_peak_dbtp = safe_peak + gain_adjustment_db;
    let passes_true_peak = projected_true_peak_dbtp <= spec.max_true_peak_dbtp;
    let passes_lra = safe_lra >= spec.min_lra_lu && safe_lra <= spec.max_lra_lu;
    let dynamic_penalty_applied = gain_adjustment_db < -0.5;

    let verdict = if !passes_true_peak || metrics.clipped_samples > 0 {
        ComplianceVerdict::Failed
    } else if !passes_lra
        || metrics.intersample_peak_events > 2
        || metrics.sanitized_non_finite_count > 0
    {
        ComplianceVerdict::Warning
    } else {
        ComplianceVerdict::Passed
    };

    PlatformEvaluation {
        target,
        gain_adjustment_db,
        projected_lufs,
        projected_true_peak_dbtp,
        passes_true_peak,
        passes_lra,
        dynamic_penalty_applied,
        verdict,
    }
}

#[must_use]
pub fn evaluate_all_platforms(
    metrics: &LoudnessPreflightMetrics,
) -> BTreeMap<u8, PlatformEvaluation> {
    let mut map = BTreeMap::new();
    for target in StreamingPlatformTarget::ALL {
        map.insert(target.index(), evaluate_platform(target, metrics));
    }
    map
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessComplianceHudState {
    pub theme_id: DawThemeId,
    pub density_mode: HudDensityMode,
    pub filter: ComplianceFilter,
    pub selected_platform: StreamingPlatformTarget,
    pub metrics: LoudnessPreflightMetrics,
    pub evaluations: BTreeMap<u8, PlatformEvaluation>,
    pub head_silence_max_ms: u32,
    pub tail_silence_max_ms: u32,
    pub dc_offset_max_threshold: f32,
}

impl Default for LoudnessComplianceHudState {
    fn default() -> Self {
        let metrics = LoudnessPreflightMetrics::default();
        let evaluations = evaluate_all_platforms(&metrics);
        Self {
            theme_id: DawThemeId::Dark,
            density_mode: HudDensityMode::Expanded,
            filter: ComplianceFilter::All,
            selected_platform: StreamingPlatformTarget::SpotifyStandard,
            metrics,
            evaluations,
            head_silence_max_ms: 1500,
            tail_silence_max_ms: 3500,
            dc_offset_max_threshold: 0.005,
        }
    }
}

impl LoudnessComplianceHudState {
    #[must_use]
    pub fn filtered_evaluations(&self) -> Vec<PlatformEvaluation> {
        self.evaluations
            .values()
            .copied()
            .filter(|eval| match self.filter {
                ComplianceFilter::All => true,
                ComplianceFilter::Passed => eval.verdict == ComplianceVerdict::Passed,
                ComplianceFilter::Warning => eval.verdict == ComplianceVerdict::Warning,
                ComplianceFilter::Failed => eval.verdict == ComplianceVerdict::Failed,
            })
            .collect()
    }

    #[must_use]
    pub fn verdict_counts(&self) -> (usize, usize, usize) {
        let mut passed = 0usize;
        let mut warning = 0usize;
        let mut failed = 0usize;
        for eval in self.evaluations.values() {
            match eval.verdict {
                ComplianceVerdict::Passed => passed += 1,
                ComplianceVerdict::Warning => warning += 1,
                ComplianceVerdict::Failed => failed += 1,
            }
        }
        (passed, warning, failed)
    }

    #[must_use]
    pub fn selected_evaluation(&self) -> Option<PlatformEvaluation> {
        self.evaluations
            .get(&self.selected_platform.index())
            .copied()
    }

    #[must_use]
    pub fn dc_offset_exceeded(&self) -> bool {
        !self.metrics.dc_offset_max_abs.is_finite()
            || self.metrics.dc_offset_max_abs > self.dc_offset_max_threshold
    }

    #[must_use]
    pub fn head_silence_exceeded(&self) -> bool {
        self.metrics.head_silence_ms > self.head_silence_max_ms
    }

    #[must_use]
    pub fn tail_silence_exceeded(&self) -> bool {
        self.metrics.tail_silence_ms > self.tail_silence_max_ms
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoudnessComplianceAction {
    SelectPlatform(StreamingPlatformTarget),
    CycleNextPlatform,
    SetFilter(ComplianceFilter),
    ToggleDensity,
    SetTheme(DawThemeId),
    UpdateMetrics(LoudnessPreflightMetrics),
    ResetDefault,
}

pub fn apply_loudness_compliance_action(
    state: &mut LoudnessComplianceHudState,
    action: LoudnessComplianceAction,
) {
    match action {
        LoudnessComplianceAction::SelectPlatform(target) => {
            state.selected_platform = target;
        }
        LoudnessComplianceAction::CycleNextPlatform => {
            let next_idx = ((state.selected_platform.index() as usize) + 1) % PLATFORM_COUNT;
            state.selected_platform = StreamingPlatformTarget::ALL[next_idx];
        }
        LoudnessComplianceAction::SetFilter(filter) => {
            state.filter = filter;
        }
        LoudnessComplianceAction::ToggleDensity => {
            state.density_mode = match state.density_mode {
                HudDensityMode::Compact => HudDensityMode::Expanded,
                HudDensityMode::Expanded => HudDensityMode::Compact,
            };
        }
        LoudnessComplianceAction::SetTheme(theme_id) => {
            state.theme_id = theme_id;
        }
        LoudnessComplianceAction::UpdateMetrics(metrics) => {
            state.metrics = metrics;
            state.evaluations = evaluate_all_platforms(&state.metrics);
        }
        LoudnessComplianceAction::ResetDefault => {
            let current_theme = state.theme_id;
            *state = LoudnessComplianceHudState::default();
            state.theme_id = current_theme;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HudRenderStats {
    pub header_primitives: usize,
    pub metrics_primitives: usize,
    pub platform_table_primitives: usize,
    pub diagnostics_primitives: usize,
    pub normalization_primitives: usize,
    pub total_primitives: usize,
}
