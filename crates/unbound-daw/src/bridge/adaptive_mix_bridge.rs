use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::automix::{
    AutoMixStage, AutoMixTarget, AutoMixTrackRole, DEFAULT_AUTOMIX_MAX_TRUE_PEAK_DBTP,
    DEFAULT_AUTOMIX_TARGET_LUFS, MAX_AUTOMIX_MAX_TRUE_PEAK_DBTP, MAX_AUTOMIX_TARGET_LUFS,
    MIN_AUTOMIX_MAX_TRUE_PEAK_DBTP, MIN_AUTOMIX_TARGET_LUFS,
};
use unbound_daw_core::broadcast_loudness_spec::{LoudnessStandardId, LoudnessStandardRegistry};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::spectral_masking_planner::{
    MaskingCollisionBand, MaskingDiagnosisReport, MaskingPlannerConfig, MaskingPlannerError,
    MaskingSeverity, PlannerSuggestionKind, SmartDynamicsSuggestion, SpectrumBandProfile,
    analyze_masking_and_plan, format_report_summary_zh,
};

pub const ADAPTIVE_MIX_MAX_ROLLBACK_DEPTH: usize = 32;
pub const ADAPTIVE_MIX_MIN_TRACK_GAIN_DB: f64 = -48.0;
pub const ADAPTIVE_MIX_MAX_TRACK_GAIN_DB: f64 = 12.0;
pub const ADAPTIVE_MIX_MAX_DYNAMIC_CUT_DB: f64 = 12.0;
pub const ADAPTIVE_MIX_SILENCE_LUFS: f64 = -70.0;
pub const ADAPTIVE_MIX_MAX_TOP_COLLISIONS: usize = 6;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AdaptiveMixBridgeError {
    #[error("频谱掩蔽诊断失败：{detail}")]
    MaskingDiagnosisFailed { detail: String },
    #[error("目标响度与平衡配置无效：{detail}")]
    InvalidTargetConfig { detail: String },
    #[error("当前混音轨道状态为空，无法生成自适应平衡建议")]
    EmptyTrackState,
    #[error("未找到编号为 {track_id} 的混音轨道")]
    TrackNotFound { track_id: u64 },
    #[error("指标字段 {field} 包含非有限数值")]
    NonFiniteMetric { field: &'static str },
    #[error("当前没有可切换或应用的自适应混音预览方案")]
    NoActivePreview,
    #[error("未找到编号为 {suggestion_id} 的频谱动态建议")]
    SuggestionNotFound { suggestion_id: u8 },
    #[error("轨道 {track_id} 已锁定，无法应用自动混音修改")]
    TrackLocked { track_id: u64 },
    #[error("当前没有可回滚的历史混音快照")]
    NothingToRollback,
    #[error("未找到修订版本 {revision} 对应的回滚快照")]
    RollbackRevisionNotFound { revision: u64 },
    #[error("轨道 {track_id} 目标增益 {gain_db:.2} 分贝超出安全范围")]
    GainOutOfSafeRange { track_id: u64, gain_db: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveMixTrackState {
    pub track_id: TrackId,
    pub name_zh: String,
    pub role: AutoMixTrackRole,
    pub gain_db: f64,
    pub pan: f64,
    pub dynamic_eq_cut_db: f64,
    pub transient_trim_db: f64,
    pub measured_lufs: f64,
    pub true_peak_dbtp: f64,
    pub locked: bool,
}

impl AdaptiveMixTrackState {
    pub fn validate(&self) -> Result<(), AdaptiveMixBridgeError> {
        ensure_finite(self.gain_db, "gain_db")?;
        ensure_finite(self.pan, "pan")?;
        ensure_finite(self.dynamic_eq_cut_db, "dynamic_eq_cut_db")?;
        ensure_finite(self.transient_trim_db, "transient_trim_db")?;
        ensure_finite(self.measured_lufs, "measured_lufs")?;
        ensure_finite(self.true_peak_dbtp, "true_peak_dbtp")?;
        if !(ADAPTIVE_MIX_MIN_TRACK_GAIN_DB..=ADAPTIVE_MIX_MAX_TRACK_GAIN_DB)
            .contains(&self.gain_db)
        {
            return Err(AdaptiveMixBridgeError::GainOutOfSafeRange {
                track_id: self.track_id.get(),
                gain_db: self.gain_db,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveMixLoudnessMetrics {
    pub integrated_lufs: f64,
    pub short_term_lufs: f64,
    pub true_peak_dbtp: f64,
    pub loudness_range_lu: f64,
}

impl Default for AdaptiveMixLoudnessMetrics {
    fn default() -> Self {
        Self {
            integrated_lufs: ADAPTIVE_MIX_SILENCE_LUFS,
            short_term_lufs: ADAPTIVE_MIX_SILENCE_LUFS,
            true_peak_dbtp: ADAPTIVE_MIX_SILENCE_LUFS,
            loudness_range_lu: 0.0,
        }
    }
}

impl AdaptiveMixLoudnessMetrics {
    pub fn validate(&self) -> Result<(), AdaptiveMixBridgeError> {
        ensure_finite(self.integrated_lufs, "integrated_lufs")?;
        ensure_finite(self.short_term_lufs, "short_term_lufs")?;
        ensure_finite(self.true_peak_dbtp, "true_peak_dbtp")?;
        ensure_finite(self.loudness_range_lu, "loudness_range_lu")?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveMixDiagnosisPull {
    pub report: MaskingDiagnosisReport,
    pub severe_band_count: usize,
    pub moderate_band_count: usize,
    pub hotspot_count: usize,
    pub summary_zh: String,
    pub top_collisions: Vec<MaskingCollisionBand>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveMixTrackDelta {
    pub track_id: TrackId,
    pub track_name_zh: String,
    pub role_label_zh: String,
    pub before_gain_db: f64,
    pub after_gain_db: f64,
    pub gain_delta_db: f64,
    pub before_dynamic_eq_cut_db: f64,
    pub after_dynamic_eq_cut_db: f64,
    pub before_transient_trim_db: f64,
    pub after_transient_trim_db: f64,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveMixPreviewPlan {
    pub plan_id: u64,
    pub base_revision: u64,
    pub target_lufs: f64,
    pub max_true_peak_dbtp: f64,
    pub standard_label_zh: String,
    pub estimated_integrated_lufs: f64,
    pub estimated_true_peak_dbtp: f64,
    pub estimated_clarity_score: f64,
    pub active_slot: PreviewSlot,
    pub track_deltas: Vec<AdaptiveMixTrackDelta>,
    pub spectral_suggestions: Vec<SmartDynamicsSuggestion>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveMixRollbackSnapshot {
    pub revision: u64,
    pub action_label_zh: String,
    pub tracks: BTreeMap<TrackId, AdaptiveMixTrackState>,
    pub metrics: AdaptiveMixLoudnessMetrics,
    pub clarity_score: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveMixApplyOutcome {
    pub new_revision: u64,
    pub rollback_revision: u64,
    pub applied_track_count: usize,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveMixRollbackOutcome {
    pub restored_revision: u64,
    pub current_revision: u64,
    pub restored_track_count: usize,
    pub summary_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdaptiveMixTelemetrySnapshot {
    pub clarity_score: f32,
    pub severe_masking_count: u32,
    pub integrated_lufs: f32,
    pub true_peak_dbtp: f32,
    pub preview_active: bool,
    pub preview_slot_candidate: bool,
    pub stage_tag: u8,
    pub revision: u64,
}

impl Default for AdaptiveMixTelemetrySnapshot {
    fn default() -> Self {
        Self {
            clarity_score: 100.0,
            severe_masking_count: 0,
            integrated_lufs: ADAPTIVE_MIX_SILENCE_LUFS as f32,
            true_peak_dbtp: ADAPTIVE_MIX_SILENCE_LUFS as f32,
            preview_active: false,
            preview_slot_candidate: false,
            stage_tag: stage_to_tag(AutoMixStage::Idle),
            revision: 0,
        }
    }
}

pub struct AdaptiveMixLockFreeTelemetry {
    clarity_score_bits: AtomicU32,
    severe_masking_count: AtomicU32,
    integrated_lufs_bits: AtomicU32,
    true_peak_dbtp_bits: AtomicU32,
    preview_active: AtomicBool,
    preview_slot_candidate: AtomicBool,
    stage_tag: AtomicU8,
    revision: AtomicU64,
}

impl Default for AdaptiveMixLockFreeTelemetry {
    fn default() -> Self {
        Self::new()
    }
}

impl AdaptiveMixLockFreeTelemetry {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            clarity_score_bits: AtomicU32::new(100.0_f32.to_bits()),
            severe_masking_count: AtomicU32::new(0),
            integrated_lufs_bits: AtomicU32::new((ADAPTIVE_MIX_SILENCE_LUFS as f32).to_bits()),
            true_peak_dbtp_bits: AtomicU32::new((ADAPTIVE_MIX_SILENCE_LUFS as f32).to_bits()),
            preview_active: AtomicBool::new(false),
            preview_slot_candidate: AtomicBool::new(false),
            stage_tag: AtomicU8::new(0),
            revision: AtomicU64::new(0),
        }
    }

    pub fn publish(&self, snap: AdaptiveMixTelemetrySnapshot) {
        let clarity = if snap.clarity_score.is_finite() {
            snap.clarity_score.clamp(0.0, 100.0)
        } else {
            0.0
        };
        let lufs = if snap.integrated_lufs.is_finite() {
            snap.integrated_lufs
        } else {
            ADAPTIVE_MIX_SILENCE_LUFS as f32
        };
        let peak = if snap.true_peak_dbtp.is_finite() {
            snap.true_peak_dbtp
        } else {
            ADAPTIVE_MIX_SILENCE_LUFS as f32
        };
        self.clarity_score_bits
            .store(clarity.to_bits(), Ordering::Release);
        self.severe_masking_count
            .store(snap.severe_masking_count, Ordering::Release);
        self.integrated_lufs_bits
            .store(lufs.to_bits(), Ordering::Release);
        self.true_peak_dbtp_bits
            .store(peak.to_bits(), Ordering::Release);
        self.preview_active
            .store(snap.preview_active, Ordering::Release);
        self.preview_slot_candidate
            .store(snap.preview_slot_candidate, Ordering::Release);
        self.stage_tag.store(snap.stage_tag, Ordering::Release);
        self.revision.store(snap.revision, Ordering::Release);
    }

    #[must_use]
    pub fn snapshot(&self) -> AdaptiveMixTelemetrySnapshot {
        AdaptiveMixTelemetrySnapshot {
            clarity_score: f32::from_bits(self.clarity_score_bits.load(Ordering::Acquire)),
            severe_masking_count: self.severe_masking_count.load(Ordering::Acquire),
            integrated_lufs: f32::from_bits(self.integrated_lufs_bits.load(Ordering::Acquire)),
            true_peak_dbtp: f32::from_bits(self.true_peak_dbtp_bits.load(Ordering::Acquire)),
            preview_active: self.preview_active.load(Ordering::Acquire),
            preview_slot_candidate: self.preview_slot_candidate.load(Ordering::Acquire),
            stage_tag: self.stage_tag.load(Ordering::Acquire),
            revision: self.revision.load(Ordering::Acquire),
        }
    }
}

pub struct AdaptiveMixBridge {
    stage: AutoMixStage,
    target: AutoMixTarget,
    loudness_standard: LoudnessStandardId,
    planner_config: MaskingPlannerConfig,
    revision: u64,
    next_plan_id: u64,
    tracks: BTreeMap<TrackId, AdaptiveMixTrackState>,
    current_metrics: AdaptiveMixLoudnessMetrics,
    latest_diagnosis: Option<AdaptiveMixDiagnosisPull>,
    active_preview: Option<AdaptiveMixPreviewPlan>,
    rollback_stack: Vec<AdaptiveMixRollbackSnapshot>,
    telemetry: AdaptiveMixLockFreeTelemetry,
    status_summary_zh: String,
}

impl Default for AdaptiveMixBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl AdaptiveMixBridge {
    #[must_use]
    pub fn new() -> Self {
        Self::with_loudness_standard(LoudnessStandardId::Spotify)
    }

    #[must_use]
    pub fn with_loudness_standard(standard: LoudnessStandardId) -> Self {
        let profile = LoudnessStandardRegistry::profile(standard);
        let mut target = AutoMixTarget::default();
        target.target_integrated_lufs = profile
            .target_lufs
            .clamp(MIN_AUTOMIX_TARGET_LUFS, MAX_AUTOMIX_TARGET_LUFS);
        target.max_true_peak_dbtp = profile.max_true_peak_dbtp.clamp(
            MIN_AUTOMIX_MAX_TRUE_PEAK_DBTP,
            MAX_AUTOMIX_MAX_TRUE_PEAK_DBTP,
        );

        let bridge = Self {
            stage: AutoMixStage::Idle,
            target,
            loudness_standard: standard,
            planner_config: MaskingPlannerConfig::default(),
            revision: 0,
            next_plan_id: 1,
            tracks: BTreeMap::new(),
            current_metrics: AdaptiveMixLoudnessMetrics::default(),
            latest_diagnosis: None,
            active_preview: None,
            rollback_stack: Vec::new(),
            telemetry: AdaptiveMixLockFreeTelemetry::new(),
            status_summary_zh: format!(
                "自适应混音助手已就绪 · 目标标准：{}（{:.1} 响度单位 / 真峰值上限 {:.1} 分贝）",
                profile.display_name_zh, profile.target_lufs, profile.max_true_peak_dbtp
            ),
        };
        bridge.sync_telemetry();
        bridge
    }

    #[must_use]
    pub fn stage(&self) -> AutoMixStage {
        self.stage
    }

    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    #[must_use]
    pub fn status_summary_zh(&self) -> &str {
        &self.status_summary_zh
    }

    #[must_use]
    pub fn target(&self) -> &AutoMixTarget {
        &self.target
    }

    #[must_use]
    pub fn loudness_standard(&self) -> LoudnessStandardId {
        self.loudness_standard
    }

    #[must_use]
    pub fn current_metrics(&self) -> AdaptiveMixLoudnessMetrics {
        self.current_metrics
    }

    #[must_use]
    pub fn latest_diagnosis(&self) -> Option<&AdaptiveMixDiagnosisPull> {
        self.latest_diagnosis.as_ref()
    }

    #[must_use]
    pub fn active_preview(&self) -> Option<&AdaptiveMixPreviewPlan> {
        self.active_preview.as_ref()
    }

    #[must_use]
    pub fn rollback_depth(&self) -> usize {
        self.rollback_stack.len()
    }

    #[must_use]
    pub fn telemetry(&self) -> &AdaptiveMixLockFreeTelemetry {
        &self.telemetry
    }

    #[must_use]
    pub fn track_state(&self, track_id: TrackId) -> Option<&AdaptiveMixTrackState> {
        self.tracks.get(&track_id)
    }

    #[must_use]
    pub fn all_tracks(&self) -> Vec<&AdaptiveMixTrackState> {
        self.tracks.values().collect()
    }

    pub fn set_loudness_standard(&mut self, standard: LoudnessStandardId) {
        let profile = LoudnessStandardRegistry::profile(standard);
        self.loudness_standard = standard;
        self.target.target_integrated_lufs = profile
            .target_lufs
            .clamp(MIN_AUTOMIX_TARGET_LUFS, MAX_AUTOMIX_TARGET_LUFS);
        self.target.max_true_peak_dbtp = profile.max_true_peak_dbtp.clamp(
            MIN_AUTOMIX_MAX_TRUE_PEAK_DBTP,
            MAX_AUTOMIX_MAX_TRUE_PEAK_DBTP,
        );
        self.status_summary_zh = format!(
            "已切换目标响度标准：{}（目标 {:.1} 响度单位，真峰值上限 {:.1} 分贝）",
            profile.display_name_zh,
            self.target.target_integrated_lufs,
            self.target.max_true_peak_dbtp
        );
        self.sync_telemetry();
    }

    pub fn set_custom_target(
        &mut self,
        target_lufs: f64,
        max_true_peak_dbtp: f64,
    ) -> Result<(), AdaptiveMixBridgeError> {
        let mut candidate = self.target.clone();
        candidate.target_integrated_lufs = target_lufs;
        candidate.max_true_peak_dbtp = max_true_peak_dbtp;
        candidate
            .validate()
            .map_err(|_| AdaptiveMixBridgeError::InvalidTargetConfig {
                detail: format!(
                    "目标响度需位于 {:.1} 至 {:.1} 之间，真峰值上限需位于 {:.1} 至 {:.1} 之间",
                    MIN_AUTOMIX_TARGET_LUFS,
                    MAX_AUTOMIX_TARGET_LUFS,
                    MIN_AUTOMIX_MAX_TRUE_PEAK_DBTP,
                    MAX_AUTOMIX_MAX_TRUE_PEAK_DBTP
                ),
            })?;
        self.target = candidate;
        self.status_summary_zh = format!(
            "已更新自定义混音目标：集成响度 {:.1} 响度单位，真峰值上限 {:.1} 分贝",
            self.target.target_integrated_lufs, self.target.max_true_peak_dbtp
        );
        self.sync_telemetry();
        Ok(())
    }

    pub fn upsert_track(
        &mut self,
        track: AdaptiveMixTrackState,
    ) -> Result<(), AdaptiveMixBridgeError> {
        track.validate()?;
        self.target.track_roles.insert(track.track_id, track.role);
        self.tracks.insert(track.track_id, track);
        Ok(())
    }

    pub fn update_loudness_metrics(
        &mut self,
        metrics: AdaptiveMixLoudnessMetrics,
    ) -> Result<(), AdaptiveMixBridgeError> {
        metrics.validate()?;
        self.current_metrics = metrics;
        self.sync_telemetry();
        Ok(())
    }

    pub fn pull_masking_diagnosis(
        &mut self,
        main_profile: &SpectrumBandProfile,
        sidechain_profile: Option<&SpectrumBandProfile>,
    ) -> Result<AdaptiveMixDiagnosisPull, AdaptiveMixBridgeError> {
        self.stage = AutoMixStage::AnalyzingStems;
        let report =
            analyze_masking_and_plan(main_profile, sidechain_profile, &self.planner_config)
                .map_err(|err| {
                    self.stage = AutoMixStage::Failed;
                    self.sync_telemetry();
                    AdaptiveMixBridgeError::MaskingDiagnosisFailed {
                        detail: format_masking_error_zh(&err),
                    }
                })?;

        let severe_band_count = report
            .collision_bands
            .iter()
            .filter(|band| band.severity == MaskingSeverity::Severe)
            .count();
        let moderate_band_count = report
            .collision_bands
            .iter()
            .filter(|band| band.severity == MaskingSeverity::Moderate)
            .count();
        let hotspot_count = report.hotspots.len();

        let mut ranked_bands: Vec<MaskingCollisionBand> = report
            .collision_bands
            .iter()
            .copied()
            .filter(|band| band.severity != MaskingSeverity::Clear)
            .collect();
        ranked_bands.sort_by(|left, right| {
            right
                .severity_norm
                .total_cmp(&left.severity_norm)
                .then_with(|| left.band_index.cmp(&right.band_index))
        });
        ranked_bands.truncate(ADAPTIVE_MIX_MAX_TOP_COLLISIONS);

        let summary_zh = format_report_summary_zh(&report);
        let pull = AdaptiveMixDiagnosisPull {
            report,
            severe_band_count,
            moderate_band_count,
            hotspot_count,
            summary_zh: summary_zh.clone(),
            top_collisions: ranked_bands,
        };

        self.latest_diagnosis = Some(pull.clone());
        self.stage = AutoMixStage::ReadyForReview;
        self.status_summary_zh = summary_zh;
        self.sync_telemetry();
        Ok(pull)
    }

    pub fn build_balance_preview(
        &mut self,
    ) -> Result<AdaptiveMixPreviewPlan, AdaptiveMixBridgeError> {
        if self.tracks.is_empty() {
            return Err(AdaptiveMixBridgeError::EmptyTrackState);
        }
        self.target
            .validate()
            .map_err(|_| AdaptiveMixBridgeError::InvalidTargetConfig {
                detail: "当前目标响度配置未通过校验".to_string(),
            })?;

        self.stage = AutoMixStage::Optimizing;

        let global_lufs_gap =
            if self.current_metrics.integrated_lufs > ADAPTIVE_MIX_SILENCE_LUFS + 1.0 {
                (self.target.target_integrated_lufs - self.current_metrics.integrated_lufs)
                    .clamp(-12.0, 12.0)
            } else {
                0.0
            };

        let headroom_limit_db =
            if self.current_metrics.true_peak_dbtp > ADAPTIVE_MIX_SILENCE_LUFS + 1.0 {
                (self.target.max_true_peak_dbtp - self.current_metrics.true_peak_dbtp)
                    .clamp(-12.0, 12.0)
            } else {
                12.0
            };

        let spectral_suggestions = self
            .latest_diagnosis
            .as_ref()
            .map(|diag| diag.report.suggestions.clone())
            .unwrap_or_default();

        let total_dynamic_suggestion_db = spectral_suggestions
            .iter()
            .filter(|item| {
                matches!(
                    item.kind,
                    PlannerSuggestionKind::DynamicEqDuck
                        | PlannerSuggestionKind::ResonanceWeightBoost
                )
            })
            .map(|item| item.recommended_dynamic_db.abs())
            .fold(0.0_f64, f64::max)
            .clamp(0.0, ADAPTIVE_MIX_MAX_DYNAMIC_CUT_DB);

        let total_transient_suggestion_db = spectral_suggestions
            .iter()
            .filter(|item| item.kind == PlannerSuggestionKind::TransientYield)
            .map(|item| item.recommended_transient_db.abs())
            .fold(0.0_f64, f64::max)
            .clamp(0.0, ADAPTIVE_MIX_MAX_DYNAMIC_CUT_DB);

        let mut deltas = Vec::with_capacity(self.tracks.len());
        let mut weighted_gain_shift_acc = 0.0_f64;
        let mut adjustable_track_count = 0usize;

        for track in self.tracks.values() {
            if track.locked {
                deltas.push(AdaptiveMixTrackDelta {
                    track_id: track.track_id,
                    track_name_zh: track.name_zh.clone(),
                    role_label_zh: role_label_zh(track.role).to_string(),
                    before_gain_db: track.gain_db,
                    after_gain_db: track.gain_db,
                    gain_delta_db: 0.0,
                    before_dynamic_eq_cut_db: track.dynamic_eq_cut_db,
                    after_dynamic_eq_cut_db: track.dynamic_eq_cut_db,
                    before_transient_trim_db: track.transient_trim_db,
                    after_transient_trim_db: track.transient_trim_db,
                    reason_zh: "轨道已锁定，保持原始电平与动态参数".to_string(),
                });
                continue;
            }

            let role_bias_db = role_balance_bias_db(track.role);
            let raw_delta = (global_lufs_gap + role_bias_db).min(headroom_limit_db);
            let after_gain = (track.gain_db + raw_delta).clamp(
                ADAPTIVE_MIX_MIN_TRACK_GAIN_DB,
                ADAPTIVE_MIX_MAX_TRACK_GAIN_DB,
            );
            let applied_delta = after_gain - track.gain_db;

            let dynamic_weight = role_masking_yield_weight(track.role);
            let after_dynamic_cut = (track.dynamic_eq_cut_db
                - total_dynamic_suggestion_db * dynamic_weight)
                .clamp(-ADAPTIVE_MIX_MAX_DYNAMIC_CUT_DB, 0.0);
            let after_transient_trim = (track.transient_trim_db
                - total_transient_suggestion_db * dynamic_weight)
                .clamp(-ADAPTIVE_MIX_MAX_DYNAMIC_CUT_DB, 0.0);

            let reason_zh = format!(
                "按{}角色权重校准响度差（{:+.1} 分贝），并结合频谱掩蔽建议微调动态避让（{:.1} 分贝）",
                role_label_zh(track.role),
                applied_delta,
                after_dynamic_cut
            );

            weighted_gain_shift_acc += applied_delta;
            adjustable_track_count += 1;

            deltas.push(AdaptiveMixTrackDelta {
                track_id: track.track_id,
                track_name_zh: track.name_zh.clone(),
                role_label_zh: role_label_zh(track.role).to_string(),
                before_gain_db: track.gain_db,
                after_gain_db: after_gain,
                gain_delta_db: applied_delta,
                before_dynamic_eq_cut_db: track.dynamic_eq_cut_db,
                after_dynamic_eq_cut_db: after_dynamic_cut,
                before_transient_trim_db: track.transient_trim_db,
                after_transient_trim_db: after_transient_trim,
                reason_zh,
            });
        }

        let avg_shift_db = if adjustable_track_count > 0 {
            weighted_gain_shift_acc / adjustable_track_count as f64
        } else {
            0.0
        };

        let estimated_integrated_lufs = (self.current_metrics.integrated_lufs + avg_shift_db)
            .clamp(ADAPTIVE_MIX_SILENCE_LUFS, 0.0);
        let estimated_true_peak_dbtp = (self.current_metrics.true_peak_dbtp + avg_shift_db)
            .min(self.target.max_true_peak_dbtp)
            .clamp(ADAPTIVE_MIX_SILENCE_LUFS, 0.0);

        let base_clarity = self
            .latest_diagnosis
            .as_ref()
            .map(|diag| diag.report.overall_clarity_score)
            .unwrap_or(85.0);
        let clarity_gain = (total_dynamic_suggestion_db * 1.4
            + total_transient_suggestion_db * 0.8)
            .clamp(0.0, 22.0);
        let estimated_clarity_score = (base_clarity + clarity_gain).clamp(0.0, 100.0);

        let profile = LoudnessStandardRegistry::profile(self.loudness_standard);
        let plan_id = self.next_plan_id;
        self.next_plan_id = self.next_plan_id.saturating_add(1);

        let summary_zh = format!(
            "已生成平衡预览方案 #{} · 预计集成响度 {:.1} 响度单位 · 预计真峰值 {:.1} 分贝 · 预计清晰度 {:.0} 分（共 {} 条轨道建议）",
            plan_id,
            estimated_integrated_lufs,
            estimated_true_peak_dbtp,
            estimated_clarity_score,
            adjustable_track_count
        );

        let plan = AdaptiveMixPreviewPlan {
            plan_id,
            base_revision: self.revision,
            target_lufs: self.target.target_integrated_lufs,
            max_true_peak_dbtp: self.target.max_true_peak_dbtp,
            standard_label_zh: profile.display_name_zh,
            estimated_integrated_lufs,
            estimated_true_peak_dbtp,
            estimated_clarity_score,
            active_slot: PreviewSlot::CandidateB,
            track_deltas: deltas,
            spectral_suggestions,
            summary_zh: summary_zh.clone(),
        };

        self.active_preview = Some(plan.clone());
        self.stage = AutoMixStage::ReadyForReview;
        self.status_summary_zh = summary_zh;
        self.sync_telemetry();
        Ok(plan)
    }

    pub fn switch_preview_slot(
        &mut self,
        slot: PreviewSlot,
    ) -> Result<PreviewSlot, AdaptiveMixBridgeError> {
        let Some(preview) = self.active_preview.as_mut() else {
            return Err(AdaptiveMixBridgeError::NoActivePreview);
        };
        preview.active_slot = slot;
        self.stage = match slot {
            PreviewSlot::BaselineA => AutoMixStage::ReadyForReview,
            PreviewSlot::CandidateB => AutoMixStage::PreviewingCandidate,
        };
        self.status_summary_zh = match slot {
            PreviewSlot::BaselineA => "已切换至原始基线试听（对比槽位 A）".to_string(),
            PreviewSlot::CandidateB => "已切换至自适应建议试听（对比槽位 B）".to_string(),
        };
        self.sync_telemetry();
        Ok(slot)
    }

    #[must_use]
    pub fn effective_audition_tracks(&self) -> Vec<AdaptiveMixTrackState> {
        let mut tracks: BTreeMap<TrackId, AdaptiveMixTrackState> = self.tracks.clone();
        if let Some(preview) = &self.active_preview
            && preview.active_slot == PreviewSlot::CandidateB
        {
            for delta in &preview.track_deltas {
                if let Some(track) = tracks.get_mut(&delta.track_id) {
                    track.gain_db = delta.after_gain_db;
                    track.dynamic_eq_cut_db = delta.after_dynamic_eq_cut_db;
                    track.transient_trim_db = delta.after_transient_trim_db;
                }
            }
        }
        tracks.into_values().collect()
    }

    pub fn apply_preview(&mut self) -> Result<AdaptiveMixApplyOutcome, AdaptiveMixBridgeError> {
        let Some(preview) = self.active_preview.clone() else {
            return Err(AdaptiveMixBridgeError::NoActivePreview);
        };

        let mut staged_tracks = self.tracks.clone();
        let mut applied_track_count = 0usize;

        for delta in &preview.track_deltas {
            let Some(track) = staged_tracks.get_mut(&delta.track_id) else {
                return Err(AdaptiveMixBridgeError::TrackNotFound {
                    track_id: delta.track_id.get(),
                });
            };
            if track.locked {
                continue;
            }
            track.gain_db = delta.after_gain_db;
            track.dynamic_eq_cut_db = delta.after_dynamic_eq_cut_db;
            track.transient_trim_db = delta.after_transient_trim_db;
            track.validate()?;
            applied_track_count += 1;
        }

        let staged_metrics = AdaptiveMixLoudnessMetrics {
            integrated_lufs: preview.estimated_integrated_lufs,
            short_term_lufs: preview.estimated_integrated_lufs,
            true_peak_dbtp: preview.estimated_true_peak_dbtp,
            loudness_range_lu: self.current_metrics.loudness_range_lu,
        };
        staged_metrics.validate()?;

        let rollback_revision = self.revision;
        let baseline_clarity = self
            .latest_diagnosis
            .as_ref()
            .map(|diag| diag.report.overall_clarity_score)
            .unwrap_or(100.0);

        self.push_rollback_snapshot(AdaptiveMixRollbackSnapshot {
            revision: rollback_revision,
            action_label_zh: format!("一键应用平衡方案 #{}", preview.plan_id),
            tracks: self.tracks.clone(),
            metrics: self.current_metrics,
            clarity_score: baseline_clarity,
        });

        self.tracks = staged_tracks;
        self.current_metrics = staged_metrics;
        if let Some(diag) = self.latest_diagnosis.as_mut() {
            diag.report.overall_clarity_score = preview.estimated_clarity_score;
        }
        self.revision = self.revision.saturating_add(1);
        self.active_preview = None;
        self.stage = AutoMixStage::Applied;

        let summary_zh = format!(
            "已一键应用自适应混音方案 #{}，更新 {} 条轨道（修订版本 {}，支持随时原子回滚）",
            preview.plan_id, applied_track_count, self.revision
        );
        self.status_summary_zh = summary_zh.clone();
        self.sync_telemetry();

        Ok(AdaptiveMixApplyOutcome {
            new_revision: self.revision,
            rollback_revision,
            applied_track_count,
            summary_zh,
        })
    }

    pub fn apply_suggestion_by_id(
        &mut self,
        suggestion_id: u8,
        target_track_id: TrackId,
    ) -> Result<AdaptiveMixApplyOutcome, AdaptiveMixBridgeError> {
        let suggestion = self
            .latest_diagnosis
            .as_ref()
            .and_then(|diag| {
                diag.report
                    .suggestions
                    .iter()
                    .find(|item| item.suggestion_id == suggestion_id)
                    .cloned()
            })
            .ok_or(AdaptiveMixBridgeError::SuggestionNotFound { suggestion_id })?;

        let mut staged_tracks = self.tracks.clone();
        let Some(track) = staged_tracks.get_mut(&target_track_id) else {
            return Err(AdaptiveMixBridgeError::TrackNotFound {
                track_id: target_track_id.get(),
            });
        };
        if track.locked {
            return Err(AdaptiveMixBridgeError::TrackLocked {
                track_id: target_track_id.get(),
            });
        }

        match suggestion.kind {
            PlannerSuggestionKind::DynamicEqDuck | PlannerSuggestionKind::ResonanceWeightBoost => {
                track.dynamic_eq_cut_db = (track.dynamic_eq_cut_db
                    + suggestion.recommended_dynamic_db)
                    .clamp(-ADAPTIVE_MIX_MAX_DYNAMIC_CUT_DB, 0.0);
            }
            PlannerSuggestionKind::TransientYield => {
                track.transient_trim_db = (track.transient_trim_db
                    + suggestion.recommended_transient_db)
                    .clamp(-ADAPTIVE_MIX_MAX_DYNAMIC_CUT_DB, 0.0);
            }
        }
        track.validate()?;

        let rollback_revision = self.revision;
        let baseline_clarity = self
            .latest_diagnosis
            .as_ref()
            .map(|diag| diag.report.overall_clarity_score)
            .unwrap_or(100.0);

        self.push_rollback_snapshot(AdaptiveMixRollbackSnapshot {
            revision: rollback_revision,
            action_label_zh: format!("定向应用建议 #{}：{}", suggestion_id, suggestion.title_zh),
            tracks: self.tracks.clone(),
            metrics: self.current_metrics,
            clarity_score: baseline_clarity,
        });

        self.tracks = staged_tracks;
        self.revision = self.revision.saturating_add(1);
        self.stage = AutoMixStage::Applied;

        let summary_zh = format!(
            "已将建议 #{}（{}）应用至轨道 {}（修订版本 {}）",
            suggestion_id,
            suggestion.title_zh,
            target_track_id.get(),
            self.revision
        );
        self.status_summary_zh = summary_zh.clone();
        self.sync_telemetry();

        Ok(AdaptiveMixApplyOutcome {
            new_revision: self.revision,
            rollback_revision,
            applied_track_count: 1,
            summary_zh,
        })
    }

    pub fn rollback_last(&mut self) -> Result<AdaptiveMixRollbackOutcome, AdaptiveMixBridgeError> {
        let Some(snapshot) = self.rollback_stack.pop() else {
            return Err(AdaptiveMixBridgeError::NothingToRollback);
        };
        Ok(self.restore_snapshot(snapshot))
    }

    pub fn rollback_to_revision(
        &mut self,
        target_revision: u64,
    ) -> Result<AdaptiveMixRollbackOutcome, AdaptiveMixBridgeError> {
        let Some(index) = self
            .rollback_stack
            .iter()
            .rposition(|snap| snap.revision == target_revision)
        else {
            return Err(AdaptiveMixBridgeError::RollbackRevisionNotFound {
                revision: target_revision,
            });
        };
        let snapshot = self.rollback_stack.remove(index);
        self.rollback_stack.truncate(index);
        Ok(self.restore_snapshot(snapshot))
    }

    fn restore_snapshot(
        &mut self,
        snapshot: AdaptiveMixRollbackSnapshot,
    ) -> AdaptiveMixRollbackOutcome {
        let restored_track_count = snapshot.tracks.len();
        self.tracks = snapshot.tracks;
        self.current_metrics = snapshot.metrics;
        if let Some(diag) = self.latest_diagnosis.as_mut() {
            diag.report.overall_clarity_score = snapshot.clarity_score;
        }
        self.active_preview = None;
        self.revision = self.revision.saturating_add(1);
        self.stage = AutoMixStage::RolledBack;

        let summary_zh = format!(
            "已原子回滚至修订版本 {}（原操作：{}），恢复 {} 条轨道状态",
            snapshot.revision, snapshot.action_label_zh, restored_track_count
        );
        self.status_summary_zh = summary_zh.clone();
        self.sync_telemetry();

        AdaptiveMixRollbackOutcome {
            restored_revision: snapshot.revision,
            current_revision: self.revision,
            restored_track_count,
            summary_zh,
        }
    }

    fn push_rollback_snapshot(&mut self, snapshot: AdaptiveMixRollbackSnapshot) {
        if self.rollback_stack.len() >= ADAPTIVE_MIX_MAX_ROLLBACK_DEPTH {
            self.rollback_stack.remove(0);
        }
        self.rollback_stack.push(snapshot);
    }

    fn sync_telemetry(&self) {
        let clarity_score = self
            .latest_diagnosis
            .as_ref()
            .map(|diag| diag.report.overall_clarity_score as f32)
            .unwrap_or(100.0);
        let severe_masking_count = self
            .latest_diagnosis
            .as_ref()
            .map(|diag| diag.severe_band_count as u32)
            .unwrap_or(0);
        let (preview_active, preview_slot_candidate) = match &self.active_preview {
            Some(preview) => (true, preview.active_slot == PreviewSlot::CandidateB),
            None => (false, false),
        };
        self.telemetry.publish(AdaptiveMixTelemetrySnapshot {
            clarity_score,
            severe_masking_count,
            integrated_lufs: self.current_metrics.integrated_lufs as f32,
            true_peak_dbtp: self.current_metrics.true_peak_dbtp as f32,
            preview_active,
            preview_slot_candidate,
            stage_tag: stage_to_tag(self.stage),
            revision: self.revision,
        });
    }
}

fn ensure_finite(value: f64, field: &'static str) -> Result<(), AdaptiveMixBridgeError> {
    if !value.is_finite() {
        return Err(AdaptiveMixBridgeError::NonFiniteMetric { field });
    }
    Ok(())
}

fn format_masking_error_zh(err: &MaskingPlannerError) -> String {
    match err {
        MaskingPlannerError::EmptyProfileFrames { track } => {
            format!("频谱轮廓（{track}）有效帧数为零")
        }
        MaskingPlannerError::NonFiniteProfileValue {
            track,
            field,
            band_index,
        } => {
            format!("频谱轮廓（{track}）字段 {field} 在第 {band_index} 频段存在非有限数值")
        }
        MaskingPlannerError::InvalidConfigValue { field } => {
            format!("掩蔽诊断配置字段 {field} 超出合法区间")
        }
    }
}

const fn stage_to_tag(stage: AutoMixStage) -> u8 {
    match stage {
        AutoMixStage::Idle => 0,
        AutoMixStage::AnalyzingStems => 1,
        AutoMixStage::Optimizing => 2,
        AutoMixStage::ReadyForReview => 3,
        AutoMixStage::PreviewingCandidate => 4,
        AutoMixStage::Applied => 5,
        AutoMixStage::RolledBack => 6,
        AutoMixStage::Failed => 7,
    }
}

const fn role_label_zh(role: AutoMixTrackRole) -> &'static str {
    match role {
        AutoMixTrackRole::Lead => "主奏",
        AutoMixTrackRole::Vocal => "人声",
        AutoMixTrackRole::Drums => "鼓组",
        AutoMixTrackRole::Bass => "低音",
        AutoMixTrackRole::Harmony => "和声",
        AutoMixTrackRole::Pad => "铺底",
        AutoMixTrackRole::Fx => "音效",
        AutoMixTrackRole::Other => "通用轨道",
    }
}

const fn role_balance_bias_db(role: AutoMixTrackRole) -> f64 {
    match role {
        AutoMixTrackRole::Vocal => 1.0,
        AutoMixTrackRole::Lead => 0.5,
        AutoMixTrackRole::Drums => 0.0,
        AutoMixTrackRole::Bass => -0.5,
        AutoMixTrackRole::Harmony => -1.0,
        AutoMixTrackRole::Pad => -1.8,
        AutoMixTrackRole::Fx => -2.0,
        AutoMixTrackRole::Other => 0.0,
    }
}

const fn role_masking_yield_weight(role: AutoMixTrackRole) -> f64 {
    match role {
        AutoMixTrackRole::Vocal => 0.15,
        AutoMixTrackRole::Lead => 0.25,
        AutoMixTrackRole::Drums => 0.45,
        AutoMixTrackRole::Bass => 0.65,
        AutoMixTrackRole::Harmony => 0.80,
        AutoMixTrackRole::Pad => 1.0,
        AutoMixTrackRole::Fx => 0.90,
        AutoMixTrackRole::Other => 0.60,
    }
}

#[must_use]
pub const fn default_target_lufs_and_peak() -> (f64, f64) {
    (
        DEFAULT_AUTOMIX_TARGET_LUFS,
        DEFAULT_AUTOMIX_MAX_TRUE_PEAK_DBTP,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use unbound_daw_core::spectral_masking_planner::MASKING_BAND_COUNT;

    fn sample_profile(base_db: f64, peak_band: usize, peak_boost_db: f64) -> SpectrumBandProfile {
        let mut band_energy_db = [base_db; MASKING_BAND_COUNT];
        let mut band_peak_db = [base_db + 3.0; MASKING_BAND_COUNT];
        let mut band_crest_db = [6.0; MASKING_BAND_COUNT];
        band_energy_db[peak_band] = base_db + peak_boost_db;
        band_peak_db[peak_band] = base_db + peak_boost_db + 6.0;
        band_crest_db[peak_band] = 13.0;
        SpectrumBandProfile {
            band_energy_db,
            band_peak_db,
            band_crest_db,
            valid_frames: 64,
        }
    }

    fn make_track(
        id: u64,
        name_zh: &str,
        role: AutoMixTrackRole,
        gain_db: f64,
        locked: bool,
    ) -> AdaptiveMixTrackState {
        AdaptiveMixTrackState {
            track_id: TrackId::new(id),
            name_zh: name_zh.to_string(),
            role,
            gain_db,
            pan: 0.0,
            dynamic_eq_cut_db: 0.0,
            transient_trim_db: 0.0,
            measured_lufs: -18.5,
            true_peak_dbtp: -4.0,
            locked,
        }
    }

    fn seed_bridge() -> AdaptiveMixBridge {
        let mut bridge = AdaptiveMixBridge::new();
        assert!(
            bridge
                .upsert_track(make_track(
                    1,
                    "主唱人声",
                    AutoMixTrackRole::Vocal,
                    -2.0,
                    false
                ))
                .is_ok()
        );
        assert!(
            bridge
                .upsert_track(make_track(
                    2,
                    "铺底合成器",
                    AutoMixTrackRole::Pad,
                    -1.0,
                    false
                ))
                .is_ok()
        );
        assert!(
            bridge
                .upsert_track(make_track(
                    3,
                    "锁定底鼓",
                    AutoMixTrackRole::Drums,
                    0.0,
                    true
                ))
                .is_ok()
        );
        assert!(
            bridge
                .update_loudness_metrics(AdaptiveMixLoudnessMetrics {
                    integrated_lufs: -18.0,
                    short_term_lufs: -17.2,
                    true_peak_dbtp: -4.5,
                    loudness_range_lu: 7.5,
                })
                .is_ok()
        );
        bridge
    }

    #[test]
    fn pull_masking_diagnosis_detects_collisions_and_publishes_telemetry() {
        let mut bridge = seed_bridge();
        let main = sample_profile(-28.0, 12, 18.0);
        let sidechain = sample_profile(-30.0, 12, 19.0);

        let result = bridge.pull_masking_diagnosis(&main, Some(&sidechain));
        assert!(result.is_ok());
        if let Ok(pull) = result {
            assert!(pull.report.overall_clarity_score < 100.0);
            assert!(!pull.top_collisions.is_empty());
            assert!(!pull.report.suggestions.is_empty());
            assert!(pull.summary_zh.contains("当前频谱清晰度评分"));

            let tel = bridge.telemetry().snapshot();
            assert!((tel.clarity_score - pull.report.overall_clarity_score as f32).abs() < 1e-3);
            assert_eq!(tel.stage_tag, stage_to_tag(AutoMixStage::ReadyForReview));
        }
    }

    #[test]
    fn pull_masking_diagnosis_rejects_empty_and_non_finite_profiles() {
        let mut bridge = seed_bridge();
        let mut empty = sample_profile(-24.0, 8, 10.0);
        empty.valid_frames = 0;
        let err_empty = bridge.pull_masking_diagnosis(&empty, None);
        assert!(matches!(
            err_empty,
            Err(AdaptiveMixBridgeError::MaskingDiagnosisFailed { .. })
        ));
        assert_eq!(bridge.stage(), AutoMixStage::Failed);

        let mut nan_profile = sample_profile(-24.0, 8, 10.0);
        nan_profile.band_energy_db[3] = f64::NAN;
        let err_nan = bridge.pull_masking_diagnosis(&nan_profile, None);
        assert!(matches!(
            err_nan,
            Err(AdaptiveMixBridgeError::MaskingDiagnosisFailed { .. })
        ));
    }

    #[test]
    fn loudness_standard_preset_and_custom_target_validation() {
        let mut bridge = AdaptiveMixBridge::with_loudness_standard(LoudnessStandardId::EbuR128);
        assert!((bridge.target().target_integrated_lufs - (-23.0)).abs() < 1e-6);
        assert!(bridge.status_summary_zh().contains("广电"));

        bridge.set_loudness_standard(LoudnessStandardId::AppleMusic);
        assert_eq!(bridge.loudness_standard(), LoudnessStandardId::AppleMusic);
        assert!((bridge.target().target_integrated_lufs - (-16.0)).abs() < 1e-6);

        assert!(bridge.set_custom_target(-13.5, -1.2).is_ok());
        assert!((bridge.target().target_integrated_lufs - (-13.5)).abs() < 1e-6);

        let invalid = bridge.set_custom_target(-80.0, 2.0);
        assert!(matches!(
            invalid,
            Err(AdaptiveMixBridgeError::InvalidTargetConfig { .. })
        ));
    }

    #[test]
    fn build_balance_preview_respects_locked_tracks_and_true_peak_headroom() {
        let mut bridge = seed_bridge();
        let main = sample_profile(-26.0, 14, 16.0);
        let sidechain = sample_profile(-28.0, 14, 17.0);
        assert!(
            bridge
                .pull_masking_diagnosis(&main, Some(&sidechain))
                .is_ok()
        );

        let preview_res = bridge.build_balance_preview();
        assert!(preview_res.is_ok());
        if let Ok(plan) = preview_res {
            assert_eq!(plan.track_deltas.len(), 3);
            assert!(plan.estimated_true_peak_dbtp <= bridge.target().max_true_peak_dbtp + 1e-6);
            assert!(plan.summary_zh.contains("已生成平衡预览方案"));

            let locked_delta = plan
                .track_deltas
                .iter()
                .find(|item| item.track_id == TrackId::new(3));
            assert!(locked_delta.is_some());
            if let Some(delta) = locked_delta {
                assert!((delta.gain_delta_db).abs() < 1e-9);
                assert!(delta.reason_zh.contains("已锁定"));
            }

            let pad_delta = plan
                .track_deltas
                .iter()
                .find(|item| item.track_id == TrackId::new(2));
            assert!(pad_delta.is_some());
            if let Some(delta) = pad_delta {
                assert!(delta.after_dynamic_eq_cut_db < 0.0);
            }
        }
    }

    #[test]
    fn preview_ab_slot_switching_is_non_destructive() {
        let mut bridge = seed_bridge();
        let baseline_vocal_gain = bridge
            .track_state(TrackId::new(1))
            .map(|t| t.gain_db)
            .unwrap_or_default();

        assert!(bridge.build_balance_preview().is_ok());
        assert_eq!(
            bridge.switch_preview_slot(PreviewSlot::CandidateB),
            Ok(PreviewSlot::CandidateB)
        );
        assert_eq!(bridge.stage(), AutoMixStage::PreviewingCandidate);
        assert!(bridge.telemetry().snapshot().preview_slot_candidate);

        let audition_b = bridge.effective_audition_tracks();
        let audition_vocal_b = audition_b
            .iter()
            .find(|t| t.track_id == TrackId::new(1))
            .map(|t| t.gain_db)
            .unwrap_or_default();
        assert!((audition_vocal_b - baseline_vocal_gain).abs() > 0.1);

        let real_vocal_gain = bridge
            .track_state(TrackId::new(1))
            .map(|t| t.gain_db)
            .unwrap_or_default();
        assert!((real_vocal_gain - baseline_vocal_gain).abs() < 1e-9);

        assert_eq!(
            bridge.switch_preview_slot(PreviewSlot::BaselineA),
            Ok(PreviewSlot::BaselineA)
        );
        let audition_a = bridge.effective_audition_tracks();
        let audition_vocal_a = audition_a
            .iter()
            .find(|t| t.track_id == TrackId::new(1))
            .map(|t| t.gain_db)
            .unwrap_or_default();
        assert!((audition_vocal_a - baseline_vocal_gain).abs() < 1e-9);
    }

    #[test]
    fn one_click_apply_and_atomic_rollback_restore_exact_baseline() {
        let mut bridge = seed_bridge();
        let main = sample_profile(-25.0, 11, 17.0);
        let sidechain = sample_profile(-27.0, 11, 18.0);
        assert!(
            bridge
                .pull_masking_diagnosis(&main, Some(&sidechain))
                .is_ok()
        );

        let before_tracks: BTreeMap<TrackId, AdaptiveMixTrackState> = bridge
            .all_tracks()
            .into_iter()
            .map(|t| (t.track_id, t.clone()))
            .collect();
        let before_metrics = bridge.current_metrics();

        assert!(bridge.build_balance_preview().is_ok());
        let apply_res = bridge.apply_preview();
        assert!(apply_res.is_ok());
        if let Ok(outcome) = apply_res {
            assert_eq!(outcome.new_revision, 1);
            assert_eq!(outcome.rollback_revision, 0);
            assert_eq!(outcome.applied_track_count, 2);
            assert_eq!(bridge.stage(), AutoMixStage::Applied);
            assert_eq!(bridge.rollback_depth(), 1);
            assert!(bridge.active_preview().is_none());
        }

        let after_apply_vocal = bridge
            .track_state(TrackId::new(1))
            .map(|t| t.gain_db)
            .unwrap_or_default();
        let before_vocal = before_tracks
            .get(&TrackId::new(1))
            .map(|t| t.gain_db)
            .unwrap_or_default();
        assert!((after_apply_vocal - before_vocal).abs() > 0.1);

        let rollback_res = bridge.rollback_last();
        assert!(rollback_res.is_ok());
        if let Ok(rb) = rollback_res {
            assert_eq!(rb.restored_revision, 0);
            assert_eq!(rb.current_revision, 2);
            assert_eq!(rb.restored_track_count, 3);
            assert_eq!(bridge.stage(), AutoMixStage::RolledBack);
            assert_eq!(bridge.rollback_depth(), 0);
        }

        let restored_tracks: BTreeMap<TrackId, AdaptiveMixTrackState> = bridge
            .all_tracks()
            .into_iter()
            .map(|t| (t.track_id, t.clone()))
            .collect();
        assert_eq!(restored_tracks, before_tracks);
        assert_eq!(bridge.current_metrics(), before_metrics);
    }

    #[test]
    fn apply_single_spectral_suggestion_by_id_and_reject_locked_track() {
        let mut bridge = seed_bridge();
        let main = sample_profile(-26.0, 15, 18.0);
        let sidechain = sample_profile(-27.0, 15, 18.0);
        let pull_res = bridge.pull_masking_diagnosis(&main, Some(&sidechain));
        assert!(pull_res.is_ok());

        let first_id = bridge
            .latest_diagnosis()
            .and_then(|d| d.report.suggestions.first())
            .map(|s| s.suggestion_id)
            .unwrap_or(0);
        assert!(first_id > 0);

        let locked_err = bridge.apply_suggestion_by_id(first_id, TrackId::new(3));
        assert!(matches!(
            locked_err,
            Err(AdaptiveMixBridgeError::TrackLocked { track_id: 3 })
        ));
        assert_eq!(bridge.revision(), 0);

        let ok_apply = bridge.apply_suggestion_by_id(first_id, TrackId::new(2));
        assert!(ok_apply.is_ok());
        assert_eq!(bridge.revision(), 1);
        assert_eq!(bridge.rollback_depth(), 1);

        let pad = bridge.track_state(TrackId::new(2));
        assert!(pad.is_some());
        if let Some(track) = pad {
            assert!(track.dynamic_eq_cut_db < 0.0 || track.transient_trim_db < 0.0);
        }

        assert!(bridge.rollback_last().is_ok());
        let restored_pad = bridge.track_state(TrackId::new(2));
        assert!(restored_pad.is_some());
        if let Some(track) = restored_pad {
            assert!((track.dynamic_eq_cut_db).abs() < 1e-9);
            assert!((track.transient_trim_db).abs() < 1e-9);
        }
    }

    #[test]
    fn rollback_to_specific_revision_across_multiple_applies() {
        let mut bridge = seed_bridge();
        let initial_gain = bridge
            .track_state(TrackId::new(1))
            .map(|t| t.gain_db)
            .unwrap_or_default();

        assert!(bridge.build_balance_preview().is_ok());
        assert!(bridge.apply_preview().is_ok());
        let rev1_gain = bridge
            .track_state(TrackId::new(1))
            .map(|t| t.gain_db)
            .unwrap_or_default();

        assert!(bridge.set_custom_target(-11.0, -0.8).is_ok());
        assert!(bridge.build_balance_preview().is_ok());
        assert!(bridge.apply_preview().is_ok());
        assert_eq!(bridge.rollback_depth(), 2);

        let rb_to_1 = bridge.rollback_to_revision(1);
        assert!(rb_to_1.is_ok());
        let after_rb1 = bridge
            .track_state(TrackId::new(1))
            .map(|t| t.gain_db)
            .unwrap_or_default();
        assert!((after_rb1 - rev1_gain).abs() < 1e-9);
        assert_eq!(bridge.rollback_depth(), 1);

        let rb_to_0 = bridge.rollback_to_revision(0);
        assert!(rb_to_0.is_ok());
        let after_rb0 = bridge
            .track_state(TrackId::new(1))
            .map(|t| t.gain_db)
            .unwrap_or_default();
        assert!((after_rb0 - initial_gain).abs() < 1e-9);
        assert_eq!(bridge.rollback_depth(), 0);
    }

    #[test]
    fn error_paths_leave_bridge_state_unchanged() {
        let mut bridge = AdaptiveMixBridge::new();
        assert!(matches!(
            bridge.build_balance_preview(),
            Err(AdaptiveMixBridgeError::EmptyTrackState)
        ));
        assert!(matches!(
            bridge.switch_preview_slot(PreviewSlot::CandidateB),
            Err(AdaptiveMixBridgeError::NoActivePreview)
        ));
        assert!(matches!(
            bridge.apply_preview(),
            Err(AdaptiveMixBridgeError::NoActivePreview)
        ));
        assert!(matches!(
            bridge.rollback_last(),
            Err(AdaptiveMixBridgeError::NothingToRollback)
        ));
        assert!(matches!(
            bridge.rollback_to_revision(99),
            Err(AdaptiveMixBridgeError::RollbackRevisionNotFound { revision: 99 })
        ));
        assert!(matches!(
            bridge.upsert_track(make_track(
                9,
                "异常轨",
                AutoMixTrackRole::Other,
                30.0,
                false
            )),
            Err(AdaptiveMixBridgeError::GainOutOfSafeRange { track_id: 9, .. })
        ));
        assert_eq!(bridge.revision(), 0);
    }

    #[test]
    fn source_hygiene_guard() {
        let source = include_str!("adaptive_mix_bridge.rs");
        let line_comment = concat!("/", "/");
        let block_comment = concat!("/", "*");
        let unsafe_kw = concat!("un", "safe ");
        let extern_kw = concat!("ex", "tern ");
        let hash_map = concat!("Hash", "Map");
        let hash_set = concat!("Hash", "Set");
        let unwrap_call = concat!(".un", "wrap(");
        let expect_call = concat!(".ex", "pect(");
        let panic_macro = concat!("pa", "nic!(");

        assert!(!source.contains(line_comment), "源码不得包含单行注释");
        assert!(!source.contains(block_comment), "源码不得包含块注释");
        assert!(!source.contains(unsafe_kw), "源码不得包含不安全代码块");
        assert!(!source.contains(extern_kw), "源码不得包含外部链接声明");
        assert!(!source.contains(hash_map), "源码不得使用非确定性映射");
        assert!(!source.contains(hash_set), "源码不得使用非确定性集合");

        let prod_section = source.split("#[cfg(test)]").next().unwrap_or(source);
        assert!(
            !prod_section.contains(unwrap_call),
            "生产路径不得包含直接解包调用"
        );
        assert!(
            !prod_section.contains(expect_call),
            "生产路径不得包含断言解包调用"
        );
        assert!(
            !prod_section.contains(panic_macro),
            "生产路径不得包含显式崩溃宏"
        );
    }
}
