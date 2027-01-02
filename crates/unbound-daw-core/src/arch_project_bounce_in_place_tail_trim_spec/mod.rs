use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_CHANNELS: u16 = 64;
const MAX_TAIL_MS: u32 = 120_000;
const MAX_FADE_MS: u32 = 10_000;
const MIN_THRESHOLD_DB: f64 = -144.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_NORM_TARGET_DB: f64 = -60.0;
const MAX_NORM_TARGET_DB: f64 = 0.0;
const MAX_NORM_GAIN_DB: f64 = 36.0;
const SILENCE_FLOOR_LINEAR: f64 = 1.0e-12;
const HIGH_MEMORY_WARN_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub enum BounceSpecError {
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    EmptyIdentifier(String),
    DuplicateRegionId(String),
    NoSourceRegions,
    InvalidTimeRange {
        start: u64,
        end: u64,
    },
    InvalidSelectionRange,
    InvalidTailDuration {
        value_ms: u32,
        limit_ms: u32,
    },
    InvalidThresholdDb(f64),
    InvalidSilenceHoldMs(u32),
    InvalidFadeDurationMs(u32),
    InvalidNormalizeTargetDb(f64),
    ChannelMismatch {
        region_id: String,
        found: u16,
        base: u16,
    },
    ChannelDownmixNotSupported {
        source: u16,
        target: u16,
    },
    InvalidBufferLength {
        len: usize,
        channels: u16,
    },
    NonFiniteSample {
        index: usize,
    },
    ContentExceedsBuffer {
        content_frames: u64,
        total_frames: u64,
    },
    DuplicatePlanId(String),
    MissingPlanId(String),
}

impl BounceSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate(rate) => {
                format!(
                    "采样率无效：{} Hz，必须在 {}..={} Hz 范围内",
                    rate, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::InvalidChannelCount(ch) => {
                format!("声道数无效：{}，必须在 1..={} 范围内", ch, MAX_CHANNELS)
            }
            Self::EmptyIdentifier(field) => {
                format!("标识符字段为空：{}", field)
            }
            Self::DuplicateRegionId(id) => {
                format!("存在重复的源片段标识符：{}", id)
            }
            Self::NoSourceRegions => String::from("源片段列表为空，无法执行原地并轨规划"),
            Self::InvalidTimeRange { start, end } => {
                format!("时间范围无效：起点 {} 必须小于终点 {}", start, end)
            }
            Self::InvalidSelectionRange => String::from("选区范围不完整：必须同时提供起点与终点"),
            Self::InvalidTailDuration { value_ms, limit_ms } => {
                format!("尾音时长无效：{} ms，超出上限 {} ms", value_ms, limit_ms)
            }
            Self::InvalidThresholdDb(db) => {
                format!(
                    "静音阈值无效：{:.2} dBFS，必须在 {}..={} dBFS 范围内",
                    db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB
                )
            }
            Self::InvalidSilenceHoldMs(ms) => {
                format!(
                    "静音保持时长无效：{} ms，必须在 1..={} ms 范围内",
                    ms, MAX_TAIL_MS
                )
            }
            Self::InvalidFadeDurationMs(ms) => {
                format!("尾音淡出时长无效：{} ms，超出上限 {} ms", ms, MAX_FADE_MS)
            }
            Self::InvalidNormalizeTargetDb(db) => {
                format!(
                    "归一化目标电平无效：{:.2} dBFS，必须在 {}..={} dBFS 范围内",
                    db, MIN_NORM_TARGET_DB, MAX_NORM_TARGET_DB
                )
            }
            Self::ChannelMismatch {
                region_id,
                found,
                base,
            } => {
                format!(
                    "源片段 {} 声道数不一致：当前 {}，基准 {}",
                    region_id, found, base
                )
            }
            Self::ChannelDownmixNotSupported { source, target } => {
                format!(
                    "不支持的声道转换组合：从 {} 声道转为 {} 声道",
                    source, target
                )
            }
            Self::InvalidBufferLength { len, channels } => {
                format!("音频缓冲区长度 {} 不是声道数 {} 的整数倍", len, channels)
            }
            Self::NonFiniteSample { index } => {
                format!("音频样本索引 {} 处存在非有限值（NaN 或无穷大）", index)
            }
            Self::ContentExceedsBuffer {
                content_frames,
                total_frames,
            } => {
                format!(
                    "主体内容帧数 {} 超过缓冲区总帧数 {}",
                    content_frames, total_frames
                )
            }
            Self::DuplicatePlanId(id) => {
                format!("批处理清单中已存在相同并轨计划标识符：{}", id)
            }
            Self::MissingPlanId(id) => {
                format!("批处理清单中未找到并轨计划标识符：{}", id)
            }
        }
    }
}

impl fmt::Display for BounceSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for BounceSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BounceScope {
    SelectedRegions,
    TrackFull,
    TimeSelection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourceHandling {
    MuteOriginal,
    KeepOriginal,
    ReplaceInPlace,
    DeleteOriginal,
}

impl SourceHandling {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MuteOriginal => "静音原片段",
            Self::KeepOriginal => "保留原片段",
            Self::ReplaceInPlace => "原地替换",
            Self::DeleteOriginal => "删除原片段",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TailHandlingMode {
    IncludeFixedTail,
    AutoDetectSilence,
    CutAtRegionEnd,
    HybridCap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TailTrimEdgeMode {
    HardCut,
    LinearFadeOut,
    EqualPowerFadeOut,
    ExponentialFadeOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TargetBitDepth {
    Int16,
    Int24,
    Int32,
    Float32,
    Float64,
}

impl TargetBitDepth {
    pub fn bytes_per_sample(self) -> u64 {
        match self {
            Self::Int16 => 2,
            Self::Int24 => 3,
            Self::Int32 | Self::Float32 => 4,
            Self::Float64 => 8,
        }
    }

    pub fn is_float(self) -> bool {
        matches!(self, Self::Float32 | Self::Float64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DitherOption {
    None,
    Rpdf,
    Tpdf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NormalizeMode {
    Off,
    PeakDb,
    TruePeakDb,
    RmsDb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BounceChannelMode {
    PreserveSource,
    ForceMonoSum,
    ForceStereoDual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EffectChainScope {
    IncludeInsertOnly,
    IncludeInsertAndSend,
    PreFaderDry,
    BypassAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TailStopReason {
    CutAtEnd,
    NoTailSamples,
    FixedLimitReached,
    SilenceHoldElapsed,
    MaxCapReached,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditCode {
    SourceDeleteRisk,
    DitherWithFloatOutput,
    LongTailMemoryUsage,
    FadeExceedsTailBudget,
    SendEffectsWithInPlace,
    NormalizeDisabledForDry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub code: AuditCode,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BounceInPlaceConfig {
    pub sample_rate_hz: u32,
    pub scope: BounceScope,
    pub source_handling: SourceHandling,
    pub tail_mode: TailHandlingMode,
    pub fixed_tail_ms: u32,
    pub max_tail_ms: u32,
    pub silence_threshold_db: f64,
    pub silence_hold_ms: u32,
    pub tail_edge_mode: TailTrimEdgeMode,
    pub fade_out_ms: u32,
    pub target_bit_depth: TargetBitDepth,
    pub dither: DitherOption,
    pub normalize_mode: NormalizeMode,
    pub normalize_target_db: f64,
    pub channel_mode: BounceChannelMode,
    pub effect_scope: EffectChainScope,
    pub preserve_clip_gain: bool,
    pub preserve_automation_baked: bool,
    pub bypass_master_bus: bool,
}

impl BounceInPlaceConfig {
    pub fn studio_default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            scope: BounceScope::SelectedRegions,
            source_handling: SourceHandling::MuteOriginal,
            tail_mode: TailHandlingMode::AutoDetectSilence,
            fixed_tail_ms: 2_000,
            max_tail_ms: 15_000,
            silence_threshold_db: -72.0,
            silence_hold_ms: 250,
            tail_edge_mode: TailTrimEdgeMode::EqualPowerFadeOut,
            fade_out_ms: 40,
            target_bit_depth: TargetBitDepth::Float32,
            dither: DitherOption::None,
            normalize_mode: NormalizeMode::Off,
            normalize_target_db: -1.0,
            channel_mode: BounceChannelMode::PreserveSource,
            effect_scope: EffectChainScope::IncludeInsertOnly,
            preserve_clip_gain: true,
            preserve_automation_baked: true,
            bypass_master_bus: true,
        }
    }

    pub fn reverb_tail_auto() -> Self {
        let mut cfg = Self::studio_default();
        cfg.tail_mode = TailHandlingMode::HybridCap;
        cfg.fixed_tail_ms = 4_000;
        cfg.max_tail_ms = 30_000;
        cfg.silence_threshold_db = -80.0;
        cfg.silence_hold_ms = 500;
        cfg.tail_edge_mode = TailTrimEdgeMode::ExponentialFadeOut;
        cfg.fade_out_ms = 120;
        cfg.effect_scope = EffectChainScope::IncludeInsertAndSend;
        cfg
    }

    pub fn stem_freeze_dry() -> Self {
        let mut cfg = Self::studio_default();
        cfg.scope = BounceScope::TrackFull;
        cfg.source_handling = SourceHandling::KeepOriginal;
        cfg.tail_mode = TailHandlingMode::IncludeFixedTail;
        cfg.fixed_tail_ms = 1_500;
        cfg.max_tail_ms = 10_000;
        cfg.tail_edge_mode = TailTrimEdgeMode::LinearFadeOut;
        cfg.fade_out_ms = 20;
        cfg.effect_scope = EffectChainScope::PreFaderDry;
        cfg.preserve_automation_baked = false;
        cfg
    }

    pub fn tight_transient_cut() -> Self {
        let mut cfg = Self::studio_default();
        cfg.tail_mode = TailHandlingMode::CutAtRegionEnd;
        cfg.fixed_tail_ms = 0;
        cfg.max_tail_ms = 0;
        cfg.tail_edge_mode = TailTrimEdgeMode::HardCut;
        cfg.fade_out_ms = 0;
        cfg
    }

    pub fn validate(&self) -> Result<(), BounceSpecError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(BounceSpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.fixed_tail_ms > MAX_TAIL_MS {
            return Err(BounceSpecError::InvalidTailDuration {
                value_ms: self.fixed_tail_ms,
                limit_ms: MAX_TAIL_MS,
            });
        }
        if self.max_tail_ms > MAX_TAIL_MS {
            return Err(BounceSpecError::InvalidTailDuration {
                value_ms: self.max_tail_ms,
                limit_ms: MAX_TAIL_MS,
            });
        }
        if matches!(self.tail_mode, TailHandlingMode::HybridCap)
            && self.fixed_tail_ms > self.max_tail_ms
        {
            return Err(BounceSpecError::InvalidTailDuration {
                value_ms: self.fixed_tail_ms,
                limit_ms: self.max_tail_ms,
            });
        }
        if !self.silence_threshold_db.is_finite()
            || self.silence_threshold_db < MIN_THRESHOLD_DB
            || self.silence_threshold_db > MAX_THRESHOLD_DB
        {
            return Err(BounceSpecError::InvalidThresholdDb(
                self.silence_threshold_db,
            ));
        }
        if self.silence_hold_ms == 0 || self.silence_hold_ms > MAX_TAIL_MS {
            return Err(BounceSpecError::InvalidSilenceHoldMs(self.silence_hold_ms));
        }
        if self.fade_out_ms > MAX_FADE_MS {
            return Err(BounceSpecError::InvalidFadeDurationMs(self.fade_out_ms));
        }
        if !self.normalize_target_db.is_finite()
            || self.normalize_target_db < MIN_NORM_TARGET_DB
            || self.normalize_target_db > MAX_NORM_TARGET_DB
        {
            return Err(BounceSpecError::InvalidNormalizeTargetDb(
                self.normalize_target_db,
            ));
        }
        Ok(())
    }

    pub fn ms_to_frames(&self, ms: u32) -> u64 {
        let rate = self.sample_rate_hz as u64;
        let ms_u64 = ms as u64;
        (rate.saturating_mul(ms_u64) + 500) / 1_000
    }

    pub fn frames_to_ms(&self, frames: u64) -> f64 {
        if self.sample_rate_hz == 0 {
            return 0.0;
        }
        (frames as f64) * 1_000.0 / (self.sample_rate_hz as f64)
    }

    pub fn effective_channel_count(&self, source_channels: u16) -> Result<u16, BounceSpecError> {
        if source_channels == 0 || source_channels > MAX_CHANNELS {
            return Err(BounceSpecError::InvalidChannelCount(source_channels));
        }
        match self.channel_mode {
            BounceChannelMode::PreserveSource => Ok(source_channels),
            BounceChannelMode::ForceMonoSum => Ok(1),
            BounceChannelMode::ForceStereoDual => {
                if source_channels == 1 || source_channels == 2 {
                    Ok(2)
                } else {
                    Err(BounceSpecError::ChannelDownmixNotSupported {
                        source: source_channels,
                        target: 2,
                    })
                }
            }
        }
    }

    pub fn tail_budget_frames(&self) -> u64 {
        match self.tail_mode {
            TailHandlingMode::CutAtRegionEnd => 0,
            TailHandlingMode::IncludeFixedTail => self.ms_to_frames(self.fixed_tail_ms),
            TailHandlingMode::AutoDetectSilence | TailHandlingMode::HybridCap => {
                self.ms_to_frames(self.max_tail_ms)
            }
        }
    }

    pub fn fingerprint_fnv64(&self) -> u64 {
        let mut h = FNV_OFFSET;
        h = hash_u32(h, self.sample_rate_hz);
        h = hash_u8(h, self.scope as u8);
        h = hash_u8(h, self.source_handling as u8);
        h = hash_u8(h, self.tail_mode as u8);
        h = hash_u32(h, self.fixed_tail_ms);
        h = hash_u32(h, self.max_tail_ms);
        h = hash_u64(h, self.silence_threshold_db.to_bits());
        h = hash_u32(h, self.silence_hold_ms);
        h = hash_u8(h, self.tail_edge_mode as u8);
        h = hash_u32(h, self.fade_out_ms);
        h = hash_u8(h, self.target_bit_depth as u8);
        h = hash_u8(h, self.dither as u8);
        h = hash_u8(h, self.normalize_mode as u8);
        h = hash_u64(h, self.normalize_target_db.to_bits());
        h = hash_u8(h, self.channel_mode as u8);
        h = hash_u8(h, self.effect_scope as u8);
        h = hash_u8(h, u8::from(self.preserve_clip_gain));
        h = hash_u8(h, u8::from(self.preserve_automation_baked));
        h = hash_u8(h, u8::from(self.bypass_master_bus));
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRegionSpec {
    pub region_id: String,
    pub track_id: String,
    pub start_frame: u64,
    pub end_frame: u64,
    pub channels: u16,
    pub has_tail_fx: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BounceRequest {
    pub request_id: String,
    pub target_track_id: String,
    pub create_new_track: bool,
    pub regions: Vec<SourceRegionSpec>,
    pub selection_start_frame: Option<u64>,
    pub selection_end_frame: Option<u64>,
    pub config: BounceInPlaceConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedSourceDisposition {
    pub region_id: String,
    pub track_id: String,
    pub handling: SourceHandling,
    pub start_frame: u64,
    pub end_frame: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BounceExecutionPlan {
    pub request_id: String,
    pub target_track_id: String,
    pub create_new_track: bool,
    pub render_start_frame: u64,
    pub content_end_frame: u64,
    pub render_end_frame: u64,
    pub content_frames: u64,
    pub tail_budget_frames: u64,
    pub total_budget_frames: u64,
    pub fade_out_frames: u64,
    pub silence_hold_frames: u64,
    pub source_channels: u16,
    pub target_channels: u16,
    pub estimated_bytes: u64,
    pub any_tail_fx: bool,
    pub dispositions: Vec<PlannedSourceDisposition>,
    pub config: BounceInPlaceConfig,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TailTrimReport {
    pub trimmed_samples: Vec<f32>,
    pub channels: u16,
    pub content_frames: u64,
    pub input_total_frames: u64,
    pub detected_tail_frames: u64,
    pub kept_tail_frames: u64,
    pub trimmed_frames: u64,
    pub output_total_frames: u64,
    pub applied_fade_frames: u64,
    pub peak_db_before: f64,
    pub peak_db_after: f64,
    pub applied_gain_db: f64,
    pub stop_reason: TailStopReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BounceAuditReport {
    pub request_id: String,
    pub findings: Vec<AuditFinding>,
    pub warning_count: usize,
    pub info_count: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BatchBounceManifest {
    plans: BTreeMap<String, BounceExecutionPlan>,
}

impl BatchBounceManifest {
    pub fn new() -> Self {
        Self {
            plans: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, plan: BounceExecutionPlan) -> Result<(), BounceSpecError> {
        if self.plans.contains_key(&plan.request_id) {
            return Err(BounceSpecError::DuplicatePlanId(plan.request_id));
        }
        self.plans.insert(plan.request_id.clone(), plan);
        Ok(())
    }

    pub fn remove(&mut self, request_id: &str) -> Result<BounceExecutionPlan, BounceSpecError> {
        match self.plans.remove(request_id) {
            Some(plan) => Ok(plan),
            None => Err(BounceSpecError::MissingPlanId(request_id.to_string())),
        }
    }

    pub fn get(&self, request_id: &str) -> Option<&BounceExecutionPlan> {
        self.plans.get(request_id)
    }

    pub fn len(&self) -> usize {
        self.plans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plans.is_empty()
    }

    pub fn total_estimated_bytes(&self) -> u64 {
        let mut total = 0u64;
        for plan in self.plans.values() {
            total = total.saturating_add(plan.estimated_bytes);
        }
        total
    }

    pub fn total_budget_frames(&self) -> u64 {
        let mut total = 0u64;
        for plan in self.plans.values() {
            total = total.saturating_add(plan.total_budget_frames);
        }
        total
    }

    pub fn ordered_ids(&self) -> Vec<String> {
        self.plans.keys().cloned().collect()
    }

    pub fn manifest_fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET;
        for (id, plan) in &self.plans {
            h = hash_str(h, id);
            h = hash_u64(h, plan.fingerprint);
        }
        h
    }
}

pub fn plan_bounce_in_place(
    request: &BounceRequest,
) -> Result<BounceExecutionPlan, BounceSpecError> {
    if request.request_id.trim().is_empty() {
        return Err(BounceSpecError::EmptyIdentifier(String::from("request_id")));
    }
    if request.target_track_id.trim().is_empty() {
        return Err(BounceSpecError::EmptyIdentifier(String::from(
            "target_track_id",
        )));
    }
    request.config.validate()?;
    if request.regions.is_empty() {
        return Err(BounceSpecError::NoSourceRegions);
    }

    let mut seen_ids = BTreeSet::new();
    let mut base_channels = 0u16;
    let mut min_start = u64::MAX;
    let mut max_end = 0u64;
    let mut any_tail_fx = false;
    let mut ordered_regions: BTreeMap<(u64, String), &SourceRegionSpec> = BTreeMap::new();

    for region in &request.regions {
        if region.region_id.trim().is_empty() {
            return Err(BounceSpecError::EmptyIdentifier(String::from("region_id")));
        }
        if region.track_id.trim().is_empty() {
            return Err(BounceSpecError::EmptyIdentifier(String::from("track_id")));
        }
        if !seen_ids.insert(region.region_id.clone()) {
            return Err(BounceSpecError::DuplicateRegionId(region.region_id.clone()));
        }
        if region.end_frame <= region.start_frame {
            return Err(BounceSpecError::InvalidTimeRange {
                start: region.start_frame,
                end: region.end_frame,
            });
        }
        if region.channels == 0 || region.channels > MAX_CHANNELS {
            return Err(BounceSpecError::InvalidChannelCount(region.channels));
        }
        if base_channels == 0 {
            base_channels = region.channels;
        } else if region.channels != base_channels {
            return Err(BounceSpecError::ChannelMismatch {
                region_id: region.region_id.clone(),
                found: region.channels,
                base: base_channels,
            });
        }
        if region.start_frame < min_start {
            min_start = region.start_frame;
        }
        if region.end_frame > max_end {
            max_end = region.end_frame;
        }
        if region.has_tail_fx {
            any_tail_fx = true;
        }
        ordered_regions.insert((region.start_frame, region.region_id.clone()), region);
    }

    let (render_start_frame, content_end_frame) = match request.config.scope {
        BounceScope::TimeSelection => {
            match (request.selection_start_frame, request.selection_end_frame) {
                (Some(s), Some(e)) => {
                    if e <= s {
                        return Err(BounceSpecError::InvalidTimeRange { start: s, end: e });
                    }
                    (s, e)
                }
                _ => return Err(BounceSpecError::InvalidSelectionRange),
            }
        }
        BounceScope::SelectedRegions | BounceScope::TrackFull => (min_start, max_end),
    };

    let target_channels = request.config.effective_channel_count(base_channels)?;
    let content_frames = content_end_frame.saturating_sub(render_start_frame);
    let tail_budget_frames = request.config.tail_budget_frames();
    let total_budget_frames = content_frames.saturating_add(tail_budget_frames);
    let render_end_frame = render_start_frame.saturating_add(total_budget_frames);
    let fade_out_frames = match request.config.tail_edge_mode {
        TailTrimEdgeMode::HardCut => 0,
        _ => request.config.ms_to_frames(request.config.fade_out_ms),
    };
    let silence_hold_frames = request.config.ms_to_frames(request.config.silence_hold_ms);

    let bytes_per_frame = request
        .config
        .target_bit_depth
        .bytes_per_sample()
        .saturating_mul(target_channels as u64);
    let estimated_bytes = total_budget_frames.saturating_mul(bytes_per_frame);

    let mut dispositions = Vec::with_capacity(ordered_regions.len());
    for region in ordered_regions.values() {
        dispositions.push(PlannedSourceDisposition {
            region_id: region.region_id.clone(),
            track_id: region.track_id.clone(),
            handling: request.config.source_handling,
            start_frame: region.start_frame,
            end_frame: region.end_frame,
        });
    }

    let mut h = FNV_OFFSET;
    h = hash_str(h, &request.request_id);
    h = hash_str(h, &request.target_track_id);
    h = hash_u8(h, u8::from(request.create_new_track));
    h = hash_u64(h, render_start_frame);
    h = hash_u64(h, content_end_frame);
    h = hash_u64(h, tail_budget_frames);
    h = hash_u16(h, target_channels);
    h = hash_u64(h, request.config.fingerprint_fnv64());
    for d in &dispositions {
        h = hash_str(h, &d.region_id);
        h = hash_u8(h, d.handling as u8);
    }

    Ok(BounceExecutionPlan {
        request_id: request.request_id.clone(),
        target_track_id: request.target_track_id.clone(),
        create_new_track: request.create_new_track,
        render_start_frame,
        content_end_frame,
        render_end_frame,
        content_frames,
        tail_budget_frames,
        total_budget_frames,
        fade_out_frames,
        silence_hold_frames,
        source_channels: base_channels,
        target_channels,
        estimated_bytes,
        any_tail_fx,
        dispositions,
        config: request.config.clone(),
        fingerprint: h,
    })
}

pub fn audit_bounce_plan(plan: &BounceExecutionPlan) -> BounceAuditReport {
    let mut findings = Vec::new();
    if matches!(plan.config.source_handling, SourceHandling::DeleteOriginal) {
        findings.push(AuditFinding {
            severity: AuditSeverity::Warning,
            code: AuditCode::SourceDeleteRisk,
            detail_zh: String::from("源片段将被直接删除，建议优先使用静音或保留模式以确保可回退"),
        });
    }
    if plan.config.target_bit_depth.is_float() && !matches!(plan.config.dither, DitherOption::None)
    {
        findings.push(AuditFinding {
            severity: AuditSeverity::Warning,
            code: AuditCode::DitherWithFloatOutput,
            detail_zh: String::from("浮点目标位深无需添加抖动，建议将抖动设为关闭"),
        });
    }
    if plan.estimated_bytes >= HIGH_MEMORY_WARN_BYTES {
        findings.push(AuditFinding {
            severity: AuditSeverity::Warning,
            code: AuditCode::LongTailMemoryUsage,
            detail_zh: format!(
                "预估未压缩体积约 {} MB，请确认磁盘与内存余量充足",
                plan.estimated_bytes / (1024 * 1024)
            ),
        });
    }
    if plan.tail_budget_frames > 0 && plan.fade_out_frames > plan.tail_budget_frames {
        findings.push(AuditFinding {
            severity: AuditSeverity::Warning,
            code: AuditCode::FadeExceedsTailBudget,
            detail_zh: String::from("尾音淡出长度大于尾音预算长度，淡出将自动向前夹紧至主体边界"),
        });
    }
    if matches!(
        plan.config.effect_scope,
        EffectChainScope::IncludeInsertAndSend
    ) && matches!(plan.config.source_handling, SourceHandling::ReplaceInPlace)
    {
        findings.push(AuditFinding {
            severity: AuditSeverity::Warning,
            code: AuditCode::SendEffectsWithInPlace,
            detail_zh: String::from("原地替换同时烘焙发送效果器可能导致干湿双倍叠加"),
        });
    }
    if matches!(plan.config.effect_scope, EffectChainScope::PreFaderDry)
        && !matches!(plan.config.normalize_mode, NormalizeMode::Off)
    {
        findings.push(AuditFinding {
            severity: AuditSeverity::Info,
            code: AuditCode::NormalizeDisabledForDry,
            detail_zh: String::from("推子前干声冻结场景启用了归一化，请注意增益一致性"),
        });
    }

    let mut warning_count = 0usize;
    let mut info_count = 0usize;
    for f in &findings {
        match f.severity {
            AuditSeverity::Warning => warning_count += 1,
            AuditSeverity::Info => info_count += 1,
        }
    }

    BounceAuditReport {
        request_id: plan.request_id.clone(),
        findings,
        warning_count,
        info_count,
    }
}

pub fn analyze_and_trim_tail(
    interleaved: &[f32],
    channels: u16,
    content_frames: u64,
    config: &BounceInPlaceConfig,
) -> Result<TailTrimReport, BounceSpecError> {
    config.validate()?;
    if channels == 0 || channels > MAX_CHANNELS {
        return Err(BounceSpecError::InvalidChannelCount(channels));
    }
    let ch = channels as usize;
    if !interleaved.len().is_multiple_of(ch) {
        return Err(BounceSpecError::InvalidBufferLength {
            len: interleaved.len(),
            channels,
        });
    }
    for (idx, sample) in interleaved.iter().enumerate() {
        if !sample.is_finite() {
            return Err(BounceSpecError::NonFiniteSample { index: idx });
        }
    }

    let total_frames = (interleaved.len() / ch) as u64;
    if content_frames > total_frames {
        return Err(BounceSpecError::ContentExceedsBuffer {
            content_frames,
            total_frames,
        });
    }

    let available_tail = total_frames - content_frames;
    let threshold_lin = db_to_linear(config.silence_threshold_db);
    let hold_frames = config.ms_to_frames(config.silence_hold_ms);

    let (kept_tail_frames, stop_reason) = match config.tail_mode {
        TailHandlingMode::CutAtRegionEnd => (0, TailStopReason::CutAtEnd),
        TailHandlingMode::IncludeFixedTail => {
            if available_tail == 0 {
                (0, TailStopReason::NoTailSamples)
            } else {
                let fixed_frames = config.ms_to_frames(config.fixed_tail_ms);
                let kept = fixed_frames.min(available_tail);
                (kept, TailStopReason::FixedLimitReached)
            }
        }
        TailHandlingMode::AutoDetectSilence | TailHandlingMode::HybridCap => {
            if available_tail == 0 {
                (0, TailStopReason::NoTailSamples)
            } else {
                let max_frames = config.ms_to_frames(config.max_tail_ms).min(available_tail);
                let min_kept = if matches!(config.tail_mode, TailHandlingMode::HybridCap) {
                    config.ms_to_frames(config.fixed_tail_ms).min(max_frames)
                } else {
                    0
                };
                detect_tail_frames(
                    interleaved,
                    ch,
                    content_frames,
                    max_frames,
                    min_kept,
                    threshold_lin,
                    hold_frames,
                )
            }
        }
    };

    let output_total_frames = content_frames.saturating_add(kept_tail_frames);
    let output_samples_len = (output_total_frames as usize).saturating_mul(ch);
    let mut trimmed = interleaved[..output_samples_len].to_vec();

    let peak_before_lin = compute_peak_linear(&trimmed);
    let peak_db_before = linear_to_db(peak_before_lin);

    let raw_fade_frames = match config.tail_edge_mode {
        TailTrimEdgeMode::HardCut => 0,
        _ => config.ms_to_frames(config.fade_out_ms),
    };
    let applied_fade_frames = raw_fade_frames.min(output_total_frames);
    if applied_fade_frames > 0 {
        apply_fade_out(
            &mut trimmed,
            ch,
            output_total_frames as usize,
            applied_fade_frames as usize,
            config.tail_edge_mode,
        );
    }

    let applied_gain_db = match config.normalize_mode {
        NormalizeMode::Off => 0.0,
        NormalizeMode::PeakDb | NormalizeMode::TruePeakDb => {
            let post_fade_peak = compute_peak_linear(&trimmed);
            if post_fade_peak <= SILENCE_FLOOR_LINEAR {
                0.0
            } else {
                let current_db = linear_to_db(post_fade_peak);
                let target_db = if matches!(config.normalize_mode, NormalizeMode::TruePeakDb) {
                    config.normalize_target_db - 0.3
                } else {
                    config.normalize_target_db
                };
                let gain_db = (target_db - current_db).clamp(-MAX_NORM_GAIN_DB, MAX_NORM_GAIN_DB);
                let gain_lin = db_to_linear(gain_db) as f32;
                for s in &mut trimmed {
                    *s *= gain_lin;
                }
                gain_db
            }
        }
        NormalizeMode::RmsDb => {
            let rms = compute_rms_linear(&trimmed);
            if rms <= SILENCE_FLOOR_LINEAR {
                0.0
            } else {
                let current_db = linear_to_db(rms);
                let gain_db = (config.normalize_target_db - current_db)
                    .clamp(-MAX_NORM_GAIN_DB, MAX_NORM_GAIN_DB);
                let gain_lin = db_to_linear(gain_db) as f32;
                for s in &mut trimmed {
                    *s *= gain_lin;
                }
                gain_db
            }
        }
    };

    let peak_after_lin = compute_peak_linear(&trimmed);
    let peak_db_after = linear_to_db(peak_after_lin);
    let trimmed_frames = total_frames.saturating_sub(output_total_frames);

    Ok(TailTrimReport {
        trimmed_samples: trimmed,
        channels,
        content_frames,
        input_total_frames: total_frames,
        detected_tail_frames: available_tail,
        kept_tail_frames,
        trimmed_frames,
        output_total_frames,
        applied_fade_frames,
        peak_db_before,
        peak_db_after,
        applied_gain_db,
        stop_reason,
    })
}

fn detect_tail_frames(
    interleaved: &[f32],
    ch: usize,
    content_frames: u64,
    max_frames: u64,
    min_kept: u64,
    threshold_lin: f64,
    hold_frames: u64,
) -> (u64, TailStopReason) {
    let mut consecutive_silent = 0u64;
    let mut last_active_offset = min_kept;
    let mut offset = 0u64;
    while offset < max_frames {
        let frame_idx = (content_frames + offset) as usize;
        let base = frame_idx * ch;
        let mut frame_peak = 0.0f64;
        for c in 0..ch {
            let v = (interleaved[base + c] as f64).abs();
            if v > frame_peak {
                frame_peak = v;
            }
        }
        if frame_peak > threshold_lin {
            consecutive_silent = 0;
            last_active_offset = (offset + 1).max(min_kept);
        } else {
            consecutive_silent = consecutive_silent.saturating_add(1);
            if offset + 1 >= min_kept && consecutive_silent >= hold_frames {
                let keep = last_active_offset.min(max_frames);
                return (keep, TailStopReason::SilenceHoldElapsed);
            }
        }
        offset += 1;
    }
    (
        last_active_offset.min(max_frames),
        TailStopReason::MaxCapReached,
    )
}

fn apply_fade_out(
    samples: &mut [f32],
    ch: usize,
    total_frames: usize,
    fade_frames: usize,
    mode: TailTrimEdgeMode,
) {
    let start_frame = total_frames.saturating_sub(fade_frames);
    let denom = if fade_frames <= 1 {
        1.0
    } else {
        (fade_frames - 1) as f64
    };
    for i in 0..fade_frames {
        let t = (i as f64) / denom;
        let gain = match mode {
            TailTrimEdgeMode::HardCut => 1.0,
            TailTrimEdgeMode::LinearFadeOut => 1.0 - t,
            TailTrimEdgeMode::EqualPowerFadeOut => (t * core::f64::consts::FRAC_PI_2).cos(),
            TailTrimEdgeMode::ExponentialFadeOut => (-6.0 * t).exp() * (1.0 - t),
        } as f32;
        let frame_base = (start_frame + i) * ch;
        for c in 0..ch {
            samples[frame_base + c] *= gain;
        }
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if linear <= SILENCE_FLOOR_LINEAR {
        MIN_THRESHOLD_DB
    } else {
        20.0 * linear.log10()
    }
}

fn compute_peak_linear(samples: &[f32]) -> f64 {
    let mut peak = 0.0f64;
    for &s in samples {
        let a = (s as f64).abs();
        if a > peak {
            peak = a;
        }
    }
    peak
}

fn compute_rms_linear(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum_sq = 0.0f64;
    for &s in samples {
        let v = s as f64;
        sum_sq += v * v;
    }
    (sum_sq / (samples.len() as f64)).sqrt()
}

fn hash_u8(mut h: u64, v: u8) -> u64 {
    h ^= v as u64;
    h.wrapping_mul(FNV_PRIME)
}

fn hash_u16(h: u64, v: u16) -> u64 {
    let bytes = v.to_le_bytes();
    hash_u8(hash_u8(h, bytes[0]), bytes[1])
}

fn hash_u32(mut h: u64, v: u32) -> u64 {
    for b in v.to_le_bytes() {
        h = hash_u8(h, b);
    }
    h
}

fn hash_u64(mut h: u64, v: u64) -> u64 {
    for b in v.to_le_bytes() {
        h = hash_u8(h, b);
    }
    h
}

fn hash_str(mut h: u64, s: &str) -> u64 {
    for b in s.as_bytes() {
        h = hash_u8(h, *b);
    }
    hash_u8(h, 0xff)
}

#[cfg(test)]
mod tests;
