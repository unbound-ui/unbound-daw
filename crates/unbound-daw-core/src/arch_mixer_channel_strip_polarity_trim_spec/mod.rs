use std::collections::{BTreeMap, BTreeSet};

const MIN_INPUT_TRIM_DB: f32 = -24.0;
const MAX_INPUT_TRIM_DB: f32 = 24.0;
const MIN_CORRELATION: f32 = -1.0;
const MAX_CORRELATION: f32 = 1.0;
const PHASE_CANCEL_WARN_CORRELATION: f32 = -0.35;
const MAX_INSERT_SLOTS_PER_STAGE: usize = 8;
const DEFAULT_TRIM_DB: f32 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PolarityState {
    Normal,
    Inverted,
}

impl PolarityState {
    pub fn multiplier(self) -> f32 {
        match self {
            Self::Normal => 1.0,
            Self::Inverted => -1.0,
        }
    }

    pub fn is_inverted(self) -> bool {
        matches!(self, Self::Inverted)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelLayout {
    Mono,
    Stereo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonoFoldMode {
    Off,
    SumMid,
    LeftOnly,
    RightOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InsertStage {
    PreTrimPolarity,
    PostTrimPreFader,
    PostFader,
}

impl InsertStage {
    pub fn rank(self) -> u8 {
        match self {
            Self::PreTrimPolarity => 0,
            Self::PostTrimPreFader => 1,
            Self::PostFader => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutingSeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutingIssueCode {
    InvalidChannelId,
    TrimDbNonFinite,
    TrimDbOutOfRange,
    MonoChannelStereoOnlyControl,
    MonoFoldPhaseCancellation,
    CorrelationNonFinite,
    CorrelationOutOfRange,
    LowCorrelationMonoFoldWarning,
    DuplicateInsertSlot,
    InsertStageOrderViolation,
    InsertStageCapacityExceeded,
    EmptyInsertId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelPolarity {
    pub left: PolarityState,
    pub right: PolarityState,
}

impl ChannelPolarity {
    pub fn normal() -> Self {
        Self {
            left: PolarityState::Normal,
            right: PolarityState::Normal,
        }
    }

    pub fn is_opposite(self) -> bool {
        self.left != self.right
    }

    pub fn both_inverted(self) -> bool {
        self.left.is_inverted() && self.right.is_inverted()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InsertSlotSpec {
    pub slot_id: String,
    pub stage: InsertStage,
    pub order_index: usize,
    pub bypassed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStripPolarityTrimSpec {
    pub channel_id: String,
    pub layout: ChannelLayout,
    pub input_trim_db: f32,
    pub polarity: ChannelPolarity,
    pub mono_fold: MonoFoldMode,
    pub stereo_correlation: Option<f32>,
    pub inserts: Vec<InsertSlotSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingDiagnostic {
    pub code: RoutingIssueCode,
    pub severity: RoutingSeverity,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStripValidationReport {
    pub channel_id: String,
    pub effective_gain_left: f32,
    pub effective_gain_right: f32,
    pub mono_fold_sum_gain: Option<f32>,
    pub active_stage_counts: BTreeMap<u8, usize>,
    pub seen_insert_ids: BTreeSet<String>,
    pub warnings: Vec<RoutingDiagnostic>,
    pub errors: Vec<RoutingDiagnostic>,
}

impl ChannelStripValidationReport {
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }
}

pub fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

fn push_error(
    errors: &mut Vec<RoutingDiagnostic>,
    code: RoutingIssueCode,
    message: impl Into<String>,
) {
    errors.push(RoutingDiagnostic {
        code,
        severity: RoutingSeverity::Error,
        message: message.into(),
    });
}

fn push_warning(
    warnings: &mut Vec<RoutingDiagnostic>,
    code: RoutingIssueCode,
    message: impl Into<String>,
) {
    warnings.push(RoutingDiagnostic {
        code,
        severity: RoutingSeverity::Warning,
        message: message.into(),
    });
}

pub fn validate_channel_strip(
    spec: &ChannelStripPolarityTrimSpec,
) -> Result<ChannelStripValidationReport, Vec<RoutingDiagnostic>> {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    if spec.channel_id.trim().is_empty() {
        push_error(
            &mut errors,
            RoutingIssueCode::InvalidChannelId,
            "通道标识不能为空或仅包含空白字符",
        );
    }

    let safe_trim_db = if !spec.input_trim_db.is_finite() {
        push_error(
            &mut errors,
            RoutingIssueCode::TrimDbNonFinite,
            "输入微调增益必须是有限数值",
        );
        DEFAULT_TRIM_DB
    } else if spec.input_trim_db < MIN_INPUT_TRIM_DB || spec.input_trim_db > MAX_INPUT_TRIM_DB {
        push_error(
            &mut errors,
            RoutingIssueCode::TrimDbOutOfRange,
            format!(
                "输入微调增益 {:.2} dB 超出允许范围（-24.0 dB 至 +24.0 dB）",
                spec.input_trim_db
            ),
        );
        DEFAULT_TRIM_DB
    } else {
        spec.input_trim_db
    };

    if spec.layout == ChannelLayout::Mono {
        if spec.polarity.right.is_inverted() {
            push_error(
                &mut errors,
                RoutingIssueCode::MonoChannelStereoOnlyControl,
                "单声道通道不支持独立反转右声道极性",
            );
        }
        if matches!(
            spec.mono_fold,
            MonoFoldMode::LeftOnly | MonoFoldMode::RightOnly
        ) {
            push_warning(
                &mut warnings,
                RoutingIssueCode::MonoChannelStereoOnlyControl,
                "单声道通道无需启用左右单侧折叠路由",
            );
        }
    }

    if spec.layout == ChannelLayout::Stereo
        && spec.mono_fold == MonoFoldMode::SumMid
        && spec.polarity.is_opposite()
    {
        push_warning(
            &mut warnings,
            RoutingIssueCode::MonoFoldPhaseCancellation,
            "单声道折叠模式下左右声道极性相反，将导致严重相位抵消",
        );
    }

    if let Some(corr) = spec.stereo_correlation {
        if !corr.is_finite() {
            push_error(
                &mut errors,
                RoutingIssueCode::CorrelationNonFinite,
                "声道相位相关性必须是有限数值",
            );
        } else if corr < MIN_CORRELATION || corr > MAX_CORRELATION {
            push_error(
                &mut errors,
                RoutingIssueCode::CorrelationOutOfRange,
                format!("声道相位相关性 {:.2} 超出允许范围（-1.0 至 +1.0）", corr),
            );
        } else if spec.layout == ChannelLayout::Stereo && spec.mono_fold == MonoFoldMode::SumMid {
            let effective_corr = if spec.polarity.is_opposite() {
                -corr
            } else {
                corr
            };
            if effective_corr <= PHASE_CANCEL_WARN_CORRELATION {
                push_warning(
                    &mut warnings,
                    RoutingIssueCode::LowCorrelationMonoFoldWarning,
                    format!(
                        "单声道折叠时等效相位相关性 {:.2} 过低，存在相位抵消风险",
                        effective_corr
                    ),
                );
            }
        }
    }

    let mut seen_insert_ids = BTreeSet::new();
    let mut active_stage_counts: BTreeMap<u8, usize> = BTreeMap::new();
    let mut prev_stage_rank: Option<u8> = None;
    let mut prev_order_index: Option<usize> = None;

    for slot in &spec.inserts {
        let trimmed = slot.slot_id.trim();
        if trimmed.is_empty() {
            push_error(
                &mut errors,
                RoutingIssueCode::EmptyInsertId,
                "插入槽位标识不能为空或仅包含空白字符",
            );
        } else if !seen_insert_ids.insert(trimmed.to_string()) {
            push_error(
                &mut errors,
                RoutingIssueCode::DuplicateInsertSlot,
                format!(
                    "检测到重复的插入槽位标识「{}」，同一通道内不可重复挂载",
                    trimmed
                ),
            );
        }

        let rank = slot.stage.rank();
        match prev_stage_rank {
            Some(prev_rank) if rank < prev_rank => {
                push_error(
                    &mut errors,
                    RoutingIssueCode::InsertStageOrderViolation,
                    format!(
                        "插入槽位「{}」阶段顺序错误，必须遵循微调极性前级、微调后推子前、推子后的先后顺序",
                        trimmed
                    ),
                );
            }
            Some(prev_rank) if rank == prev_rank => {
                if let Some(prev_idx) = prev_order_index
                    && slot.order_index <= prev_idx
                {
                    push_error(
                        &mut errors,
                        RoutingIssueCode::InsertStageOrderViolation,
                        format!(
                            "同一阶段内的插入槽位「{}」序号 {} 必须严格大于前序槽位序号 {}",
                            trimmed, slot.order_index, prev_idx
                        ),
                    );
                }
            }
            _ => {}
        }

        prev_stage_rank = Some(rank);
        prev_order_index = Some(slot.order_index);

        let entry = active_stage_counts.entry(rank).or_insert(0);
        *entry += 1;
        if *entry > MAX_INSERT_SLOTS_PER_STAGE {
            push_error(
                &mut errors,
                RoutingIssueCode::InsertStageCapacityExceeded,
                format!(
                    "阶段 {} 的插入槽位数量超出上限（最多 {} 个）",
                    rank, MAX_INSERT_SLOTS_PER_STAGE
                ),
            );
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    let linear_trim = db_to_linear(safe_trim_db);
    let effective_gain_left = linear_trim * spec.polarity.left.multiplier();
    let effective_gain_right = if spec.layout == ChannelLayout::Stereo {
        linear_trim * spec.polarity.right.multiplier()
    } else {
        effective_gain_left
    };

    let mono_fold_sum_gain = match spec.mono_fold {
        MonoFoldMode::Off => None,
        MonoFoldMode::SumMid => Some(0.5 * (effective_gain_left + effective_gain_right)),
        MonoFoldMode::LeftOnly => Some(effective_gain_left),
        MonoFoldMode::RightOnly => Some(effective_gain_right),
    };

    Ok(ChannelStripValidationReport {
        channel_id: spec.channel_id.clone(),
        effective_gain_left,
        effective_gain_right,
        mono_fold_sum_gain,
        active_stage_counts,
        seen_insert_ids,
        warnings,
        errors,
    })
}

pub fn validate_mixer_strip_batch(
    specs: &[ChannelStripPolarityTrimSpec],
) -> Result<BTreeMap<String, ChannelStripValidationReport>, Vec<RoutingDiagnostic>> {
    let mut reports = BTreeMap::new();
    let mut errors = Vec::new();
    let mut seen_channels = BTreeSet::new();

    for spec in specs {
        let trimmed = spec.channel_id.trim();
        if !trimmed.is_empty() && !seen_channels.insert(trimmed.to_string()) {
            push_error(
                &mut errors,
                RoutingIssueCode::DuplicateInsertSlot,
                format!(
                    "存在重复的通道标识「{}」，请确保每个通道条标识唯一",
                    trimmed
                ),
            );
            continue;
        }
        match validate_channel_strip(spec) {
            Ok(report) => {
                reports.insert(spec.channel_id.clone(), report);
            }
            Err(mut spec_errors) => {
                errors.append(&mut spec_errors);
            }
        }
    }

    if errors.is_empty() {
        Ok(reports)
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests;
