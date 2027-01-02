use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const REFTIMES_PER_SEC: u64 = 10_000_000;
const REFTIMES_PER_MILLISEC: u64 = 10_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_CHANNELS: u16 = 64;
const MAX_ALLOWED_REINIT_ATTEMPTS: u32 = 3;
const MAX_ALLOWED_DRIFT_PPM: u32 = 5_000;
const MAX_ALLOWED_SAFETY_HEADROOM_PCT: u32 = 100;

const HR_S_OK: i32 = 0;
const HR_AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED: i32 = 0x8889_0019_u32 as i32;
const HR_AUDCLNT_E_DEVICE_IN_USE: i32 = 0x8889_000A_u32 as i32;
const HR_AUDCLNT_E_UNSUPPORTED_FORMAT: i32 = 0x8889_0008_u32 as i32;
const HR_AUDCLNT_E_BUFFER_SIZE_ERROR: i32 = 0x8889_0016_u32 as i32;
const HR_AUDCLNT_E_ENDPOINT_CREATE_FAILED: i32 = 0x8889_000F_u32 as i32;

pub fn reftimes_per_sec() -> u64 {
    REFTIMES_PER_SEC
}

pub fn reftimes_per_millisec() -> u64 {
    REFTIMES_PER_MILLISEC
}

pub fn hresult_buffer_size_not_aligned() -> i32 {
    HR_AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED
}

pub fn hresult_ok() -> i32 {
    HR_S_OK
}

pub fn hresult_device_in_use() -> i32 {
    HR_AUDCLNT_E_DEVICE_IN_USE
}

pub fn hresult_unsupported_format() -> i32 {
    HR_AUDCLNT_E_UNSUPPORTED_FORMAT
}

pub fn hresult_buffer_size_error() -> i32 {
    HR_AUDCLNT_E_BUFFER_SIZE_ERROR
}

pub fn hresult_endpoint_create_failed() -> i32 {
    HR_AUDCLNT_E_ENDPOINT_CREATE_FAILED
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WasapiShareMode {
    ExclusiveEventDriven,
    ExclusiveTimerDriven,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InitHresultCode {
    Ok,
    BufferSizeNotAligned,
    DeviceInUse,
    UnsupportedFormat,
    BufferSizeError,
    EndpointCreateFailed,
    Other(i32),
}

impl InitHresultCode {
    pub fn from_raw(hr: i32) -> Self {
        match hr {
            HR_S_OK => Self::Ok,
            HR_AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED => Self::BufferSizeNotAligned,
            HR_AUDCLNT_E_DEVICE_IN_USE => Self::DeviceInUse,
            HR_AUDCLNT_E_UNSUPPORTED_FORMAT => Self::UnsupportedFormat,
            HR_AUDCLNT_E_BUFFER_SIZE_ERROR => Self::BufferSizeError,
            HR_AUDCLNT_E_ENDPOINT_CREATE_FAILED => Self::EndpointCreateFailed,
            other => Self::Other(other),
        }
    }

    pub fn to_raw(self) -> i32 {
        match self {
            Self::Ok => HR_S_OK,
            Self::BufferSizeNotAligned => HR_AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED,
            Self::DeviceInUse => HR_AUDCLNT_E_DEVICE_IN_USE,
            Self::UnsupportedFormat => HR_AUDCLNT_E_UNSUPPORTED_FORMAT,
            Self::BufferSizeError => HR_AUDCLNT_E_BUFFER_SIZE_ERROR,
            Self::EndpointCreateFailed => HR_AUDCLNT_E_ENDPOINT_CREATE_FAILED,
            Self::Other(code) => code,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InitPhase {
    Initial,
    AwaitingReinit,
    Ready,
    FallbackShared,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeriodicityAlignError {
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    InvalidBitDepth(u16),
    InvalidBlockAlign { expected_min: u16, actual: u16 },
    InvalidDmaAlignment(u32),
    ZeroBufferFrames,
    MissingReportedBufferFrames,
    InvalidPeriodRange { min_hns: u64, default_hns: u64 },
    InvalidMaxAttempts(u32),
    InvalidJitterThreshold(u64),
    InvalidDriftThreshold(u32),
    InvalidHeadroomPercent(u32),
    ArithmeticOverflow,
    BufferFrameOscillation(u32),
    RetryExhausted { attempts: u32, max_attempts: u32 },
    UnrecoverableHresult(i32),
    InvalidStateTransition(InitPhase),
    NonMonotonicTimestamp { previous_hns: u64, current_hns: u64 },
    ZeroNominalPeriod,
}

impl fmt::Display for PeriodicityAlignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(sr) => {
                write!(f, "采样率超出允许范围（8000-384000 Hz）：{sr} Hz")
            }
            Self::InvalidChannelCount(ch) => {
                write!(f, "声道数超出允许范围（1-64）：{ch}")
            }
            Self::InvalidBitDepth(bits) => {
                write!(f, "不支持的采样位深（仅支持 16/24/32 位）：{bits}")
            }
            Self::InvalidBlockAlign {
                expected_min,
                actual,
            } => {
                write!(
                    f,
                    "音频块对齐字节数无效：至少需要 {expected_min} 字节，实际为 {actual} 字节"
                )
            }
            Self::InvalidDmaAlignment(align) => {
                write!(f, "DMA 对齐粒度必须为非零 2 的幂次：{align}")
            }
            Self::ZeroBufferFrames => {
                write!(f, "硬件上报的缓冲帧数不能为零")
            }
            Self::MissingReportedBufferFrames => {
                write!(f, "触发缓冲区未对齐错误时必须提供 GetBufferSize 返回的帧数")
            }
            Self::InvalidPeriodRange {
                min_hns,
                default_hns,
            } => {
                write!(
                    f,
                    "设备周期范围无效：最小周期 {min_hns} hns 不能为零或大于默认周期 {default_hns} hns"
                )
            }
            Self::InvalidMaxAttempts(n) => {
                write!(f, "二次初始化最大重试次数超出范围（1-3）：{n}")
            }
            Self::InvalidJitterThreshold(hns) => {
                write!(f, "时钟抖动阈值不能为零：{hns} hns")
            }
            Self::InvalidDriftThreshold(ppm) => {
                write!(f, "时钟漂移阈值超出允许范围（1-5000 ppm）：{ppm} ppm")
            }
            Self::InvalidHeadroomPercent(pct) => {
                write!(f, "安全裕量百分比超出范围（0-100）：{pct}%")
            }
            Self::ArithmeticOverflow => {
                write!(f, "周期性时间单位换算发生算术溢出")
            }
            Self::BufferFrameOscillation(frames) => {
                write!(f, "检测到硬件缓冲帧数重复振荡：{frames} 帧")
            }
            Self::RetryExhausted {
                attempts,
                max_attempts,
            } => {
                write!(
                    f,
                    "WASAPI 独占模式周期性对齐重试耗尽（已尝试 {attempts}/{max_attempts} 次）"
                )
            }
            Self::UnrecoverableHresult(hr) => {
                write!(
                    f,
                    "遇到不可恢复的 WASAPI 初始化错误码：0x{:08X}",
                    *hr as u32
                )
            }
            Self::InvalidStateTransition(phase) => {
                write!(f, "当前状态 {:?} 不允许执行该初始化迁移", phase)
            }
            Self::NonMonotonicTimestamp {
                previous_hns,
                current_hns,
            } => {
                write!(
                    f,
                    "回调时间戳非单调递增：上次 {previous_hns} hns，当前 {current_hns} hns"
                )
            }
            Self::ZeroNominalPeriod => {
                write!(f, "标称回调周期不能为零")
            }
        }
    }
}

impl std::error::Error for PeriodicityAlignError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExclusiveStreamFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub block_align_bytes: u16,
    pub dma_alignment_bytes: u32,
}

impl ExclusiveStreamFormat {
    pub fn new(
        sample_rate_hz: u32,
        channels: u16,
        bits_per_sample: u16,
        block_align_bytes: u16,
        dma_alignment_bytes: u32,
    ) -> Result<Self, PeriodicityAlignError> {
        let fmt = Self {
            sample_rate_hz,
            channels,
            bits_per_sample,
            block_align_bytes,
            dma_alignment_bytes,
        };
        fmt.validate()?;
        Ok(fmt)
    }

    pub fn validate(&self) -> Result<(), PeriodicityAlignError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(PeriodicityAlignError::InvalidSampleRate(
                self.sample_rate_hz,
            ));
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(PeriodicityAlignError::InvalidChannelCount(self.channels));
        }
        if !matches!(self.bits_per_sample, 16 | 24 | 32) {
            return Err(PeriodicityAlignError::InvalidBitDepth(self.bits_per_sample));
        }
        let bytes_per_sample = self.bits_per_sample / 8;
        let expected_min = self
            .channels
            .checked_mul(bytes_per_sample)
            .ok_or(PeriodicityAlignError::ArithmeticOverflow)?;
        if self.block_align_bytes < expected_min
            || !self.block_align_bytes.is_multiple_of(self.channels)
        {
            return Err(PeriodicityAlignError::InvalidBlockAlign {
                expected_min,
                actual: self.block_align_bytes,
            });
        }
        if self.dma_alignment_bytes == 0 || !self.dma_alignment_bytes.is_power_of_two() {
            return Err(PeriodicityAlignError::InvalidDmaAlignment(
                self.dma_alignment_bytes,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JitterGuardConfig {
    pub max_period_jitter_hns: u64,
    pub max_drift_ppm: u32,
    pub max_consecutive_jitter_violations: u32,
    pub safety_headroom_pct: u32,
}

impl JitterGuardConfig {
    pub fn validate(&self) -> Result<(), PeriodicityAlignError> {
        if self.max_period_jitter_hns == 0 {
            return Err(PeriodicityAlignError::InvalidJitterThreshold(
                self.max_period_jitter_hns,
            ));
        }
        if self.max_drift_ppm == 0 || self.max_drift_ppm > MAX_ALLOWED_DRIFT_PPM {
            return Err(PeriodicityAlignError::InvalidDriftThreshold(
                self.max_drift_ppm,
            ));
        }
        if self.safety_headroom_pct > MAX_ALLOWED_SAFETY_HEADROOM_PCT {
            return Err(PeriodicityAlignError::InvalidHeadroomPercent(
                self.safety_headroom_pct,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeriodicityReinitConfig {
    pub share_mode: WasapiShareMode,
    pub requested_buffer_hns: u64,
    pub requested_period_hns: u64,
    pub device_default_period_hns: u64,
    pub device_min_period_hns: u64,
    pub max_reinit_attempts: u32,
    pub allow_shared_fallback: bool,
    pub jitter_guard: JitterGuardConfig,
}

impl PeriodicityReinitConfig {
    pub fn validate(&self) -> Result<(), PeriodicityAlignError> {
        if self.device_min_period_hns == 0
            || self.device_default_period_hns < self.device_min_period_hns
        {
            return Err(PeriodicityAlignError::InvalidPeriodRange {
                min_hns: self.device_min_period_hns,
                default_hns: self.device_default_period_hns,
            });
        }
        if self.max_reinit_attempts == 0 || self.max_reinit_attempts > MAX_ALLOWED_REINIT_ATTEMPTS {
            return Err(PeriodicityAlignError::InvalidMaxAttempts(
                self.max_reinit_attempts,
            ));
        }
        self.jitter_guard.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlignedBufferSpec {
    pub buffer_frames: u32,
    pub aligned_duration_hns: u64,
    pub aligned_period_hns: u64,
    pub effective_bytes: u64,
    pub dma_aligned: bool,
    pub attempt_index: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReinitAttemptRecord {
    pub attempt_index: u32,
    pub hresult_code: InitHresultCode,
    pub reported_buffer_frames: Option<u32>,
    pub computed_duration_hns: Option<u64>,
    pub computed_period_hns: Option<u64>,
    pub resulting_phase: InitPhase,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReinitDirective {
    InitializedReady,
    ReinitializeWith(AlignedBufferSpec),
    FallbackToSharedMode { reason: String },
}

pub fn compute_aligned_duration_hns(
    buffer_frames: u32,
    sample_rate_hz: u32,
) -> Result<u64, PeriodicityAlignError> {
    if buffer_frames == 0 {
        return Err(PeriodicityAlignError::ZeroBufferFrames);
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(PeriodicityAlignError::InvalidSampleRate(sample_rate_hz));
    }
    let sr = u128::from(sample_rate_hz);
    let numerator = u128::from(REFTIMES_PER_SEC)
        .checked_mul(u128::from(buffer_frames))
        .and_then(|v| v.checked_add(sr / 2))
        .ok_or(PeriodicityAlignError::ArithmeticOverflow)?;
    let duration = numerator / sr;
    u64::try_from(duration).map_err(|_| PeriodicityAlignError::ArithmeticOverflow)
}

pub fn compute_frames_from_hns(
    duration_hns: u64,
    sample_rate_hz: u32,
) -> Result<u32, PeriodicityAlignError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(PeriodicityAlignError::InvalidSampleRate(sample_rate_hz));
    }
    let denom = u128::from(REFTIMES_PER_SEC);
    let numerator = u128::from(duration_hns)
        .checked_mul(u128::from(sample_rate_hz))
        .and_then(|v| v.checked_add(denom / 2))
        .ok_or(PeriodicityAlignError::ArithmeticOverflow)?;
    let frames = numerator / denom;
    u32::try_from(frames).map_err(|_| PeriodicityAlignError::ArithmeticOverflow)
}

pub fn is_dma_aligned(
    buffer_frames: u32,
    block_align_bytes: u16,
    dma_alignment_bytes: u32,
) -> bool {
    if dma_alignment_bytes == 0 || !dma_alignment_bytes.is_power_of_two() {
        return false;
    }
    let total_bytes = u64::from(buffer_frames).saturating_mul(u64::from(block_align_bytes));
    total_bytes.is_multiple_of(u64::from(dma_alignment_bytes))
}

pub fn compute_dma_aligned_frames(
    raw_frames: u32,
    block_align_bytes: u16,
    dma_alignment_bytes: u32,
) -> Result<u32, PeriodicityAlignError> {
    if raw_frames == 0 {
        return Err(PeriodicityAlignError::ZeroBufferFrames);
    }
    if block_align_bytes == 0 {
        return Err(PeriodicityAlignError::InvalidBlockAlign {
            expected_min: 1,
            actual: 0,
        });
    }
    if dma_alignment_bytes == 0 || !dma_alignment_bytes.is_power_of_two() {
        return Err(PeriodicityAlignError::InvalidDmaAlignment(
            dma_alignment_bytes,
        ));
    }
    let block = u64::from(block_align_bytes);
    let align = u64::from(dma_alignment_bytes);
    let gcd = compute_gcd(block, align);
    let frame_step = align / gcd;
    let raw = u64::from(raw_frames);
    let remainder = raw % frame_step;
    let aligned = if remainder == 0 {
        raw
    } else {
        raw.checked_add(frame_step - remainder)
            .ok_or(PeriodicityAlignError::ArithmeticOverflow)?
    };
    u32::try_from(aligned).map_err(|_| PeriodicityAlignError::ArithmeticOverflow)
}

fn compute_gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

#[derive(Debug, Clone)]
pub struct PeriodicityReinitStateMachine {
    format: ExclusiveStreamFormat,
    config: PeriodicityReinitConfig,
    phase: InitPhase,
    attempt_count: u32,
    last_aligned: Option<AlignedBufferSpec>,
    audit_log: BTreeMap<u32, ReinitAttemptRecord>,
    seen_buffer_frames: BTreeSet<u32>,
}

impl PeriodicityReinitStateMachine {
    pub fn new(
        format: ExclusiveStreamFormat,
        config: PeriodicityReinitConfig,
    ) -> Result<Self, PeriodicityAlignError> {
        format.validate()?;
        config.validate()?;
        Ok(Self {
            format,
            config,
            phase: InitPhase::Initial,
            attempt_count: 0,
            last_aligned: None,
            audit_log: BTreeMap::new(),
            seen_buffer_frames: BTreeSet::new(),
        })
    }

    pub fn phase(&self) -> InitPhase {
        self.phase
    }

    pub fn attempt_count(&self) -> u32 {
        self.attempt_count
    }

    pub fn last_aligned(&self) -> Option<AlignedBufferSpec> {
        self.last_aligned
    }

    pub fn audit_log(&self) -> &BTreeMap<u32, ReinitAttemptRecord> {
        &self.audit_log
    }

    pub fn handle_init_result(
        &mut self,
        hresult_raw: i32,
        reported_buffer_frames: Option<u32>,
    ) -> Result<ReinitDirective, PeriodicityAlignError> {
        if !matches!(self.phase, InitPhase::Initial | InitPhase::AwaitingReinit) {
            return Err(PeriodicityAlignError::InvalidStateTransition(self.phase));
        }

        let code = InitHresultCode::from_raw(hresult_raw);
        let attempt_index = self.attempt_count + 1;
        self.attempt_count = attempt_index;

        match code {
            InitHresultCode::Ok => {
                self.phase = InitPhase::Ready;
                if let Some(frames) = reported_buffer_frames {
                    let duration_hns =
                        compute_aligned_duration_hns(frames, self.format.sample_rate_hz)?;
                    let effective_bytes =
                        u64::from(frames).saturating_mul(u64::from(self.format.block_align_bytes));
                    let period_hns = match self.config.share_mode {
                        WasapiShareMode::ExclusiveEventDriven => duration_hns,
                        WasapiShareMode::ExclusiveTimerDriven => {
                            duration_hns.max(self.config.device_min_period_hns)
                        }
                    };
                    self.last_aligned = Some(AlignedBufferSpec {
                        buffer_frames: frames,
                        aligned_duration_hns: duration_hns,
                        aligned_period_hns: period_hns,
                        effective_bytes,
                        dma_aligned: is_dma_aligned(
                            frames,
                            self.format.block_align_bytes,
                            self.format.dma_alignment_bytes,
                        ),
                        attempt_index,
                    });
                }
                self.audit_log.insert(
                    attempt_index,
                    ReinitAttemptRecord {
                        attempt_index,
                        hresult_code: code,
                        reported_buffer_frames,
                        computed_duration_hns: self.last_aligned.map(|s| s.aligned_duration_hns),
                        computed_period_hns: self.last_aligned.map(|s| s.aligned_period_hns),
                        resulting_phase: self.phase,
                    },
                );
                Ok(ReinitDirective::InitializedReady)
            }
            InitHresultCode::BufferSizeNotAligned => {
                let raw_frames = reported_buffer_frames
                    .ok_or(PeriodicityAlignError::MissingReportedBufferFrames)?;
                if raw_frames == 0 {
                    self.phase = InitPhase::Failed;
                    return Err(PeriodicityAlignError::ZeroBufferFrames);
                }

                if attempt_index > self.config.max_reinit_attempts {
                    if self.config.allow_shared_fallback {
                        self.phase = InitPhase::FallbackShared;
                        self.audit_log.insert(
                            attempt_index,
                            ReinitAttemptRecord {
                                attempt_index,
                                hresult_code: code,
                                reported_buffer_frames: Some(raw_frames),
                                computed_duration_hns: None,
                                computed_period_hns: None,
                                resulting_phase: self.phase,
                            },
                        );
                        return Ok(ReinitDirective::FallbackToSharedMode {
                            reason: String::from("独占模式周期性对齐重试耗尽，已回退至共享模式"),
                        });
                    }
                    self.phase = InitPhase::Failed;
                    self.audit_log.insert(
                        attempt_index,
                        ReinitAttemptRecord {
                            attempt_index,
                            hresult_code: code,
                            reported_buffer_frames: Some(raw_frames),
                            computed_duration_hns: None,
                            computed_period_hns: None,
                            resulting_phase: self.phase,
                        },
                    );
                    return Err(PeriodicityAlignError::RetryExhausted {
                        attempts: attempt_index,
                        max_attempts: self.config.max_reinit_attempts,
                    });
                }

                if !self.seen_buffer_frames.insert(raw_frames) {
                    if self.config.allow_shared_fallback {
                        self.phase = InitPhase::FallbackShared;
                        return Ok(ReinitDirective::FallbackToSharedMode {
                            reason: String::from("检测到硬件缓冲帧数重复振荡，已回退至共享模式"),
                        });
                    }
                    self.phase = InitPhase::Failed;
                    return Err(PeriodicityAlignError::BufferFrameOscillation(raw_frames));
                }

                let aligned_frames = compute_dma_aligned_frames(
                    raw_frames,
                    self.format.block_align_bytes,
                    self.format.dma_alignment_bytes,
                )?;
                let aligned_duration_hns =
                    compute_aligned_duration_hns(aligned_frames, self.format.sample_rate_hz)?;
                let aligned_period_hns = match self.config.share_mode {
                    WasapiShareMode::ExclusiveEventDriven => aligned_duration_hns,
                    WasapiShareMode::ExclusiveTimerDriven => {
                        aligned_duration_hns.max(self.config.device_min_period_hns)
                    }
                };
                let effective_bytes = u64::from(aligned_frames)
                    .saturating_mul(u64::from(self.format.block_align_bytes));
                let spec = AlignedBufferSpec {
                    buffer_frames: aligned_frames,
                    aligned_duration_hns,
                    aligned_period_hns,
                    effective_bytes,
                    dma_aligned: true,
                    attempt_index,
                };
                self.last_aligned = Some(spec);
                self.phase = InitPhase::AwaitingReinit;
                self.audit_log.insert(
                    attempt_index,
                    ReinitAttemptRecord {
                        attempt_index,
                        hresult_code: code,
                        reported_buffer_frames: Some(raw_frames),
                        computed_duration_hns: Some(aligned_duration_hns),
                        computed_period_hns: Some(aligned_period_hns),
                        resulting_phase: self.phase,
                    },
                );
                Ok(ReinitDirective::ReinitializeWith(spec))
            }
            other => {
                self.phase = InitPhase::Failed;
                self.audit_log.insert(
                    attempt_index,
                    ReinitAttemptRecord {
                        attempt_index,
                        hresult_code: other,
                        reported_buffer_frames,
                        computed_duration_hns: None,
                        computed_period_hns: None,
                        resulting_phase: self.phase,
                    },
                );
                Err(PeriodicityAlignError::UnrecoverableHresult(other.to_raw()))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JitterGuardAction {
    Nominal,
    WarnJitter {
        delta_hns: u64,
        drift_ppm: u32,
    },
    ExpandSafetyHeadroom {
        recommended_period_hns: u64,
        delta_hns: u64,
    },
    TriggerRealign {
        consecutive_violations: u32,
        recommended_period_hns: u64,
    },
}

#[derive(Debug, Clone)]
pub struct ClockJitterGuard {
    config: JitterGuardConfig,
    nominal_period_hns: u64,
    last_timestamp_hns: Option<u64>,
    total_callbacks: u64,
    consecutive_violations: u32,
    max_observed_jitter_hns: u64,
    cumulative_signed_drift_hns: i128,
    event_counters: BTreeMap<String, u64>,
}

impl ClockJitterGuard {
    pub fn new(
        config: JitterGuardConfig,
        nominal_period_hns: u64,
    ) -> Result<Self, PeriodicityAlignError> {
        config.validate()?;
        if nominal_period_hns == 0 {
            return Err(PeriodicityAlignError::ZeroNominalPeriod);
        }
        Ok(Self {
            config,
            nominal_period_hns,
            last_timestamp_hns: None,
            total_callbacks: 0,
            consecutive_violations: 0,
            max_observed_jitter_hns: 0,
            cumulative_signed_drift_hns: 0,
            event_counters: BTreeMap::new(),
        })
    }

    pub fn observe_callback(
        &mut self,
        timestamp_hns: u64,
    ) -> Result<JitterGuardAction, PeriodicityAlignError> {
        let Some(prev) = self.last_timestamp_hns else {
            self.last_timestamp_hns = Some(timestamp_hns);
            self.total_callbacks = 1;
            self.bump_counter("nominal");
            return Ok(JitterGuardAction::Nominal);
        };

        if timestamp_hns < prev {
            return Err(PeriodicityAlignError::NonMonotonicTimestamp {
                previous_hns: prev,
                current_hns: timestamp_hns,
            });
        }

        let elapsed_hns = timestamp_hns - prev;
        self.last_timestamp_hns = Some(timestamp_hns);
        self.total_callbacks = self.total_callbacks.saturating_add(1);

        let signed_error = i128::from(elapsed_hns) - i128::from(self.nominal_period_hns);
        let delta_hns = signed_error.unsigned_abs() as u64;
        self.cumulative_signed_drift_hns = self
            .cumulative_signed_drift_hns
            .saturating_add(signed_error);
        if delta_hns > self.max_observed_jitter_hns {
            self.max_observed_jitter_hns = delta_hns;
        }

        let drift_ppm = self.estimated_drift_ppm();
        let jitter_exceeded = delta_hns > self.config.max_period_jitter_hns;
        let drift_exceeded = drift_ppm > self.config.max_drift_ppm;

        if !jitter_exceeded && !drift_exceeded {
            self.consecutive_violations = 0;
            self.bump_counter("nominal");
            return Ok(JitterGuardAction::Nominal);
        }

        self.consecutive_violations = self.consecutive_violations.saturating_add(1);
        let recommended = self.recommended_period_hns();

        if self.config.max_consecutive_jitter_violations > 0
            && self.consecutive_violations >= self.config.max_consecutive_jitter_violations
        {
            self.bump_counter("trigger_realign");
            return Ok(JitterGuardAction::TriggerRealign {
                consecutive_violations: self.consecutive_violations,
                recommended_period_hns: recommended,
            });
        }

        if delta_hns >= self.config.max_period_jitter_hns.saturating_mul(2) {
            self.bump_counter("expand_headroom");
            return Ok(JitterGuardAction::ExpandSafetyHeadroom {
                recommended_period_hns: recommended,
                delta_hns,
            });
        }

        self.bump_counter("warn_jitter");
        Ok(JitterGuardAction::WarnJitter {
            delta_hns,
            drift_ppm,
        })
    }

    pub fn estimated_drift_ppm(&self) -> u32 {
        let intervals = self.total_callbacks.saturating_sub(1);
        if intervals == 0 {
            return 0;
        }
        let expected_total =
            u128::from(intervals).saturating_mul(u128::from(self.nominal_period_hns));
        if expected_total == 0 {
            return 0;
        }
        let abs_drift = self.cumulative_signed_drift_hns.unsigned_abs();
        let ppm = abs_drift.saturating_mul(1_000_000) / expected_total;
        u32::try_from(ppm).unwrap_or(u32::MAX)
    }

    pub fn recommended_period_hns(&self) -> u64 {
        let headroom = self
            .nominal_period_hns
            .saturating_mul(u64::from(self.config.safety_headroom_pct))
            / 100;
        self.nominal_period_hns
            .saturating_add(headroom.max(self.max_observed_jitter_hns))
    }

    pub fn max_observed_jitter_hns(&self) -> u64 {
        self.max_observed_jitter_hns
    }

    pub fn consecutive_violations(&self) -> u32 {
        self.consecutive_violations
    }

    pub fn event_counters(&self) -> &BTreeMap<String, u64> {
        &self.event_counters
    }

    pub fn reset(&mut self) {
        self.last_timestamp_hns = None;
        self.total_callbacks = 0;
        self.consecutive_violations = 0;
        self.max_observed_jitter_hns = 0;
        self.cumulative_signed_drift_hns = 0;
        self.event_counters.clear();
    }

    fn bump_counter(&mut self, key: &str) {
        let entry = self.event_counters.entry(String::from(key)).or_insert(0);
        *entry = entry.saturating_add(1);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecAuditSummary {
    pub phase: InitPhase,
    pub total_attempts: u32,
    pub aligned_buffer: Option<AlignedBufferSpec>,
    pub drift_ppm: u32,
    pub max_observed_jitter_hns: u64,
    pub event_counters: BTreeMap<String, u64>,
}

pub fn build_audit_summary(
    machine: &PeriodicityReinitStateMachine,
    guard: &ClockJitterGuard,
) -> SpecAuditSummary {
    SpecAuditSummary {
        phase: machine.phase(),
        total_attempts: machine.attempt_count(),
        aligned_buffer: machine.last_aligned(),
        drift_ppm: guard.estimated_drift_ppm(),
        max_observed_jitter_hns: guard.max_observed_jitter_hns(),
        event_counters: guard.event_counters().clone(),
    }
}

#[cfg(test)]
mod tests;
