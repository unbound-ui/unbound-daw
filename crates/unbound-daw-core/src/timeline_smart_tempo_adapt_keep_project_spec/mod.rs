use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProjectTempoMode {
    Keep,
    Adapt,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecordingContextKind {
    EmptyProjectFirstTake,
    ExistingContentOverdub,
    ClickTrackFreePerformance,
    MultiTrackStemCapture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResolvedEffectiveMode {
    KeepLocked,
    AdaptFollowRecording,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeatConfidenceLevel {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TempoCurveShape {
    Constant,
    Step,
    LinearRamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TempoAlignmentPhase {
    Idle,
    RecordingCaptured,
    TransientsAnalyzed,
    DownbeatResolved,
    TempoCurveInferred,
    RegionFlexAligned,
    Committed,
    RolledBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlignmentAction {
    PreserveProjectCurve,
    ConformClipToGrid,
    ReplaceProjectCurveFromTake,
    SpliceProjectCurveRange,
    SkipEmptyAnalysis,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmartTempoError {
    InvalidBpm(u32),
    InvalidSampleRate(u32),
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidDuration(u64),
    InvalidTransition {
        from: TempoAlignmentPhase,
        to: TempoAlignmentPhase,
    },
    EmptyTakeId,
    DuplicateTakeId(String),
    UnknownTakeId(String),
    EmptyBeatAnchors,
    NonMonotonicAnchor {
        index: usize,
        prev_sample: u64,
        current_sample: u64,
    },
    AnchorOutOfRange {
        sample: u64,
        duration_samples: u64,
    },
    ConfidenceTooLow {
        detected_permille: u16,
        threshold_permille: u16,
    },
    InvalidRange {
        start_beat_milli: u64,
        end_beat_milli: u64,
    },
    NoCurveSnapshotToRollback,
    ActiveTakeMissing,
    InferredResultMissing,
    ModeSwitchDisallowed(TempoAlignmentPhase),
    EmptyProjectCurve,
    InsufficientAnchorsForTempo(usize),
}

impl fmt::Display for SmartTempoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBpm(bpm_milli) => {
                write!(f, "拍速值非法：{} 毫拍每分钟超出允许范围", bpm_milli)
            }
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率非法：{} Hz 必须大于 0", rate)
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号非法：{}/{} 不受支持", numerator, denominator)
            }
            Self::InvalidDuration(samples) => {
                write!(f, "录音时长非法：{} 采样点必须大于 0", samples)
            }
            Self::InvalidTransition { from, to } => {
                write!(f, "状态迁移非法：无法从 {:?} 切换至 {:?}", from, to)
            }
            Self::EmptyTakeId => write!(f, "录音片段标识不能为空"),
            Self::DuplicateTakeId(id) => write!(f, "录音片段标识重复：{}", id),
            Self::UnknownTakeId(id) => write!(f, "未找到录音片段：{}", id),
            Self::EmptyBeatAnchors => write!(f, "未检测到任何节拍瞬态锚点"),
            Self::NonMonotonicAnchor {
                index,
                prev_sample,
                current_sample,
            } => {
                write!(
                    f,
                    "节拍锚点位置未单调递增：索引 {} 处当前采样 {} 小于或等于前值 {}",
                    index, current_sample, prev_sample
                )
            }
            Self::AnchorOutOfRange {
                sample,
                duration_samples,
            } => {
                write!(
                    f,
                    "节拍锚点超出录音范围：采样位置 {} 超过总时长 {}",
                    sample, duration_samples
                )
            }
            Self::ConfidenceTooLow {
                detected_permille,
                threshold_permille,
            } => {
                write!(
                    f,
                    "节拍检测置信度过低：实测 {} 千分比，低于阈值 {} 千分比",
                    detected_permille, threshold_permille
                )
            }
            Self::InvalidRange {
                start_beat_milli,
                end_beat_milli,
            } => {
                write!(
                    f,
                    "拍速曲线区间非法：起点 {} 大于或等于终点 {}",
                    start_beat_milli, end_beat_milli
                )
            }
            Self::NoCurveSnapshotToRollback => write!(f, "没有可回滚的历史拍速曲线快照"),
            Self::ActiveTakeMissing => write!(f, "当前没有正在处理的活动录音片段"),
            Self::InferredResultMissing => write!(f, "尚未完成拍速反推结果计算"),
            Self::ModeSwitchDisallowed(phase) => {
                write!(f, "当前状态 {:?} 下不允许切换智能拍速模式", phase)
            }
            Self::EmptyProjectCurve => write!(f, "工程拍速曲线为空，无法执行拍速插值"),
            Self::InsufficientAnchorsForTempo(count) => {
                write!(f, "节拍锚点数量不足以反推拍速：当前仅有 {} 个", count)
            }
        }
    }
}

impl std::error::Error for SmartTempoError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, SmartTempoError> {
        let valid_num = (1..=32).contains(&numerator);
        let valid_den = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if !valid_num || !valid_den {
            return Err(SmartTempoError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoPoint {
    pub beat_position_milli: u64,
    pub bpm_milli: u32,
    pub shape: TempoCurveShape,
}

impl TempoPoint {
    pub fn new(
        beat_position_milli: u64,
        bpm_milli: u32,
        shape: TempoCurveShape,
    ) -> Result<Self, SmartTempoError> {
        if !(20_000..=400_000).contains(&bpm_milli) {
            return Err(SmartTempoError::InvalidBpm(bpm_milli));
        }
        Ok(Self {
            beat_position_milli,
            bpm_milli,
            shape,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoCurve {
    pub points: BTreeMap<u64, TempoPoint>,
    pub time_signature: TimeSignature,
}

impl TempoCurve {
    pub fn new_constant(
        bpm_milli: u32,
        time_signature: TimeSignature,
    ) -> Result<Self, SmartTempoError> {
        let initial = TempoPoint::new(0, bpm_milli, TempoCurveShape::Constant)?;
        let mut points = BTreeMap::new();
        points.insert(0, initial);
        Ok(Self {
            points,
            time_signature,
        })
    }

    pub fn upsert_point(&mut self, point: TempoPoint) {
        self.points.insert(point.beat_position_milli, point);
    }

    pub fn remove_range(
        &mut self,
        start_beat_milli: u64,
        end_beat_milli: u64,
    ) -> Result<usize, SmartTempoError> {
        if start_beat_milli >= end_beat_milli {
            return Err(SmartTempoError::InvalidRange {
                start_beat_milli,
                end_beat_milli,
            });
        }
        let keys: Vec<u64> = self
            .points
            .range(start_beat_milli..end_beat_milli)
            .map(|(k, _)| *k)
            .collect();
        for key in &keys {
            self.points.remove(key);
        }
        Ok(keys.len())
    }

    pub fn point_count(&self) -> usize {
        self.points.len()
    }

    pub fn is_constant(&self) -> bool {
        let mut iter = self.points.values();
        let Some(first) = iter.next() else {
            return true;
        };
        iter.all(|p| p.bpm_milli == first.bpm_milli)
    }

    pub fn average_bpm_milli(&self) -> Result<u32, SmartTempoError> {
        if self.points.is_empty() {
            return Err(SmartTempoError::EmptyProjectCurve);
        }
        let sum: u128 = self.points.values().map(|p| u128::from(p.bpm_milli)).sum();
        let avg = sum / (self.points.len() as u128);
        Ok(avg as u32)
    }

    pub fn bpm_at_beat_milli(&self, beat_milli: u64) -> Result<u32, SmartTempoError> {
        if self.points.is_empty() {
            return Err(SmartTempoError::EmptyProjectCurve);
        }
        let prev = self
            .points
            .range(..=beat_milli)
            .next_back()
            .map(|(_, p)| *p);
        let next = self.points.range(beat_milli..).next().map(|(_, p)| *p);
        match (prev, next) {
            (Some(p), None) => Ok(p.bpm_milli),
            (None, Some(n)) => Ok(n.bpm_milli),
            (Some(p), Some(n)) => {
                if p.beat_position_milli == n.beat_position_milli {
                    return Ok(p.bpm_milli);
                }
                if p.shape == TempoCurveShape::LinearRamp {
                    let span = u128::from(n.beat_position_milli - p.beat_position_milli);
                    let offset = u128::from(beat_milli - p.beat_position_milli);
                    if n.bpm_milli >= p.bpm_milli {
                        let delta = u128::from(n.bpm_milli - p.bpm_milli);
                        Ok(p.bpm_milli + ((delta * offset) / span) as u32)
                    } else {
                        let delta = u128::from(p.bpm_milli - n.bpm_milli);
                        Ok(p.bpm_milli - ((delta * offset) / span) as u32)
                    }
                } else {
                    Ok(p.bpm_milli)
                }
            }
            (None, None) => Err(SmartTempoError::EmptyProjectCurve),
        }
    }

    pub fn splice_from(
        &mut self,
        start_beat_milli: u64,
        end_beat_milli: u64,
        source: &Self,
    ) -> Result<usize, SmartTempoError> {
        if start_beat_milli >= end_beat_milli {
            return Err(SmartTempoError::InvalidRange {
                start_beat_milli,
                end_beat_milli,
            });
        }
        self.remove_range(start_beat_milli, end_beat_milli)?;
        let mut inserted = 0usize;
        for (beat, point) in source.points.range(start_beat_milli..end_beat_milli) {
            self.points.insert(*beat, *point);
            inserted += 1;
        }
        Ok(inserted)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeatAnchor {
    pub sample_pos: u64,
    pub beat_index: u64,
    pub is_downbeat: bool,
    pub confidence_permille: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlexWarpMarker {
    pub source_sample: u64,
    pub target_beat_milli: u64,
    pub stretch_ratio_permille: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedTake {
    pub take_id: String,
    pub start_sample: u64,
    pub duration_samples: u64,
    pub sample_rate_hz: u32,
    pub context: RecordingContextKind,
    pub anchors: Vec<BeatAnchor>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmartTempoConfig {
    pub mode: ProjectTempoMode,
    pub min_bpm_milli: u32,
    pub max_bpm_milli: u32,
    pub min_confidence_permille: u16,
    pub smooth_window_beats: usize,
    pub snap_to_bar_downbeat: bool,
    pub preserve_outside_range: bool,
    pub max_stretch_deviation_permille: u32,
}

impl Default for SmartTempoConfig {
    fn default() -> Self {
        Self {
            mode: ProjectTempoMode::Auto,
            min_bpm_milli: 40_000,
            max_bpm_milli: 240_000,
            min_confidence_permille: 450,
            smooth_window_beats: 2,
            snap_to_bar_downbeat: true,
            preserve_outside_range: true,
            max_stretch_deviation_permille: 500,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InferredTempoResult {
    pub take_id: String,
    pub effective_mode: ResolvedEffectiveMode,
    pub action: AlignmentAction,
    pub inferred_curve: TempoCurve,
    pub warp_markers: Vec<FlexWarpMarker>,
    pub average_confidence_permille: u16,
    pub confidence_level: BeatConfidenceLevel,
    pub downbeat_offset_samples: u64,
    pub detected_bpm_milli: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateAuditEntry {
    pub sequence: u64,
    pub phase: TempoAlignmentPhase,
    pub note: String,
}

pub fn resolve_effective_mode(
    mode: ProjectTempoMode,
    context: RecordingContextKind,
    has_existing_regions: bool,
) -> ResolvedEffectiveMode {
    match mode {
        ProjectTempoMode::Keep => ResolvedEffectiveMode::KeepLocked,
        ProjectTempoMode::Adapt => ResolvedEffectiveMode::AdaptFollowRecording,
        ProjectTempoMode::Auto => match context {
            RecordingContextKind::EmptyProjectFirstTake => {
                ResolvedEffectiveMode::AdaptFollowRecording
            }
            RecordingContextKind::ClickTrackFreePerformance if !has_existing_regions => {
                ResolvedEffectiveMode::AdaptFollowRecording
            }
            _ => ResolvedEffectiveMode::KeepLocked,
        },
    }
}

pub fn classify_confidence(confidence_permille: u16) -> BeatConfidenceLevel {
    if confidence_permille >= 750 {
        BeatConfidenceLevel::High
    } else if confidence_permille >= 450 {
        BeatConfidenceLevel::Medium
    } else {
        BeatConfidenceLevel::Low
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmartTempoStateMachine {
    config: SmartTempoConfig,
    phase: TempoAlignmentPhase,
    project_curve: TempoCurve,
    curve_history: Vec<TempoCurve>,
    takes: BTreeMap<String, CapturedTake>,
    active_take_id: Option<String>,
    effective_mode: Option<ResolvedEffectiveMode>,
    average_confidence_permille: u16,
    downbeat_offset_samples: u64,
    inferred_result: Option<InferredTempoResult>,
    committed_take_ids: BTreeSet<String>,
    audit_log: Vec<StateAuditEntry>,
    sequence: u64,
}

impl SmartTempoStateMachine {
    pub fn new(
        config: SmartTempoConfig,
        initial_curve: TempoCurve,
    ) -> Result<Self, SmartTempoError> {
        if !(20_000..=400_000).contains(&config.min_bpm_milli)
            || !(20_000..=400_000).contains(&config.max_bpm_milli)
            || config.min_bpm_milli >= config.max_bpm_milli
        {
            return Err(SmartTempoError::InvalidBpm(config.min_bpm_milli));
        }
        if initial_curve.points.is_empty() {
            return Err(SmartTempoError::EmptyProjectCurve);
        }
        Ok(Self {
            config,
            phase: TempoAlignmentPhase::Idle,
            project_curve: initial_curve,
            curve_history: Vec::new(),
            takes: BTreeMap::new(),
            active_take_id: None,
            effective_mode: None,
            average_confidence_permille: 0,
            downbeat_offset_samples: 0,
            inferred_result: None,
            committed_take_ids: BTreeSet::new(),
            audit_log: Vec::new(),
            sequence: 0,
        })
    }

    pub fn config(&self) -> &SmartTempoConfig {
        &self.config
    }

    pub fn phase(&self) -> TempoAlignmentPhase {
        self.phase
    }

    pub fn project_curve(&self) -> &TempoCurve {
        &self.project_curve
    }

    pub fn effective_mode(&self) -> Option<ResolvedEffectiveMode> {
        self.effective_mode
    }

    pub fn inferred_result(&self) -> Option<&InferredTempoResult> {
        self.inferred_result.as_ref()
    }

    pub fn committed_take_ids(&self) -> &BTreeSet<String> {
        &self.committed_take_ids
    }

    pub fn audit_log(&self) -> &[StateAuditEntry] {
        &self.audit_log
    }

    pub fn history_depth(&self) -> usize {
        self.curve_history.len()
    }

    pub fn switch_mode(&mut self, mode: ProjectTempoMode) -> Result<(), SmartTempoError> {
        if !matches!(
            self.phase,
            TempoAlignmentPhase::Idle
                | TempoAlignmentPhase::Committed
                | TempoAlignmentPhase::RolledBack
        ) {
            return Err(SmartTempoError::ModeSwitchDisallowed(self.phase));
        }
        self.config.mode = mode;
        self.record_audit(self.phase, format!("切换智能拍速模式为 {:?}", mode));
        Ok(())
    }

    pub fn register_take(
        &mut self,
        take: CapturedTake,
        has_existing_regions: bool,
    ) -> Result<ResolvedEffectiveMode, SmartTempoError> {
        if !matches!(
            self.phase,
            TempoAlignmentPhase::Idle
                | TempoAlignmentPhase::Committed
                | TempoAlignmentPhase::RolledBack
        ) {
            return Err(SmartTempoError::InvalidTransition {
                from: self.phase,
                to: TempoAlignmentPhase::RecordingCaptured,
            });
        }
        if take.take_id.trim().is_empty() {
            return Err(SmartTempoError::EmptyTakeId);
        }
        if take.sample_rate_hz == 0 {
            return Err(SmartTempoError::InvalidSampleRate(take.sample_rate_hz));
        }
        if take.duration_samples == 0 {
            return Err(SmartTempoError::InvalidDuration(take.duration_samples));
        }
        if self.takes.contains_key(&take.take_id) {
            return Err(SmartTempoError::DuplicateTakeId(take.take_id));
        }
        let resolved = resolve_effective_mode(self.config.mode, take.context, has_existing_regions);
        let id = take.take_id.clone();
        self.takes.insert(id.clone(), take);
        self.active_take_id = Some(id.clone());
        self.effective_mode = Some(resolved);
        self.inferred_result = None;
        self.average_confidence_permille = 0;
        self.downbeat_offset_samples = 0;
        self.phase = TempoAlignmentPhase::RecordingCaptured;
        self.record_audit(
            self.phase,
            format!("捕获录音片段 {}，解析生效模式为 {:?}", id, resolved),
        );
        Ok(resolved)
    }

    pub fn analyze_transients(&mut self, take_id: &str) -> Result<u16, SmartTempoError> {
        if self.phase != TempoAlignmentPhase::RecordingCaptured {
            return Err(SmartTempoError::InvalidTransition {
                from: self.phase,
                to: TempoAlignmentPhase::TransientsAnalyzed,
            });
        }
        let take = self
            .takes
            .get(take_id)
            .ok_or_else(|| SmartTempoError::UnknownTakeId(take_id.to_string()))?;
        if take.anchors.is_empty() {
            return Err(SmartTempoError::EmptyBeatAnchors);
        }
        let mut prev_sample: Option<u64> = None;
        let mut conf_sum: u64 = 0;
        for (idx, anchor) in take.anchors.iter().enumerate() {
            if anchor.sample_pos > take.duration_samples {
                return Err(SmartTempoError::AnchorOutOfRange {
                    sample: anchor.sample_pos,
                    duration_samples: take.duration_samples,
                });
            }
            if let Some(prev) = prev_sample
                && anchor.sample_pos <= prev
            {
                return Err(SmartTempoError::NonMonotonicAnchor {
                    index: idx,
                    prev_sample: prev,
                    current_sample: anchor.sample_pos,
                });
            }
            prev_sample = Some(anchor.sample_pos);
            let clamped = anchor.confidence_permille.min(1000);
            conf_sum += u64::from(clamped);
        }
        let avg_conf = (conf_sum / (take.anchors.len() as u64)) as u16;
        if avg_conf < self.config.min_confidence_permille {
            return Err(SmartTempoError::ConfidenceTooLow {
                detected_permille: avg_conf,
                threshold_permille: self.config.min_confidence_permille,
            });
        }
        self.average_confidence_permille = avg_conf;
        self.phase = TempoAlignmentPhase::TransientsAnalyzed;
        self.record_audit(
            self.phase,
            format!(
                "完成瞬态分析：锚点数 {}，平均置信度 {}‰",
                take.anchors.len(),
                avg_conf
            ),
        );
        Ok(avg_conf)
    }

    pub fn resolve_downbeat(&mut self) -> Result<u64, SmartTempoError> {
        if self.phase != TempoAlignmentPhase::TransientsAnalyzed {
            return Err(SmartTempoError::InvalidTransition {
                from: self.phase,
                to: TempoAlignmentPhase::DownbeatResolved,
            });
        }
        let take_id = self
            .active_take_id
            .as_deref()
            .ok_or(SmartTempoError::ActiveTakeMissing)?;
        let take = self
            .takes
            .get(take_id)
            .ok_or_else(|| SmartTempoError::UnknownTakeId(take_id.to_string()))?;
        let offset = if self.config.snap_to_bar_downbeat {
            take.anchors
                .iter()
                .find(|a| a.is_downbeat)
                .or_else(|| take.anchors.first())
                .map(|a| a.sample_pos)
                .ok_or(SmartTempoError::EmptyBeatAnchors)?
        } else {
            take.anchors
                .first()
                .map(|a| a.sample_pos)
                .ok_or(SmartTempoError::EmptyBeatAnchors)?
        };
        self.downbeat_offset_samples = offset;
        self.phase = TempoAlignmentPhase::DownbeatResolved;
        self.record_audit(self.phase, format!("确定重拍偏移采样位置：{}", offset));
        Ok(offset)
    }

    pub fn infer_project_tempo_curve(&mut self) -> Result<TempoCurve, SmartTempoError> {
        if self.phase != TempoAlignmentPhase::DownbeatResolved {
            return Err(SmartTempoError::InvalidTransition {
                from: self.phase,
                to: TempoAlignmentPhase::TempoCurveInferred,
            });
        }
        let take_id = self
            .active_take_id
            .clone()
            .ok_or(SmartTempoError::ActiveTakeMissing)?;
        let take = self
            .takes
            .get(&take_id)
            .ok_or_else(|| SmartTempoError::UnknownTakeId(take_id.clone()))?;
        if take.anchors.len() < 2 {
            return Err(SmartTempoError::InsufficientAnchorsForTempo(
                take.anchors.len(),
            ));
        }
        let mode = self
            .effective_mode
            .unwrap_or(ResolvedEffectiveMode::KeepLocked);
        let (inferred_curve, action, detected_bpm_milli) = match mode {
            ResolvedEffectiveMode::KeepLocked => {
                let bpm = self.project_curve.average_bpm_milli()?;
                (
                    self.project_curve.clone(),
                    AlignmentAction::ConformClipToGrid,
                    bpm,
                )
            }
            ResolvedEffectiveMode::AdaptFollowRecording => {
                let raw_bpms = self.compute_interval_bpms(take)?;
                let smoothed = self.smooth_bpms(&raw_bpms);
                let mut curve = self.project_curve.clone();
                let mut candidate = TempoCurve {
                    points: BTreeMap::new(),
                    time_signature: self.project_curve.time_signature,
                };
                for (idx, bpm_milli) in smoothed.iter().enumerate() {
                    let beat_milli = take.anchors[idx].beat_index.saturating_mul(1000);
                    let shape = if self.config.smooth_window_beats > 0 {
                        TempoCurveShape::LinearRamp
                    } else {
                        TempoCurveShape::Step
                    };
                    let point = TempoPoint::new(beat_milli, *bpm_milli, shape)?;
                    candidate.upsert_point(point);
                }
                let action = if self.config.preserve_outside_range {
                    let start = take
                        .anchors
                        .first()
                        .map(|a| a.beat_index.saturating_mul(1000))
                        .unwrap_or(0);
                    let end = take
                        .anchors
                        .last()
                        .map(|a| a.beat_index.saturating_mul(1000).saturating_add(1000))
                        .unwrap_or(1000);
                    curve.splice_from(start, end, &candidate)?;
                    AlignmentAction::SpliceProjectCurveRange
                } else {
                    curve = candidate;
                    AlignmentAction::ReplaceProjectCurveFromTake
                };
                let avg = curve.average_bpm_milli()?;
                (curve, action, avg)
            }
        };

        let result = InferredTempoResult {
            take_id,
            effective_mode: mode,
            action,
            inferred_curve: inferred_curve.clone(),
            warp_markers: Vec::new(),
            average_confidence_permille: self.average_confidence_permille,
            confidence_level: classify_confidence(self.average_confidence_permille),
            downbeat_offset_samples: self.downbeat_offset_samples,
            detected_bpm_milli,
        };
        self.inferred_result = Some(result);
        self.phase = TempoAlignmentPhase::TempoCurveInferred;
        self.record_audit(
            self.phase,
            format!(
                "完成工程拍速反推：动作 {:?}，平均拍速 {} 毫拍每分钟",
                action, detected_bpm_milli
            ),
        );
        Ok(inferred_curve)
    }

    pub fn align_region_flex(&mut self) -> Result<Vec<FlexWarpMarker>, SmartTempoError> {
        if self.phase != TempoAlignmentPhase::TempoCurveInferred {
            return Err(SmartTempoError::InvalidTransition {
                from: self.phase,
                to: TempoAlignmentPhase::RegionFlexAligned,
            });
        }
        let take_id = self
            .active_take_id
            .clone()
            .ok_or(SmartTempoError::ActiveTakeMissing)?;
        let take = self
            .takes
            .get(&take_id)
            .ok_or_else(|| SmartTempoError::UnknownTakeId(take_id))?;
        let detected_bpm_milli = self
            .inferred_result
            .as_ref()
            .ok_or(SmartTempoError::InferredResultMissing)?
            .detected_bpm_milli;
        let project_bpm_milli = self.project_curve.average_bpm_milli()?;

        let mut markers = Vec::with_capacity(take.anchors.len());
        let first_beat = take.anchors.first().map(|a| a.beat_index).unwrap_or(0);
        for (idx, anchor) in take.anchors.iter().enumerate() {
            let target_beat_milli = anchor.beat_index.saturating_mul(1000);
            let ratio_permille = if idx == 0 {
                1000
            } else {
                let prev = take.anchors[idx - 1];
                let sample_delta = anchor.sample_pos.saturating_sub(prev.sample_pos);
                let beat_delta = anchor.beat_index.saturating_sub(prev.beat_index).max(1);
                let expected_bpm = match self.effective_mode {
                    Some(ResolvedEffectiveMode::KeepLocked) => project_bpm_milli,
                    _ => detected_bpm_milli,
                };
                let expected_samples =
                    u128::from(take.sample_rate_hz) * 60_000u128 * u128::from(beat_delta)
                        / u128::from(expected_bpm.max(1));
                let raw = if expected_samples == 0 {
                    1000u32
                } else {
                    ((u128::from(sample_delta) * 1000u128) / expected_samples) as u32
                };
                let low = 1000u32.saturating_sub(self.config.max_stretch_deviation_permille);
                let high = 1000u32.saturating_add(self.config.max_stretch_deviation_permille);
                raw.clamp(low, high)
            };
            let adjusted_beat = if anchor.beat_index >= first_beat {
                target_beat_milli
            } else {
                0
            };
            markers.push(FlexWarpMarker {
                source_sample: anchor.sample_pos,
                target_beat_milli: adjusted_beat,
                stretch_ratio_permille: ratio_permille,
            });
        }

        if let Some(res) = self.inferred_result.as_mut() {
            res.warp_markers = markers.clone();
        }
        self.phase = TempoAlignmentPhase::RegionFlexAligned;
        self.record_audit(self.phase, format!("生成弹性伸缩锚点 {} 个", markers.len()));
        Ok(markers)
    }

    pub fn commit(&mut self) -> Result<InferredTempoResult, SmartTempoError> {
        if self.phase != TempoAlignmentPhase::RegionFlexAligned {
            return Err(SmartTempoError::InvalidTransition {
                from: self.phase,
                to: TempoAlignmentPhase::Committed,
            });
        }
        let result = self
            .inferred_result
            .clone()
            .ok_or(SmartTempoError::InferredResultMissing)?;
        self.curve_history.push(self.project_curve.clone());
        if result.effective_mode == ResolvedEffectiveMode::AdaptFollowRecording {
            self.project_curve = result.inferred_curve.clone();
        }
        self.committed_take_ids.insert(result.take_id.clone());
        self.phase = TempoAlignmentPhase::Committed;
        self.record_audit(
            self.phase,
            format!("提交录音片段 {} 的拍速对齐结果", result.take_id),
        );
        Ok(result)
    }

    pub fn rollback(&mut self) -> Result<TempoCurve, SmartTempoError> {
        let prev = self
            .curve_history
            .pop()
            .ok_or(SmartTempoError::NoCurveSnapshotToRollback)?;
        self.project_curve = prev.clone();
        self.phase = TempoAlignmentPhase::RolledBack;
        self.record_audit(self.phase, "已回滚至上一版工程拍速曲线快照".to_string());
        Ok(prev)
    }

    pub fn reset_to_idle(&mut self) {
        self.active_take_id = None;
        self.effective_mode = None;
        self.inferred_result = None;
        self.average_confidence_permille = 0;
        self.downbeat_offset_samples = 0;
        self.phase = TempoAlignmentPhase::Idle;
        self.record_audit(self.phase, "状态机已重置为空闲状态".to_string());
    }

    fn compute_interval_bpms(&self, take: &CapturedTake) -> Result<Vec<u32>, SmartTempoError> {
        let mut bpms = Vec::with_capacity(take.anchors.len());
        for pair in take.anchors.windows(2) {
            let a = pair[0];
            let b = pair[1];
            let sample_delta = b.sample_pos.saturating_sub(a.sample_pos);
            let beat_delta = b.beat_index.saturating_sub(a.beat_index).max(1);
            if sample_delta == 0 {
                return Err(SmartTempoError::NonMonotonicAnchor {
                    index: b.beat_index as usize,
                    prev_sample: a.sample_pos,
                    current_sample: b.sample_pos,
                });
            }
            let bpm_u128 = u128::from(take.sample_rate_hz) * 60_000u128 * u128::from(beat_delta)
                / u128::from(sample_delta);
            let clamped =
                (bpm_u128 as u32).clamp(self.config.min_bpm_milli, self.config.max_bpm_milli);
            bpms.push(clamped);
        }
        if let Some(last) = bpms.last().copied() {
            bpms.push(last);
        }
        Ok(bpms)
    }

    fn smooth_bpms(&self, raw: &[u32]) -> Vec<u32> {
        let radius = self.config.smooth_window_beats;
        if radius == 0 || raw.len() <= 2 {
            return raw.to_vec();
        }
        let mut out = Vec::with_capacity(raw.len());
        for idx in 0..raw.len() {
            let start = idx.saturating_sub(radius);
            let end = (idx + radius + 1).min(raw.len());
            let sum: u64 = raw[start..end].iter().map(|v| u64::from(*v)).sum();
            let avg = (sum / ((end - start) as u64)) as u32;
            out.push(avg.clamp(self.config.min_bpm_milli, self.config.max_bpm_milli));
        }
        out
    }

    fn record_audit(&mut self, phase: TempoAlignmentPhase, note: String) {
        self.sequence += 1;
        self.audit_log.push(StateAuditEntry {
            sequence: self.sequence,
            phase,
            note,
        });
    }
}

#[cfg(test)]
mod tests;
