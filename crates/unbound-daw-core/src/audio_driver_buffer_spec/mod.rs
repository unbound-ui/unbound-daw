use std::collections::BTreeSet;
use std::fmt;

pub const AUDIO_DRIVER_BUFFER_SPEC_SCHEMA_VERSION: u32 = 1;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
pub const MIN_BUFFER_FRAMES: u32 = 16;
pub const MAX_BUFFER_FRAMES: u32 = 8_192;
pub const MAX_CLOCK_TOLERANCE_PPM: u32 = 500;

pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

pub fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn fnv1a_64_hex(bytes: &[u8]) -> String {
    format!("{:016x}", fnv1a_64_bytes(bytes))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DriverBufferSpecError {
    EmptyDeviceId,
    EmptyDriverName,
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidBufferSize {
        frames: u32,
    },
    EmptySampleRateList,
    EmptyBufferSizeList {
        rate_hz: u32,
    },
    UnsupportedConfiguration {
        rate_hz: u32,
        frames: u32,
    },
    InvalidChannelCount {
        input_channels: u16,
        output_channels: u16,
    },
    EmptyClockSourceList,
    ClockSourceUnavailable {
        source: ClockSourceKind,
    },
    InvalidClockTolerancePpm {
        ppm: u32,
    },
    InvalidFallbackLatencyLimit,
    InvalidFallbackLadder,
    JsonSyntaxError {
        position: usize,
        detail: String,
    },
    JsonSchemaError {
        field: &'static str,
        detail: String,
    },
    UnsupportedSchemaVersion {
        expected: u32,
        actual: u32,
    },
    ChecksumMismatch {
        expected: String,
        actual: String,
    },
}

impl fmt::Display for DriverBufferSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDeviceId => write!(f, "音频设备标识不能为空。"),
            Self::EmptyDriverName => write!(f, "音频驱动名称不能为空。"),
            Self::InvalidSampleRate { rate_hz } => write!(
                f,
                "采样率 {rate_hz} Hz 无效，须位于 {MIN_SAMPLE_RATE_HZ} Hz 至 {MAX_SAMPLE_RATE_HZ} Hz 之间。"
            ),
            Self::InvalidBufferSize { frames } => write!(
                f,
                "缓冲帧长 {frames} 无效，须位于 {MIN_BUFFER_FRAMES} 至 {MAX_BUFFER_FRAMES} 帧之间。"
            ),
            Self::EmptySampleRateList => write!(f, "设备能力矩阵至少需要包含一个可用采样率。"),
            Self::EmptyBufferSizeList { rate_hz } => {
                write!(f, "采样率 {rate_hz} Hz 下至少需要声明一个可用缓冲帧长。")
            }
            Self::UnsupportedConfiguration { rate_hz, frames } => write!(
                f,
                "当前音频设备不支持采样率 {rate_hz} Hz 与缓冲帧长 {frames} 帧的组合。"
            ),
            Self::InvalidChannelCount {
                input_channels,
                output_channels,
            } => write!(
                f,
                "通道配置无效：输入 {input_channels} 通道、输出 {output_channels} 通道，至少需要一个有效通道。"
            ),
            Self::EmptyClockSourceList => write!(f, "硬件时钟能力列表不能为空。"),
            Self::ClockSourceUnavailable { source } => {
                write!(f, "请求的硬件时钟源（{source}）在当前设备上不可用。")
            }
            Self::InvalidClockTolerancePpm { ppm } => write!(
                f,
                "时钟频偏容差 {ppm} ppm 超出允许范围（0 至 {MAX_CLOCK_TOLERANCE_PPM} ppm）。"
            ),
            Self::InvalidFallbackLatencyLimit => {
                write!(f, "延迟上限必须为非负有限数值。")
            }
            Self::InvalidFallbackLadder => {
                write!(f, "当前设备与延迟约束下无法生成任何可用的安全降级配置。")
            }
            Self::JsonSyntaxError { position, detail } => {
                write!(f, "JSON 语法错误（字节位置 {position}）：{detail}")
            }
            Self::JsonSchemaError { field, detail } => {
                write!(f, "JSON 字段“{field}”校验失败：{detail}")
            }
            Self::UnsupportedSchemaVersion { expected, actual } => {
                write!(f, "不支持的规格版本 {actual}，当前仅支持版本 {expected}。")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(f, "规格校验和不匹配：期望 {expected}，实际 {actual}。")
            }
        }
    }
}

impl std::error::Error for DriverBufferSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DriverBackendKind {
    Asio,
    WasapiExclusive,
    WasapiShared,
    CoreAudio,
    Jack,
    Alsa,
    PipeWire,
    Dummy,
}

impl DriverBackendKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Asio => "asio",
            Self::WasapiExclusive => "wasapi_exclusive",
            Self::WasapiShared => "wasapi_shared",
            Self::CoreAudio => "core_audio",
            Self::Jack => "jack",
            Self::Alsa => "alsa",
            Self::PipeWire => "pipewire",
            Self::Dummy => "dummy",
        }
    }

    pub fn parse_str(value: &str) -> Option<Self> {
        match value {
            "asio" => Some(Self::Asio),
            "wasapi_exclusive" => Some(Self::WasapiExclusive),
            "wasapi_shared" => Some(Self::WasapiShared),
            "core_audio" => Some(Self::CoreAudio),
            "jack" => Some(Self::Jack),
            "alsa" => Some(Self::Alsa),
            "pipewire" => Some(Self::PipeWire),
            "dummy" => Some(Self::Dummy),
            _ => None,
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Asio => "ASIO 低延迟驱动",
            Self::WasapiExclusive => "WASAPI 独占模式",
            Self::WasapiShared => "WASAPI 共享模式",
            Self::CoreAudio => "CoreAudio 核心音频",
            Self::Jack => "JACK 音频服务",
            Self::Alsa => "ALSA 硬件接口",
            Self::PipeWire => "PipeWire 音频总线",
            Self::Dummy => "虚拟离线驱动",
        }
    }
}

impl fmt::Display for DriverBackendKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockSourceKind {
    InternalOscillator,
    WordClockBnc,
    SpdifCoax,
    AdatOptical,
    AesEbu,
    PtpV2,
    SystemMonotonic,
}

impl ClockSourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InternalOscillator => "internal_oscillator",
            Self::WordClockBnc => "word_clock_bnc",
            Self::SpdifCoax => "spdif_coax",
            Self::AdatOptical => "adat_optical",
            Self::AesEbu => "aes_ebu",
            Self::PtpV2 => "ptp_v2",
            Self::SystemMonotonic => "system_monotonic",
        }
    }

    pub fn parse_str(value: &str) -> Option<Self> {
        match value {
            "internal_oscillator" => Some(Self::InternalOscillator),
            "word_clock_bnc" => Some(Self::WordClockBnc),
            "spdif_coax" => Some(Self::SpdifCoax),
            "adat_optical" => Some(Self::AdatOptical),
            "aes_ebu" => Some(Self::AesEbu),
            "ptp_v2" => Some(Self::PtpV2),
            "system_monotonic" => Some(Self::SystemMonotonic),
            _ => None,
        }
    }

    pub fn is_external(self) -> bool {
        matches!(
            self,
            Self::WordClockBnc | Self::SpdifCoax | Self::AdatOptical | Self::AesEbu | Self::PtpV2
        )
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::InternalOscillator => "板载内部晶振",
            Self::WordClockBnc => "BNC 字时钟",
            Self::SpdifCoax => "S/PDIF 同轴时钟",
            Self::AdatOptical => "ADAT 光纤时钟",
            Self::AesEbu => "AES/EBU 数字时钟",
            Self::PtpV2 => "PTP v2 网络时钟",
            Self::SystemMonotonic => "系统单调时钟",
        }
    }
}

impl fmt::Display for ClockSourceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name_zh())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SampleRateBufferCapability {
    pub rate_hz: u32,
    pub buffer_frames: Vec<u32>,
    pub hardware_roundtrip_extra_frames: u32,
    pub exclusive_mode_capable: bool,
}

impl SampleRateBufferCapability {
    pub fn validate(&self) -> Result<(), DriverBufferSpecError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.rate_hz) {
            return Err(DriverBufferSpecError::InvalidSampleRate {
                rate_hz: self.rate_hz,
            });
        }
        if self.buffer_frames.is_empty() {
            return Err(DriverBufferSpecError::EmptyBufferSizeList {
                rate_hz: self.rate_hz,
            });
        }
        for &frames in &self.buffer_frames {
            if !(MIN_BUFFER_FRAMES..=MAX_BUFFER_FRAMES).contains(&frames) {
                return Err(DriverBufferSpecError::InvalidBufferSize { frames });
            }
        }
        Ok(())
    }

    pub fn normalize(&mut self) -> Result<(), DriverBufferSpecError> {
        self.validate()?;
        self.buffer_frames.sort_unstable();
        self.buffer_frames.dedup();
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriverCapabilityMatrix {
    pub device_id: String,
    pub driver_name: String,
    pub backend: DriverBackendKind,
    pub input_channels: u16,
    pub output_channels: u16,
    pub capabilities: Vec<SampleRateBufferCapability>,
    pub supported_clock_sources: Vec<ClockSourceKind>,
    pub max_clock_tolerance_ppm: u32,
}

impl DriverCapabilityMatrix {
    pub fn validate(&self) -> Result<(), DriverBufferSpecError> {
        if self.device_id.trim().is_empty() {
            return Err(DriverBufferSpecError::EmptyDeviceId);
        }
        if self.driver_name.trim().is_empty() {
            return Err(DriverBufferSpecError::EmptyDriverName);
        }
        if self.input_channels == 0 && self.output_channels == 0 {
            return Err(DriverBufferSpecError::InvalidChannelCount {
                input_channels: self.input_channels,
                output_channels: self.output_channels,
            });
        }
        if self.capabilities.is_empty() {
            return Err(DriverBufferSpecError::EmptySampleRateList);
        }
        for cap in &self.capabilities {
            cap.validate()?;
        }
        if self.supported_clock_sources.is_empty() {
            return Err(DriverBufferSpecError::EmptyClockSourceList);
        }
        if self.max_clock_tolerance_ppm > MAX_CLOCK_TOLERANCE_PPM {
            return Err(DriverBufferSpecError::InvalidClockTolerancePpm {
                ppm: self.max_clock_tolerance_ppm,
            });
        }
        Ok(())
    }

    pub fn normalized(&self) -> Result<Self, DriverBufferSpecError> {
        let mut copy = self.clone();
        copy.normalize()?;
        Ok(copy)
    }

    pub fn normalize(&mut self) -> Result<(), DriverBufferSpecError> {
        self.device_id = self.device_id.trim().to_string();
        self.driver_name = self.driver_name.trim().to_string();
        self.validate()?;

        let mut merged: Vec<SampleRateBufferCapability> =
            Vec::with_capacity(self.capabilities.len());
        let mut raw_caps = std::mem::take(&mut self.capabilities);
        raw_caps.sort_by_key(|c| c.rate_hz);
        for mut cap in raw_caps {
            cap.normalize()?;
            if let Some(last) = merged.last_mut()
                && last.rate_hz == cap.rate_hz
            {
                last.buffer_frames.extend(cap.buffer_frames);
                last.buffer_frames.sort_unstable();
                last.buffer_frames.dedup();
                last.hardware_roundtrip_extra_frames = last
                    .hardware_roundtrip_extra_frames
                    .max(cap.hardware_roundtrip_extra_frames);
                last.exclusive_mode_capable =
                    last.exclusive_mode_capable && cap.exclusive_mode_capable;
            } else {
                merged.push(cap);
            }
        }
        self.capabilities = merged;

        self.supported_clock_sources.sort();
        self.supported_clock_sources.dedup();
        Ok(())
    }

    pub fn capability_for_rate(&self, rate_hz: u32) -> Option<&SampleRateBufferCapability> {
        self.capabilities.iter().find(|c| c.rate_hz == rate_hz)
    }

    pub fn supports(&self, rate_hz: u32, buffer_frames: u32) -> bool {
        self.capability_for_rate(rate_hz)
            .is_some_and(|c| c.buffer_frames.contains(&buffer_frames))
    }

    pub fn supported_sample_rates(&self) -> Vec<u32> {
        let mut rates: Vec<u32> = self.capabilities.iter().map(|c| c.rate_hz).collect();
        rates.sort_unstable();
        rates.dedup();
        rates
    }

    pub fn roundtrip_latency_frames(
        &self,
        rate_hz: u32,
        buffer_frames: u32,
    ) -> Result<u64, DriverBufferSpecError> {
        let cap = self.capability_for_rate(rate_hz).ok_or(
            DriverBufferSpecError::UnsupportedConfiguration {
                rate_hz,
                frames: buffer_frames,
            },
        )?;
        if !cap.buffer_frames.contains(&buffer_frames) {
            return Err(DriverBufferSpecError::UnsupportedConfiguration {
                rate_hz,
                frames: buffer_frames,
            });
        }
        let roundtrip = u64::from(buffer_frames)
            .saturating_mul(2)
            .saturating_add(u64::from(cap.hardware_roundtrip_extra_frames));
        Ok(roundtrip)
    }

    pub fn estimate_nominal_latency_ms(
        &self,
        rate_hz: u32,
        buffer_frames: u32,
    ) -> Result<f64, DriverBufferSpecError> {
        let frames = self.roundtrip_latency_frames(rate_hz, buffer_frames)?;
        Ok((frames as f64) * 1000.0 / f64::from(rate_hz))
    }

    pub fn supports_clock(&self, source: ClockSourceKind) -> bool {
        self.supported_clock_sources.contains(&source)
    }

    pub fn to_canonical_json(&self) -> Result<String, DriverBufferSpecError> {
        let norm = self.normalized()?;
        let mut out = String::with_capacity(512);
        write_matrix_json(&norm, &mut out);
        Ok(out)
    }

    pub fn compute_fnv1a64_hex(&self) -> Result<String, DriverBufferSpecError> {
        let json = self.to_canonical_json()?;
        Ok(fnv1a_64_hex(json.as_bytes()))
    }

    pub fn from_canonical_json(input: &str) -> Result<Self, DriverBufferSpecError> {
        let value = parse_json(input)?;
        let matrix = decode_matrix(&value)?;
        matrix.normalized()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FallbackReason {
    ExactMatch,
    BufferRaisedForSafety,
    BufferLoweredToSupported,
    SampleRateSnappedToNearest,
    ExclusiveModeDowngraded,
}

impl FallbackReason {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::ExactMatch => "精确匹配首选配置",
            Self::BufferRaisedForSafety => "增大缓冲帧长以提升实时稳定性",
            Self::BufferLoweredToSupported => "调整至设备支持的较低缓冲帧长",
            Self::SampleRateSnappedToNearest => "采样率对齐至最接近的硬件支持值",
            Self::ExclusiveModeDowngraded => "设备不支持独占模式，已回退为共享模式",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FallbackPolicy {
    pub preferred_rate_hz: u32,
    pub preferred_buffer_frames: u32,
    pub max_acceptable_latency_ms: f64,
    pub prefer_power_of_two: bool,
    pub require_exclusive_mode: bool,
    pub max_steps: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FallbackLadderStep {
    pub rank: usize,
    pub rate_hz: u32,
    pub buffer_frames: u32,
    pub nominal_latency_ms: f64,
    pub exclusive_mode: bool,
    pub reason: FallbackReason,
    pub note_zh: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FallbackLadderPlan {
    pub requested_rate_hz: u32,
    pub requested_buffer_frames: u32,
    pub steps: Vec<FallbackLadderStep>,
}

impl FallbackLadderPlan {
    pub fn build(
        matrix: &DriverCapabilityMatrix,
        policy: &FallbackPolicy,
    ) -> Result<Self, DriverBufferSpecError> {
        let norm = matrix.normalized()?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&policy.preferred_rate_hz) {
            return Err(DriverBufferSpecError::InvalidSampleRate {
                rate_hz: policy.preferred_rate_hz,
            });
        }
        if !(MIN_BUFFER_FRAMES..=MAX_BUFFER_FRAMES).contains(&policy.preferred_buffer_frames) {
            return Err(DriverBufferSpecError::InvalidBufferSize {
                frames: policy.preferred_buffer_frames,
            });
        }
        if !policy.max_acceptable_latency_ms.is_finite() || policy.max_acceptable_latency_ms < 0.0 {
            return Err(DriverBufferSpecError::InvalidFallbackLatencyLimit);
        }

        let mut candidates: Vec<(CandidateKey, FallbackLadderStep)> = Vec::new();
        for cap in &norm.capabilities {
            let exclusive_downgraded = policy.require_exclusive_mode && !cap.exclusive_mode_capable;
            let rate_distance = cap.rate_hz.abs_diff(policy.preferred_rate_hz);
            for &frames in &cap.buffer_frames {
                let roundtrip_frames = u64::from(frames)
                    .saturating_mul(2)
                    .saturating_add(u64::from(cap.hardware_roundtrip_extra_frames));
                let latency_ms = (roundtrip_frames as f64) * 1000.0 / f64::from(cap.rate_hz);
                if policy.max_acceptable_latency_ms > 0.0
                    && latency_ms > policy.max_acceptable_latency_ms
                {
                    continue;
                }
                let reason = if rate_distance > 0 {
                    FallbackReason::SampleRateSnappedToNearest
                } else if exclusive_downgraded {
                    FallbackReason::ExclusiveModeDowngraded
                } else if frames == policy.preferred_buffer_frames {
                    FallbackReason::ExactMatch
                } else if frames > policy.preferred_buffer_frames {
                    FallbackReason::BufferRaisedForSafety
                } else {
                    FallbackReason::BufferLoweredToSupported
                };

                let tier = match reason {
                    FallbackReason::ExactMatch => 0u8,
                    FallbackReason::ExclusiveModeDowngraded => 1,
                    FallbackReason::BufferRaisedForSafety => 2,
                    FallbackReason::BufferLoweredToSupported => 3,
                    FallbackReason::SampleRateSnappedToNearest => 4,
                };
                let non_pow2_penalty = if policy.prefer_power_of_two && !frames.is_power_of_two() {
                    1u8
                } else {
                    0
                };
                let buffer_distance = frames.abs_diff(policy.preferred_buffer_frames);
                let note_zh = format!(
                    "{}（{} Hz / {} 帧，估算往返延迟 {:.2} ms）",
                    reason.display_name_zh(),
                    cap.rate_hz,
                    frames,
                    latency_ms
                );
                let key = CandidateKey {
                    tier,
                    exclusive_penalty: u8::from(exclusive_downgraded),
                    rate_distance,
                    non_pow2_penalty,
                    buffer_distance,
                    rate_hz: cap.rate_hz,
                    buffer_frames: frames,
                };
                candidates.push((
                    key,
                    FallbackLadderStep {
                        rank: 0,
                        rate_hz: cap.rate_hz,
                        buffer_frames: frames,
                        nominal_latency_ms: latency_ms,
                        exclusive_mode: cap.exclusive_mode_capable,
                        reason,
                        note_zh,
                    },
                ));
            }
        }

        if candidates.is_empty() {
            return Err(DriverBufferSpecError::InvalidFallbackLadder);
        }

        candidates.sort_by_key(|(k, _)| *k);
        let limit = if policy.max_steps == 0 {
            candidates.len()
        } else {
            policy.max_steps.min(candidates.len())
        };
        let steps: Vec<FallbackLadderStep> = candidates
            .into_iter()
            .take(limit)
            .enumerate()
            .map(|(idx, (_, mut step))| {
                step.rank = idx;
                step
            })
            .collect();

        Ok(Self {
            requested_rate_hz: policy.preferred_rate_hz,
            requested_buffer_frames: policy.preferred_buffer_frames,
            steps,
        })
    }

    pub fn primary(&self) -> Option<&FallbackLadderStep> {
        self.steps.first()
    }

    pub fn next_safer_after(
        &self,
        current_rate_hz: u32,
        current_buffer_frames: u32,
    ) -> Option<&FallbackLadderStep> {
        self.steps.iter().find(|step| {
            step.rate_hz == current_rate_hz && step.buffer_frames > current_buffer_frames
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CandidateKey {
    tier: u8,
    exclusive_penalty: u8,
    rate_distance: u32,
    non_pow2_penalty: u8,
    buffer_distance: u32,
    rate_hz: u32,
    buffer_frames: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClockSelectionRequest {
    pub primary_clock: ClockSourceKind,
    pub fallback_clocks: Vec<ClockSourceKind>,
    pub target_rate_hz: u32,
    pub external_rate_hz: Option<u32>,
    pub observed_drift_ppm: i32,
    pub external_lock_acquired: bool,
    pub dual_master_detected: bool,
    pub word_clock_loop_detected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockConflictKind {
    RequestedSourceUnavailable,
    ExternalClockUnlocked,
    SampleRateMismatch,
    DriftExceedsTolerance,
    DualMasterConflict,
    WordClockLoopDetected,
    FallbackEngaged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockDiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClockDiagnosticItem {
    pub kind: ClockConflictKind,
    pub severity: ClockDiagnosticSeverity,
    pub message_zh: String,
    pub recommendation_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClockSelectionReport {
    pub selected_clock: ClockSourceKind,
    pub used_fallback: bool,
    pub healthy: bool,
    pub diagnostics: Vec<ClockDiagnosticItem>,
}

impl ClockSelectionReport {
    pub fn evaluate(
        matrix: &DriverCapabilityMatrix,
        request: &ClockSelectionRequest,
    ) -> Result<Self, DriverBufferSpecError> {
        let norm = matrix.normalized()?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&request.target_rate_hz) {
            return Err(DriverBufferSpecError::InvalidSampleRate {
                rate_hz: request.target_rate_hz,
            });
        }

        let mut diagnostics = Vec::new();

        if request.dual_master_detected {
            diagnostics.push(ClockDiagnosticItem {
                kind: ClockConflictKind::DualMasterConflict,
                severity: ClockDiagnosticSeverity::Critical,
                message_zh: "检测到多个硬件主时钟源同时输出时钟信号。".to_string(),
                recommendation_zh: "请仅保留一台设备作为主时钟源，并将其余设备切换为外部同步从属模式。".to_string(),
            });
        }

        if request.word_clock_loop_detected {
            diagnostics.push(ClockDiagnosticItem {
                kind: ClockConflictKind::WordClockLoopDetected,
                severity: ClockDiagnosticSeverity::Critical,
                message_zh: "检测到 BNC 字时钟链路存在闭合环路。".to_string(),
                recommendation_zh: "请检查字时钟输入与输出连线，确保拓扑为单向星型或无环菊花链并开启终端 75 欧姆匹配。".to_string(),
            });
        }

        let mut selected = None;
        let mut used_fallback = false;

        let mut attempt_order = Vec::with_capacity(1 + request.fallback_clocks.len());
        attempt_order.push(request.primary_clock);
        for &fb in &request.fallback_clocks {
            if !attempt_order.contains(&fb) {
                attempt_order.push(fb);
            }
        }

        for (index, candidate) in attempt_order.into_iter().enumerate() {
            let is_primary = index == 0;
            if !norm.supports_clock(candidate) {
                diagnostics.push(ClockDiagnosticItem {
                    kind: ClockConflictKind::RequestedSourceUnavailable,
                    severity: if is_primary {
                        ClockDiagnosticSeverity::Warning
                    } else {
                        ClockDiagnosticSeverity::Info
                    },
                    message_zh: format!("当前设备不支持时钟源“{candidate}”。"),
                    recommendation_zh: "请选择设备能力矩阵中已声明的硬件时钟源。".to_string(),
                });
                continue;
            }

            if candidate.is_external() {
                if !request.external_lock_acquired {
                    diagnostics.push(ClockDiagnosticItem {
                        kind: ClockConflictKind::ExternalClockUnlocked,
                        severity: ClockDiagnosticSeverity::Warning,
                        message_zh: format!("外部时钟源“{candidate}”尚未锁定。"),
                        recommendation_zh: "请检查线缆连接与上游主时钟输出状态，或暂退回板载内部晶振。".to_string(),
                    });
                    continue;
                }
                if let Some(ext_rate) = request.external_rate_hz
                    && ext_rate != request.target_rate_hz
                {
                    diagnostics.push(ClockDiagnosticItem {
                        kind: ClockConflictKind::SampleRateMismatch,
                        severity: ClockDiagnosticSeverity::Warning,
                        message_zh: format!(
                            "外部时钟采样率（{ext_rate} Hz）与目标工程采样率（{} Hz）不一致。",
                            request.target_rate_hz
                        ),
                        recommendation_zh: "请统一上游主时钟与工程采样率，以避免变调、抖动或爆音。"
                            .to_string(),
                    });
                    continue;
                }
            }

            selected = Some(candidate);
            used_fallback = !is_primary;
            break;
        }

        let selected_clock = match selected {
            Some(clock) => clock,
            None => {
                return Err(DriverBufferSpecError::ClockSourceUnavailable {
                    source: request.primary_clock,
                });
            }
        };

        if used_fallback {
            diagnostics.push(ClockDiagnosticItem {
                kind: ClockConflictKind::FallbackEngaged,
                severity: ClockDiagnosticSeverity::Info,
                message_zh: format!(
                    "首选时钟源“{}”不可用，已切换至备用时钟源“{selected_clock}”。",
                    request.primary_clock
                ),
                recommendation_zh: "建议在恢复外部同步前复核多机采样率与延迟补偿设置。".to_string(),
            });
        }

        let abs_drift = request.observed_drift_ppm.unsigned_abs();
        if abs_drift > norm.max_clock_tolerance_ppm {
            diagnostics.push(ClockDiagnosticItem {
                kind: ClockConflictKind::DriftExceedsTolerance,
                severity: ClockDiagnosticSeverity::Critical,
                message_zh: format!(
                    "实测时钟频偏 {} ppm 超出容差上限 {} ppm。",
                    request.observed_drift_ppm, norm.max_clock_tolerance_ppm
                ),
                recommendation_zh: "请检查时钟线缆质量、主从设备温漂或改用更高精度的主时钟源。"
                    .to_string(),
            });
        }

        let healthy = !diagnostics.iter().any(|item| {
            matches!(
                item.severity,
                ClockDiagnosticSeverity::Critical | ClockDiagnosticSeverity::Warning
            )
        });

        Ok(Self {
            selected_clock,
            used_fallback,
            healthy,
            diagnostics,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedDriverBufferSpecEnvelope {
    pub schema_version: u32,
    pub fnv1a64_hex: String,
    pub matrix: DriverCapabilityMatrix,
}

impl SignedDriverBufferSpecEnvelope {
    pub fn seal(matrix: DriverCapabilityMatrix) -> Result<Self, DriverBufferSpecError> {
        let norm = matrix.normalized()?;
        let checksum = norm.compute_fnv1a64_hex()?;
        Ok(Self {
            schema_version: AUDIO_DRIVER_BUFFER_SPEC_SCHEMA_VERSION,
            fnv1a64_hex: checksum,
            matrix: norm,
        })
    }

    pub fn verify(&self) -> Result<(), DriverBufferSpecError> {
        if self.schema_version != AUDIO_DRIVER_BUFFER_SPEC_SCHEMA_VERSION {
            return Err(DriverBufferSpecError::UnsupportedSchemaVersion {
                expected: AUDIO_DRIVER_BUFFER_SPEC_SCHEMA_VERSION,
                actual: self.schema_version,
            });
        }
        let actual = self.matrix.compute_fnv1a64_hex()?;
        if actual != self.fnv1a64_hex {
            return Err(DriverBufferSpecError::ChecksumMismatch {
                expected: self.fnv1a64_hex.clone(),
                actual,
            });
        }
        Ok(())
    }

    pub fn to_json(&self) -> Result<String, DriverBufferSpecError> {
        self.verify()?;
        let norm = self.matrix.normalized()?;
        let mut out = String::with_capacity(640);
        out.push_str("{\"schema_version\":");
        out.push_str(&self.schema_version.to_string());
        out.push_str(",\"fnv1a64_hex\":");
        write_json_string(&self.fnv1a64_hex, &mut out);
        out.push_str(",\"matrix\":");
        write_matrix_json(&norm, &mut out);
        out.push('}');
        Ok(out)
    }

    pub fn from_json(input: &str) -> Result<Self, DriverBufferSpecError> {
        let value = parse_json(input)?;
        let obj = expect_object(&value, "root")?;
        let schema_version = expect_u32_field(obj, "schema_version")?;
        if schema_version != AUDIO_DRIVER_BUFFER_SPEC_SCHEMA_VERSION {
            return Err(DriverBufferSpecError::UnsupportedSchemaVersion {
                expected: AUDIO_DRIVER_BUFFER_SPEC_SCHEMA_VERSION,
                actual: schema_version,
            });
        }
        let checksum = expect_string_field(obj, "fnv1a64_hex")?;
        let matrix_val = find_field(obj, "matrix")?;
        let matrix = decode_matrix(matrix_val)?.normalized()?;
        let envelope = Self {
            schema_version,
            fnv1a64_hex: checksum,
            matrix,
        };
        envelope.verify()?;
        Ok(envelope)
    }
}

fn write_json_string(value: &str, out: &mut String) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_matrix_json(matrix: &DriverCapabilityMatrix, out: &mut String) {
    out.push_str("{\"backend\":");
    write_json_string(matrix.backend.as_str(), out);
    out.push_str(",\"capabilities\":[");
    for (idx, cap) in matrix.capabilities.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str("{\"buffer_frames\":[");
        for (bidx, frames) in cap.buffer_frames.iter().enumerate() {
            if bidx > 0 {
                out.push(',');
            }
            out.push_str(&frames.to_string());
        }
        out.push_str("],\"exclusive_mode_capable\":");
        out.push_str(if cap.exclusive_mode_capable {
            "true"
        } else {
            "false"
        });
        out.push_str(",\"hardware_roundtrip_extra_frames\":");
        out.push_str(&cap.hardware_roundtrip_extra_frames.to_string());
        out.push_str(",\"rate_hz\":");
        out.push_str(&cap.rate_hz.to_string());
        out.push('}');
    }
    out.push_str("],\"device_id\":");
    write_json_string(&matrix.device_id, out);
    out.push_str(",\"driver_name\":");
    write_json_string(&matrix.driver_name, out);
    out.push_str(",\"input_channels\":");
    out.push_str(&matrix.input_channels.to_string());
    out.push_str(",\"max_clock_tolerance_ppm\":");
    out.push_str(&matrix.max_clock_tolerance_ppm.to_string());
    out.push_str(",\"output_channels\":");
    out.push_str(&matrix.output_channels.to_string());
    out.push_str(",\"supported_clock_sources\":[");
    for (idx, source) in matrix.supported_clock_sources.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        write_json_string(source.as_str(), out);
    }
    out.push_str("]}");
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum JsonValue {
    Null,
    Bool(bool),
    Unsigned(u64),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn err(&self, detail: impl Into<String>) -> DriverBufferSpecError {
        DriverBufferSpecError::JsonSyntaxError {
            position: self.pos,
            detail: detail.into(),
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> Result<u8, DriverBufferSpecError> {
        let b = self.peek().ok_or_else(|| self.err("意外到达输入末尾"))?;
        self.pos += 1;
        Ok(b)
    }

    fn parse_value(&mut self) -> Result<JsonValue, DriverBufferSpecError> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => {
                self.consume_literal(b"true")?;
                Ok(JsonValue::Bool(true))
            }
            Some(b'f') => {
                self.consume_literal(b"false")?;
                Ok(JsonValue::Bool(false))
            }
            Some(b'n') => {
                self.consume_literal(b"null")?;
                Ok(JsonValue::Null)
            }
            Some(b'0'..=b'9') => self.parse_unsigned().map(JsonValue::Unsigned),
            Some(_) => Err(self.err("遇到无法识别的 JSON 值起始字符")),
            None => Err(self.err("JSON 内容为空或意外截断")),
        }
    }

    fn consume_literal(&mut self, expected: &[u8]) -> Result<(), DriverBufferSpecError> {
        for &b in expected {
            if self.next_byte()? != b {
                return Err(self.err("字面量拼写无效"));
            }
        }
        Ok(())
    }

    fn parse_unsigned(&mut self) -> Result<u64, DriverBufferSpecError> {
        let start = self.pos;
        if self.peek() == Some(b'0') {
            self.pos += 1;
            if matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err("数字不允许包含前导零"));
            }
        } else {
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            return Err(self.err("当前契约仅接受非负整数数值"));
        }
        let slice = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| self.err("数字包含非法 UTF-8 字节"))?;
        slice
            .parse::<u64>()
            .map_err(|_| self.err("整数溢出或格式无效"))
    }

    fn parse_hex4(&mut self) -> Result<u16, DriverBufferSpecError> {
        let mut value: u16 = 0;
        for _ in 0..4 {
            let b = self.next_byte()?;
            let digit = match b {
                b'0'..=b'9' => u16::from(b - b'0'),
                b'a'..=b'f' => u16::from(b - b'a' + 10),
                b'A'..=b'F' => u16::from(b - b'A' + 10),
                _ => return Err(self.err("Unicode 转义序列包含非十六进制字符")),
            };
            value = (value << 4) | digit;
        }
        Ok(value)
    }

    fn parse_string(&mut self) -> Result<String, DriverBufferSpecError> {
        if self.next_byte()? != b'"' {
            return Err(self.err("字符串必须以双引号开头"));
        }
        let mut out = String::new();
        while let Some(b) = self.peek() {
            match b {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let esc = self.next_byte()?;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            if (0xd800..=0xdbff).contains(&code) {
                                if self.next_byte()? != b'\\' || self.next_byte()? != b'u' {
                                    return Err(self.err("缺少配对的 Unicode 低位代理项"));
                                }
                                let low = self.parse_hex4()?;
                                if !(0xdc00..=0xdfff).contains(&low) {
                                    return Err(self.err("Unicode 低位代理项范围无效"));
                                }
                                let combined = 0x10000
                                    + (((u32::from(code) - 0xd800) << 10)
                                        | (u32::from(low) - 0xdc00));
                                let ch = char::from_u32(combined)
                                    .ok_or_else(|| self.err("Unicode 代理对无法解码为合法字符"))?;
                                out.push(ch);
                            } else {
                                let ch = char::from_u32(u32::from(code))
                                    .ok_or_else(|| self.err("Unicode 码点无效"))?;
                                out.push(ch);
                            }
                        }
                        _ => return Err(self.err("遇到不支持的转义字符")),
                    }
                }
                b if b < 0x20 => {
                    return Err(self.err("字符串内不允许出现未转义控制字符"));
                }
                _ => {
                    let start = self.pos;
                    while let Some(c) = self.peek() {
                        if c == b'"' || c == b'\\' || c < 0x20 {
                            break;
                        }
                        self.pos += 1;
                    }
                    let chunk = std::str::from_utf8(&self.bytes[start..self.pos])
                        .map_err(|_| self.err("字符串包含非法 UTF-8 序列"))?;
                    out.push_str(chunk);
                }
            }
        }
        Err(self.err("字符串缺少闭合双引号"))
    }

    fn parse_array(&mut self) -> Result<JsonValue, DriverBufferSpecError> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.next_byte()? {
                b',' => {
                    self.skip_ws();
                    if self.peek() == Some(b']') {
                        return Err(self.err("数组不允许尾部多余逗号"));
                    }
                }
                b']' => return Ok(JsonValue::Array(items)),
                _ => return Err(self.err("数组元素后必须为逗号或右方括号")),
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, DriverBufferSpecError> {
        self.pos += 1;
        let mut fields = Vec::new();
        let mut seen = BTreeSet::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(fields));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            if !seen.insert(key.clone()) {
                return Err(self.err(format!("对象存在重复键“{key}”")));
            }
            self.skip_ws();
            if self.next_byte()? != b':' {
                return Err(self.err("对象键后必须为冒号"));
            }
            let val = self.parse_value()?;
            fields.push((key, val));
            self.skip_ws();
            match self.next_byte()? {
                b',' => {
                    self.skip_ws();
                    if self.peek() == Some(b'}') {
                        return Err(self.err("对象不允许尾部多余逗号"));
                    }
                }
                b'}' => return Ok(JsonValue::Object(fields)),
                _ => return Err(self.err("对象成员后必须为逗号或右花括号")),
            }
        }
    }
}

fn parse_json(input: &str) -> Result<JsonValue, DriverBufferSpecError> {
    let mut parser = JsonParser::new(input);
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(parser.err("JSON 末尾存在多余内容"));
    }
    Ok(value)
}

fn expect_object<'a>(
    value: &'a JsonValue,
    field: &'static str,
) -> Result<&'a [(String, JsonValue)], DriverBufferSpecError> {
    match value {
        JsonValue::Object(entries) => Ok(entries),
        _ => Err(DriverBufferSpecError::JsonSchemaError {
            field,
            detail: "预期为 JSON 对象。".to_string(),
        }),
    }
}

fn find_field<'a>(
    obj: &'a [(String, JsonValue)],
    field: &'static str,
) -> Result<&'a JsonValue, DriverBufferSpecError> {
    obj.iter()
        .find(|(k, _)| k == field)
        .map(|(_, v)| v)
        .ok_or_else(|| DriverBufferSpecError::JsonSchemaError {
            field,
            detail: "缺少必填字段。".to_string(),
        })
}

fn expect_string_field(
    obj: &[(String, JsonValue)],
    field: &'static str,
) -> Result<String, DriverBufferSpecError> {
    match find_field(obj, field)? {
        JsonValue::String(s) => Ok(s.clone()),
        _ => Err(DriverBufferSpecError::JsonSchemaError {
            field,
            detail: "预期为字符串。".to_string(),
        }),
    }
}

fn expect_u32_field(
    obj: &[(String, JsonValue)],
    field: &'static str,
) -> Result<u32, DriverBufferSpecError> {
    match find_field(obj, field)? {
        JsonValue::Unsigned(v) => {
            u32::try_from(*v).map_err(|_| DriverBufferSpecError::JsonSchemaError {
                field,
                detail: "数值超出 32 位无符号整数范围。".to_string(),
            })
        }
        _ => Err(DriverBufferSpecError::JsonSchemaError {
            field,
            detail: "预期为非负整数。".to_string(),
        }),
    }
}

fn expect_u16_field(
    obj: &[(String, JsonValue)],
    field: &'static str,
) -> Result<u16, DriverBufferSpecError> {
    match find_field(obj, field)? {
        JsonValue::Unsigned(v) => {
            u16::try_from(*v).map_err(|_| DriverBufferSpecError::JsonSchemaError {
                field,
                detail: "数值超出 16 位无符号整数范围。".to_string(),
            })
        }
        _ => Err(DriverBufferSpecError::JsonSchemaError {
            field,
            detail: "预期为非负整数。".to_string(),
        }),
    }
}

fn expect_bool_field(
    obj: &[(String, JsonValue)],
    field: &'static str,
) -> Result<bool, DriverBufferSpecError> {
    match find_field(obj, field)? {
        JsonValue::Bool(b) => Ok(*b),
        _ => Err(DriverBufferSpecError::JsonSchemaError {
            field,
            detail: "预期为布尔值。".to_string(),
        }),
    }
}

fn decode_matrix(value: &JsonValue) -> Result<DriverCapabilityMatrix, DriverBufferSpecError> {
    let obj = expect_object(value, "matrix")?;
    let device_id = expect_string_field(obj, "device_id")?;
    let driver_name = expect_string_field(obj, "driver_name")?;
    let backend_str = expect_string_field(obj, "backend")?;
    let backend = DriverBackendKind::parse_str(&backend_str).ok_or_else(|| {
        DriverBufferSpecError::JsonSchemaError {
            field: "backend",
            detail: format!("未知驱动后端标识“{backend_str}”。"),
        }
    })?;
    let input_channels = expect_u16_field(obj, "input_channels")?;
    let output_channels = expect_u16_field(obj, "output_channels")?;
    let max_clock_tolerance_ppm = expect_u32_field(obj, "max_clock_tolerance_ppm")?;

    let cap_items = match find_field(obj, "capabilities")? {
        JsonValue::Array(items) => items,
        _ => {
            return Err(DriverBufferSpecError::JsonSchemaError {
                field: "capabilities",
                detail: "预期为能力条目数组。".to_string(),
            });
        }
    };
    let mut capabilities = Vec::with_capacity(cap_items.len());
    for item in cap_items {
        let cap_obj = expect_object(item, "capabilities")?;
        let rate_hz = expect_u32_field(cap_obj, "rate_hz")?;
        let hardware_roundtrip_extra_frames =
            expect_u32_field(cap_obj, "hardware_roundtrip_extra_frames")?;
        let exclusive_mode_capable = expect_bool_field(cap_obj, "exclusive_mode_capable")?;
        let buffer_items = match find_field(cap_obj, "buffer_frames")? {
            JsonValue::Array(items) => items,
            _ => {
                return Err(DriverBufferSpecError::JsonSchemaError {
                    field: "buffer_frames",
                    detail: "预期为缓冲帧长数组。".to_string(),
                });
            }
        };
        let mut buffer_frames = Vec::with_capacity(buffer_items.len());
        for buf in buffer_items {
            match buf {
                JsonValue::Unsigned(v) => {
                    let frames =
                        u32::try_from(*v).map_err(|_| DriverBufferSpecError::JsonSchemaError {
                            field: "buffer_frames",
                            detail: "缓冲帧长超出 32 位无符号整数范围。".to_string(),
                        })?;
                    buffer_frames.push(frames);
                }
                _ => {
                    return Err(DriverBufferSpecError::JsonSchemaError {
                        field: "buffer_frames",
                        detail: "缓冲帧长元素预期为非负整数。".to_string(),
                    });
                }
            }
        }
        capabilities.push(SampleRateBufferCapability {
            rate_hz,
            buffer_frames,
            hardware_roundtrip_extra_frames,
            exclusive_mode_capable,
        });
    }

    let clock_items = match find_field(obj, "supported_clock_sources")? {
        JsonValue::Array(items) => items,
        _ => {
            return Err(DriverBufferSpecError::JsonSchemaError {
                field: "supported_clock_sources",
                detail: "预期为时钟源数组。".to_string(),
            });
        }
    };
    let mut supported_clock_sources = Vec::with_capacity(clock_items.len());
    for item in clock_items {
        match item {
            JsonValue::String(s) => {
                let source = ClockSourceKind::parse_str(s).ok_or_else(|| {
                    DriverBufferSpecError::JsonSchemaError {
                        field: "supported_clock_sources",
                        detail: format!("未知时钟源标识“{s}”。"),
                    }
                })?;
                supported_clock_sources.push(source);
            }
            _ => {
                return Err(DriverBufferSpecError::JsonSchemaError {
                    field: "supported_clock_sources",
                    detail: "时钟源元素预期为字符串。".to_string(),
                });
            }
        }
    }

    Ok(DriverCapabilityMatrix {
        device_id,
        driver_name,
        backend,
        input_channels,
        output_channels,
        capabilities,
        supported_clock_sources,
        max_clock_tolerance_ppm,
    })
}

#[cfg(test)]
mod tests;
