use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TrackId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PluginInstanceId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ClipId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct AutomationLaneId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SendBusId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct FreezeArtifactId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SessionRevision(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SampleRateHz(pub u32);

impl SampleRateHz {
    pub fn validate(self) -> Result<Self, FreezeSpecError> {
        if self.0 < 8_000 || self.0 > 768_000 {
            return Err(FreezeSpecError::InvalidSampleRate {
                sample_rate_hz: self.0,
            });
        }
        Ok(self)
    }

    pub fn ms_to_samples_ceil(self, duration_ms: u32) -> u64 {
        let num = (u128::from(duration_ms))
            .saturating_mul(u128::from(self.0))
            .saturating_add(999);
        let samples = num / 1_000;
        if samples > u128::from(u64::MAX) {
            u64::MAX
        } else {
            samples as u64
        }
    }

    pub fn samples_to_ms_ceil(self, samples: u64) -> u32 {
        if self.0 == 0 {
            return 0;
        }
        let num = u128::from(samples)
            .saturating_mul(1_000)
            .saturating_add(u128::from(self.0 - 1));
        let ms = num / u128::from(self.0);
        if ms > u128::from(u32::MAX) {
            u32::MAX
        } else {
            ms as u32
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
    AmbisonicsFirstOrder,
}

impl ChannelLayout {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::AmbisonicsFirstOrder => 4,
        }
    }

    pub fn tag_code(self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 5,
            Self::Surround71 => 6,
            Self::AmbisonicsFirstOrder => 7,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FreezeDepthMode {
    InstrumentOnly,
    ThroughSlot { max_insert_slot: u16 },
    PreFaderInserts,
    FullChannelStrip,
}

impl FreezeDepthMode {
    pub fn includes_insert_slot(self, slot_index: u16, is_post_fader: bool) -> bool {
        match self {
            Self::InstrumentOnly => false,
            Self::ThroughSlot { max_insert_slot } => {
                !is_post_fader && slot_index <= max_insert_slot
            }
            Self::PreFaderInserts => !is_post_fader,
            Self::FullChannelStrip => true,
        }
    }

    pub fn includes_fader_and_pan(self) -> bool {
        matches!(self, Self::FullChannelStrip)
    }

    pub fn tag_code(self) -> u64 {
        match self {
            Self::InstrumentOnly => 1,
            Self::ThroughSlot { max_insert_slot } => 10_000 + u64::from(max_insert_slot),
            Self::PreFaderInserts => 2,
            Self::FullChannelStrip => 3,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TailMeasurementMode {
    FixedDurationMs,
    PluginReportedPlusMargin,
    EnergyThresholdDecay,
    HybridCapped,
}

impl TailMeasurementMode {
    pub fn tag_code(self) -> u8 {
        match self {
            Self::FixedDurationMs => 1,
            Self::PluginReportedPlusMargin => 2,
            Self::EnergyThresholdDecay => 3,
            Self::HybridCapped => 4,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TailTruncationPolicy {
    FadeOutAtCap,
    HardCutAtCap,
    RejectOverflow,
    ExtendWithinHeadroom,
}

impl TailTruncationPolicy {
    pub fn tag_code(self) -> u8 {
        match self {
            Self::FadeOutAtCap => 1,
            Self::HardCutAtCap => 2,
            Self::RejectOverflow => 3,
            Self::ExtendWithinHeadroom => 4,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PluginTailCategory {
    DryProcessor,
    DelayLine,
    AlgorithmicReverb,
    ConvolutionReverb,
    InstrumentRelease,
    NonlinearFeedback,
    InfiniteHold,
}

impl PluginTailCategory {
    pub fn tag_code(self) -> u8 {
        match self {
            Self::DryProcessor => 1,
            Self::DelayLine => 2,
            Self::AlgorithmicReverb => 3,
            Self::ConvolutionReverb => 4,
            Self::InstrumentRelease => 5,
            Self::NonlinearFeedback => 6,
            Self::InfiniteHold => 7,
        }
    }

    pub fn is_time_stretching(self) -> bool {
        !matches!(self, Self::DryProcessor)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FreezeSpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidSampleSpan {
        start_sample: u64,
        end_sample: u64,
    },
    InvalidTailPolicy {
        reason: String,
    },
    InvalidBytesPerSample {
        bytes_per_sample: u8,
    },
    DuplicatePluginSlot {
        track_id: TrackId,
        slot_index: u16,
    },
    InvalidFeedbackRatio {
        plugin_id: PluginInstanceId,
        feedback_ratio_permille: u16,
    },
    InfiniteTailRejected {
        track_id: TrackId,
        plugin_id: PluginInstanceId,
    },
    TailBudgetOverflowRejected {
        track_id: TrackId,
        required_tail_ms: u32,
        max_tail_ms: u32,
    },
    DiskBudgetExceeded {
        track_id: TrackId,
        estimated_bytes: u64,
        max_bytes: u64,
    },
    TrackNotFound {
        track_id: TrackId,
    },
    ArtifactNotFound {
        artifact_id: FreezeArtifactId,
    },
    DuplicateArtifactId {
        artifact_id: FreezeArtifactId,
    },
    DependencyCycleDetected {
        cycle_path: Vec<TrackId>,
    },
    SelfDependencyForbidden {
        track_id: TrackId,
    },
    InvalidProbeBlock {
        reason: String,
    },
}

impl fmt::Display for FreezeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率超出合法范围（8000 至 768000 赫兹）：当前值为 {} 赫兹",
                sample_rate_hz
            ),
            Self::InvalidSampleSpan {
                start_sample,
                end_sample,
            } => write!(
                f,
                "渲染采样区间非法：起始采样点 {} 大于结束采样点 {}",
                start_sample, end_sample
            ),
            Self::InvalidTailPolicy { reason } => {
                write!(f, "尾音预算策略参数无效：{}", reason)
            }
            Self::InvalidBytesPerSample { bytes_per_sample } => write!(
                f,
                "每采样字节数非法：仅支持 2、3、4 或 8 字节，当前值为 {}",
                bytes_per_sample
            ),
            Self::DuplicatePluginSlot {
                track_id,
                slot_index,
            } => write!(f, "轨道 {} 存在重复插件槽位索引 {}", track_id.0, slot_index),
            Self::InvalidFeedbackRatio {
                plugin_id,
                feedback_ratio_permille,
            } => write!(
                f,
                "插件 {} 的反馈系数千分比超出 0 至 1000 范围：当前值为 {}",
                plugin_id.0, feedback_ratio_permille
            ),
            Self::InfiniteTailRejected {
                track_id,
                plugin_id,
            } => write!(
                f,
                "轨道 {} 包含无限尾音插件 {}，当前截断策略禁止渲染无限尾音",
                track_id.0, plugin_id.0
            ),
            Self::TailBudgetOverflowRejected {
                track_id,
                required_tail_ms,
                max_tail_ms,
            } => write!(
                f,
                "轨道 {} 所需尾音时长 {} 毫秒超出硬上限 {} 毫秒，已按策略拒绝冻结",
                track_id.0, required_tail_ms, max_tail_ms
            ),
            Self::DiskBudgetExceeded {
                track_id,
                estimated_bytes,
                max_bytes,
            } => write!(
                f,
                "轨道 {} 预估冻结文件大小 {} 字节超出单轨磁盘预算 {} 字节",
                track_id.0, estimated_bytes, max_bytes
            ),
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到目标轨道 {}", track_id.0)
            }
            Self::ArtifactNotFound { artifact_id } => {
                write!(f, "未找到冻结产物 {}", artifact_id.0)
            }
            Self::DuplicateArtifactId { artifact_id } => {
                write!(f, "冻结产物编号 {} 已存在，禁止重复注册", artifact_id.0)
            }
            Self::DependencyCycleDetected { cycle_path } => {
                let ids: Vec<String> = cycle_path.iter().map(|t| t.0.to_string()).collect();
                write!(f, "检测到轨道冻结依赖环路：{}", ids.join(" -> "))
            }
            Self::SelfDependencyForbidden { track_id } => {
                write!(f, "轨道 {} 禁止将自身声明为冻结上游依赖", track_id.0)
            }
            Self::InvalidProbeBlock { reason } => {
                write!(f, "尾音衰减探测分块参数无效：{}", reason)
            }
        }
    }
}

impl std::error::Error for FreezeSpecError {}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TailBudgetPolicy {
    pub mode: TailMeasurementMode,
    pub truncation: TailTruncationPolicy,
    pub fixed_tail_ms: u32,
    pub silence_threshold_db_tenths: i32,
    pub silence_hold_ms: u32,
    pub safety_margin_ms: u32,
    pub fade_out_ms: u32,
    pub max_tail_ms: u32,
    pub emergency_headroom_ms: u32,
    pub max_disk_bytes_per_track: u64,
    pub bytes_per_sample: u8,
}

impl TailBudgetPolicy {
    pub fn studio_default() -> Self {
        Self {
            mode: TailMeasurementMode::HybridCapped,
            truncation: TailTruncationPolicy::FadeOutAtCap,
            fixed_tail_ms: 4_000,
            silence_threshold_db_tenths: -720,
            silence_hold_ms: 250,
            safety_margin_ms: 150,
            fade_out_ms: 60,
            max_tail_ms: 30_000,
            emergency_headroom_ms: 5_000,
            max_disk_bytes_per_track: 512 * 1024 * 1024,
            bytes_per_sample: 4,
        }
    }

    pub fn live_tight_budget() -> Self {
        Self {
            mode: TailMeasurementMode::PluginReportedPlusMargin,
            truncation: TailTruncationPolicy::FadeOutAtCap,
            fixed_tail_ms: 1_500,
            silence_threshold_db_tenths: -600,
            silence_hold_ms: 120,
            safety_margin_ms: 80,
            fade_out_ms: 30,
            max_tail_ms: 8_000,
            emergency_headroom_ms: 1_000,
            max_disk_bytes_per_track: 128 * 1024 * 1024,
            bytes_per_sample: 3,
        }
    }

    pub fn mastering_long_reverb() -> Self {
        Self {
            mode: TailMeasurementMode::EnergyThresholdDecay,
            truncation: TailTruncationPolicy::ExtendWithinHeadroom,
            fixed_tail_ms: 8_000,
            silence_threshold_db_tenths: -960,
            silence_hold_ms: 400,
            safety_margin_ms: 250,
            fade_out_ms: 120,
            max_tail_ms: 60_000,
            emergency_headroom_ms: 15_000,
            max_disk_bytes_per_track: 1_024 * 1024 * 1024,
            bytes_per_sample: 4,
        }
    }

    pub fn validate(&self) -> Result<(), FreezeSpecError> {
        if !matches!(self.bytes_per_sample, 2 | 3 | 4 | 8) {
            return Err(FreezeSpecError::InvalidBytesPerSample {
                bytes_per_sample: self.bytes_per_sample,
            });
        }
        if self.silence_threshold_db_tenths > -180 || self.silence_threshold_db_tenths < -1_440 {
            return Err(FreezeSpecError::InvalidTailPolicy {
                reason: String::from(
                    "静默判定阈值须位于 -144.0 分贝至 -18.0 分贝之间（即 -1440 至 -180）",
                ),
            });
        }
        if self.max_tail_ms == 0 || self.max_tail_ms > 300_000 {
            return Err(FreezeSpecError::InvalidTailPolicy {
                reason: String::from("尾音硬上限须位于 1 毫秒至 300000 毫秒之间"),
            });
        }
        if self.fade_out_ms > self.max_tail_ms {
            return Err(FreezeSpecError::InvalidTailPolicy {
                reason: String::from("尾音淡出时长不得大于尾音硬上限"),
            });
        }
        if self.silence_hold_ms == 0 || self.silence_hold_ms > self.max_tail_ms {
            return Err(FreezeSpecError::InvalidTailPolicy {
                reason: String::from("静默持续确认窗口须大于 0 且不得超过尾音硬上限"),
            });
        }
        if self.max_disk_bytes_per_track < 65_536 {
            return Err(FreezeSpecError::InvalidTailPolicy {
                reason: String::from("单轨冻结磁盘预算不得小于 65536 字节"),
            });
        }
        Ok(())
    }

    pub fn policy_digest(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        hasher.write_u8(self.mode.tag_code());
        hasher.write_u8(self.truncation.tag_code());
        hasher.write_u32(self.fixed_tail_ms);
        hasher.write_i32(self.silence_threshold_db_tenths);
        hasher.write_u32(self.silence_hold_ms);
        hasher.write_u32(self.safety_margin_ms);
        hasher.write_u32(self.fade_out_ms);
        hasher.write_u32(self.max_tail_ms);
        hasher.write_u32(self.emergency_headroom_ms);
        hasher.write_u64(self.max_disk_bytes_per_track);
        hasher.write_u8(self.bytes_per_sample);
        hasher.finish()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PluginTailProfile {
    pub plugin_id: PluginInstanceId,
    pub slot_index: u16,
    pub is_post_fader: bool,
    pub category: PluginTailCategory,
    pub reported_tail_ms: u32,
    pub estimated_rt60_ms: u32,
    pub feedback_ratio_permille: u16,
    pub latency_samples: u32,
    pub bypassed: bool,
    pub is_infinite_tail: bool,
    pub state_digest: u64,
}

impl PluginTailProfile {
    pub fn validate(&self) -> Result<(), FreezeSpecError> {
        if self.feedback_ratio_permille > 1_000 {
            return Err(FreezeSpecError::InvalidFeedbackRatio {
                plugin_id: self.plugin_id,
                feedback_ratio_permille: self.feedback_ratio_permille,
            });
        }
        Ok(())
    }

    pub fn effective_decay_ms(&self, threshold_db_tenths: i32) -> u32 {
        if self.bypassed || !self.category.is_time_stretching() {
            return 0;
        }
        let abs_db_tenths = threshold_db_tenths.unsigned_abs();
        let rt60_scaled = if self.estimated_rt60_ms > 0 {
            let scaled = (u64::from(self.estimated_rt60_ms)
                .saturating_mul(u64::from(abs_db_tenths))
                .saturating_add(599))
                / 600;
            if scaled > u64::from(u32::MAX) {
                u32::MAX
            } else {
                scaled as u32
            }
        } else {
            0
        };
        let feedback_boost = if self.feedback_ratio_permille >= 850 && self.reported_tail_ms > 0 {
            let factor = u64::from(self.feedback_ratio_permille - 800);
            let boost = (u64::from(self.reported_tail_ms).saturating_mul(factor)) / 200;
            if boost > u64::from(u32::MAX) {
                u32::MAX
            } else {
                boost as u32
            }
        } else {
            0
        };
        let reported_with_boost = self.reported_tail_ms.saturating_add(feedback_boost);
        if rt60_scaled > reported_with_boost {
            rt60_scaled
        } else {
            reported_with_boost
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TailBudgetWarning {
    InfiniteTailCapped {
        plugin_id: PluginInstanceId,
        applied_cap_ms: u32,
    },
    TailTruncatedWithFade {
        required_tail_ms: u32,
        capped_tail_ms: u32,
        fade_out_ms: u32,
    },
    TailHardCut {
        required_tail_ms: u32,
        capped_tail_ms: u32,
    },
    TailExtendedIntoHeadroom {
        required_tail_ms: u32,
        extended_tail_ms: u32,
    },
    NoFrozenPluginsMatched {
        depth_mode: FreezeDepthMode,
    },
}

impl fmt::Display for TailBudgetWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InfiniteTailCapped {
                plugin_id,
                applied_cap_ms,
            } => write!(
                f,
                "插件 {} 声明无限尾音，已按上限 {} 毫秒截断",
                plugin_id.0, applied_cap_ms
            ),
            Self::TailTruncatedWithFade {
                required_tail_ms,
                capped_tail_ms,
                fade_out_ms,
            } => write!(
                f,
                "所需尾音 {} 毫秒超出预算，已截断至 {} 毫秒并附加 {} 毫秒淡出",
                required_tail_ms, capped_tail_ms, fade_out_ms
            ),
            Self::TailHardCut {
                required_tail_ms,
                capped_tail_ms,
            } => write!(
                f,
                "所需尾音 {} 毫秒超出预算，已按硬截断策略收敛至 {} 毫秒",
                required_tail_ms, capped_tail_ms
            ),
            Self::TailExtendedIntoHeadroom {
                required_tail_ms,
                extended_tail_ms,
            } => write!(
                f,
                "所需尾音 {} 毫秒超出常规上限，已启用应急余量延伸至 {} 毫秒",
                required_tail_ms, extended_tail_ms
            ),
            Self::NoFrozenPluginsMatched { depth_mode } => write!(
                f,
                "当前冻结深度 {:?} 下未命中任何启用中的插入插件，仅保留基础渲染区间",
                depth_mode
            ),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TailBudgetRequest {
    pub track_id: TrackId,
    pub sample_rate: SampleRateHz,
    pub channel_layout: ChannelLayout,
    pub depth_mode: FreezeDepthMode,
    pub content_start_sample: u64,
    pub content_end_sample: u64,
    pub instrument_release_tail_ms: u32,
    pub plugins: Vec<PluginTailProfile>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TailBudgetPlan {
    pub track_id: TrackId,
    pub sample_rate: SampleRateHz,
    pub channel_layout: ChannelLayout,
    pub depth_mode: FreezeDepthMode,
    pub content_start_sample: u64,
    pub content_end_sample: u64,
    pub render_end_sample: u64,
    pub raw_required_tail_ms: u32,
    pub budgeted_tail_ms: u32,
    pub tail_samples: u64,
    pub fade_out_samples: u64,
    pub pdc_preroll_samples: u64,
    pub total_render_samples: u64,
    pub estimated_disk_bytes: u64,
    pub capped: bool,
    pub overflow_ms: u32,
    pub frozen_plugin_ids: Vec<PluginInstanceId>,
    pub warnings: Vec<TailBudgetWarning>,
    pub plan_digest: u64,
}

pub fn compute_tail_budget_plan(
    request: &TailBudgetRequest,
    policy: &TailBudgetPolicy,
) -> Result<TailBudgetPlan, FreezeSpecError> {
    request.sample_rate.validate()?;
    policy.validate()?;
    if request.content_start_sample > request.content_end_sample {
        return Err(FreezeSpecError::InvalidSampleSpan {
            start_sample: request.content_start_sample,
            end_sample: request.content_end_sample,
        });
    }

    let mut seen_slots = BTreeSet::new();
    let mut ordered_plugins = request.plugins.clone();
    ordered_plugins.sort_by_key(|p| (p.is_post_fader, p.slot_index, p.plugin_id));
    for plugin in &ordered_plugins {
        plugin.validate()?;
        if !seen_slots.insert((plugin.is_post_fader, plugin.slot_index)) {
            return Err(FreezeSpecError::DuplicatePluginSlot {
                track_id: request.track_id,
                slot_index: plugin.slot_index,
            });
        }
    }

    let mut frozen_plugin_ids = Vec::new();
    let mut warnings = Vec::new();
    let mut pdc_preroll_samples: u64 = 0;
    let mut reported_sum_ms: u32 = request.instrument_release_tail_ms;
    let mut decay_sum_ms: u32 = request.instrument_release_tail_ms;
    let mut infinite_plugins = Vec::new();

    for plugin in &ordered_plugins {
        if !request
            .depth_mode
            .includes_insert_slot(plugin.slot_index, plugin.is_post_fader)
        {
            continue;
        }
        frozen_plugin_ids.push(plugin.plugin_id);
        if plugin.bypassed {
            continue;
        }
        pdc_preroll_samples = pdc_preroll_samples.saturating_add(u64::from(plugin.latency_samples));
        if plugin.is_infinite_tail || matches!(plugin.category, PluginTailCategory::InfiniteHold) {
            infinite_plugins.push(plugin.plugin_id);
            continue;
        }
        if plugin.category.is_time_stretching() {
            reported_sum_ms = reported_sum_ms.saturating_add(plugin.reported_tail_ms);
            decay_sum_ms = decay_sum_ms
                .saturating_add(plugin.effective_decay_ms(policy.silence_threshold_db_tenths));
        }
    }

    if frozen_plugin_ids.is_empty()
        && !matches!(request.depth_mode, FreezeDepthMode::InstrumentOnly)
    {
        warnings.push(TailBudgetWarning::NoFrozenPluginsMatched {
            depth_mode: request.depth_mode,
        });
    }

    if !infinite_plugins.is_empty() {
        if matches!(policy.truncation, TailTruncationPolicy::RejectOverflow) {
            return Err(FreezeSpecError::InfiniteTailRejected {
                track_id: request.track_id,
                plugin_id: infinite_plugins[0],
            });
        }
        for plugin_id in &infinite_plugins {
            warnings.push(TailBudgetWarning::InfiniteTailCapped {
                plugin_id: *plugin_id,
                applied_cap_ms: policy.max_tail_ms,
            });
        }
    }

    let raw_required_tail_ms = if !infinite_plugins.is_empty() {
        policy.max_tail_ms.saturating_add(policy.safety_margin_ms)
    } else {
        match policy.mode {
            TailMeasurementMode::FixedDurationMs => policy.fixed_tail_ms,
            TailMeasurementMode::PluginReportedPlusMargin => {
                if reported_sum_ms == 0 {
                    0
                } else {
                    reported_sum_ms.saturating_add(policy.safety_margin_ms)
                }
            }
            TailMeasurementMode::EnergyThresholdDecay => {
                if decay_sum_ms == 0 {
                    0
                } else {
                    decay_sum_ms
                        .saturating_add(policy.silence_hold_ms)
                        .saturating_add(policy.safety_margin_ms)
                }
            }
            TailMeasurementMode::HybridCapped => {
                let dominant = if decay_sum_ms > reported_sum_ms {
                    decay_sum_ms
                } else {
                    reported_sum_ms
                };
                if dominant == 0 {
                    0
                } else {
                    dominant
                        .saturating_add(policy.silence_hold_ms)
                        .saturating_add(policy.safety_margin_ms)
                }
            }
        }
    };

    let mut capped = false;
    let mut overflow_ms: u32 = 0;
    let mut applied_fade_ms: u32 = 0;
    let budgeted_tail_ms = if raw_required_tail_ms <= policy.max_tail_ms {
        raw_required_tail_ms
    } else {
        overflow_ms = raw_required_tail_ms - policy.max_tail_ms;
        match policy.truncation {
            TailTruncationPolicy::RejectOverflow => {
                return Err(FreezeSpecError::TailBudgetOverflowRejected {
                    track_id: request.track_id,
                    required_tail_ms: raw_required_tail_ms,
                    max_tail_ms: policy.max_tail_ms,
                });
            }
            TailTruncationPolicy::FadeOutAtCap => {
                capped = true;
                applied_fade_ms = policy.fade_out_ms;
                warnings.push(TailBudgetWarning::TailTruncatedWithFade {
                    required_tail_ms: raw_required_tail_ms,
                    capped_tail_ms: policy.max_tail_ms,
                    fade_out_ms: policy.fade_out_ms,
                });
                policy.max_tail_ms
            }
            TailTruncationPolicy::HardCutAtCap => {
                capped = true;
                warnings.push(TailBudgetWarning::TailHardCut {
                    required_tail_ms: raw_required_tail_ms,
                    capped_tail_ms: policy.max_tail_ms,
                });
                policy.max_tail_ms
            }
            TailTruncationPolicy::ExtendWithinHeadroom => {
                let hard_ceiling = policy
                    .max_tail_ms
                    .saturating_add(policy.emergency_headroom_ms);
                if raw_required_tail_ms <= hard_ceiling {
                    warnings.push(TailBudgetWarning::TailExtendedIntoHeadroom {
                        required_tail_ms: raw_required_tail_ms,
                        extended_tail_ms: raw_required_tail_ms,
                    });
                    raw_required_tail_ms
                } else {
                    capped = true;
                    applied_fade_ms = policy.fade_out_ms;
                    warnings.push(TailBudgetWarning::TailTruncatedWithFade {
                        required_tail_ms: raw_required_tail_ms,
                        capped_tail_ms: hard_ceiling,
                        fade_out_ms: policy.fade_out_ms,
                    });
                    hard_ceiling
                }
            }
        }
    };

    let tail_samples = request.sample_rate.ms_to_samples_ceil(budgeted_tail_ms);
    let fade_out_samples = request
        .sample_rate
        .ms_to_samples_ceil(applied_fade_ms)
        .min(tail_samples);
    let content_samples = request
        .content_end_sample
        .saturating_sub(request.content_start_sample);
    let total_render_samples = content_samples.saturating_add(tail_samples);
    let render_end_sample = request.content_end_sample.saturating_add(tail_samples);

    let bytes_per_frame = u64::from(request.channel_layout.channel_count())
        .saturating_mul(u64::from(policy.bytes_per_sample));
    let estimated_disk_bytes = total_render_samples.saturating_mul(bytes_per_frame);
    if estimated_disk_bytes > policy.max_disk_bytes_per_track {
        return Err(FreezeSpecError::DiskBudgetExceeded {
            track_id: request.track_id,
            estimated_bytes: estimated_disk_bytes,
            max_bytes: policy.max_disk_bytes_per_track,
        });
    }

    let mut hasher = Fnv1a64::new();
    hasher.write_u64(request.track_id.0);
    hasher.write_u32(request.sample_rate.0);
    hasher.write_u8(request.channel_layout.tag_code());
    hasher.write_u64(request.depth_mode.tag_code());
    hasher.write_u64(request.content_start_sample);
    hasher.write_u64(request.content_end_sample);
    hasher.write_u64(render_end_sample);
    hasher.write_u32(budgeted_tail_ms);
    hasher.write_u64(tail_samples);
    hasher.write_u64(fade_out_samples);
    hasher.write_u64(pdc_preroll_samples);
    hasher.write_u64(estimated_disk_bytes);
    hasher.write_u64(policy.policy_digest());
    for pid in &frozen_plugin_ids {
        hasher.write_u64(pid.0);
    }

    Ok(TailBudgetPlan {
        track_id: request.track_id,
        sample_rate: request.sample_rate,
        channel_layout: request.channel_layout,
        depth_mode: request.depth_mode,
        content_start_sample: request.content_start_sample,
        content_end_sample: request.content_end_sample,
        render_end_sample,
        raw_required_tail_ms,
        budgeted_tail_ms,
        tail_samples,
        fade_out_samples,
        pdc_preroll_samples,
        total_render_samples,
        estimated_disk_bytes,
        capped,
        overflow_ms,
        frozen_plugin_ids,
        warnings,
        plan_digest: hasher.finish(),
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TailProbeDecision {
    ContinueTail {
        rendered_tail_samples: u64,
        consecutive_silent_samples: u64,
    },
    StartFadeOut {
        rendered_tail_samples: u64,
        remaining_fade_samples: u64,
    },
    CompleteSilenceReached {
        trimmed_tail_samples: u64,
    },
    CompleteCapped {
        final_tail_samples: u64,
    },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TailDecayProbe {
    threshold_db_tenths: i32,
    silence_hold_samples: u64,
    max_tail_samples: u64,
    fade_out_samples: u64,
    rendered_tail_samples: u64,
    consecutive_silent_samples: u64,
    completed: bool,
}

impl TailDecayProbe {
    pub fn from_plan(
        plan: &TailBudgetPlan,
        policy: &TailBudgetPolicy,
    ) -> Result<Self, FreezeSpecError> {
        plan.sample_rate.validate()?;
        policy.validate()?;
        let silence_hold_samples = plan.sample_rate.ms_to_samples_ceil(policy.silence_hold_ms);
        Ok(Self {
            threshold_db_tenths: policy.silence_threshold_db_tenths,
            silence_hold_samples,
            max_tail_samples: plan.tail_samples,
            fade_out_samples: plan.fade_out_samples,
            rendered_tail_samples: 0,
            consecutive_silent_samples: 0,
            completed: false,
        })
    }

    pub fn feed_block(
        &mut self,
        block_samples: u64,
        block_peak_db_tenths: i32,
    ) -> Result<TailProbeDecision, FreezeSpecError> {
        if block_samples == 0 {
            return Err(FreezeSpecError::InvalidProbeBlock {
                reason: String::from("探测音频分块采样数必须大于 0"),
            });
        }
        if self.completed {
            return Err(FreezeSpecError::InvalidProbeBlock {
                reason: String::from("尾音探测器已收敛完成，禁止继续输入分块"),
            });
        }

        self.rendered_tail_samples = self.rendered_tail_samples.saturating_add(block_samples);

        if block_peak_db_tenths <= self.threshold_db_tenths {
            self.consecutive_silent_samples = self
                .consecutive_silent_samples
                .saturating_add(block_samples);
        } else {
            self.consecutive_silent_samples = 0;
        }

        if self.consecutive_silent_samples >= self.silence_hold_samples {
            self.completed = true;
            let trimmed = self
                .rendered_tail_samples
                .saturating_sub(self.consecutive_silent_samples)
                .saturating_add(self.silence_hold_samples)
                .min(self.max_tail_samples);
            return Ok(TailProbeDecision::CompleteSilenceReached {
                trimmed_tail_samples: trimmed,
            });
        }

        if self.rendered_tail_samples >= self.max_tail_samples {
            self.completed = true;
            return Ok(TailProbeDecision::CompleteCapped {
                final_tail_samples: self.max_tail_samples,
            });
        }

        let remaining = self.max_tail_samples - self.rendered_tail_samples;
        if self.fade_out_samples > 0 && remaining <= self.fade_out_samples {
            return Ok(TailProbeDecision::StartFadeOut {
                rendered_tail_samples: self.rendered_tail_samples,
                remaining_fade_samples: remaining,
            });
        }

        Ok(TailProbeDecision::ContinueTail {
            rendered_tail_samples: self.rendered_tail_samples,
            consecutive_silent_samples: self.consecutive_silent_samples,
        })
    }

    pub fn is_completed(&self) -> bool {
        self.completed
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ClipDigest {
    pub clip_id: ClipId,
    pub start_sample: u64,
    pub end_sample: u64,
    pub content_digest: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct AutomationLaneDigest {
    pub lane_id: AutomationLaneId,
    pub target_slot_index: Option<u16>,
    pub targets_post_fader: bool,
    pub targets_fader_or_pan: bool,
    pub curve_digest: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TrackFreezeSnapshot {
    pub track_id: TrackId,
    pub revision: SessionRevision,
    pub sample_rate: SampleRateHz,
    pub channel_layout: ChannelLayout,
    pub depth_mode: FreezeDepthMode,
    pub tail_policy_digest: u64,
    pub tempo_map_digest: u64,
    pub time_signature_digest: u64,
    pub clips: BTreeMap<ClipId, ClipDigest>,
    pub plugins: Vec<PluginTailProfile>,
    pub automation_lanes: BTreeMap<AutomationLaneId, AutomationLaneDigest>,
    pub sidechain_sources: BTreeSet<TrackId>,
    pub upstream_child_tracks: BTreeSet<TrackId>,
    pub fader_gain_millidb: i32,
    pub pan_permille: i16,
    pub post_freeze_sends: BTreeMap<SendBusId, i32>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DependencyFingerprint {
    pub clips_digest: u64,
    pub frozen_plugins_digest: u64,
    pub frozen_automation_digest: u64,
    pub timing_digest: u64,
    pub routing_digest: u64,
    pub format_digest: u64,
    pub combined_digest: u64,
}

pub fn compute_snapshot_fingerprint(
    snapshot: &TrackFreezeSnapshot,
) -> Result<DependencyFingerprint, FreezeSpecError> {
    snapshot.sample_rate.validate()?;

    let mut clips_hasher = Fnv1a64::new();
    for (clip_id, clip) in &snapshot.clips {
        if clip.start_sample > clip.end_sample {
            return Err(FreezeSpecError::InvalidSampleSpan {
                start_sample: clip.start_sample,
                end_sample: clip.end_sample,
            });
        }
        clips_hasher.write_u64(clip_id.0);
        clips_hasher.write_u64(clip.start_sample);
        clips_hasher.write_u64(clip.end_sample);
        clips_hasher.write_u64(clip.content_digest);
    }
    let clips_digest = clips_hasher.finish();

    let mut ordered_plugins = snapshot.plugins.clone();
    ordered_plugins.sort_by_key(|p| (p.is_post_fader, p.slot_index, p.plugin_id));
    let mut plugins_hasher = Fnv1a64::new();
    for plugin in &ordered_plugins {
        plugin.validate()?;
        if !snapshot
            .depth_mode
            .includes_insert_slot(plugin.slot_index, plugin.is_post_fader)
        {
            continue;
        }
        plugins_hasher.write_u64(plugin.plugin_id.0);
        plugins_hasher.write_u16(plugin.slot_index);
        plugins_hasher.write_u8(u8::from(plugin.is_post_fader));
        plugins_hasher.write_u8(plugin.category.tag_code());
        plugins_hasher.write_u32(plugin.reported_tail_ms);
        plugins_hasher.write_u32(plugin.estimated_rt60_ms);
        plugins_hasher.write_u16(plugin.feedback_ratio_permille);
        plugins_hasher.write_u32(plugin.latency_samples);
        plugins_hasher.write_u8(u8::from(plugin.bypassed));
        plugins_hasher.write_u8(u8::from(plugin.is_infinite_tail));
        plugins_hasher.write_u64(plugin.state_digest);
    }
    let frozen_plugins_digest = plugins_hasher.finish();

    let mut auto_hasher = Fnv1a64::new();
    for (lane_id, lane) in &snapshot.automation_lanes {
        let included = if lane.targets_fader_or_pan {
            snapshot.depth_mode.includes_fader_and_pan()
        } else if let Some(slot_index) = lane.target_slot_index {
            snapshot
                .depth_mode
                .includes_insert_slot(slot_index, lane.targets_post_fader)
        } else {
            true
        };
        if !included {
            continue;
        }
        auto_hasher.write_u64(lane_id.0);
        auto_hasher.write_u64(lane.curve_digest);
    }
    if snapshot.depth_mode.includes_fader_and_pan() {
        auto_hasher.write_i32(snapshot.fader_gain_millidb);
        auto_hasher.write_i16(snapshot.pan_permille);
    }
    let frozen_automation_digest = auto_hasher.finish();

    let mut timing_hasher = Fnv1a64::new();
    timing_hasher.write_u64(snapshot.tempo_map_digest);
    timing_hasher.write_u64(snapshot.time_signature_digest);
    let timing_digest = timing_hasher.finish();

    let mut routing_hasher = Fnv1a64::new();
    for src in &snapshot.sidechain_sources {
        routing_hasher.write_u64(src.0);
    }
    routing_hasher.write_u8(0xff);
    for child in &snapshot.upstream_child_tracks {
        routing_hasher.write_u64(child.0);
    }
    let routing_digest = routing_hasher.finish();

    let mut format_hasher = Fnv1a64::new();
    format_hasher.write_u32(snapshot.sample_rate.0);
    format_hasher.write_u8(snapshot.channel_layout.tag_code());
    format_hasher.write_u64(snapshot.depth_mode.tag_code());
    format_hasher.write_u64(snapshot.tail_policy_digest);
    let format_digest = format_hasher.finish();

    let mut combined = Fnv1a64::new();
    combined.write_u64(clips_digest);
    combined.write_u64(frozen_plugins_digest);
    combined.write_u64(frozen_automation_digest);
    combined.write_u64(timing_digest);
    combined.write_u64(routing_digest);
    combined.write_u64(format_digest);

    Ok(DependencyFingerprint {
        clips_digest,
        frozen_plugins_digest,
        frozen_automation_digest,
        timing_digest,
        routing_digest,
        format_digest,
        combined_digest: combined.finish(),
    })
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DirtySampleRange {
    pub start_sample: u64,
    pub end_sample: u64,
}

impl DirtySampleRange {
    pub fn new(start_sample: u64, end_sample: u64) -> Result<Self, FreezeSpecError> {
        if start_sample > end_sample {
            return Err(FreezeSpecError::InvalidSampleSpan {
                start_sample,
                end_sample,
            });
        }
        Ok(Self {
            start_sample,
            end_sample,
        })
    }

    pub fn extend_with_tail(self, tail_samples: u64) -> Self {
        Self {
            start_sample: self.start_sample,
            end_sample: self.end_sample.saturating_add(tail_samples),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct DirtyRangeSet {
    ranges: Vec<DirtySampleRange>,
}

impl DirtyRangeSet {
    pub fn new() -> Self {
        Self { ranges: Vec::new() }
    }

    pub fn insert(&mut self, range: DirtySampleRange) {
        self.ranges.push(range);
        self.coalesce();
    }

    pub fn ranges(&self) -> &[DirtySampleRange] {
        &self.ranges
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    pub fn total_dirty_samples(&self) -> u64 {
        let mut total: u64 = 0;
        for r in &self.ranges {
            total = total.saturating_add(r.end_sample.saturating_sub(r.start_sample));
        }
        total
    }

    fn coalesce(&mut self) {
        if self.ranges.len() <= 1 {
            return;
        }
        self.ranges.sort_by_key(|r| (r.start_sample, r.end_sample));
        let mut merged: Vec<DirtySampleRange> = Vec::with_capacity(self.ranges.len());
        for current in &self.ranges {
            if let Some(last) = merged.last_mut() {
                if current.start_sample <= last.end_sample {
                    if current.end_sample > last.end_sample {
                        last.end_sample = current.end_sample;
                    }
                } else {
                    merged.push(*current);
                }
            } else {
                merged.push(*current);
            }
        }
        self.ranges = merged;
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DirtyChangeKind {
    ClipEdited {
        clip_id: ClipId,
        start_sample: u64,
        end_sample: u64,
    },
    ClipAddedOrRemoved {
        clip_id: ClipId,
        start_sample: u64,
        end_sample: u64,
    },
    PluginParamChanged {
        plugin_id: PluginInstanceId,
        slot_index: u16,
        is_post_fader: bool,
    },
    PluginBypassToggled {
        plugin_id: PluginInstanceId,
        slot_index: u16,
        is_post_fader: bool,
    },
    PluginChainReordered {
        affects_frozen_prefix: bool,
    },
    AutomationEdited {
        lane_id: AutomationLaneId,
        target_slot_index: Option<u16>,
        targets_post_fader: bool,
        targets_fader_or_pan: bool,
        start_sample: u64,
        end_sample: u64,
    },
    TempoMapChanged {
        start_sample: u64,
        end_sample: u64,
    },
    SidechainSourceDirty {
        source_track_id: TrackId,
        start_sample: u64,
        end_sample: u64,
    },
    UpstreamChildTrackDirty {
        child_track_id: TrackId,
        start_sample: u64,
        end_sample: u64,
    },
    SampleRateChanged {
        old_hz: SampleRateHz,
        new_hz: SampleRateHz,
    },
    ChannelLayoutChanged {
        old_layout: ChannelLayout,
        new_layout: ChannelLayout,
    },
    FreezeDepthModeChanged {
        old_mode: FreezeDepthMode,
        new_mode: FreezeDepthMode,
    },
    TailPolicyChanged {
        new_policy_digest: u64,
    },
    FaderOrPanAdjusted,
    MuteOrSoloToggled,
    PostFreezeSendAdjusted {
        send_bus_id: SendBusId,
    },
    TrackMetadataCosmeticChanged,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DirtyChangeEvent {
    pub track_id: TrackId,
    pub revision: SessionRevision,
    pub kind: DirtyChangeKind,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum InvalidationScope {
    NoInvalidation,
    PartialRegionRerender,
    FullTrackRerender,
    UnfreezeRequired,
}

impl InvalidationScope {
    pub fn severity_rank(self) -> u8 {
        match self {
            Self::NoInvalidation => 0,
            Self::PartialRegionRerender => 1,
            Self::FullTrackRerender => 2,
            Self::UnfreezeRequired => 3,
        }
    }

    pub fn escalate(self, other: Self) -> Self {
        if other.severity_rank() > self.severity_rank() {
            other
        } else {
            self
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct InvalidationDecision {
    pub track_id: TrackId,
    pub scope: InvalidationScope,
    pub dirty_ranges: DirtyRangeSet,
    pub reasons: Vec<String>,
    pub propagates_downstream: bool,
}

pub fn evaluate_single_change(
    depth_mode: FreezeDepthMode,
    tail_samples: u64,
    total_render_samples: u64,
    partial_rerender_threshold_permille: u16,
    event: &DirtyChangeEvent,
) -> Result<InvalidationDecision, FreezeSpecError> {
    let mut dirty_ranges = DirtyRangeSet::new();
    let mut reasons = Vec::new();
    let mut scope = InvalidationScope::NoInvalidation;
    let mut propagates_downstream = false;

    match &event.kind {
        DirtyChangeKind::ClipEdited {
            clip_id,
            start_sample,
            end_sample,
        } => {
            let range = DirtySampleRange::new(*start_sample, *end_sample)?;
            dirty_ranges.insert(range.extend_with_tail(tail_samples));
            scope = choose_partial_or_full(
                &dirty_ranges,
                total_render_samples,
                partial_rerender_threshold_permille,
            );
            propagates_downstream = true;
            reasons.push(format!(
                "冻结片段 {} 发生编辑，脏区范围 {} 至 {}（含尾音延展）",
                clip_id.0,
                range.start_sample,
                range.extend_with_tail(tail_samples).end_sample
            ));
        }
        DirtyChangeKind::ClipAddedOrRemoved {
            clip_id,
            start_sample,
            end_sample,
        } => {
            let range = DirtySampleRange::new(*start_sample, *end_sample)?;
            dirty_ranges.insert(range.extend_with_tail(tail_samples));
            scope = choose_partial_or_full(
                &dirty_ranges,
                total_render_samples,
                partial_rerender_threshold_permille,
            );
            propagates_downstream = true;
            reasons.push(format!(
                "轨道片段 {} 新增或删除，触发冻结区段失效判定",
                clip_id.0
            ));
        }
        DirtyChangeKind::PluginParamChanged {
            plugin_id,
            slot_index,
            is_post_fader,
        } => {
            if depth_mode.includes_insert_slot(*slot_index, *is_post_fader) {
                scope = InvalidationScope::FullTrackRerender;
                propagates_downstream = true;
                reasons.push(format!(
                    "已冻结槽位 {} 的插件 {} 参数变更，触发整轨重渲染",
                    slot_index, plugin_id.0
                ));
            } else {
                reasons.push(format!(
                    "实时槽位 {} 的插件 {} 参数变更，位于冻结边界之外，缓存保持有效",
                    slot_index, plugin_id.0
                ));
            }
        }
        DirtyChangeKind::PluginBypassToggled {
            plugin_id,
            slot_index,
            is_post_fader,
        } => {
            if depth_mode.includes_insert_slot(*slot_index, *is_post_fader) {
                scope = InvalidationScope::FullTrackRerender;
                propagates_downstream = true;
                reasons.push(format!(
                    "已冻结槽位 {} 的插件 {} 旁通状态切换，触发整轨重渲染",
                    slot_index, plugin_id.0
                ));
            } else {
                reasons.push(format!(
                    "实时槽位 {} 的插件 {} 旁通状态切换，不影响冻结缓存",
                    slot_index, plugin_id.0
                ));
            }
        }
        DirtyChangeKind::PluginChainReordered {
            affects_frozen_prefix,
        } => {
            if *affects_frozen_prefix {
                scope = InvalidationScope::FullTrackRerender;
                propagates_downstream = true;
                reasons.push(String::from("冻结前缀内的插件链顺序调整，触发整轨重渲染"));
            } else {
                reasons.push(String::from("仅实时后段插件顺序调整，冻结缓存保持有效"));
            }
        }
        DirtyChangeKind::AutomationEdited {
            lane_id,
            target_slot_index,
            targets_post_fader,
            targets_fader_or_pan,
            start_sample,
            end_sample,
        } => {
            let range = DirtySampleRange::new(*start_sample, *end_sample)?;
            let included = if *targets_fader_or_pan {
                depth_mode.includes_fader_and_pan()
            } else if let Some(slot_index) = *target_slot_index {
                depth_mode.includes_insert_slot(slot_index, *targets_post_fader)
            } else {
                true
            };
            if included {
                dirty_ranges.insert(range.extend_with_tail(tail_samples));
                scope = choose_partial_or_full(
                    &dirty_ranges,
                    total_render_samples,
                    partial_rerender_threshold_permille,
                );
                propagates_downstream = true;
                reasons.push(format!(
                    "已冻结自动化通道 {} 发生曲线编辑，触发脏区重渲染判定",
                    lane_id.0
                ));
            } else {
                reasons.push(format!(
                    "实时自动化通道 {} 曲线编辑位于冻结边界之外，缓存保持有效",
                    lane_id.0
                ));
            }
        }
        DirtyChangeKind::TempoMapChanged {
            start_sample,
            end_sample,
        } => {
            let range = DirtySampleRange::new(*start_sample, *end_sample)?;
            dirty_ranges.insert(range.extend_with_tail(tail_samples));
            scope = InvalidationScope::FullTrackRerender;
            propagates_downstream = true;
            reasons.push(String::from("全局速度映射变更，触发冻结轨道整轨重渲染"));
        }
        DirtyChangeKind::SidechainSourceDirty {
            source_track_id,
            start_sample,
            end_sample,
        } => {
            let range = DirtySampleRange::new(*start_sample, *end_sample)?;
            dirty_ranges.insert(range.extend_with_tail(tail_samples));
            scope = choose_partial_or_full(
                &dirty_ranges,
                total_render_samples,
                partial_rerender_threshold_permille,
            );
            propagates_downstream = true;
            reasons.push(format!(
                "上游侧链源轨道 {} 变脏，触发当前冻结轨道级联失效",
                source_track_id.0
            ));
        }
        DirtyChangeKind::UpstreamChildTrackDirty {
            child_track_id,
            start_sample,
            end_sample,
        } => {
            let range = DirtySampleRange::new(*start_sample, *end_sample)?;
            dirty_ranges.insert(range.extend_with_tail(tail_samples));
            scope = choose_partial_or_full(
                &dirty_ranges,
                total_render_samples,
                partial_rerender_threshold_permille,
            );
            propagates_downstream = true;
            reasons.push(format!(
                "上游子轨道 {} 内容变脏，触发冻结编组总线级联失效",
                child_track_id.0
            ));
        }
        DirtyChangeKind::SampleRateChanged { old_hz, new_hz } => {
            if old_hz != new_hz {
                scope = InvalidationScope::UnfreezeRequired;
                propagates_downstream = true;
                reasons.push(format!(
                    "工程采样率由 {} 赫兹切换为 {} 赫兹，必须重建冻结产物",
                    old_hz.0, new_hz.0
                ));
            } else {
                reasons.push(String::from("工程采样率未发生变化，冻结缓存保持有效"));
            }
        }
        DirtyChangeKind::ChannelLayoutChanged {
            old_layout,
            new_layout,
        } => {
            if old_layout != new_layout {
                scope = InvalidationScope::UnfreezeRequired;
                propagates_downstream = true;
                reasons.push(format!(
                    "轨道声道布局由 {:?} 变更为 {:?}，必须重建冻结产物",
                    old_layout, new_layout
                ));
            } else {
                reasons.push(String::from("轨道声道布局未发生变化，冻结缓存保持有效"));
            }
        }
        DirtyChangeKind::FreezeDepthModeChanged { old_mode, new_mode } => {
            if old_mode != new_mode {
                scope = InvalidationScope::UnfreezeRequired;
                propagates_downstream = true;
                reasons.push(format!(
                    "冻结深度模式由 {:?} 切换为 {:?}，必须重建冻结产物",
                    old_mode, new_mode
                ));
            } else {
                reasons.push(String::from("冻结深度模式未发生变化，冻结缓存保持有效"));
            }
        }
        DirtyChangeKind::TailPolicyChanged { new_policy_digest } => {
            scope = InvalidationScope::FullTrackRerender;
            propagates_downstream = true;
            reasons.push(format!(
                "尾音预算策略变更为摘要 {:016x}，触发整轨重渲染",
                new_policy_digest
            ));
        }
        DirtyChangeKind::FaderOrPanAdjusted => {
            if depth_mode.includes_fader_and_pan() {
                scope = InvalidationScope::FullTrackRerender;
                propagates_downstream = true;
                reasons.push(String::from(
                    "全通道条冻结模式下推子或声像变更，触发整轨重渲染",
                ));
            } else {
                reasons.push(String::from("推子或声像位于冻结后实时区，缓存保持有效"));
            }
        }
        DirtyChangeKind::MuteOrSoloToggled => {
            reasons.push(String::from(
                "静音或独奏切换仅影响回放路由，不使冻结缓存失效",
            ));
        }
        DirtyChangeKind::PostFreezeSendAdjusted { send_bus_id } => {
            reasons.push(format!(
                "推子后发送总线 {} 参数调节位于冻结边界之外，缓存保持有效",
                send_bus_id.0
            ));
        }
        DirtyChangeKind::TrackMetadataCosmeticChanged => {
            reasons.push(String::from(
                "轨道名称或配色等外观元数据变更，不使冻结缓存失效",
            ));
        }
    }

    Ok(InvalidationDecision {
        track_id: event.track_id,
        scope,
        dirty_ranges,
        reasons,
        propagates_downstream,
    })
}

fn choose_partial_or_full(
    dirty_ranges: &DirtyRangeSet,
    total_render_samples: u64,
    threshold_permille: u16,
) -> InvalidationScope {
    if total_render_samples == 0 || dirty_ranges.is_empty() {
        return InvalidationScope::FullTrackRerender;
    }
    let clamped_threshold = u128::from(threshold_permille.min(1_000));
    let dirty_total = u128::from(dirty_ranges.total_dirty_samples());
    let limit = (u128::from(total_render_samples).saturating_mul(clamped_threshold)) / 1_000;
    if dirty_total > limit {
        InvalidationScope::FullTrackRerender
    } else {
        InvalidationScope::PartialRegionRerender
    }
}

pub fn diff_snapshots_for_invalidation(
    baseline: &TrackFreezeSnapshot,
    current: &TrackFreezeSnapshot,
) -> Result<InvalidationScope, FreezeSpecError> {
    let base_fp = compute_snapshot_fingerprint(baseline)?;
    let curr_fp = compute_snapshot_fingerprint(current)?;
    if base_fp.combined_digest == curr_fp.combined_digest {
        return Ok(InvalidationScope::NoInvalidation);
    }
    if baseline.sample_rate != current.sample_rate
        || baseline.channel_layout != current.channel_layout
        || baseline.depth_mode != current.depth_mode
    {
        return Ok(InvalidationScope::UnfreezeRequired);
    }
    if base_fp.frozen_plugins_digest != curr_fp.frozen_plugins_digest
        || base_fp.timing_digest != curr_fp.timing_digest
        || base_fp.routing_digest != curr_fp.routing_digest
        || base_fp.format_digest != curr_fp.format_digest
    {
        return Ok(InvalidationScope::FullTrackRerender);
    }
    Ok(InvalidationScope::PartialRegionRerender)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DependencyEdgeKind {
    SidechainFeed,
    FolderBusChild,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FrozenTrackRuntimeRecord {
    pub track_id: TrackId,
    pub artifact_id: FreezeArtifactId,
    pub depth_mode: FreezeDepthMode,
    pub tail_samples: u64,
    pub total_render_samples: u64,
    pub disk_bytes: u64,
    pub fingerprint: DependencyFingerprint,
    pub last_verified_revision: SessionRevision,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ArtifactCacheState {
    Valid,
    PartiallyDirty,
    Invalidated,
    UnfreezeRequired,
    Evicted,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PropagationReport {
    pub decisions: BTreeMap<TrackId, InvalidationDecision>,
    pub affected_order: Vec<TrackId>,
    pub report_digest: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EvictionPlan {
    pub evicted_artifacts: Vec<FreezeArtifactId>,
    pub reclaimed_bytes: u64,
    pub remaining_bytes: u64,
    pub within_quota: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CacheAuditReport {
    pub total_artifacts: usize,
    pub valid_count: usize,
    pub partially_dirty_count: usize,
    pub invalidated_count: usize,
    pub unfreeze_required_count: usize,
    pub evicted_count: usize,
    pub total_disk_bytes: u64,
    pub global_disk_quota_bytes: u64,
    pub quota_exceeded: bool,
    pub diagnostics: Vec<String>,
    pub audit_digest: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FreezeDependencyCoordinator {
    tracks: BTreeMap<TrackId, FrozenTrackRuntimeRecord>,
    states: BTreeMap<TrackId, ArtifactCacheState>,
    downstream_edges: BTreeMap<TrackId, BTreeMap<TrackId, DependencyEdgeKind>>,
    partial_rerender_threshold_permille: u16,
    global_disk_quota_bytes: u64,
}

impl FreezeDependencyCoordinator {
    pub fn new(partial_rerender_threshold_permille: u16, global_disk_quota_bytes: u64) -> Self {
        Self {
            tracks: BTreeMap::new(),
            states: BTreeMap::new(),
            downstream_edges: BTreeMap::new(),
            partial_rerender_threshold_permille: partial_rerender_threshold_permille.min(1_000),
            global_disk_quota_bytes,
        }
    }

    pub fn register_frozen_track(
        &mut self,
        record: FrozenTrackRuntimeRecord,
    ) -> Result<(), FreezeSpecError> {
        for existing in self.tracks.values() {
            if existing.artifact_id == record.artifact_id && existing.track_id != record.track_id {
                return Err(FreezeSpecError::DuplicateArtifactId {
                    artifact_id: record.artifact_id,
                });
            }
        }
        let track_id = record.track_id;
        self.tracks.insert(track_id, record);
        self.states.insert(track_id, ArtifactCacheState::Valid);
        Ok(())
    }

    pub fn add_dependency(
        &mut self,
        upstream: TrackId,
        downstream: TrackId,
        edge_kind: DependencyEdgeKind,
    ) -> Result<(), FreezeSpecError> {
        if upstream == downstream {
            return Err(FreezeSpecError::SelfDependencyForbidden { track_id: upstream });
        }
        let entry = self.downstream_edges.entry(upstream).or_default();
        let previous = entry.insert(downstream, edge_kind);
        if let Err(err) = self.validate_acyclic() {
            if let Some(prev) = previous {
                if let Some(map) = self.downstream_edges.get_mut(&upstream) {
                    map.insert(downstream, prev);
                }
            } else if let Some(map) = self.downstream_edges.get_mut(&upstream) {
                map.remove(&downstream);
            }
            return Err(err);
        }
        Ok(())
    }

    pub fn validate_acyclic(&self) -> Result<Vec<TrackId>, FreezeSpecError> {
        let mut nodes = BTreeSet::new();
        for tid in self.tracks.keys() {
            nodes.insert(*tid);
        }
        for (src, targets) in &self.downstream_edges {
            nodes.insert(*src);
            for dst in targets.keys() {
                nodes.insert(*dst);
            }
        }

        let mut indegree: BTreeMap<TrackId, usize> = BTreeMap::new();
        for n in &nodes {
            indegree.insert(*n, 0);
        }
        for targets in self.downstream_edges.values() {
            for dst in targets.keys() {
                if let Some(deg) = indegree.get_mut(dst) {
                    *deg += 1;
                }
            }
        }

        let mut ready = BTreeSet::new();
        for (node, deg) in &indegree {
            if *deg == 0 {
                ready.insert(*node);
            }
        }

        let mut topo = Vec::with_capacity(nodes.len());
        while let Some(current) = ready.pop_first() {
            topo.push(current);
            if let Some(targets) = self.downstream_edges.get(&current) {
                for dst in targets.keys() {
                    if let Some(deg) = indegree.get_mut(dst) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.insert(*dst);
                        }
                    }
                }
            }
        }

        if topo.len() != nodes.len() {
            let cycle_path = self.find_cycle_witness(&nodes);
            return Err(FreezeSpecError::DependencyCycleDetected { cycle_path });
        }
        Ok(topo)
    }

    fn find_cycle_witness(&self, nodes: &BTreeSet<TrackId>) -> Vec<TrackId> {
        let mut color: BTreeMap<TrackId, u8> = BTreeMap::new();
        let mut stack: Vec<TrackId> = Vec::new();
        for start in nodes {
            if match color.get(start) {
                Some(c) => *c,
                None => 0,
            } != 0
            {
                continue;
            }
            if let Some(cycle) = self.dfs_cycle(*start, &mut color, &mut stack) {
                return cycle;
            }
        }
        Vec::new()
    }

    fn dfs_cycle(
        &self,
        node: TrackId,
        color: &mut BTreeMap<TrackId, u8>,
        stack: &mut Vec<TrackId>,
    ) -> Option<Vec<TrackId>> {
        color.insert(node, 1);
        stack.push(node);
        if let Some(targets) = self.downstream_edges.get(&node) {
            for next in targets.keys() {
                let state = match color.get(next) {
                    Some(c) => *c,
                    None => 0,
                };
                if state == 1 {
                    let mut cycle = Vec::new();
                    let mut found = false;
                    for item in stack.iter() {
                        if *item == *next {
                            found = true;
                        }
                        if found {
                            cycle.push(*item);
                        }
                    }
                    cycle.push(*next);
                    return Some(cycle);
                }
                if state == 0 {
                    if let Some(cycle) = self.dfs_cycle(*next, color, stack) {
                        return Some(cycle);
                    }
                }
            }
        }
        stack.pop();
        color.insert(node, 2);
        None
    }

    pub fn apply_change_events(
        &mut self,
        events: &[DirtyChangeEvent],
    ) -> Result<PropagationReport, FreezeSpecError> {
        let topo_order = self.validate_acyclic()?;
        let mut decisions: BTreeMap<TrackId, InvalidationDecision> = BTreeMap::new();

        for event in events {
            let record = match self.tracks.get(&event.track_id) {
                Some(rec) => rec.clone(),
                None => {
                    return Err(FreezeSpecError::TrackNotFound {
                        track_id: event.track_id,
                    });
                }
            };
            let decision = evaluate_single_change(
                record.depth_mode,
                record.tail_samples,
                record.total_render_samples,
                self.partial_rerender_threshold_permille,
                event,
            )?;
            merge_decision(&mut decisions, decision);
        }

        for upstream_id in &topo_order {
            let upstream_decision = match decisions.get(upstream_id) {
                Some(d) if d.propagates_downstream => d.clone(),
                _ => continue,
            };
            let targets = match self.downstream_edges.get(upstream_id) {
                Some(t) => t.clone(),
                None => continue,
            };
            for (downstream_id, edge_kind) in targets {
                let downstream_record = match self.tracks.get(&downstream_id) {
                    Some(rec) => rec.clone(),
                    None => continue,
                };
                let propagated_scope = match upstream_decision.scope {
                    InvalidationScope::NoInvalidation => InvalidationScope::NoInvalidation,
                    InvalidationScope::PartialRegionRerender => {
                        let mut ranges = DirtyRangeSet::new();
                        for r in upstream_decision.dirty_ranges.ranges() {
                            ranges.insert(r.extend_with_tail(downstream_record.tail_samples));
                        }
                        choose_partial_or_full(
                            &ranges,
                            downstream_record.total_render_samples,
                            self.partial_rerender_threshold_permille,
                        )
                    }
                    InvalidationScope::FullTrackRerender | InvalidationScope::UnfreezeRequired => {
                        InvalidationScope::FullTrackRerender
                    }
                };
                if propagated_scope == InvalidationScope::NoInvalidation {
                    continue;
                }
                let mut propagated_ranges = DirtyRangeSet::new();
                for r in upstream_decision.dirty_ranges.ranges() {
                    propagated_ranges.insert(r.extend_with_tail(downstream_record.tail_samples));
                }
                let relation_label = match edge_kind {
                    DependencyEdgeKind::SidechainFeed => "侧链输入",
                    DependencyEdgeKind::FolderBusChild => "编组子轨",
                };
                let propagated = InvalidationDecision {
                    track_id: downstream_id,
                    scope: propagated_scope,
                    dirty_ranges: propagated_ranges,
                    reasons: vec![format!(
                        "因上游轨道 {}（{}）失效，触发下游冻结轨道 {} 级联失效",
                        upstream_id.0, relation_label, downstream_id.0
                    )],
                    propagates_downstream: true,
                };
                merge_decision(&mut decisions, propagated);
            }
        }

        let mut affected_order = Vec::new();
        for tid in &topo_order {
            if let Some(decision) = decisions.get(tid) {
                if decision.scope != InvalidationScope::NoInvalidation {
                    affected_order.push(*tid);
                    let next_state = match decision.scope {
                        InvalidationScope::NoInvalidation => ArtifactCacheState::Valid,
                        InvalidationScope::PartialRegionRerender => {
                            ArtifactCacheState::PartiallyDirty
                        }
                        InvalidationScope::FullTrackRerender => ArtifactCacheState::Invalidated,
                        InvalidationScope::UnfreezeRequired => ArtifactCacheState::UnfreezeRequired,
                    };
                    self.states.insert(*tid, next_state);
                }
            }
        }

        let mut hasher = Fnv1a64::new();
        for tid in &affected_order {
            hasher.write_u64(tid.0);
            if let Some(dec) = decisions.get(tid) {
                hasher.write_u8(dec.scope.severity_rank());
                for r in dec.dirty_ranges.ranges() {
                    hasher.write_u64(r.start_sample);
                    hasher.write_u64(r.end_sample);
                }
            }
        }

        Ok(PropagationReport {
            decisions,
            affected_order,
            report_digest: hasher.finish(),
        })
    }

    pub fn cache_state(&self, track_id: TrackId) -> Option<ArtifactCacheState> {
        self.states.get(&track_id).copied()
    }

    pub fn plan_stale_eviction(&mut self) -> EvictionPlan {
        let mut total_bytes: u64 = 0;
        let mut candidates: Vec<(u8, u64, FreezeArtifactId, TrackId, u64)> = Vec::new();
        for (tid, rec) in &self.tracks {
            let state = match self.states.get(tid) {
                Some(s) => *s,
                None => ArtifactCacheState::Valid,
            };
            if state == ArtifactCacheState::Evicted {
                continue;
            }
            total_bytes = total_bytes.saturating_add(rec.disk_bytes);
            let priority = match state {
                ArtifactCacheState::UnfreezeRequired => 0,
                ArtifactCacheState::Invalidated => 1,
                ArtifactCacheState::PartiallyDirty => 2,
                ArtifactCacheState::Valid => 3,
                ArtifactCacheState::Evicted => 4,
            };
            if priority <= 2 {
                candidates.push((
                    priority,
                    rec.last_verified_revision.0,
                    rec.artifact_id,
                    *tid,
                    rec.disk_bytes,
                ));
            }
        }

        candidates.sort();

        let mut evicted_artifacts = Vec::new();
        let mut reclaimed_bytes: u64 = 0;
        let mut remaining_bytes = total_bytes;

        for (_, _, artifact_id, tid, bytes) in candidates {
            if remaining_bytes <= self.global_disk_quota_bytes {
                break;
            }
            self.states.insert(tid, ArtifactCacheState::Evicted);
            evicted_artifacts.push(artifact_id);
            reclaimed_bytes = reclaimed_bytes.saturating_add(bytes);
            remaining_bytes = remaining_bytes.saturating_sub(bytes);
        }

        EvictionPlan {
            evicted_artifacts,
            reclaimed_bytes,
            remaining_bytes,
            within_quota: remaining_bytes <= self.global_disk_quota_bytes,
        }
    }

    pub fn audit_cache(&self) -> CacheAuditReport {
        let mut valid_count = 0usize;
        let mut partially_dirty_count = 0usize;
        let mut invalidated_count = 0usize;
        let mut unfreeze_required_count = 0usize;
        let mut evicted_count = 0usize;
        let mut total_disk_bytes = 0u64;
        let mut diagnostics = Vec::new();
        let mut hasher = Fnv1a64::new();

        for (tid, rec) in &self.tracks {
            let state = match self.states.get(tid) {
                Some(s) => *s,
                None => ArtifactCacheState::Valid,
            };
            hasher.write_u64(tid.0);
            hasher.write_u64(rec.artifact_id.0);
            hasher.write_u64(rec.disk_bytes);
            match state {
                ArtifactCacheState::Valid => {
                    valid_count += 1;
                    total_disk_bytes = total_disk_bytes.saturating_add(rec.disk_bytes);
                    hasher.write_u8(1);
                }
                ArtifactCacheState::PartiallyDirty => {
                    partially_dirty_count += 1;
                    total_disk_bytes = total_disk_bytes.saturating_add(rec.disk_bytes);
                    hasher.write_u8(2);
                    diagnostics.push(format!(
                        "轨道 {}（产物 {}）处于局部脏区待重渲染状态",
                        tid.0, rec.artifact_id.0
                    ));
                }
                ArtifactCacheState::Invalidated => {
                    invalidated_count += 1;
                    total_disk_bytes = total_disk_bytes.saturating_add(rec.disk_bytes);
                    hasher.write_u8(3);
                    diagnostics.push(format!(
                        "轨道 {}（产物 {}）已整轨失效，需要重新冻结或清理",
                        tid.0, rec.artifact_id.0
                    ));
                }
                ArtifactCacheState::UnfreezeRequired => {
                    unfreeze_required_count += 1;
                    total_disk_bytes = total_disk_bytes.saturating_add(rec.disk_bytes);
                    hasher.write_u8(4);
                    diagnostics.push(format!(
                        "轨道 {}（产物 {}）因结构变更必须先解冻再重建",
                        tid.0, rec.artifact_id.0
                    ));
                }
                ArtifactCacheState::Evicted => {
                    evicted_count += 1;
                    hasher.write_u8(5);
                }
            }
        }

        let quota_exceeded = total_disk_bytes > self.global_disk_quota_bytes;
        if quota_exceeded {
            diagnostics.push(format!(
                "冻结缓存总磁盘占用 {} 字节超出全局配额 {} 字节",
                total_disk_bytes, self.global_disk_quota_bytes
            ));
        }

        CacheAuditReport {
            total_artifacts: self.tracks.len(),
            valid_count,
            partially_dirty_count,
            invalidated_count,
            unfreeze_required_count,
            evicted_count,
            total_disk_bytes,
            global_disk_quota_bytes: self.global_disk_quota_bytes,
            quota_exceeded,
            diagnostics,
            audit_digest: hasher.finish(),
        }
    }
}

fn merge_decision(
    decisions: &mut BTreeMap<TrackId, InvalidationDecision>,
    incoming: InvalidationDecision,
) {
    if let Some(existing) = decisions.get_mut(&incoming.track_id) {
        existing.scope = existing.scope.escalate(incoming.scope);
        for r in incoming.dirty_ranges.ranges() {
            existing.dirty_ranges.insert(*r);
        }
        existing.reasons.extend(incoming.reasons);
        existing.propagates_downstream =
            existing.propagates_downstream || incoming.propagates_downstream;
    } else {
        decisions.insert(incoming.track_id, incoming);
    }
}

#[derive(Clone, Copy, Debug)]
struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: 0xcbf2_9ce4_8422_2325,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.state ^= u64::from(b);
            self.state = self.state.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn write_u8(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }

    fn write_u16(&mut self, v: u16) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_i16(&mut self, v: i16) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_i32(&mut self, v: i32) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u64(&mut self, v: u64) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn finish(self) -> u64 {
        self.state
    }
}

#[cfg(test)]
mod tests;
