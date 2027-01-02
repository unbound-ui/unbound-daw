use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const HNS_PER_SECOND: u64 = 10_000_000;
const HNS_PER_MILLISECOND: u64 = 10_000;
const NS_PER_HNS: u64 = 100;
const NS_PER_MICROSECOND: u64 = 1_000;
const NS_PER_MILLISECOND: u64 = 1_000_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_PERIOD_FRAMES: u32 = 16;
const MAX_PERIOD_FRAMES: u32 = 8_192;
const MIN_EXCLUSIVE_CHANNELS: u16 = 1;
const MAX_EXCLUSIVE_CHANNELS: u16 = 64;
const MIN_DMA_ALIGNMENT_BYTES: u32 = 4;
const MAX_DMA_ALIGNMENT_BYTES: u32 = 4_096;
const DEFAULT_DMA_ALIGNMENT_BYTES: u32 = 128;
const DEFAULT_SYSTEM_RESPONSIVENESS_PCT: u8 = 20;
const PRO_AUDIO_RECOMMENDED_RESPONSIVENESS_PCT: u8 = 10;
const MAX_WAIT_TIMEOUT_MS: u32 = 2_000;
const MIN_WAIT_TIMEOUT_MS: u32 = 10;
const DEFAULT_RETRY_LIMIT: u32 = 3;
const DEFAULT_BACKOFF_BASE_MS: u64 = 15;
const MAX_BACKOFF_MS: u64 = 1_000;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WasapiMmcssError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidPeriodFrames {
        frames: u32,
    },
    InvalidPeriodDuration {
        period_hns: u64,
        min_period_hns: u64,
    },
    InvalidChannelCount {
        channels: u16,
    },
    InvalidChannelMask {
        channels: u16,
        mask: u32,
    },
    InvalidDmaAlignment {
        alignment_bytes: u32,
    },
    InvalidResponsiveness {
        percent: u8,
    },
    InvalidCoreTopology {
        message: String,
    },
    InvalidAffinityMask {
        mask: u64,
        logical_cores: u8,
    },
    InvalidThreadTransition {
        from: MmcssRegistrationState,
        to: MmcssRegistrationState,
    },
    InvalidAudioStateTransition {
        from: AudioThreadState,
        to: AudioThreadState,
    },
    ShareModeUnsupported {
        mode: WasapiShareMode,
    },
    EmptyTelemetrySeries,
    ZeroBufferCapacity,
    NumericOverflow {
        context: String,
    },
    DuplicatePresetName {
        name: String,
    },
    PresetNotFound {
        name: String,
    },
    InvalidBudgetThreshold {
        warning_pct: u8,
        critical_pct: u8,
    },
    InvalidRetryPolicy {
        max_retries: u32,
        base_backoff_ms: u64,
    },
    NonMonotonicSequence {
        prev: u64,
        current: u64,
    },
}

impl fmt::Display for WasapiMmcssError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率 {rate_hz} Hz 超出支持范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidPeriodFrames { frames } => {
                write!(
                    f,
                    "周期帧数 {frames} 超出允许范围（{MIN_PERIOD_FRAMES}..={MAX_PERIOD_FRAMES}）"
                )
            }
            Self::InvalidPeriodDuration {
                period_hns,
                min_period_hns,
            } => {
                write!(
                    f,
                    "周期时长 {period_hns} hns 低于设备最小周期 {min_period_hns} hns"
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(
                    f,
                    "声道数 {channels} 超出允许范围（{MIN_EXCLUSIVE_CHANNELS}..={MAX_EXCLUSIVE_CHANNELS}）"
                )
            }
            Self::InvalidChannelMask { channels, mask } => {
                write!(f, "声道掩码 0x{mask:08x} 与声道数 {channels} 不一致")
            }
            Self::InvalidDmaAlignment { alignment_bytes } => {
                write!(
                    f,
                    "DMA 对齐字节数 {alignment_bytes} 无效（须为 2 的幂且在 {MIN_DMA_ALIGNMENT_BYTES}..={MAX_DMA_ALIGNMENT_BYTES} 范围内）"
                )
            }
            Self::InvalidResponsiveness { percent } => {
                write!(f, "MMCSS 系统响应度 {percent}% 无效（须在 0..=100 范围内）")
            }
            Self::InvalidCoreTopology { message } => {
                write!(f, "CPU 拓扑配置无效：{message}")
            }
            Self::InvalidAffinityMask {
                mask,
                logical_cores,
            } => {
                write!(
                    f,
                    "线程亲和性掩码 0x{mask:x} 无效或超出逻辑核心数 {logical_cores}"
                )
            }
            Self::InvalidThreadTransition { from, to } => {
                write!(
                    f,
                    "非法的 MMCSS 线程状态转换：从 {from:?} 无法切换至 {to:?}"
                )
            }
            Self::InvalidAudioStateTransition { from, to } => {
                write!(f, "非法的音频线程状态转换：从 {from:?} 无法切换至 {to:?}")
            }
            Self::ShareModeUnsupported { mode } => {
                write!(f, "当前独占规范不支持共享模式 {mode:?}")
            }
            Self::EmptyTelemetrySeries => write!(f, "遥测样本序列为空，无法执行统计审计"),
            Self::ZeroBufferCapacity => write!(f, "环形缓冲区容量不能为零"),
            Self::NumericOverflow { context } => {
                write!(f, "数值计算溢出：{context}")
            }
            Self::DuplicatePresetName { name } => {
                write!(f, "预设名称重复：{name}")
            }
            Self::PresetNotFound { name } => {
                write!(f, "未找到指定的配置预设：{name}")
            }
            Self::InvalidBudgetThreshold {
                warning_pct,
                critical_pct,
            } => {
                write!(
                    f,
                    "预算告警阈值无效：警告阈值 {warning_pct}% 与严重阈值 {critical_pct}% 必须满足 0 < 警告 < 严重 <= 100"
                )
            }
            Self::InvalidRetryPolicy {
                max_retries,
                base_backoff_ms,
            } => {
                write!(
                    f,
                    "重连退避策略无效：最大重试次数 {max_retries}，基础退避 {base_backoff_ms} ms"
                )
            }
            Self::NonMonotonicSequence { prev, current } => {
                write!(
                    f,
                    "遥测回调序号非单调递增：上一序号 {prev}，当前序号 {current}"
                )
            }
        }
    }
}

impl Error for WasapiMmcssError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MmcssTaskName {
    ProAudio,
    Audio,
    Capture,
    Playback,
    LowLatency,
}

impl MmcssTaskName {
    pub fn task_label(self) -> &'static str {
        match self {
            Self::ProAudio => "Pro Audio",
            Self::Audio => "Audio",
            Self::Capture => "Capture",
            Self::Playback => "Playback",
            Self::LowLatency => "Low Latency",
        }
    }

    pub fn base_scheduling_priority(self) -> u8 {
        match self {
            Self::ProAudio => 22,
            Self::LowLatency => 20,
            Self::Audio => 16,
            Self::Capture => 16,
            Self::Playback => 16,
        }
    }

    pub fn recommended_responsiveness_pct(self) -> u8 {
        match self {
            Self::ProAudio | Self::LowLatency => PRO_AUDIO_RECOMMENDED_RESPONSIVENESS_PCT,
            Self::Audio | Self::Capture | Self::Playback => DEFAULT_SYSTEM_RESPONSIVENESS_PCT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AvrtPriority {
    Low,
    Normal,
    High,
    Critical,
}

impl AvrtPriority {
    pub fn relative_offset(self) -> i8 {
        match self {
            Self::Low => -2,
            Self::Normal => 0,
            Self::High => 1,
            Self::Critical => 2,
        }
    }

    pub fn effective_windows_priority(self, task: MmcssTaskName) -> u8 {
        let base = i16::from(task.base_scheduling_priority());
        let adj = i16::from(self.relative_offset());
        (base + adj).clamp(1, 31) as u8
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::Low => "低（AVRT_PRIORITY_LOW）",
            Self::Normal => "标准（AVRT_PRIORITY_NORMAL）",
            Self::High => "高（AVRT_PRIORITY_HIGH）",
            Self::Critical => "关键（AVRT_PRIORITY_CRITICAL）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MmcssRegistrationState {
    Unregistered,
    Registered,
    Boosted,
    Suspended,
    Reverted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadPrioritySpec {
    pub task_name: MmcssTaskName,
    pub avrt_priority: AvrtPriority,
    pub system_responsiveness_pct: u8,
    pub disable_power_throttling: bool,
    pub disable_background_eco_qos: bool,
    pub pin_stack_pages: bool,
    pub affinity_policy: AffinityPolicy,
}

impl ThreadPrioritySpec {
    pub fn pro_audio_default() -> Self {
        Self {
            task_name: MmcssTaskName::ProAudio,
            avrt_priority: AvrtPriority::Critical,
            system_responsiveness_pct: PRO_AUDIO_RECOMMENDED_RESPONSIVENESS_PCT,
            disable_power_throttling: true,
            disable_background_eco_qos: true,
            pin_stack_pages: true,
            affinity_policy: AffinityPolicy::PerformanceCoresOnly,
        }
    }

    pub fn validate(&self) -> Result<(), WasapiMmcssError> {
        if self.system_responsiveness_pct > 100 {
            return Err(WasapiMmcssError::InvalidResponsiveness {
                percent: self.system_responsiveness_pct,
            });
        }
        Ok(())
    }

    pub fn effective_priority(&self) -> u8 {
        self.avrt_priority
            .effective_windows_priority(self.task_name)
    }

    pub fn responsiveness_clamped_for_pro_audio(&self) -> u8 {
        if self.task_name == MmcssTaskName::ProAudio && self.system_responsiveness_pct == 0 {
            PRO_AUDIO_RECOMMENDED_RESPONSIVENESS_PCT
        } else {
            self.system_responsiveness_pct
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmcssSession {
    pub spec: ThreadPrioritySpec,
    pub state: MmcssRegistrationState,
    pub handle_id: Option<u64>,
    pub effective_priority: u8,
    pub transition_count: u64,
    pub demotion_events: u64,
    next_handle_id: u64,
}

impl MmcssSession {
    pub fn new(spec: ThreadPrioritySpec) -> Result<Self, WasapiMmcssError> {
        spec.validate()?;
        let effective_priority = spec.effective_priority();
        Ok(Self {
            spec,
            state: MmcssRegistrationState::Unregistered,
            handle_id: None,
            effective_priority,
            transition_count: 0,
            demotion_events: 0,
            next_handle_id: 1,
        })
    }

    pub fn register(&mut self) -> Result<u64, WasapiMmcssError> {
        match self.state {
            MmcssRegistrationState::Unregistered | MmcssRegistrationState::Reverted => {
                let id = self.next_handle_id;
                self.next_handle_id = self.next_handle_id.saturating_add(1);
                self.handle_id = Some(id);
                self.state = MmcssRegistrationState::Registered;
                self.effective_priority = self.spec.task_name.base_scheduling_priority();
                self.transition_count = self.transition_count.saturating_add(1);
                Ok(id)
            }
            _ => Err(WasapiMmcssError::InvalidThreadTransition {
                from: self.state,
                to: MmcssRegistrationState::Registered,
            }),
        }
    }

    pub fn apply_priority_boost(&mut self) -> Result<u8, WasapiMmcssError> {
        match self.state {
            MmcssRegistrationState::Registered | MmcssRegistrationState::Suspended => {
                self.state = MmcssRegistrationState::Boosted;
                self.effective_priority = self.spec.effective_priority();
                self.transition_count = self.transition_count.saturating_add(1);
                Ok(self.effective_priority)
            }
            _ => Err(WasapiMmcssError::InvalidThreadTransition {
                from: self.state,
                to: MmcssRegistrationState::Boosted,
            }),
        }
    }

    pub fn suspend(&mut self) -> Result<(), WasapiMmcssError> {
        match self.state {
            MmcssRegistrationState::Registered | MmcssRegistrationState::Boosted => {
                self.state = MmcssRegistrationState::Suspended;
                self.effective_priority = 8;
                self.demotion_events = self.demotion_events.saturating_add(1);
                self.transition_count = self.transition_count.saturating_add(1);
                Ok(())
            }
            _ => Err(WasapiMmcssError::InvalidThreadTransition {
                from: self.state,
                to: MmcssRegistrationState::Suspended,
            }),
        }
    }

    pub fn revert(&mut self) -> Result<(), WasapiMmcssError> {
        match self.state {
            MmcssRegistrationState::Registered
            | MmcssRegistrationState::Boosted
            | MmcssRegistrationState::Suspended => {
                self.handle_id = None;
                self.state = MmcssRegistrationState::Reverted;
                self.effective_priority = 8;
                self.transition_count = self.transition_count.saturating_add(1);
                Ok(())
            }
            _ => Err(WasapiMmcssError::InvalidThreadTransition {
                from: self.state,
                to: MmcssRegistrationState::Reverted,
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AffinityPolicy {
    AnyCore,
    PerformanceCoresOnly,
    ExcludeCoreZero,
    PinnedMask(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreTopology {
    pub logical_core_count: u8,
    pub p_core_mask: u64,
    pub e_core_mask: u64,
    pub smt_sibling_pairs: Vec<(u8, u8)>,
}

impl CoreTopology {
    pub fn validate(&self) -> Result<(), WasapiMmcssError> {
        if self.logical_core_count == 0 || self.logical_core_count > 64 {
            return Err(WasapiMmcssError::InvalidCoreTopology {
                message: format!(
                    "逻辑核心数 {} 必须在 1..=64 范围内",
                    self.logical_core_count
                ),
            });
        }
        let valid_mask = full_mask_for_cores(self.logical_core_count);
        if (self.p_core_mask & !valid_mask) != 0 || (self.e_core_mask & !valid_mask) != 0 {
            return Err(WasapiMmcssError::InvalidCoreTopology {
                message: "P 核或 E 核掩码超出逻辑核心范围".to_string(),
            });
        }
        if (self.p_core_mask & self.e_core_mask) != 0 {
            return Err(WasapiMmcssError::InvalidCoreTopology {
                message: "P 核掩码与 E 核掩码存在重叠".to_string(),
            });
        }
        for &(a, b) in &self.smt_sibling_pairs {
            if a == b || a >= self.logical_core_count || b >= self.logical_core_count {
                return Err(WasapiMmcssError::InvalidCoreTopology {
                    message: format!("超线程兄弟核心对 ({a}, {b}) 无效"),
                });
            }
        }
        Ok(())
    }

    pub fn resolve_affinity_mask(&self, policy: AffinityPolicy) -> Result<u64, WasapiMmcssError> {
        self.validate()?;
        let valid_mask = full_mask_for_cores(self.logical_core_count);
        let mask = match policy {
            AffinityPolicy::AnyCore => valid_mask,
            AffinityPolicy::PerformanceCoresOnly => {
                if self.p_core_mask != 0 {
                    self.p_core_mask
                } else {
                    valid_mask
                }
            }
            AffinityPolicy::ExcludeCoreZero => {
                let without_zero = valid_mask & !1u64;
                if without_zero != 0 {
                    without_zero
                } else {
                    valid_mask
                }
            }
            AffinityPolicy::PinnedMask(explicit) => {
                if explicit == 0 || (explicit & !valid_mask) != 0 {
                    return Err(WasapiMmcssError::InvalidAffinityMask {
                        mask: explicit,
                        logical_cores: self.logical_core_count,
                    });
                }
                explicit
            }
        };
        Ok(mask)
    }

    pub fn detect_smt_collision(&self, audio_mask: u64, ui_or_io_mask: u64) -> Vec<(u8, u8)> {
        let mut collisions = Vec::new();
        for &(a, b) in &self.smt_sibling_pairs {
            let a_bit = 1u64 << a;
            let b_bit = 1u64 << b;
            let audio_on_a = (audio_mask & a_bit) != 0;
            let audio_on_b = (audio_mask & b_bit) != 0;
            let other_on_a = (ui_or_io_mask & a_bit) != 0;
            let other_on_b = (ui_or_io_mask & b_bit) != 0;
            if (audio_on_a && other_on_b) || (audio_on_b && other_on_a) {
                collisions.push((a, b));
            }
        }
        collisions
    }

    pub fn is_pure_e_core_mask(&self, mask: u64) -> bool {
        mask != 0 && self.e_core_mask != 0 && (mask & !self.e_core_mask) == 0
    }
}

fn full_mask_for_cores(count: u8) -> u64 {
    if count >= 64 {
        u64::MAX
    } else {
        (1u64 << count) - 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WasapiShareMode {
    ExclusiveEventDriven,
    ExclusiveTimerDriven,
    SharedEventDriven,
}

impl WasapiShareMode {
    pub fn is_exclusive(self) -> bool {
        matches!(
            self,
            Self::ExclusiveEventDriven | Self::ExclusiveTimerDriven
        )
    }

    pub fn is_event_driven(self) -> bool {
        matches!(self, Self::ExclusiveEventDriven | Self::SharedEventDriven)
    }

    pub fn buffer_count(self) -> u32 {
        match self {
            Self::ExclusiveEventDriven => 2,
            Self::ExclusiveTimerDriven => 2,
            Self::SharedEventDriven => 1,
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::ExclusiveEventDriven => "独占模式（事件驱动）",
            Self::ExclusiveTimerDriven => "独占模式（定时轮询）",
            Self::SharedEventDriven => "共享模式（事件驱动）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleFormatSpec {
    Pcm16,
    Pcm24Packed,
    Pcm24In32,
    Pcm32Int,
    Float32,
}

impl SampleFormatSpec {
    pub fn valid_bits_per_sample(self) -> u16 {
        match self {
            Self::Pcm16 => 16,
            Self::Pcm24Packed | Self::Pcm24In32 => 24,
            Self::Pcm32Int | Self::Float32 => 32,
        }
    }

    pub fn container_bits_per_sample(self) -> u16 {
        match self {
            Self::Pcm16 => 16,
            Self::Pcm24Packed => 24,
            Self::Pcm24In32 | Self::Pcm32Int | Self::Float32 => 32,
        }
    }

    pub fn bytes_per_sample(self) -> u16 {
        self.container_bits_per_sample() / 8
    }

    pub fn is_float(self) -> bool {
        matches!(self, Self::Float32)
    }

    pub fn frame_bytes(self, channels: u16) -> Result<u32, WasapiMmcssError> {
        if channels < MIN_EXCLUSIVE_CHANNELS || channels > MAX_EXCLUSIVE_CHANNELS {
            return Err(WasapiMmcssError::InvalidChannelCount { channels });
        }
        Ok(u32::from(self.bytes_per_sample()) * u32::from(channels))
    }

    pub fn exclusive_preference_rank(self) -> u8 {
        match self {
            Self::Pcm32Int => 5,
            Self::Pcm24In32 => 4,
            Self::Float32 => 3,
            Self::Pcm24Packed => 2,
            Self::Pcm16 => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Quad,
    Surround51,
    Surround71,
    Custom { channels: u16, mask: u32 },
}

impl ChannelLayout {
    pub fn channels(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Custom { channels, .. } => channels,
        }
    }

    pub fn channel_mask(self) -> u32 {
        match self {
            Self::Mono => 0x0004,
            Self::Stereo => 0x0003,
            Self::Quad => 0x0033,
            Self::Surround51 => 0x003F,
            Self::Surround71 => 0x063F,
            Self::Custom { mask, .. } => mask,
        }
    }

    pub fn validate(self) -> Result<(), WasapiMmcssError> {
        let channels = self.channels();
        if channels < MIN_EXCLUSIVE_CHANNELS || channels > MAX_EXCLUSIVE_CHANNELS {
            return Err(WasapiMmcssError::InvalidChannelCount { channels });
        }
        if let Self::Custom { mask, .. } = self {
            if mask != 0 && mask.count_ones() != u32::from(channels) {
                return Err(WasapiMmcssError::InvalidChannelMask { channels, mask });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoundingMode {
    Nearest,
    Up,
    Down,
}

pub fn frames_to_hns(
    frames: u32,
    sample_rate_hz: u32,
    rounding: RoundingMode,
) -> Result<u64, WasapiMmcssError> {
    validate_sample_rate(sample_rate_hz)?;
    let num = u128::from(frames)
        .checked_mul(u128::from(HNS_PER_SECOND))
        .ok_or_else(|| WasapiMmcssError::NumericOverflow {
            context: "帧数转参考时间溢出".to_string(),
        })?;
    let den = u128::from(sample_rate_hz);
    let q = match rounding {
        RoundingMode::Down => num / den,
        RoundingMode::Up => num.div_ceil(den),
        RoundingMode::Nearest => (num + den / 2) / den,
    };
    u64::try_from(q).map_err(|_| WasapiMmcssError::NumericOverflow {
        context: "参考时间超出 u64 范围".to_string(),
    })
}

pub fn hns_to_frames(
    hns: u64,
    sample_rate_hz: u32,
    rounding: RoundingMode,
) -> Result<u32, WasapiMmcssError> {
    validate_sample_rate(sample_rate_hz)?;
    let num = u128::from(hns)
        .checked_mul(u128::from(sample_rate_hz))
        .ok_or_else(|| WasapiMmcssError::NumericOverflow {
            context: "参考时间转帧数溢出".to_string(),
        })?;
    let den = u128::from(HNS_PER_SECOND);
    let q = match rounding {
        RoundingMode::Down => num / den,
        RoundingMode::Up => num.div_ceil(den),
        RoundingMode::Nearest => (num + den / 2) / den,
    };
    u32::try_from(q).map_err(|_| WasapiMmcssError::NumericOverflow {
        context: "帧数超出 u32 范围".to_string(),
    })
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), WasapiMmcssError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(WasapiMmcssError::InvalidSampleRate {
            rate_hz: sample_rate_hz,
        });
    }
    Ok(())
}

pub fn validate_dma_alignment(alignment_bytes: u32) -> Result<(), WasapiMmcssError> {
    if !alignment_bytes.is_power_of_two()
        || !(MIN_DMA_ALIGNMENT_BYTES..=MAX_DMA_ALIGNMENT_BYTES).contains(&alignment_bytes)
    {
        return Err(WasapiMmcssError::InvalidDmaAlignment { alignment_bytes });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevicePeriodConstraints {
    pub sample_rate_hz: u32,
    pub default_period_hns: u64,
    pub minimum_period_hns: u64,
    pub dma_alignment_bytes: u32,
}

impl DevicePeriodConstraints {
    pub fn new(
        sample_rate_hz: u32,
        default_period_hns: u64,
        minimum_period_hns: u64,
        dma_alignment_bytes: u32,
    ) -> Result<Self, WasapiMmcssError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_dma_alignment(dma_alignment_bytes)?;
        if minimum_period_hns == 0 || default_period_hns < minimum_period_hns {
            return Err(WasapiMmcssError::InvalidPeriodDuration {
                period_hns: default_period_hns,
                min_period_hns: minimum_period_hns,
            });
        }
        Ok(Self {
            sample_rate_hz,
            default_period_hns,
            minimum_period_hns,
            dma_alignment_bytes,
        })
    }

    pub fn align_period_frames(
        &self,
        requested_frames: u32,
        frame_bytes: u32,
    ) -> Result<u32, WasapiMmcssError> {
        if !(MIN_PERIOD_FRAMES..=MAX_PERIOD_FRAMES).contains(&requested_frames) {
            return Err(WasapiMmcssError::InvalidPeriodFrames {
                frames: requested_frames,
            });
        }
        if frame_bytes == 0 {
            return Err(WasapiMmcssError::ZeroBufferCapacity);
        }
        let min_frames = hns_to_frames(
            self.minimum_period_hns,
            self.sample_rate_hz,
            RoundingMode::Up,
        )?;
        let clamped_frames = requested_frames.max(min_frames);
        let align = u64::from(self.dma_alignment_bytes);
        let fb = u64::from(frame_bytes);
        let step_frames = align / gcd_u64(align, fb);
        let aligned_frames_u64 = u64::from(clamped_frames)
            .div_ceil(step_frames)
            .checked_mul(step_frames)
            .ok_or_else(|| WasapiMmcssError::NumericOverflow {
                context: "周期字节数计算溢出".to_string(),
            })?;
        let aligned_frames =
            u32::try_from(aligned_frames_u64).map_err(|_| WasapiMmcssError::NumericOverflow {
                context: "对齐后帧数超出 u32 范围".to_string(),
            })?;
        if aligned_frames > MAX_PERIOD_FRAMES {
            return Err(WasapiMmcssError::InvalidPeriodFrames {
                frames: aligned_frames,
            });
        }
        Ok(aligned_frames)
    }

    pub fn compute_realign_retry_hns(
        &self,
        reported_buffer_frames: u32,
    ) -> Result<u64, WasapiMmcssError> {
        if reported_buffer_frames == 0 {
            return Err(WasapiMmcssError::ZeroBufferCapacity);
        }
        let realigned = frames_to_hns(
            reported_buffer_frames,
            self.sample_rate_hz,
            RoundingMode::Nearest,
        )?;
        Ok(realigned.max(self.minimum_period_hns))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferGeometry {
    pub share_mode: WasapiShareMode,
    pub sample_rate_hz: u32,
    pub format: SampleFormatSpec,
    pub layout: ChannelLayout,
    pub period_frames: u32,
    pub buffer_frames: u32,
    pub period_hns: u64,
    pub buffer_duration_hns: u64,
    pub frame_bytes: u32,
    pub period_bytes: u64,
    pub total_buffer_bytes: u64,
    pub dma_alignment_bytes: u32,
    pub dma_aligned: bool,
    pub one_way_latency_us: u64,
    pub round_trip_latency_us: u64,
    pub recommended_wait_timeout_ms: u32,
}

impl BufferGeometry {
    pub fn derive(
        share_mode: WasapiShareMode,
        constraints: &DevicePeriodConstraints,
        format: SampleFormatSpec,
        layout: ChannelLayout,
        requested_frames: u32,
    ) -> Result<Self, WasapiMmcssError> {
        layout.validate()?;
        constraints.validate_internal()?;
        let frame_bytes = format.frame_bytes(layout.channels())?;
        let period_frames = constraints.align_period_frames(requested_frames, frame_bytes)?;
        let buffer_multiplier = share_mode.buffer_count();
        let buffer_frames = period_frames
            .checked_mul(buffer_multiplier)
            .ok_or_else(|| WasapiMmcssError::NumericOverflow {
                context: "双缓冲帧数计算溢出".to_string(),
            })?;
        let period_hns =
            frames_to_hns(period_frames, constraints.sample_rate_hz, RoundingMode::Up)?;
        if period_hns < constraints.minimum_period_hns {
            return Err(WasapiMmcssError::InvalidPeriodDuration {
                period_hns,
                min_period_hns: constraints.minimum_period_hns,
            });
        }
        let buffer_duration_hns = period_hns
            .checked_mul(u64::from(buffer_multiplier))
            .ok_or_else(|| WasapiMmcssError::NumericOverflow {
                context: "缓冲区总时长计算溢出".to_string(),
            })?;
        let period_bytes = u64::from(period_frames) * u64::from(frame_bytes);
        let total_buffer_bytes = u64::from(buffer_frames) * u64::from(frame_bytes);
        let align = u64::from(constraints.dma_alignment_bytes);
        let dma_aligned = (period_bytes % align) == 0;
        let one_way_latency_us = (buffer_duration_hns * NS_PER_HNS) / NS_PER_MICROSECOND;
        let round_trip_latency_us = one_way_latency_us.saturating_mul(2);
        let period_ms = period_hns.div_ceil(HNS_PER_MILLISECOND);
        let recommended_wait_timeout_ms = (period_ms.saturating_mul(2)).clamp(
            u64::from(MIN_WAIT_TIMEOUT_MS),
            u64::from(MAX_WAIT_TIMEOUT_MS),
        ) as u32;

        Ok(Self {
            share_mode,
            sample_rate_hz: constraints.sample_rate_hz,
            format,
            layout,
            period_frames,
            buffer_frames,
            period_hns,
            buffer_duration_hns,
            frame_bytes,
            period_bytes,
            total_buffer_bytes,
            dma_alignment_bytes: constraints.dma_alignment_bytes,
            dma_aligned,
            one_way_latency_us,
            round_trip_latency_us,
            recommended_wait_timeout_ms,
        })
    }

    pub fn deadline_ns(&self) -> u64 {
        (u64::from(self.period_frames) * 1_000_000_000u64) / u64::from(self.sample_rate_hz)
    }

    pub fn verify_exclusive_mode(&self) -> Result<(), WasapiMmcssError> {
        if !self.share_mode.is_exclusive() {
            return Err(WasapiMmcssError::ShareModeUnsupported {
                mode: self.share_mode,
            });
        }
        Ok(())
    }
}

impl DevicePeriodConstraints {
    fn validate_internal(&self) -> Result<(), WasapiMmcssError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_dma_alignment(self.dma_alignment_bytes)?;
        if self.minimum_period_hns == 0 || self.default_period_hns < self.minimum_period_hns {
            return Err(WasapiMmcssError::InvalidPeriodDuration {
                period_hns: self.default_period_hns,
                min_period_hns: self.minimum_period_hns,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioThreadState {
    Stopped,
    Initializing,
    Primed,
    Running,
    Recovering,
    Faulted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WaitOutcome {
    Signaled,
    Timeout,
    Abandoned,
    Failed(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceErrorKind {
    BufferSizeNotAligned,
    DeviceInvalidated,
    DeviceInUse,
    ExclusiveModeNotAllowed,
    UnsupportedFormat,
    BufferError,
    EndpointCreateFailed,
    ServiceNotRunning,
    Unknown(u32),
}

impl DeviceErrorKind {
    pub fn from_hresult(code: u32) -> Self {
        match code {
            0x8889_0019 => Self::BufferSizeNotAligned,
            0x8889_0004 => Self::DeviceInvalidated,
            0x8889_000A => Self::DeviceInUse,
            0x8889_000E => Self::ExclusiveModeNotAllowed,
            0x8889_0008 => Self::UnsupportedFormat,
            0x8889_0018 => Self::BufferError,
            0x8889_000F => Self::EndpointCreateFailed,
            0x8889_0010 => Self::ServiceNotRunning,
            other => Self::Unknown(other),
        }
    }

    pub fn hresult(self) -> u32 {
        match self {
            Self::BufferSizeNotAligned => 0x8889_0019,
            Self::DeviceInvalidated => 0x8889_0004,
            Self::DeviceInUse => 0x8889_000A,
            Self::ExclusiveModeNotAllowed => 0x8889_000E,
            Self::UnsupportedFormat => 0x8889_0008,
            Self::BufferError => 0x8889_0018,
            Self::EndpointCreateFailed => 0x8889_000F,
            Self::ServiceNotRunning => 0x8889_0010,
            Self::Unknown(other) => other,
        }
    }

    pub fn description_zh(self) -> &'static str {
        match self {
            Self::BufferSizeNotAligned => "缓冲区大小未按硬件 DMA 边界对齐",
            Self::DeviceInvalidated => "音频端点设备已失效或被拔出",
            Self::DeviceInUse => "音频端点正被其他应用程序独占占用",
            Self::ExclusiveModeNotAllowed => "系统策略禁止独占模式访问",
            Self::UnsupportedFormat => "设备不支持请求的独占采样格式或声道布局",
            Self::BufferError => "缓冲区读写指针或长度异常",
            Self::EndpointCreateFailed => "音频端点创建失败",
            Self::ServiceNotRunning => "Windows 音频服务未运行",
            Self::Unknown(_) => "未知 WASAPI 错误",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecoveryAction {
    RealignBufferAndReinit,
    ReconnectEndpoint,
    FallbackToSharedMode,
    NegotiateFormat,
    BackoffAndRetry,
    NotifyUserFatal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPolicy {
    pub max_retries: u32,
    pub base_backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub allow_shared_fallback: bool,
    pub allow_format_downgrade: bool,
}

impl RecoveryPolicy {
    pub fn default_exclusive() -> Self {
        Self {
            max_retries: DEFAULT_RETRY_LIMIT,
            base_backoff_ms: DEFAULT_BACKOFF_BASE_MS,
            max_backoff_ms: MAX_BACKOFF_MS,
            allow_shared_fallback: true,
            allow_format_downgrade: true,
        }
    }

    pub fn validate(&self) -> Result<(), WasapiMmcssError> {
        if self.max_retries == 0 || self.base_backoff_ms == 0 {
            return Err(WasapiMmcssError::InvalidRetryPolicy {
                max_retries: self.max_retries,
                base_backoff_ms: self.base_backoff_ms,
            });
        }
        Ok(())
    }

    pub fn backoff_ms_for_attempt(&self, attempt: u32) -> u64 {
        let shift = attempt.min(10);
        let factor = 1u64 << shift;
        self.base_backoff_ms
            .saturating_mul(factor)
            .min(self.max_backoff_ms)
    }

    pub fn decide_action(&self, error: DeviceErrorKind, attempts_used: u32) -> RecoveryPlan {
        let exhausted = attempts_used >= self.max_retries;
        let (action, backoff_ms, should_retry, reason_zh) = match error {
            DeviceErrorKind::BufferSizeNotAligned if attempts_used == 0 => (
                RecoveryAction::RealignBufferAndReinit,
                0,
                true,
                "按硬件返回的对齐帧数重算 hns 周期并立即重新初始化",
            ),
            DeviceErrorKind::BufferSizeNotAligned => (
                RecoveryAction::NotifyUserFatal,
                0,
                false,
                "重新对齐缓冲后仍失败，终止独占初始化",
            ),
            DeviceErrorKind::DeviceInvalidated if !exhausted => (
                RecoveryAction::ReconnectEndpoint,
                self.backoff_ms_for_attempt(attempts_used),
                true,
                "端点热插拔或失效，按退避间隔重建端点会话",
            ),
            DeviceErrorKind::DeviceInvalidated => (
                RecoveryAction::NotifyUserFatal,
                0,
                false,
                "端点重连次数耗尽，请检查音频设备连接状态",
            ),
            DeviceErrorKind::DeviceInUse | DeviceErrorKind::ExclusiveModeNotAllowed => {
                if self.allow_shared_fallback {
                    (
                        RecoveryAction::FallbackToSharedMode,
                        0,
                        false,
                        "独占不可用，按策略降级至共享事件驱动模式",
                    )
                } else {
                    (
                        RecoveryAction::NotifyUserFatal,
                        0,
                        false,
                        "独占不可用且禁止降级共享模式，等待用户释放设备",
                    )
                }
            }
            DeviceErrorKind::UnsupportedFormat => {
                if self.allow_format_downgrade {
                    (
                        RecoveryAction::NegotiateFormat,
                        0,
                        true,
                        "请求格式不被硬件支持，回退至次优整数/浮点格式协商",
                    )
                } else {
                    (
                        RecoveryAction::NotifyUserFatal,
                        0,
                        false,
                        "请求格式不受支持且禁止格式协商回退",
                    )
                }
            }
            DeviceErrorKind::BufferError if !exhausted => (
                RecoveryAction::BackoffAndRetry,
                self.backoff_ms_for_attempt(attempts_used),
                true,
                "检测到缓冲异常，短暂退避后复位事件流",
            ),
            DeviceErrorKind::EndpointCreateFailed | DeviceErrorKind::ServiceNotRunning => {
                if !exhausted {
                    (
                        RecoveryAction::BackoffAndRetry,
                        self.backoff_ms_for_attempt(attempts_used),
                        true,
                        "音频服务或端点暂不可用，等待服务就绪后重试",
                    )
                } else {
                    (
                        RecoveryAction::NotifyUserFatal,
                        0,
                        false,
                        "音频服务持续不可用，终止自动恢复",
                    )
                }
            }
            DeviceErrorKind::BufferError | DeviceErrorKind::Unknown(_) => (
                RecoveryAction::NotifyUserFatal,
                0,
                false,
                "重试次数耗尽或遇到不可恢复错误",
            ),
        };
        RecoveryPlan {
            error,
            action,
            backoff_ms,
            should_retry,
            reason_zh: reason_zh.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPlan {
    pub error: DeviceErrorKind,
    pub action: RecoveryAction,
    pub backoff_ms: u64,
    pub should_retry: bool,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderLoopStateMachine {
    pub state: AudioThreadState,
    pub primed_buffers: u32,
    pub required_prime_buffers: u32,
    pub cycles_completed: u64,
    pub timeout_count: u64,
    pub recovery_attempts: u32,
    pub last_error: Option<DeviceErrorKind>,
}

impl RenderLoopStateMachine {
    pub fn new(required_prime_buffers: u32) -> Result<Self, WasapiMmcssError> {
        if required_prime_buffers == 0 {
            return Err(WasapiMmcssError::ZeroBufferCapacity);
        }
        Ok(Self {
            state: AudioThreadState::Stopped,
            primed_buffers: 0,
            required_prime_buffers,
            cycles_completed: 0,
            timeout_count: 0,
            recovery_attempts: 0,
            last_error: None,
        })
    }

    pub fn begin_init(&mut self) -> Result<(), WasapiMmcssError> {
        match self.state {
            AudioThreadState::Stopped
            | AudioThreadState::Recovering
            | AudioThreadState::Faulted => {
                self.state = AudioThreadState::Initializing;
                self.primed_buffers = 0;
                Ok(())
            }
            _ => Err(WasapiMmcssError::InvalidAudioStateTransition {
                from: self.state,
                to: AudioThreadState::Initializing,
            }),
        }
    }

    pub fn submit_prime_buffer(&mut self) -> Result<bool, WasapiMmcssError> {
        if self.state != AudioThreadState::Initializing {
            return Err(WasapiMmcssError::InvalidAudioStateTransition {
                from: self.state,
                to: AudioThreadState::Primed,
            });
        }
        self.primed_buffers = self.primed_buffers.saturating_add(1);
        if self.primed_buffers >= self.required_prime_buffers {
            self.state = AudioThreadState::Primed;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn start_running(&mut self) -> Result<(), WasapiMmcssError> {
        if self.state != AudioThreadState::Primed {
            return Err(WasapiMmcssError::InvalidAudioStateTransition {
                from: self.state,
                to: AudioThreadState::Running,
            });
        }
        self.state = AudioThreadState::Running;
        self.recovery_attempts = 0;
        self.last_error = None;
        Ok(())
    }

    pub fn step_wait(
        &mut self,
        outcome: WaitOutcome,
        policy: &RecoveryPolicy,
    ) -> Result<Option<RecoveryPlan>, WasapiMmcssError> {
        if self.state != AudioThreadState::Running {
            return Err(WasapiMmcssError::InvalidAudioStateTransition {
                from: self.state,
                to: AudioThreadState::Running,
            });
        }
        match outcome {
            WaitOutcome::Signaled => {
                self.cycles_completed = self.cycles_completed.saturating_add(1);
                Ok(None)
            }
            WaitOutcome::Timeout => {
                self.timeout_count = self.timeout_count.saturating_add(1);
                if self.timeout_count >= 3 {
                    let plan =
                        policy.decide_action(DeviceErrorKind::BufferError, self.recovery_attempts);
                    self.apply_recovery_plan(&plan);
                    Ok(Some(plan))
                } else {
                    Ok(None)
                }
            }
            WaitOutcome::Abandoned => {
                let plan = policy
                    .decide_action(DeviceErrorKind::DeviceInvalidated, self.recovery_attempts);
                self.apply_recovery_plan(&plan);
                Ok(Some(plan))
            }
            WaitOutcome::Failed(code) => {
                let err = DeviceErrorKind::from_hresult(code);
                let plan = policy.decide_action(err, self.recovery_attempts);
                self.apply_recovery_plan(&plan);
                Ok(Some(plan))
            }
        }
    }

    fn apply_recovery_plan(&mut self, plan: &RecoveryPlan) {
        self.last_error = Some(plan.error);
        if plan.should_retry {
            self.recovery_attempts = self.recovery_attempts.saturating_add(1);
            self.state = AudioThreadState::Recovering;
        } else {
            self.state = AudioThreadState::Faulted;
        }
    }

    pub fn stop(&mut self) {
        self.state = AudioThreadState::Stopped;
        self.primed_buffers = 0;
        self.timeout_count = 0;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackSample {
    pub sequence: u64,
    pub period_frames: u32,
    pub expected_interval_ns: u64,
    pub actual_interval_ns: u64,
    pub process_duration_ns: u64,
    pub wait_duration_ns: u64,
    pub underrun: bool,
    pub overrun: bool,
    pub padding_frames: u32,
}

impl CallbackSample {
    pub fn abs_jitter_ns(&self) -> u64 {
        self.actual_interval_ns.abs_diff(self.expected_interval_ns)
    }

    pub fn rtf_ppm(&self) -> u64 {
        if self.expected_interval_ns == 0 {
            0
        } else {
            (u128::from(self.process_duration_ns) * 1_000_000u128
                / u128::from(self.expected_interval_ns))
            .min(u128::from(u64::MAX)) as u64
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtDeadlineBudget {
    pub warning_pct: u8,
    pub critical_pct: u8,
    pub max_allowed_xruns: u64,
    pub max_jitter_pct_of_period: u8,
}

impl RtDeadlineBudget {
    pub fn new(
        warning_pct: u8,
        critical_pct: u8,
        max_allowed_xruns: u64,
        max_jitter_pct_of_period: u8,
    ) -> Result<Self, WasapiMmcssError> {
        if warning_pct == 0 || warning_pct >= critical_pct || critical_pct > 100 {
            return Err(WasapiMmcssError::InvalidBudgetThreshold {
                warning_pct,
                critical_pct,
            });
        }
        Ok(Self {
            warning_pct,
            critical_pct,
            max_allowed_xruns,
            max_jitter_pct_of_period,
        })
    }

    pub fn default_commercial() -> Self {
        Self {
            warning_pct: 70,
            critical_pct: 85,
            max_allowed_xruns: 0,
            max_jitter_pct_of_period: 25,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtTelemetrySummary {
    pub sample_count: usize,
    pub min_process_ns: u64,
    pub max_process_ns: u64,
    pub mean_process_ns: u64,
    pub p95_process_ns: u64,
    pub p99_process_ns: u64,
    pub max_jitter_ns: u64,
    pub max_rtf_ppm: u64,
    pub underrun_count: u64,
    pub overrun_count: u64,
    pub deadline_miss_count: u64,
    pub max_consecutive_glitch_streak: u64,
    pub mmcss_demotion_suspected: bool,
}

pub fn summarize_telemetry(
    samples: &[CallbackSample],
    budget: &RtDeadlineBudget,
) -> Result<RtTelemetrySummary, WasapiMmcssError> {
    if samples.is_empty() {
        return Err(WasapiMmcssError::EmptyTelemetrySeries);
    }
    let mut durations = Vec::with_capacity(samples.len());
    let mut sum_process: u128 = 0;
    let mut max_jitter_ns: u64 = 0;
    let mut max_rtf_ppm: u64 = 0;
    let mut underrun_count: u64 = 0;
    let mut overrun_count: u64 = 0;
    let mut deadline_miss_count: u64 = 0;
    let mut current_streak: u64 = 0;
    let mut max_streak: u64 = 0;
    let mut severe_jitter_count: u64 = 0;
    let mut prev_seq: Option<u64> = None;

    for sample in samples {
        if let Some(prev) = prev_seq {
            if sample.sequence <= prev {
                return Err(WasapiMmcssError::NonMonotonicSequence {
                    prev,
                    current: sample.sequence,
                });
            }
        }
        prev_seq = Some(sample.sequence);

        durations.push(sample.process_duration_ns);
        sum_process = sum_process.saturating_add(u128::from(sample.process_duration_ns));

        let jitter = sample.abs_jitter_ns();
        if jitter > max_jitter_ns {
            max_jitter_ns = jitter;
        }
        if sample.expected_interval_ns > 0
            && jitter * 100
                > sample.expected_interval_ns * u64::from(budget.max_jitter_pct_of_period)
        {
            severe_jitter_count = severe_jitter_count.saturating_add(1);
        }

        let rtf = sample.rtf_ppm();
        if rtf > max_rtf_ppm {
            max_rtf_ppm = rtf;
        }

        let is_glitch = sample.underrun
            || sample.overrun
            || sample.process_duration_ns > sample.expected_interval_ns;
        if sample.underrun {
            underrun_count = underrun_count.saturating_add(1);
        }
        if sample.overrun {
            overrun_count = overrun_count.saturating_add(1);
        }
        if sample.process_duration_ns > sample.expected_interval_ns {
            deadline_miss_count = deadline_miss_count.saturating_add(1);
        }
        if is_glitch {
            current_streak = current_streak.saturating_add(1);
            if current_streak > max_streak {
                max_streak = current_streak;
            }
        } else {
            current_streak = 0;
        }
    }

    durations.sort_unstable();
    let min_process_ns = durations[0];
    let max_process_ns = durations[durations.len() - 1];
    let mean_process_ns = (sum_process / samples.len() as u128) as u64;
    let p95_process_ns = percentile_sorted(&durations, 95);
    let p99_process_ns = percentile_sorted(&durations, 99);
    let mmcss_demotion_suspected = severe_jitter_count >= 3 && max_streak >= 2;

    Ok(RtTelemetrySummary {
        sample_count: samples.len(),
        min_process_ns,
        max_process_ns,
        mean_process_ns,
        p95_process_ns,
        p99_process_ns,
        max_jitter_ns,
        max_rtf_ppm,
        underrun_count,
        overrun_count,
        deadline_miss_count,
        max_consecutive_glitch_streak: max_streak,
        mmcss_demotion_suspected,
    })
}

fn percentile_sorted(sorted: &[u64], pct: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = (sorted.len().saturating_mul(pct))
        .div_ceil(100)
        .saturating_sub(1);
    sorted[idx.min(sorted.len() - 1)]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub code: &'static str,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecPreset {
    pub name: String,
    pub thread_spec: ThreadPrioritySpec,
    pub share_mode: WasapiShareMode,
    pub sample_rate_hz: u32,
    pub requested_frames: u32,
    pub format: SampleFormatSpec,
    pub layout: ChannelLayout,
    pub budget: RtDeadlineBudget,
    pub recovery: RecoveryPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetCatalog {
    entries: BTreeMap<String, SpecPreset>,
}

impl PresetCatalog {
    pub fn built_in() -> Self {
        let mut entries = BTreeMap::new();
        let presets = vec![
            SpecPreset {
                name: "mastering_stable".to_string(),
                thread_spec: ThreadPrioritySpec {
                    task_name: MmcssTaskName::ProAudio,
                    avrt_priority: AvrtPriority::High,
                    system_responsiveness_pct: 10,
                    disable_power_throttling: true,
                    disable_background_eco_qos: true,
                    pin_stack_pages: true,
                    affinity_policy: AffinityPolicy::PerformanceCoresOnly,
                },
                share_mode: WasapiShareMode::ExclusiveEventDriven,
                sample_rate_hz: 48_000,
                requested_frames: 256,
                format: SampleFormatSpec::Pcm32Int,
                layout: ChannelLayout::Stereo,
                budget: RtDeadlineBudget::default_commercial(),
                recovery: RecoveryPolicy::default_exclusive(),
            },
            SpecPreset {
                name: "live_low_latency".to_string(),
                thread_spec: ThreadPrioritySpec::pro_audio_default(),
                share_mode: WasapiShareMode::ExclusiveEventDriven,
                sample_rate_hz: 48_000,
                requested_frames: 128,
                format: SampleFormatSpec::Pcm24In32,
                layout: ChannelLayout::Stereo,
                budget: RtDeadlineBudget::default_commercial(),
                recovery: RecoveryPolicy::default_exclusive(),
            },
            SpecPreset {
                name: "ultra_low_latency".to_string(),
                thread_spec: ThreadPrioritySpec::pro_audio_default(),
                share_mode: WasapiShareMode::ExclusiveEventDriven,
                sample_rate_hz: 96_000,
                requested_frames: 64,
                format: SampleFormatSpec::Pcm32Int,
                layout: ChannelLayout::Stereo,
                budget: RtDeadlineBudget {
                    warning_pct: 65,
                    critical_pct: 80,
                    max_allowed_xruns: 0,
                    max_jitter_pct_of_period: 15,
                },
                recovery: RecoveryPolicy {
                    max_retries: 2,
                    base_backoff_ms: 10,
                    max_backoff_ms: 200,
                    allow_shared_fallback: false,
                    allow_format_downgrade: true,
                },
            },
            SpecPreset {
                name: "compatibility_safe".to_string(),
                thread_spec: ThreadPrioritySpec {
                    task_name: MmcssTaskName::Audio,
                    avrt_priority: AvrtPriority::High,
                    system_responsiveness_pct: 20,
                    disable_power_throttling: true,
                    disable_background_eco_qos: false,
                    pin_stack_pages: false,
                    affinity_policy: AffinityPolicy::ExcludeCoreZero,
                },
                share_mode: WasapiShareMode::ExclusiveEventDriven,
                sample_rate_hz: 44_100,
                requested_frames: 512,
                format: SampleFormatSpec::Pcm16,
                layout: ChannelLayout::Stereo,
                budget: RtDeadlineBudget {
                    warning_pct: 75,
                    critical_pct: 90,
                    max_allowed_xruns: 1,
                    max_jitter_pct_of_period: 35,
                },
                recovery: RecoveryPolicy::default_exclusive(),
            },
        ];
        for preset in presets {
            entries.insert(preset.name.clone(), preset);
        }
        Self { entries }
    }

    pub fn register(&mut self, preset: SpecPreset) -> Result<(), WasapiMmcssError> {
        preset.thread_spec.validate()?;
        preset.layout.validate()?;
        validate_sample_rate(preset.sample_rate_hz)?;
        preset.recovery.validate()?;
        if self.entries.contains_key(&preset.name) {
            return Err(WasapiMmcssError::DuplicatePresetName { name: preset.name });
        }
        self.entries.insert(preset.name.clone(), preset);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<&SpecPreset, WasapiMmcssError> {
        self.entries
            .get(name)
            .ok_or_else(|| WasapiMmcssError::PresetNotFound {
                name: name.to_string(),
            })
    }

    pub fn names(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }
}

pub fn negotiate_exclusive_format(
    requested: SampleFormatSpec,
    supported: &BTreeSet<SampleFormatSpec>,
) -> Option<SampleFormatSpec> {
    if supported.contains(&requested) {
        return Some(requested);
    }
    supported
        .iter()
        .copied()
        .max_by_key(|fmt_spec| fmt_spec.exclusive_preference_rank())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub geometry: BufferGeometry,
    pub resolved_affinity_mask: u64,
    pub smt_collisions: Vec<(u8, u8)>,
    pub findings: Vec<AuditFinding>,
    pub checksum_fnv1a64: u64,
}

impl AuditReport {
    pub fn has_critical(&self) -> bool {
        self.findings
            .iter()
            .any(|f| f.severity == AuditSeverity::Critical)
    }

    pub fn count_by_severity(&self, severity: AuditSeverity) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == severity)
            .count()
    }
}

pub fn audit_configuration(
    thread_spec: &ThreadPrioritySpec,
    topology: &CoreTopology,
    ui_or_io_mask: u64,
    geometry: &BufferGeometry,
    budget: &RtDeadlineBudget,
    telemetry: Option<&RtTelemetrySummary>,
) -> Result<AuditReport, WasapiMmcssError> {
    thread_spec.validate()?;
    let resolved_affinity_mask = topology.resolve_affinity_mask(thread_spec.affinity_policy)?;
    let smt_collisions = topology.detect_smt_collision(resolved_affinity_mask, ui_or_io_mask);
    let mut findings = Vec::new();

    if !geometry.share_mode.is_exclusive() {
        findings.push(AuditFinding {
            severity: AuditSeverity::Critical,
            code: "SHARE_MODE_NOT_EXCLUSIVE",
            message_zh: "当前音频会话未处于独占模式，无法获得最低端到端延迟保障".to_string(),
        });
    }

    if !geometry.share_mode.is_event_driven() {
        findings.push(AuditFinding {
            severity: AuditSeverity::Warning,
            code: "TIMER_DRIVEN_JITTER",
            message_zh: "当前为定时轮询驱动而非事件驱动，线程唤醒抖动风险较高".to_string(),
        });
    }

    if !geometry.dma_aligned {
        findings.push(AuditFinding {
            severity: AuditSeverity::Critical,
            code: "DMA_UNALIGNED",
            message_zh: format!(
                "单周期字节数 {} 未按 DMA 边界 {} 字节对齐",
                geometry.period_bytes, geometry.dma_alignment_bytes
            ),
        });
    }

    if thread_spec.task_name != MmcssTaskName::ProAudio {
        findings.push(AuditFinding {
            severity: AuditSeverity::Warning,
            code: "MMCSS_PROFILE_SUBOPTIMAL",
            message_zh: format!(
                "建议使用 Pro Audio 任务档位，当前为 {}",
                thread_spec.task_name.task_label()
            ),
        });
    }

    if thread_spec.avrt_priority == AvrtPriority::Low {
        findings.push(AuditFinding {
            severity: AuditSeverity::Critical,
            code: "AVRT_PRIORITY_TOO_LOW",
            message_zh: "实时音频线程不应使用低优先级（AVRT_PRIORITY_LOW）".to_string(),
        });
    }

    if thread_spec.system_responsiveness_pct > 20 {
        findings.push(AuditFinding {
            severity: AuditSeverity::Warning,
            code: "SYSTEM_RESPONSIVENESS_HIGH",
            message_zh: format!(
                "系统响应度保留 {}% 偏高，建议低延迟场景设为 10%",
                thread_spec.system_responsiveness_pct
            ),
        });
    }

    if !thread_spec.disable_power_throttling {
        findings.push(AuditFinding {
            severity: AuditSeverity::Warning,
            code: "POWER_THROTTLING_ENABLED",
            message_zh: "未禁用电源节流（PowerThrottling），可能触发频率骤降与爆音".to_string(),
        });
    }

    if topology.is_pure_e_core_mask(resolved_affinity_mask) {
        findings.push(AuditFinding {
            severity: AuditSeverity::Critical,
            code: "BOUND_TO_E_CORE_ONLY",
            message_zh: "音频实时线程仅绑定到能效核（E 核），高负载下极易错过硬截止".to_string(),
        });
    }

    if !smt_collisions.is_empty() {
        findings.push(AuditFinding {
            severity: AuditSeverity::Warning,
            code: "SMT_SIBLING_CONTENTION",
            message_zh: format!(
                "检测到 {} 组超线程兄弟核心与 UI/IO 线程共享物理核",
                smt_collisions.len()
            ),
        });
    }

    if let Some(summary) = telemetry {
        let total_xruns = summary.underrun_count.saturating_add(summary.overrun_count);
        if total_xruns > budget.max_allowed_xruns {
            findings.push(AuditFinding {
                severity: AuditSeverity::Critical,
                code: "XRUN_BUDGET_EXCEEDED",
                message_zh: format!(
                    "发生 {total_xruns} 次 XRun（允许上限 {}）",
                    budget.max_allowed_xruns
                ),
            });
        }
        let deadline_ns = geometry.deadline_ns();
        if deadline_ns > 0 {
            let p99_pct =
                (u128::from(summary.p99_process_ns) * 100u128 / u128::from(deadline_ns)) as u64;
            if p99_pct >= u64::from(budget.critical_pct) {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Critical,
                    code: "P99_LATENCY_CRITICAL",
                    message_zh: format!(
                        "P99 处理耗时占比 {p99_pct}% 达到或超过严重阈值 {}%",
                        budget.critical_pct
                    ),
                });
            } else if p99_pct >= u64::from(budget.warning_pct) {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Warning,
                    code: "P99_LATENCY_WARNING",
                    message_zh: format!(
                        "P99 处理耗时占比 {p99_pct}% 达到警告阈值 {}%",
                        budget.warning_pct
                    ),
                });
            }
        }
        if summary.mmcss_demotion_suspected {
            findings.push(AuditFinding {
                severity: AuditSeverity::Critical,
                code: "MMCSS_DEMOTION_SUSPECTED",
                message_zh: "检测到连续大幅唤醒抖动，疑似触发 MMCSS 调度降级".to_string(),
            });
        }
    }

    if findings.is_empty() {
        findings.push(AuditFinding {
            severity: AuditSeverity::Info,
            code: "SPEC_HEALTHY",
            message_zh: "WASAPI 独占模式与 MMCSS 实时线程配置符合规范要求".to_string(),
        });
    }

    let checksum_fnv1a64 = compute_spec_checksum(thread_spec, geometry, resolved_affinity_mask);

    Ok(AuditReport {
        geometry: geometry.clone(),
        resolved_affinity_mask,
        smt_collisions,
        findings,
        checksum_fnv1a64,
    })
}

pub fn compute_spec_checksum(
    thread_spec: &ThreadPrioritySpec,
    geometry: &BufferGeometry,
    resolved_affinity_mask: u64,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_bytes(hash, thread_spec.task_name.task_label().as_bytes());
    hash = fnv1a_u64(hash, u64::from(thread_spec.effective_priority()));
    hash = fnv1a_u64(hash, u64::from(thread_spec.system_responsiveness_pct));
    hash = fnv1a_u64(
        hash,
        u64::from(u8::from(thread_spec.disable_power_throttling)),
    );
    hash = fnv1a_u64(
        hash,
        u64::from(u8::from(thread_spec.disable_background_eco_qos)),
    );
    hash = fnv1a_u64(hash, u64::from(u8::from(thread_spec.pin_stack_pages)));
    hash = fnv1a_u64(hash, resolved_affinity_mask);
    hash = fnv1a_u64(hash, u64::from(geometry.sample_rate_hz));
    hash = fnv1a_u64(hash, u64::from(geometry.period_frames));
    hash = fnv1a_u64(hash, u64::from(geometry.buffer_frames));
    hash = fnv1a_u64(hash, u64::from(geometry.frame_bytes));
    hash = fnv1a_u64(hash, geometry.period_hns);
    hash = fnv1a_u64(hash, u64::from(geometry.dma_alignment_bytes));
    hash
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.max(1)
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

pub fn recommended_default_dma_alignment() -> u32 {
    DEFAULT_DMA_ALIGNMENT_BYTES
}

pub fn recommended_timer_resolution_us(period_frames: u32, sample_rate_hz: u32) -> u64 {
    if sample_rate_hz == 0 {
        return NS_PER_MILLISECOND / NS_PER_MICROSECOND;
    }
    let period_us = (u64::from(period_frames) * 1_000_000u64) / u64::from(sample_rate_hz);
    if period_us <= 1_500 { 500 } else { 1_000 }
}

#[cfg(test)]
mod tests;
