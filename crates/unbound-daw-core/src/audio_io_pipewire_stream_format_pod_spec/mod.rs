use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_PIPEWIRE_CHANNELS: usize = 64;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_QUANTUM_FRAMES: u32 = 16;
const MAX_QUANTUM_FRAMES: u32 = 8_192;
const MAX_DRIFT_PPM_LIMIT: u32 = 5_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PipewireSampleFormat {
    S16Le,
    S24Le,
    S24_32Le,
    S32Le,
    F32Le,
    F64Le,
    F32Planar,
    F64Planar,
}

impl PipewireSampleFormat {
    pub fn spa_id(self) -> u32 {
        match self {
            Self::S16Le => 0x103,
            Self::S24Le => 0x107,
            Self::S24_32Le => 0x105,
            Self::S32Le => 0x109,
            Self::F32Le => 0x10b,
            Self::F64Le => 0x10d,
            Self::F32Planar => 0x20b,
            Self::F64Planar => 0x20d,
        }
    }

    pub fn spa_name(self) -> &'static str {
        match self {
            Self::S16Le => "S16LE",
            Self::S24Le => "S24LE",
            Self::S24_32Le => "S24_32LE",
            Self::S32Le => "S32LE",
            Self::F32Le => "F32LE",
            Self::F64Le => "F64LE",
            Self::F32Planar => "F32P",
            Self::F64Planar => "F64P",
        }
    }

    pub fn byte_width(self) -> u8 {
        match self {
            Self::S16Le => 2,
            Self::S24Le => 3,
            Self::S24_32Le | Self::S32Le | Self::F32Le | Self::F32Planar => 4,
            Self::F64Le | Self::F64Planar => 8,
        }
    }

    pub fn bit_depth(self) -> u8 {
        match self {
            Self::S16Le => 16,
            Self::S24Le | Self::S24_32Le => 24,
            Self::S32Le | Self::F32Le | Self::F32Planar => 32,
            Self::F64Le | Self::F64Planar => 64,
        }
    }

    pub fn is_planar(self) -> bool {
        matches!(self, Self::F32Planar | Self::F64Planar)
    }

    pub fn is_float(self) -> bool {
        matches!(
            self,
            Self::F32Le | Self::F64Le | Self::F32Planar | Self::F64Planar
        )
    }

    pub fn is_interleaved(self) -> bool {
        !self.is_planar()
    }

    pub fn rank_score(self, prefer_planar: bool) -> u8 {
        match (self, prefer_planar) {
            (Self::F32Planar, true) => 100,
            (Self::F32Le, false) => 100,
            (Self::F32Le, true) => 92,
            (Self::F32Planar, false) => 90,
            (Self::F64Planar, true) => 86,
            (Self::F64Le, false) => 86,
            (Self::F64Le, true) => 82,
            (Self::F64Planar, false) => 80,
            (Self::S32Le, _) => 70,
            (Self::S24_32Le, _) => 60,
            (Self::S24Le, _) => 50,
            (Self::S16Le, _) => 30,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PipewireChannelPosition {
    Unknown,
    Mono,
    FrontLeft,
    FrontRight,
    FrontCenter,
    LowFreq,
    RearLeft,
    RearRight,
    FrontLeftOfCenter,
    FrontRightOfCenter,
    RearCenter,
    SideLeft,
    SideRight,
    TopCenter,
    TopFrontLeft,
    TopFrontRight,
    TopRearLeft,
    TopRearRight,
}

impl PipewireChannelPosition {
    pub fn spa_id(self) -> u32 {
        match self {
            Self::Unknown => 0,
            Self::Mono => 2,
            Self::FrontLeft => 3,
            Self::FrontRight => 4,
            Self::FrontCenter => 5,
            Self::LowFreq => 6,
            Self::RearLeft => 9,
            Self::RearRight => 10,
            Self::FrontLeftOfCenter => 7,
            Self::FrontRightOfCenter => 8,
            Self::RearCenter => 11,
            Self::SideLeft => 12,
            Self::SideRight => 13,
            Self::TopCenter => 14,
            Self::TopFrontLeft => 15,
            Self::TopFrontRight => 17,
            Self::TopRearLeft => 18,
            Self::TopRearRight => 20,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "UNK",
            Self::Mono => "MONO",
            Self::FrontLeft => "FL",
            Self::FrontRight => "FR",
            Self::FrontCenter => "FC",
            Self::LowFreq => "LFE",
            Self::RearLeft => "RL",
            Self::RearRight => "RR",
            Self::FrontLeftOfCenter => "FLC",
            Self::FrontRightOfCenter => "FRC",
            Self::RearCenter => "RC",
            Self::SideLeft => "SL",
            Self::SideRight => "SR",
            Self::TopCenter => "TC",
            Self::TopFrontLeft => "TFL",
            Self::TopFrontRight => "TFR",
            Self::TopRearLeft => "TRL",
            Self::TopRearRight => "TRR",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayoutKind {
    Mono,
    Stereo,
    Surround21,
    Quad,
    Surround51,
    Surround71,
    Atmos714,
    Custom,
}

impl ChannelLayoutKind {
    pub fn expected_channels(self) -> Option<usize> {
        match self {
            Self::Mono => Some(1),
            Self::Stereo => Some(2),
            Self::Surround21 => Some(3),
            Self::Quad => Some(4),
            Self::Surround51 => Some(6),
            Self::Surround71 => Some(8),
            Self::Atmos714 => Some(12),
            Self::Custom => None,
        }
    }

    pub fn default_positions(self) -> Vec<PipewireChannelPosition> {
        match self {
            Self::Mono => vec![PipewireChannelPosition::Mono],
            Self::Stereo => vec![
                PipewireChannelPosition::FrontLeft,
                PipewireChannelPosition::FrontRight,
            ],
            Self::Surround21 => vec![
                PipewireChannelPosition::FrontLeft,
                PipewireChannelPosition::FrontRight,
                PipewireChannelPosition::LowFreq,
            ],
            Self::Quad => vec![
                PipewireChannelPosition::FrontLeft,
                PipewireChannelPosition::FrontRight,
                PipewireChannelPosition::RearLeft,
                PipewireChannelPosition::RearRight,
            ],
            Self::Surround51 => vec![
                PipewireChannelPosition::FrontLeft,
                PipewireChannelPosition::FrontRight,
                PipewireChannelPosition::FrontCenter,
                PipewireChannelPosition::LowFreq,
                PipewireChannelPosition::RearLeft,
                PipewireChannelPosition::RearRight,
            ],
            Self::Surround71 => vec![
                PipewireChannelPosition::FrontLeft,
                PipewireChannelPosition::FrontRight,
                PipewireChannelPosition::FrontCenter,
                PipewireChannelPosition::LowFreq,
                PipewireChannelPosition::RearLeft,
                PipewireChannelPosition::RearRight,
                PipewireChannelPosition::SideLeft,
                PipewireChannelPosition::SideRight,
            ],
            Self::Atmos714 => vec![
                PipewireChannelPosition::FrontLeft,
                PipewireChannelPosition::FrontRight,
                PipewireChannelPosition::FrontCenter,
                PipewireChannelPosition::LowFreq,
                PipewireChannelPosition::RearLeft,
                PipewireChannelPosition::RearRight,
                PipewireChannelPosition::SideLeft,
                PipewireChannelPosition::SideRight,
                PipewireChannelPosition::TopFrontLeft,
                PipewireChannelPosition::TopFrontRight,
                PipewireChannelPosition::TopRearLeft,
                PipewireChannelPosition::TopRearRight,
            ],
            Self::Custom => Vec::new(),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::Stereo => "stereo",
            Self::Surround21 => "2.1",
            Self::Quad => "quad",
            Self::Surround51 => "5.1",
            Self::Surround71 => "7.1",
            Self::Atmos714 => "7.1.4",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipewireChannelMap {
    kind: ChannelLayoutKind,
    positions: Vec<PipewireChannelPosition>,
}

impl PipewireChannelMap {
    pub fn new(
        kind: ChannelLayoutKind,
        positions: Vec<PipewireChannelPosition>,
    ) -> Result<Self, PipewirePodSpecError> {
        if positions.is_empty() {
            return Err(PipewirePodSpecError::EmptyChannelMap);
        }
        if positions.len() > MAX_PIPEWIRE_CHANNELS {
            return Err(PipewirePodSpecError::TooManyChannels {
                count: positions.len(),
                max: MAX_PIPEWIRE_CHANNELS,
            });
        }
        if let Some(expected) = kind.expected_channels()
            && positions.len() != expected
        {
            return Err(PipewirePodSpecError::ChannelCountMismatch {
                kind,
                expected,
                actual: positions.len(),
            });
        }
        let mut seen = BTreeSet::new();
        for pos in &positions {
            if *pos != PipewireChannelPosition::Unknown && !seen.insert(pos.spa_id()) {
                return Err(PipewirePodSpecError::DuplicateChannelPosition { position: *pos });
            }
        }
        Ok(Self { kind, positions })
    }

    pub fn from_preset(kind: ChannelLayoutKind) -> Result<Self, PipewirePodSpecError> {
        let positions = kind.default_positions();
        Self::new(kind, positions)
    }

    pub fn kind(&self) -> ChannelLayoutKind {
        self.kind
    }

    pub fn positions(&self) -> &[PipewireChannelPosition] {
        &self.positions
    }

    pub fn channel_count(&self) -> usize {
        self.positions.len()
    }

    pub fn is_identical_to(&self, other: &Self) -> bool {
        self.positions == other.positions
    }

    pub fn format_positions_csv(&self) -> String {
        let mut out = String::new();
        for (idx, pos) in self.positions.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str(pos.label());
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PipewireResampleQuality {
    Off,
    Fast,
    Balanced,
    High,
    Mastering,
}

impl PipewireResampleQuality {
    pub fn spa_quality_level(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Fast => 2,
            Self::Balanced => 4,
            Self::High => 7,
            Self::Mastering => 10,
        }
    }

    pub fn min_taps(self) -> u16 {
        match self {
            Self::Off => 0,
            Self::Fast => 16,
            Self::Balanced => 48,
            Self::High => 96,
            Self::Mastering => 192,
        }
    }

    pub fn cpu_budget_percent(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Fast => 2,
            Self::Balanced => 5,
            Self::High => 10,
            Self::Mastering => 18,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Fast => "fast",
            Self::Balanced => "balanced",
            Self::High => "high",
            Self::Mastering => "mastering",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipewireResamplePolicy {
    AllowNone,
    MatchDeviceRate {
        quality: PipewireResampleQuality,
    },
    FixedTargetRate {
        target_hz: u32,
        quality: PipewireResampleQuality,
    },
    AdaptiveLowLatency {
        max_drift_ppm: u32,
        quality: PipewireResampleQuality,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpaPodPropertyKey {
    Format,
    Rate,
    Channels,
    Position,
    Quantum,
    LatencyNum,
    LatencyDen,
}

impl SpaPodPropertyKey {
    pub fn spa_key_id(self) -> u32 {
        match self {
            Self::Format => 0x0001_0001,
            Self::Rate => 0x0001_0003,
            Self::Channels => 0x0001_0004,
            Self::Position => 0x0001_0005,
            Self::Quantum => 0x0002_0001,
            Self::LatencyNum => 0x0002_0002,
            Self::LatencyDen => 0x0002_0003,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Format => "audio.format",
            Self::Rate => "audio.rate",
            Self::Channels => "audio.channels",
            Self::Position => "audio.position",
            Self::Quantum => "node.quantum",
            Self::LatencyNum => "node.latency.num",
            Self::LatencyDen => "node.latency.den",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaPodFormatOffer {
    pub formats: BTreeSet<PipewireSampleFormat>,
    pub sample_rates_hz: BTreeSet<u32>,
    pub channel_map: PipewireChannelMap,
    pub preferred_quantum_frames: u32,
    pub min_quantum_frames: u32,
    pub max_quantum_frames: u32,
}

impl SpaPodFormatOffer {
    pub fn validate(&self, role: &'static str) -> Result<(), PipewirePodSpecError> {
        if self.formats.is_empty() {
            return Err(PipewirePodSpecError::EmptyFormats { role });
        }
        if self.sample_rates_hz.is_empty() {
            return Err(PipewirePodSpecError::EmptySampleRates { role });
        }
        for rate in &self.sample_rates_hz {
            if *rate < MIN_SAMPLE_RATE_HZ || *rate > MAX_SAMPLE_RATE_HZ {
                return Err(PipewirePodSpecError::InvalidSampleRate {
                    role,
                    rate_hz: *rate,
                });
            }
        }
        if self.min_quantum_frames < MIN_QUANTUM_FRAMES
            || self.max_quantum_frames > MAX_QUANTUM_FRAMES
            || self.min_quantum_frames > self.max_quantum_frames
        {
            return Err(PipewirePodSpecError::InvalidQuantumRange {
                role,
                min_frames: self.min_quantum_frames,
                max_frames: self.max_quantum_frames,
            });
        }
        if self.preferred_quantum_frames < self.min_quantum_frames
            || self.preferred_quantum_frames > self.max_quantum_frames
        {
            return Err(PipewirePodSpecError::PreferredQuantumOutOfRange {
                role,
                preferred: self.preferred_quantum_frames,
                min_frames: self.min_quantum_frames,
                max_frames: self.max_quantum_frames,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipewireNegotiationRequest {
    pub client_offer: SpaPodFormatOffer,
    pub graph_offer: SpaPodFormatOffer,
    pub resample_policy: PipewireResamplePolicy,
    pub prefer_planar: bool,
    pub allow_channel_remix: bool,
    pub max_round_trip_us: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipewireNegotiatedFormat {
    pub sample_format: PipewireSampleFormat,
    pub sample_rate_hz: u32,
    pub device_rate_hz: u32,
    pub channel_map: PipewireChannelMap,
    pub quantum_frames: u32,
    pub resample_required: bool,
    pub resample_quality: PipewireResampleQuality,
    pub remix_required: bool,
    pub estimated_latency_us: u32,
    pub frame_bytes: u32,
    pub pod_properties: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipewirePodSpecError {
    EmptyChannelMap,
    TooManyChannels {
        count: usize,
        max: usize,
    },
    ChannelCountMismatch {
        kind: ChannelLayoutKind,
        expected: usize,
        actual: usize,
    },
    DuplicateChannelPosition {
        position: PipewireChannelPosition,
    },
    EmptyFormats {
        role: &'static str,
    },
    EmptySampleRates {
        role: &'static str,
    },
    InvalidSampleRate {
        role: &'static str,
        rate_hz: u32,
    },
    InvalidQuantumRange {
        role: &'static str,
        min_frames: u32,
        max_frames: u32,
    },
    PreferredQuantumOutOfRange {
        role: &'static str,
        preferred: u32,
        min_frames: u32,
        max_frames: u32,
    },
    NoCommonSampleFormat,
    NoCommonSampleRate,
    TargetRateUnsupported {
        target_hz: u32,
    },
    InvalidResampleDrift {
        max_drift_ppm: u32,
        limit_ppm: u32,
    },
    ChannelRemixDisallowed {
        client_layout: ChannelLayoutKind,
        graph_layout: ChannelLayoutKind,
    },
    NoOverlappingQuantumRange,
    LatencyBudgetExceeded {
        estimated_us: u32,
        budget_us: u32,
    },
}

impl fmt::Display for PipewirePodSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChannelMap => write!(f, "声道映射表不能为空"),
            Self::TooManyChannels { count, max } => {
                write!(f, "声道数量 {count} 超出 PipeWire 上限 {max}")
            }
            Self::ChannelCountMismatch {
                kind,
                expected,
                actual,
            } => write!(
                f,
                "声道布局 {} 期望 {expected} 声道，实际提供 {actual} 声道",
                kind.label()
            ),
            Self::DuplicateChannelPosition { position } => {
                write!(f, "声道映射中存在重复声道位置 {}", position.label())
            }
            Self::EmptyFormats { role } => write!(f, "{role} 的采样格式集合不能为空"),
            Self::EmptySampleRates { role } => write!(f, "{role} 的采样率集合不能为空"),
            Self::InvalidSampleRate { role, rate_hz } => {
                write!(f, "{role} 的采样率 {rate_hz} Hz 超出有效范围")
            }
            Self::InvalidQuantumRange {
                role,
                min_frames,
                max_frames,
            } => write!(f, "{role} 的量子帧数区间 [{min_frames}, {max_frames}] 无效"),
            Self::PreferredQuantumOutOfRange {
                role,
                preferred,
                min_frames,
                max_frames,
            } => write!(
                f,
                "{role} 的首选量子帧数 {preferred} 不在 [{min_frames}, {max_frames}] 内"
            ),
            Self::NoCommonSampleFormat => write!(f, "客户端与音频图之间无可用公共采样格式"),
            Self::NoCommonSampleRate => {
                write!(f, "禁用重采样时客户端与音频图无公共采样率")
            }
            Self::TargetRateUnsupported { target_hz } => {
                write!(f, "固定重采样目标采样率 {target_hz} Hz 不受支持")
            }
            Self::InvalidResampleDrift {
                max_drift_ppm,
                limit_ppm,
            } => write!(
                f,
                "自适应低延迟重采样漂移容限 {max_drift_ppm} ppm 超出限制 {limit_ppm} ppm"
            ),
            Self::ChannelRemixDisallowed {
                client_layout,
                graph_layout,
            } => write!(
                f,
                "声道布局不匹配且禁止重混音：客户端 {}，音频图 {}",
                client_layout.label(),
                graph_layout.label()
            ),
            Self::NoOverlappingQuantumRange => write!(f, "客户端与音频图的量子帧数区间无交集"),
            Self::LatencyBudgetExceeded {
                estimated_us,
                budget_us,
            } => write!(
                f,
                "估算往返延迟 {estimated_us} 微秒超出预算上限 {budget_us} 微秒"
            ),
        }
    }
}

impl std::error::Error for PipewirePodSpecError {}

fn pick_best_format(
    client_formats: &BTreeSet<PipewireSampleFormat>,
    graph_formats: &BTreeSet<PipewireSampleFormat>,
    prefer_planar: bool,
) -> Result<PipewireSampleFormat, PipewirePodSpecError> {
    let mut best: Option<(u8, PipewireSampleFormat)> = None;
    for fmt in client_formats.intersection(graph_formats) {
        let score = fmt.rank_score(prefer_planar);
        let replace = match best {
            None => true,
            Some((best_score, best_fmt)) => {
                score > best_score || (score == best_score && *fmt > best_fmt)
            }
        };
        if replace {
            best = Some((score, *fmt));
        }
    }
    best.map(|(_, fmt)| fmt)
        .ok_or(PipewirePodSpecError::NoCommonSampleFormat)
}

fn pick_nearest_rate(rates: &BTreeSet<u32>, preferred: u32) -> Option<u32> {
    rates
        .iter()
        .copied()
        .min_by_key(|rate| (rate.abs_diff(preferred), *rate))
}

fn resolve_sample_rates(
    client_rates: &BTreeSet<u32>,
    graph_rates: &BTreeSet<u32>,
    policy: PipewireResamplePolicy,
) -> Result<(u32, u32, bool, PipewireResampleQuality), PipewirePodSpecError> {
    let common_rate = client_rates.intersection(graph_rates).copied().max();
    match policy {
        PipewireResamplePolicy::AllowNone => {
            let rate = common_rate.ok_or(PipewirePodSpecError::NoCommonSampleRate)?;
            Ok((rate, rate, false, PipewireResampleQuality::Off))
        }
        PipewireResamplePolicy::MatchDeviceRate { quality } => {
            if let Some(rate) = common_rate {
                return Ok((rate, rate, false, PipewireResampleQuality::Off));
            }
            let device_rate = graph_rates
                .iter()
                .copied()
                .max()
                .ok_or(PipewirePodSpecError::EmptySampleRates { role: "音频图" })?;
            let client_rate = pick_nearest_rate(client_rates, device_rate)
                .ok_or(PipewirePodSpecError::EmptySampleRates { role: "客户端" })?;
            let required = client_rate != device_rate;
            let resolved_quality = if required {
                quality
            } else {
                PipewireResampleQuality::Off
            };
            Ok((client_rate, device_rate, required, resolved_quality))
        }
        PipewireResamplePolicy::FixedTargetRate { target_hz, quality } => {
            if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&target_hz)
                || !graph_rates.contains(&target_hz)
            {
                return Err(PipewirePodSpecError::TargetRateUnsupported { target_hz });
            }
            let client_rate = if client_rates.contains(&target_hz) {
                target_hz
            } else {
                pick_nearest_rate(client_rates, target_hz)
                    .ok_or(PipewirePodSpecError::EmptySampleRates { role: "客户端" })?
            };
            let required = client_rate != target_hz;
            let resolved_quality = if required {
                quality
            } else {
                PipewireResampleQuality::Off
            };
            Ok((client_rate, target_hz, required, resolved_quality))
        }
        PipewireResamplePolicy::AdaptiveLowLatency {
            max_drift_ppm,
            quality,
        } => {
            if max_drift_ppm == 0 || max_drift_ppm > MAX_DRIFT_PPM_LIMIT {
                return Err(PipewirePodSpecError::InvalidResampleDrift {
                    max_drift_ppm,
                    limit_ppm: MAX_DRIFT_PPM_LIMIT,
                });
            }
            if let Some(rate) = common_rate {
                return Ok((rate, rate, false, PipewireResampleQuality::Off));
            }
            let device_rate = graph_rates
                .iter()
                .copied()
                .max()
                .ok_or(PipewirePodSpecError::EmptySampleRates { role: "音频图" })?;
            let client_rate = pick_nearest_rate(client_rates, device_rate)
                .ok_or(PipewirePodSpecError::EmptySampleRates { role: "客户端" })?;
            Ok((client_rate, device_rate, true, quality))
        }
    }
}

fn estimate_round_trip_us(quantum_frames: u32, device_rate_hz: u32) -> u32 {
    let double_buffer_frames = u64::from(quantum_frames).saturating_mul(2);
    let micros = double_buffer_frames.saturating_mul(1_000_000) / u64::from(device_rate_hz);
    u32::try_from(micros).unwrap_or(u32::MAX)
}

pub fn negotiate_pipewire_stream_format(
    req: &PipewireNegotiationRequest,
) -> Result<PipewireNegotiatedFormat, PipewirePodSpecError> {
    req.client_offer.validate("客户端")?;
    req.graph_offer.validate("音频图")?;

    let sample_format = pick_best_format(
        &req.client_offer.formats,
        &req.graph_offer.formats,
        req.prefer_planar,
    )?;

    let (sample_rate_hz, device_rate_hz, resample_required, resample_quality) =
        resolve_sample_rates(
            &req.client_offer.sample_rates_hz,
            &req.graph_offer.sample_rates_hz,
            req.resample_policy,
        )?;

    let remix_required = !req
        .client_offer
        .channel_map
        .is_identical_to(&req.graph_offer.channel_map);
    if remix_required && !req.allow_channel_remix {
        return Err(PipewirePodSpecError::ChannelRemixDisallowed {
            client_layout: req.client_offer.channel_map.kind(),
            graph_layout: req.graph_offer.channel_map.kind(),
        });
    }

    let channel_map = if remix_required {
        req.graph_offer.channel_map.clone()
    } else {
        req.client_offer.channel_map.clone()
    };

    let overlap_min = req
        .client_offer
        .min_quantum_frames
        .max(req.graph_offer.min_quantum_frames);
    let overlap_max = req
        .client_offer
        .max_quantum_frames
        .min(req.graph_offer.max_quantum_frames);
    if overlap_min > overlap_max {
        return Err(PipewirePodSpecError::NoOverlappingQuantumRange);
    }

    let quantum_frames = req
        .client_offer
        .preferred_quantum_frames
        .min(req.graph_offer.preferred_quantum_frames)
        .clamp(overlap_min, overlap_max);

    let estimated_latency_us = estimate_round_trip_us(quantum_frames, device_rate_hz);
    if req.max_round_trip_us > 0 && estimated_latency_us > req.max_round_trip_us {
        return Err(PipewirePodSpecError::LatencyBudgetExceeded {
            estimated_us: estimated_latency_us,
            budget_us: req.max_round_trip_us,
        });
    }

    let frame_bytes = u32::from(sample_format.byte_width())
        .saturating_mul(u32::try_from(channel_map.channel_count()).unwrap_or(u32::MAX));

    let mut pod_properties = BTreeMap::new();
    pod_properties.insert(
        SpaPodPropertyKey::Format.name().to_owned(),
        sample_format.spa_name().to_owned(),
    );
    pod_properties.insert(
        SpaPodPropertyKey::Rate.name().to_owned(),
        device_rate_hz.to_string(),
    );
    pod_properties.insert(
        SpaPodPropertyKey::Channels.name().to_owned(),
        channel_map.channel_count().to_string(),
    );
    pod_properties.insert(
        SpaPodPropertyKey::Position.name().to_owned(),
        channel_map.format_positions_csv(),
    );
    pod_properties.insert(
        SpaPodPropertyKey::Quantum.name().to_owned(),
        quantum_frames.to_string(),
    );
    pod_properties.insert(
        SpaPodPropertyKey::LatencyNum.name().to_owned(),
        quantum_frames.to_string(),
    );
    pod_properties.insert(
        SpaPodPropertyKey::LatencyDen.name().to_owned(),
        device_rate_hz.to_string(),
    );
    pod_properties.insert(
        "resample.required".to_owned(),
        resample_required.to_string(),
    );
    pod_properties.insert(
        "resample.quality".to_owned(),
        resample_quality.label().to_owned(),
    );
    pod_properties.insert("channel.remix".to_owned(), remix_required.to_string());

    Ok(PipewireNegotiatedFormat {
        sample_format,
        sample_rate_hz,
        device_rate_hz,
        channel_map,
        quantum_frames,
        resample_required,
        resample_quality,
        remix_required,
        estimated_latency_us,
        frame_bytes,
        pod_properties,
    })
}

pub fn build_spa_pod_summary(negotiated: &PipewireNegotiatedFormat) -> String {
    let mut lines = String::new();
    for (idx, (key, value)) in negotiated.pod_properties.iter().enumerate() {
        if idx > 0 {
            lines.push('\n');
        }
        lines.push_str(key);
        lines.push('=');
        lines.push_str(value);
    }
    lines
}

#[cfg(test)]
mod tests;
