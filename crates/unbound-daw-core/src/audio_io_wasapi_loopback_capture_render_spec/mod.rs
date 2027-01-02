use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FLAG_DATA_DISCONTINUITY: u32 = 0x0000_0001;
const FLAG_SILENT: u32 = 0x0000_0002;
const FLAG_TIMESTAMP_ERROR: u32 = 0x0000_0004;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_CHANNELS: u16 = 32;
const MAX_FRAMES_PER_PACKET: u32 = 65_536;
const DENORMAL_THRESHOLD: f32 = 1.0e-30;
const DEFAULT_MAX_SILENCE_FILL_FRAMES: u32 = 4_096;
const DEFAULT_DISCONTINUITY_FADE_FRAMES: u32 = 64;
const DEFAULT_MAX_ROUTING_HOPS: usize = 32;
const DEFAULT_ATTENUATION_DB_LIMIT: f32 = -12.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopbackSpecError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidChannelCount {
        channels: u16,
    },
    InvalidBitDepth {
        bits: u16,
        valid_bits: u16,
    },
    InvalidBlockAlign {
        expected: u16,
        actual: u16,
    },
    PacketTooLarge {
        frames: u32,
        max_frames: u32,
    },
    BufferLengthMismatch {
        expected: usize,
        actual: usize,
    },
    EndpointIdEmpty {
        role: &'static str,
    },
    UnsupportedFormatConversion {
        reason: String,
    },
    InvalidStateTransition {
        from: &'static str,
        to: &'static str,
    },
    FeedbackLoopDetected {
        detail: String,
    },
}

impl fmt::Display for LoopbackSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率无效：{rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "声道数无效：{channels}，允许范围为 1 至 {MAX_CHANNELS}")
            }
            Self::InvalidBitDepth { bits, valid_bits } => {
                write!(f, "位深参数无效：容器位深 {bits}，有效位深 {valid_bits}")
            }
            Self::InvalidBlockAlign { expected, actual } => {
                write!(
                    f,
                    "块对齐字节数不一致：期望 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::PacketTooLarge { frames, max_frames } => {
                write!(
                    f,
                    "单包帧数超出上限：实际 {frames} 帧，上限 {max_frames} 帧"
                )
            }
            Self::BufferLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "缓冲区长度不匹配：期望 {expected} 字节或样本，实际 {actual}"
                )
            }
            Self::EndpointIdEmpty { role } => {
                write!(f, "端点标识不能为空：{role}")
            }
            Self::UnsupportedFormatConversion { reason } => {
                write!(f, "不支持的混音格式转换：{reason}")
            }
            Self::InvalidStateTransition { from, to } => {
                write!(f, "非法会话状态转移：不能从“{from}”切换至“{to}”")
            }
            Self::FeedbackLoopDetected { detail } => {
                write!(f, "检测到音频反馈环并已拦截：{detail}")
            }
        }
    }
}

impl std::error::Error for LoopbackSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LoopbackPacketFlags(u32);

impl LoopbackPacketFlags {
    pub fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    pub fn raw(self) -> u32 {
        self.0
    }

    pub fn is_silent(self) -> bool {
        (self.0 & FLAG_SILENT) != 0
    }

    pub fn has_discontinuity(self) -> bool {
        (self.0 & FLAG_DATA_DISCONTINUITY) != 0
    }

    pub fn has_timestamp_error(self) -> bool {
        (self.0 & FLAG_TIMESTAMP_ERROR) != 0
    }

    pub fn flag_silent_bit() -> u32 {
        FLAG_SILENT
    }

    pub fn flag_discontinuity_bit() -> u32 {
        FLAG_DATA_DISCONTINUITY
    }

    pub fn flag_timestamp_error_bit() -> u32 {
        FLAG_TIMESTAMP_ERROR
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SilenceFillMode {
    ZeroFill,
    DiscontinuityFadeIn,
    IdleStarvationPad,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SilenceFillPolicy {
    pub max_synthetic_frames_per_tick: u32,
    pub discontinuity_fade_frames: u32,
    pub treat_timestamp_error_as_discontinuity: bool,
    pub sanitize_denormals: bool,
}

impl Default for SilenceFillPolicy {
    fn default() -> Self {
        Self {
            max_synthetic_frames_per_tick: DEFAULT_MAX_SILENCE_FILL_FRAMES,
            discontinuity_fade_frames: DEFAULT_DISCONTINUITY_FADE_FRAMES,
            treat_timestamp_error_as_discontinuity: true,
            sanitize_denormals: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SilenceFillPlan {
    pub mode: SilenceFillMode,
    pub fill_frames: u32,
    pub fade_in_frames: u32,
    pub discontinuity_flagged: bool,
    pub timestamp_error_flagged: bool,
}

pub fn compute_silence_fill_plan(
    flags: LoopbackPacketFlags,
    packet_frames: u32,
    elapsed_qpc_ticks: u64,
    qpc_freq_hz: u64,
    sample_rate_hz: u32,
    policy: &SilenceFillPolicy,
) -> Result<SilenceFillPlan, LoopbackSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(LoopbackSpecError::InvalidSampleRate {
            rate_hz: sample_rate_hz,
        });
    }
    if packet_frames > MAX_FRAMES_PER_PACKET {
        return Err(LoopbackSpecError::PacketTooLarge {
            frames: packet_frames,
            max_frames: MAX_FRAMES_PER_PACKET,
        });
    }

    let ts_err = flags.has_timestamp_error();
    let disc =
        flags.has_discontinuity() || (ts_err && policy.treat_timestamp_error_as_discontinuity);

    if packet_frames == 0 {
        let synthetic = if qpc_freq_hz > 0 && elapsed_qpc_ticks > 0 {
            let num = (elapsed_qpc_ticks as u128).saturating_mul(sample_rate_hz as u128);
            let raw_frames = num / (qpc_freq_hz as u128);
            let capped = raw_frames.min(policy.max_synthetic_frames_per_tick as u128);
            capped as u32
        } else {
            0
        };
        return Ok(SilenceFillPlan {
            mode: SilenceFillMode::IdleStarvationPad,
            fill_frames: synthetic,
            fade_in_frames: if synthetic > 0 {
                policy.discontinuity_fade_frames.min(synthetic)
            } else {
                0
            },
            discontinuity_flagged: disc,
            timestamp_error_flagged: ts_err,
        });
    }

    if flags.is_silent() {
        return Ok(SilenceFillPlan {
            mode: SilenceFillMode::ZeroFill,
            fill_frames: packet_frames,
            fade_in_frames: 0,
            discontinuity_flagged: disc,
            timestamp_error_flagged: ts_err,
        });
    }

    let fade = if disc {
        policy.discontinuity_fade_frames.min(packet_frames)
    } else {
        0
    };
    Ok(SilenceFillPlan {
        mode: SilenceFillMode::DiscontinuityFadeIn,
        fill_frames: 0,
        fade_in_frames: fade,
        discontinuity_flagged: disc,
        timestamp_error_flagged: ts_err,
    })
}

pub fn apply_silence_fill_interleaved_f32(
    buffer: &mut [f32],
    channels: u16,
    plan: &SilenceFillPlan,
    sanitize_denormals: bool,
) -> Result<(u32, u64), LoopbackSpecError> {
    if channels == 0 || channels > MAX_CHANNELS {
        return Err(LoopbackSpecError::InvalidChannelCount { channels });
    }
    let ch = channels as usize;
    if buffer.len() % ch != 0 {
        let aligned = (buffer.len() / ch) * ch;
        return Err(LoopbackSpecError::BufferLengthMismatch {
            expected: aligned,
            actual: buffer.len(),
        });
    }

    let total_frames = buffer.len() / ch;
    let mut sanitized_count: u64 = 0;

    if matches!(
        plan.mode,
        SilenceFillMode::ZeroFill | SilenceFillMode::IdleStarvationPad
    ) {
        let target_frames = (plan.fill_frames as usize).min(total_frames);
        let sample_count = target_frames * ch;
        for sample in buffer.iter_mut().take(sample_count) {
            *sample = 0.0;
        }
        return Ok((target_frames as u32, 0));
    }

    let fade_frames = (plan.fade_in_frames as usize).min(total_frames);
    if fade_frames > 0 {
        let denom = fade_frames as f32;
        for frame_idx in 0..fade_frames {
            let gain = (frame_idx as f32) / denom;
            let base = frame_idx * ch;
            for c in 0..ch {
                let s =
                    sanitize_sample_f32(buffer[base + c], sanitize_denormals, &mut sanitized_count);
                buffer[base + c] = s * gain;
            }
        }
    }

    if sanitize_denormals {
        for sample in buffer.iter_mut().skip(fade_frames * ch) {
            *sample = sanitize_sample_f32(*sample, true, &mut sanitized_count);
        }
    }

    Ok((0, sanitized_count))
}

fn sanitize_sample_f32(value: f32, sanitize_denormals: bool, counter: &mut u64) -> f32 {
    if !value.is_finite() {
        *counter = counter.saturating_add(1);
        return 0.0;
    }
    if sanitize_denormals && value.abs() < DENORMAL_THRESHOLD && value != 0.0 {
        *counter = counter.saturating_add(1);
        return 0.0;
    }
    value
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WasapiSampleFormat {
    Pcm16,
    Pcm24Packed,
    Pcm24In32,
    Pcm32,
    Float32,
    Float64,
}

impl WasapiSampleFormat {
    pub fn container_bits(self) -> u16 {
        match self {
            Self::Pcm16 => 16,
            Self::Pcm24Packed => 24,
            Self::Pcm24In32 => 32,
            Self::Pcm32 => 32,
            Self::Float32 => 32,
            Self::Float64 => 64,
        }
    }

    pub fn valid_bits(self) -> u16 {
        match self {
            Self::Pcm16 => 16,
            Self::Pcm24Packed => 24,
            Self::Pcm24In32 => 24,
            Self::Pcm32 => 32,
            Self::Float32 => 32,
            Self::Float64 => 64,
        }
    }

    pub fn bytes_per_sample(self) -> u16 {
        self.container_bits() / 8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasapiShareMode {
    Shared,
    Exclusive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Quad,
    Surround51,
    Surround71,
    Custom(u32),
}

impl ChannelLayout {
    pub fn default_mask(channels: u16) -> Self {
        match channels {
            1 => Self::Mono,
            2 => Self::Stereo,
            4 => Self::Quad,
            6 => Self::Surround51,
            8 => Self::Surround71,
            n => {
                let mask = if n >= 32 {
                    u32::MAX
                } else {
                    (1u32 << n).saturating_sub(1)
                };
                Self::Custom(mask)
            }
        }
    }

    pub fn speaker_mask(self) -> u32 {
        match self {
            Self::Mono => 0x0004,
            Self::Stereo => 0x0003,
            Self::Quad => 0x0033,
            Self::Surround51 => 0x003F,
            Self::Surround71 => 0x063F,
            Self::Custom(mask) => mask,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasapiMixFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub valid_bits_per_sample: u16,
    pub block_align: u16,
    pub channel_mask: u32,
    pub sample_format: WasapiSampleFormat,
    pub share_mode: WasapiShareMode,
    pub is_extensible: bool,
}

impl WasapiMixFormat {
    pub fn new(
        sample_rate_hz: u32,
        channels: u16,
        sample_format: WasapiSampleFormat,
        share_mode: WasapiShareMode,
    ) -> Result<Self, LoopbackSpecError> {
        let bits = sample_format.container_bits();
        let valid_bits = sample_format.valid_bits();
        let block_align = channels.saturating_mul(sample_format.bytes_per_sample());
        let mask = ChannelLayout::default_mask(channels).speaker_mask();
        let fmt = Self {
            sample_rate_hz,
            channels,
            bits_per_sample: bits,
            valid_bits_per_sample: valid_bits,
            block_align,
            channel_mask: mask,
            sample_format,
            share_mode,
            is_extensible: channels > 2 || bits >= 24,
        };
        fmt.validate()?;
        Ok(fmt)
    }

    pub fn validate(&self) -> Result<(), LoopbackSpecError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(LoopbackSpecError::InvalidSampleRate {
                rate_hz: self.sample_rate_hz,
            });
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(LoopbackSpecError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        if self.bits_per_sample == 0
            || self.bits_per_sample % 8 != 0
            || self.valid_bits_per_sample == 0
            || self.valid_bits_per_sample > self.bits_per_sample
        {
            return Err(LoopbackSpecError::InvalidBitDepth {
                bits: self.bits_per_sample,
                valid_bits: self.valid_bits_per_sample,
            });
        }
        let expected_align = self.channels.saturating_mul(self.bits_per_sample / 8);
        if self.block_align != expected_align {
            return Err(LoopbackSpecError::InvalidBlockAlign {
                expected: expected_align,
                actual: self.block_align,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixFormatAlignmentKind {
    DirectPassThrough,
    BitDepthConvertOnly,
    ChannelRemapOnly,
    BitDepthAndChannelRemap,
    ResampleRequired,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixFormatAlignmentPlan {
    pub kind: MixFormatAlignmentKind,
    pub src_rate_hz: u32,
    pub dst_rate_hz: u32,
    pub rate_ratio_num: u32,
    pub rate_ratio_den: u32,
    pub src_channels: u16,
    pub dst_channels: u16,
    pub convert_to_float32: bool,
    pub channel_remap_required: bool,
    pub description: String,
}

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.max(1)
}

pub fn align_mix_format(
    source: &WasapiMixFormat,
    engine_target: &WasapiMixFormat,
) -> Result<MixFormatAlignmentPlan, LoopbackSpecError> {
    source.validate()?;
    engine_target.validate()?;

    if source.share_mode == WasapiShareMode::Shared
        && source.sample_format != WasapiSampleFormat::Float32
        && engine_target.sample_format == WasapiSampleFormat::Float32
        && !source.is_extensible
        && source.bits_per_sample > 32
    {
        return Err(LoopbackSpecError::UnsupportedFormatConversion {
            reason: "共享模式非可扩展高比特流无法直接对齐为 Float32".to_string(),
        });
    }

    let rate_diff = source.sample_rate_hz != engine_target.sample_rate_hz;
    let ch_diff = source.channels != engine_target.channels
        || source.channel_mask != engine_target.channel_mask;
    let fmt_diff = source.sample_format != engine_target.sample_format;

    let divisor = gcd_u32(source.sample_rate_hz, engine_target.sample_rate_hz);
    let ratio_num = source.sample_rate_hz / divisor;
    let ratio_den = engine_target.sample_rate_hz / divisor;

    let (kind, desc) = if rate_diff {
        (
            MixFormatAlignmentKind::ResampleRequired,
            format!(
                "采样率不一致（{} Hz -> {} Hz），需按比例 {ratio_num}:{ratio_den} 重采样对齐",
                source.sample_rate_hz, engine_target.sample_rate_hz
            ),
        )
    } else if fmt_diff && ch_diff {
        (
            MixFormatAlignmentKind::BitDepthAndChannelRemap,
            "需同时执行样本位深转换与声道矩阵重映射".to_string(),
        )
    } else if fmt_diff {
        (
            MixFormatAlignmentKind::BitDepthConvertOnly,
            "采样率与声道布局一致，仅需转换样本格式".to_string(),
        )
    } else if ch_diff {
        (
            MixFormatAlignmentKind::ChannelRemapOnly,
            "采样率与样本格式一致，仅需执行声道矩阵重映射".to_string(),
        )
    } else {
        (
            MixFormatAlignmentKind::DirectPassThrough,
            "混音格式完全一致，可直接透传".to_string(),
        )
    };

    Ok(MixFormatAlignmentPlan {
        kind,
        src_rate_hz: source.sample_rate_hz,
        dst_rate_hz: engine_target.sample_rate_hz,
        rate_ratio_num: ratio_num,
        rate_ratio_den: ratio_den,
        src_channels: source.channels,
        dst_channels: engine_target.channels,
        convert_to_float32: fmt_diff,
        channel_remap_required: ch_diff,
        description: desc,
    })
}

pub fn decode_packet_to_interleaved_f32(
    raw_bytes: &[u8],
    format: &WasapiMixFormat,
    out: &mut [f32],
    sanitize_denormals: bool,
) -> Result<(usize, u64), LoopbackSpecError> {
    format.validate()?;
    let align = format.block_align as usize;
    if raw_bytes.len() % align != 0 {
        let aligned = (raw_bytes.len() / align) * align;
        return Err(LoopbackSpecError::BufferLengthMismatch {
            expected: aligned,
            actual: raw_bytes.len(),
        });
    }
    let frames = raw_bytes.len() / align;
    let total_samples = frames.saturating_mul(format.channels as usize);
    if out.len() < total_samples {
        return Err(LoopbackSpecError::BufferLengthMismatch {
            expected: total_samples,
            actual: out.len(),
        });
    }

    let bps = format.sample_format.bytes_per_sample() as usize;
    let mut sanitized_count: u64 = 0;
    for sample_idx in 0..total_samples {
        let offset = sample_idx * bps;
        let decoded = match format.sample_format {
            WasapiSampleFormat::Pcm16 => {
                let b0 = raw_bytes[offset];
                let b1 = raw_bytes[offset + 1];
                let v = i16::from_le_bytes([b0, b1]);
                (v as f32) / 32_768.0
            }
            WasapiSampleFormat::Pcm24Packed => {
                let b0 = raw_bytes[offset];
                let b1 = raw_bytes[offset + 1];
                let b2 = raw_bytes[offset + 2];
                let sign = if (b2 & 0x80) != 0 { 0xFF } else { 0x00 };
                let v = i32::from_le_bytes([b0, b1, b2, sign]);
                (v as f32) / 8_388_608.0
            }
            WasapiSampleFormat::Pcm24In32 => {
                let v = i32::from_le_bytes([
                    raw_bytes[offset],
                    raw_bytes[offset + 1],
                    raw_bytes[offset + 2],
                    raw_bytes[offset + 3],
                ]);
                let shifted = v >> 8;
                (shifted as f32) / 8_388_608.0
            }
            WasapiSampleFormat::Pcm32 => {
                let v = i32::from_le_bytes([
                    raw_bytes[offset],
                    raw_bytes[offset + 1],
                    raw_bytes[offset + 2],
                    raw_bytes[offset + 3],
                ]);
                (v as f64 / 2_147_483_648.0) as f32
            }
            WasapiSampleFormat::Float32 => f32::from_le_bytes([
                raw_bytes[offset],
                raw_bytes[offset + 1],
                raw_bytes[offset + 2],
                raw_bytes[offset + 3],
            ]),
            WasapiSampleFormat::Float64 => {
                let v = f64::from_le_bytes([
                    raw_bytes[offset],
                    raw_bytes[offset + 1],
                    raw_bytes[offset + 2],
                    raw_bytes[offset + 3],
                    raw_bytes[offset + 4],
                    raw_bytes[offset + 5],
                    raw_bytes[offset + 6],
                    raw_bytes[offset + 7],
                ]);
                v as f32
            }
        };
        out[sample_idx] = sanitize_sample_f32(decoded, sanitize_denormals, &mut sanitized_count);
    }

    Ok((frames, sanitized_count))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackDecision {
    Allow,
    MuteMonitor,
    BlockRoute,
    InsertAttenuation,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeedbackGuardConfig {
    pub max_hops: usize,
    pub allow_attenuated_monitoring: bool,
    pub attenuation_db_limit: f32,
    pub auto_mute_on_cycle: bool,
    pub block_shared_device_container: bool,
}

impl Default for FeedbackGuardConfig {
    fn default() -> Self {
        Self {
            max_hops: DEFAULT_MAX_ROUTING_HOPS,
            allow_attenuated_monitoring: false,
            attenuation_db_limit: DEFAULT_ATTENUATION_DB_LIMIT,
            auto_mute_on_cycle: true,
            block_shared_device_container: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackEndpointDescriptor {
    pub endpoint_id: String,
    pub container_id: Option<String>,
    pub monitor_enabled: bool,
}

impl FeedbackEndpointDescriptor {
    pub fn normalized_id(&self) -> String {
        normalize_endpoint_id(&self.endpoint_id)
    }

    pub fn normalized_container(&self) -> Option<String> {
        self.container_id
            .as_ref()
            .map(|c| normalize_endpoint_id(c))
            .filter(|c| !c.is_empty())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackInterceptionReport {
    pub decision: FeedbackDecision,
    pub detected_cycle: Vec<String>,
    pub violated_endpoints: BTreeSet<String>,
    pub applied_attenuation_db: Option<f32>,
    pub reason: String,
    pub recommended_action: String,
}

pub fn normalize_endpoint_id(id: &str) -> String {
    id.trim().to_ascii_lowercase()
}

pub fn evaluate_feedback_loop(
    capture_render_endpoint: &FeedbackEndpointDescriptor,
    active_render_outputs: &[FeedbackEndpointDescriptor],
    routing_edges: &BTreeMap<String, BTreeSet<String>>,
    config: &FeedbackGuardConfig,
) -> Result<FeedbackInterceptionReport, LoopbackSpecError> {
    let capture_id = capture_render_endpoint.normalized_id();
    if capture_id.is_empty() {
        return Err(LoopbackSpecError::EndpointIdEmpty {
            role: "回环捕获源渲染端点",
        });
    }

    let mut normalized_graph: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (src, targets) in routing_edges {
        let src_norm = normalize_endpoint_id(src);
        if src_norm.is_empty() {
            continue;
        }
        let dst_set = normalized_graph.entry(src_norm).or_default();
        for dst in targets {
            let dst_norm = normalize_endpoint_id(dst);
            if !dst_norm.is_empty() {
                dst_set.insert(dst_norm);
            }
        }
    }

    let mut monitored_outputs: BTreeSet<String> = BTreeSet::new();
    let mut shared_container_hit: Option<String> = None;
    let capture_container = capture_render_endpoint.normalized_container();

    for out in active_render_outputs {
        let out_id = out.normalized_id();
        if out_id.is_empty() {
            return Err(LoopbackSpecError::EndpointIdEmpty {
                role: "活动渲染输出端点",
            });
        }
        if out.monitor_enabled {
            monitored_outputs.insert(out_id.clone());
            if out_id == capture_id {
                let mut violated = BTreeSet::new();
                violated.insert(capture_id.clone());
                let decision = if config.auto_mute_on_cycle {
                    FeedbackDecision::MuteMonitor
                } else {
                    FeedbackDecision::BlockRoute
                };
                return Ok(FeedbackInterceptionReport {
                    decision,
                    detected_cycle: vec![capture_id.clone(), out_id],
                    violated_endpoints: violated,
                    applied_attenuation_db: None,
                    reason: "回环捕获源端点与开启监听的渲染输出端点完全一致，形成直接自激反馈环"
                        .to_string(),
                    recommended_action: "立即静音该轨道输出监听或切换至独立物理渲染端点"
                        .to_string(),
                });
            }
            if config.block_shared_device_container
                && let (Some(cc), Some(oc)) = (&capture_container, out.normalized_container())
                && cc == &oc
            {
                shared_container_hit = Some(out_id);
            }
        }
    }

    if let Some(cycle) = find_cycle_to_targets(
        &capture_id,
        &monitored_outputs,
        &normalized_graph,
        config.max_hops,
    ) {
        let mut violated = BTreeSet::new();
        for node in &cycle {
            violated.insert(node.clone());
        }
        let (decision, attenuation, action) = if config.allow_attenuated_monitoring {
            (
                FeedbackDecision::InsertAttenuation,
                Some(config.attenuation_db_limit),
                "已在反馈路径插入安全衰减，建议关闭监听以彻底消除啸叫风险".to_string(),
            )
        } else if config.auto_mute_on_cycle {
            (
                FeedbackDecision::MuteMonitor,
                None,
                "已自动静音监听输出，请调整路由拓扑后再恢复监听".to_string(),
            )
        } else {
            (
                FeedbackDecision::BlockRoute,
                None,
                "已阻断反馈路由连接，请断开环路边后重试".to_string(),
            )
        };
        return Ok(FeedbackInterceptionReport {
            decision,
            detected_cycle: cycle,
            violated_endpoints: violated,
            applied_attenuation_db: attenuation,
            reason: "通过有向路由图检测到从回环捕获源回流至活动监听输出的多跳反馈环".to_string(),
            recommended_action: action,
        });
    }

    if let Some(hit_out) = shared_container_hit {
        let mut violated = BTreeSet::new();
        violated.insert(capture_id);
        violated.insert(hit_out);
        return Ok(FeedbackInterceptionReport {
            decision: FeedbackDecision::MuteMonitor,
            detected_cycle: Vec::new(),
            violated_endpoints: violated,
            applied_attenuation_db: None,
            reason: "捕获源与活动监听输出共享同一物理设备容器，存在硬件串扰或回声反馈风险"
                .to_string(),
            recommended_action: "已静音监听输出，建议改用独立声卡或关闭直通监听".to_string(),
        });
    }

    Ok(FeedbackInterceptionReport {
        decision: FeedbackDecision::Allow,
        detected_cycle: Vec::new(),
        violated_endpoints: BTreeSet::new(),
        applied_attenuation_db: None,
        reason: "未检测到直接自环、多跳路由环路或共享容器反馈风险".to_string(),
        recommended_action: "允许正常执行回环捕获".to_string(),
    })
}

fn find_cycle_to_targets(
    start: &str,
    targets: &BTreeSet<String>,
    graph: &BTreeMap<String, BTreeSet<String>>,
    max_hops: usize,
) -> Option<Vec<String>> {
    if targets.is_empty() || max_hops == 0 {
        return None;
    }

    let mut stack: Vec<(String, Vec<String>)> = Vec::new();
    let mut visited: BTreeSet<String> = BTreeSet::new();
    stack.push((start.to_string(), vec![start.to_string()]));
    visited.insert(start.to_string());

    while let Some((node, path)) = stack.pop() {
        if path.len() > max_hops.saturating_add(1) {
            continue;
        }
        if let Some(neighbors) = graph.get(&node) {
            for next in neighbors {
                if next == start || targets.contains(next) {
                    let mut cycle = path;
                    cycle.push(next.clone());
                    return Some(cycle);
                }
                if visited.insert(next.clone()) {
                    let mut next_path = path.clone();
                    next_path.push(next.clone());
                    stack.push((next.clone(), next_path));
                }
            }
        }
    }

    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopbackSessionState {
    Idle,
    Configured,
    Capturing,
    StarvingSilenceFill,
    BlockedFeedback,
    Stopped,
}

impl LoopbackSessionState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Configured => "已配置",
            Self::Capturing => "捕获中",
            Self::StarvingSilenceFill => "饥饿静音填充",
            Self::BlockedFeedback => "反馈拦截阻断",
            Self::Stopped => "已停止",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LoopbackSessionTelemetry {
    pub total_frames_captured: u64,
    pub total_silent_frames_filled: u64,
    pub discontinuity_count: u64,
    pub timestamp_error_count: u64,
    pub format_decode_packets: u64,
    pub sanitized_sample_count: u64,
    pub feedback_interception_count: u64,
    pub peak_abs_level: f32,
}

#[derive(Debug, Clone)]
pub struct WasapiLoopbackSession {
    state: LoopbackSessionState,
    source_format: Option<WasapiMixFormat>,
    engine_format: Option<WasapiMixFormat>,
    alignment: Option<MixFormatAlignmentPlan>,
    silence_policy: SilenceFillPolicy,
    feedback_config: FeedbackGuardConfig,
    capture_endpoint: Option<FeedbackEndpointDescriptor>,
    active_outputs: Vec<FeedbackEndpointDescriptor>,
    routing_edges: BTreeMap<String, BTreeSet<String>>,
    telemetry: LoopbackSessionTelemetry,
}

impl WasapiLoopbackSession {
    pub fn new(silence_policy: SilenceFillPolicy, feedback_config: FeedbackGuardConfig) -> Self {
        Self {
            state: LoopbackSessionState::Idle,
            source_format: None,
            engine_format: None,
            alignment: None,
            silence_policy,
            feedback_config,
            capture_endpoint: None,
            active_outputs: Vec::new(),
            routing_edges: BTreeMap::new(),
            telemetry: LoopbackSessionTelemetry::default(),
        }
    }

    pub fn state(&self) -> LoopbackSessionState {
        self.state
    }

    pub fn telemetry(&self) -> &LoopbackSessionTelemetry {
        &self.telemetry
    }

    pub fn alignment(&self) -> Option<&MixFormatAlignmentPlan> {
        self.alignment.as_ref()
    }

    pub fn configure(
        &mut self,
        source_format: WasapiMixFormat,
        engine_format: WasapiMixFormat,
        capture_endpoint: FeedbackEndpointDescriptor,
        active_outputs: Vec<FeedbackEndpointDescriptor>,
        routing_edges: BTreeMap<String, BTreeSet<String>>,
    ) -> Result<MixFormatAlignmentPlan, LoopbackSpecError> {
        if !matches!(
            self.state,
            LoopbackSessionState::Idle
                | LoopbackSessionState::Stopped
                | LoopbackSessionState::Configured
        ) {
            return Err(LoopbackSpecError::InvalidStateTransition {
                from: self.state.label_zh(),
                to: LoopbackSessionState::Configured.label_zh(),
            });
        }
        if capture_endpoint.normalized_id().is_empty() {
            return Err(LoopbackSpecError::EndpointIdEmpty {
                role: "回环捕获源渲染端点",
            });
        }
        let plan = align_mix_format(&source_format, &engine_format)?;
        self.source_format = Some(source_format);
        self.engine_format = Some(engine_format);
        self.alignment = Some(plan.clone());
        self.capture_endpoint = Some(capture_endpoint);
        self.active_outputs = active_outputs;
        self.routing_edges = routing_edges;
        self.state = LoopbackSessionState::Configured;
        Ok(plan)
    }

    pub fn start(&mut self) -> Result<FeedbackInterceptionReport, LoopbackSpecError> {
        if self.state != LoopbackSessionState::Configured {
            return Err(LoopbackSpecError::InvalidStateTransition {
                from: self.state.label_zh(),
                to: LoopbackSessionState::Capturing.label_zh(),
            });
        }
        let capture = self
            .capture_endpoint
            .as_ref()
            .ok_or(LoopbackSpecError::EndpointIdEmpty {
                role: "回环捕获源渲染端点",
            })?;
        let report = evaluate_feedback_loop(
            capture,
            &self.active_outputs,
            &self.routing_edges,
            &self.feedback_config,
        )?;
        if report.decision != FeedbackDecision::Allow {
            self.telemetry.feedback_interception_count =
                self.telemetry.feedback_interception_count.saturating_add(1);
            if report.decision == FeedbackDecision::BlockRoute {
                self.state = LoopbackSessionState::BlockedFeedback;
                return Err(LoopbackSpecError::FeedbackLoopDetected {
                    detail: report.reason.clone(),
                });
            }
        }
        self.state = LoopbackSessionState::Capturing;
        Ok(report)
    }

    pub fn process_capture_packet(
        &mut self,
        raw_bytes: &[u8],
        flags: LoopbackPacketFlags,
        packet_frames: u32,
        out_interleaved_f32: &mut [f32],
    ) -> Result<SilenceFillPlan, LoopbackSpecError> {
        if !matches!(
            self.state,
            LoopbackSessionState::Capturing | LoopbackSessionState::StarvingSilenceFill
        ) {
            return Err(LoopbackSpecError::InvalidStateTransition {
                from: self.state.label_zh(),
                to: LoopbackSessionState::Capturing.label_zh(),
            });
        }
        let src_fmt =
            self.source_format
                .as_ref()
                .ok_or(LoopbackSpecError::UnsupportedFormatConversion {
                    reason: "尚未配置源混音格式".to_string(),
                })?;
        let plan = compute_silence_fill_plan(
            flags,
            packet_frames,
            0,
            0,
            src_fmt.sample_rate_hz,
            &self.silence_policy,
        )?;
        if plan.discontinuity_flagged {
            self.telemetry.discontinuity_count =
                self.telemetry.discontinuity_count.saturating_add(1);
        }
        if plan.timestamp_error_flagged {
            self.telemetry.timestamp_error_count =
                self.telemetry.timestamp_error_count.saturating_add(1);
        }

        if plan.mode == SilenceFillMode::ZeroFill {
            let (filled, _) = apply_silence_fill_interleaved_f32(
                out_interleaved_f32,
                src_fmt.channels,
                &plan,
                self.silence_policy.sanitize_denormals,
            )?;
            self.telemetry.total_silent_frames_filled = self
                .telemetry
                .total_silent_frames_filled
                .saturating_add(filled as u64);
            self.telemetry.total_frames_captured = self
                .telemetry
                .total_frames_captured
                .saturating_add(filled as u64);
            self.state = LoopbackSessionState::Capturing;
            return Ok(plan);
        }

        let (decoded_frames, decode_sanitized) = decode_packet_to_interleaved_f32(
            raw_bytes,
            src_fmt,
            out_interleaved_f32,
            self.silence_policy.sanitize_denormals,
        )?;
        self.telemetry.format_decode_packets =
            self.telemetry.format_decode_packets.saturating_add(1);
        self.telemetry.sanitized_sample_count = self
            .telemetry
            .sanitized_sample_count
            .saturating_add(decode_sanitized);

        let sample_count = decoded_frames.saturating_mul(src_fmt.channels as usize);
        let slice = &mut out_interleaved_f32[..sample_count];
        let (_, fill_sanitized) = apply_silence_fill_interleaved_f32(
            slice,
            src_fmt.channels,
            &plan,
            self.silence_policy.sanitize_denormals,
        )?;
        self.telemetry.sanitized_sample_count = self
            .telemetry
            .sanitized_sample_count
            .saturating_add(fill_sanitized);
        for &s in slice.iter() {
            let abs_s = s.abs();
            if abs_s > self.telemetry.peak_abs_level {
                self.telemetry.peak_abs_level = abs_s;
            }
        }
        self.telemetry.total_frames_captured = self
            .telemetry
            .total_frames_captured
            .saturating_add(decoded_frames as u64);
        self.state = LoopbackSessionState::Capturing;
        Ok(plan)
    }

    pub fn tick_idle_silence(
        &mut self,
        elapsed_qpc_ticks: u64,
        qpc_freq_hz: u64,
        out_interleaved_f32: &mut [f32],
    ) -> Result<SilenceFillPlan, LoopbackSpecError> {
        if !matches!(
            self.state,
            LoopbackSessionState::Capturing | LoopbackSessionState::StarvingSilenceFill
        ) {
            return Err(LoopbackSpecError::InvalidStateTransition {
                from: self.state.label_zh(),
                to: LoopbackSessionState::StarvingSilenceFill.label_zh(),
            });
        }
        let src_fmt =
            self.source_format
                .as_ref()
                .ok_or(LoopbackSpecError::UnsupportedFormatConversion {
                    reason: "尚未配置源混音格式".to_string(),
                })?;
        let plan = compute_silence_fill_plan(
            LoopbackPacketFlags::from_raw(FLAG_SILENT),
            0,
            elapsed_qpc_ticks,
            qpc_freq_hz,
            src_fmt.sample_rate_hz,
            &self.silence_policy,
        )?;
        let (filled, _) = apply_silence_fill_interleaved_f32(
            out_interleaved_f32,
            src_fmt.channels,
            &plan,
            self.silence_policy.sanitize_denormals,
        )?;
        self.telemetry.total_silent_frames_filled = self
            .telemetry
            .total_silent_frames_filled
            .saturating_add(filled as u64);
        if filled > 0 {
            self.state = LoopbackSessionState::StarvingSilenceFill;
        }
        Ok(plan)
    }

    pub fn update_routing_edges(
        &mut self,
        routing_edges: BTreeMap<String, BTreeSet<String>>,
    ) -> Result<FeedbackInterceptionReport, LoopbackSpecError> {
        let capture = self
            .capture_endpoint
            .as_ref()
            .ok_or(LoopbackSpecError::EndpointIdEmpty {
                role: "回环捕获源渲染端点",
            })?;
        let report = evaluate_feedback_loop(
            capture,
            &self.active_outputs,
            &routing_edges,
            &self.feedback_config,
        )?;
        if report.decision != FeedbackDecision::Allow {
            self.telemetry.feedback_interception_count =
                self.telemetry.feedback_interception_count.saturating_add(1);
            if report.decision == FeedbackDecision::BlockRoute {
                self.state = LoopbackSessionState::BlockedFeedback;
                return Err(LoopbackSpecError::FeedbackLoopDetected {
                    detail: report.reason.clone(),
                });
            }
        }
        self.routing_edges = routing_edges;
        Ok(report)
    }

    pub fn stop(&mut self) {
        self.state = LoopbackSessionState::Stopped;
    }
}

#[cfg(test)]
mod tests;
