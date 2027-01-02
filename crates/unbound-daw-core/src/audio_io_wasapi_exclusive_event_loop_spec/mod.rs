use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const HNS_PER_SECOND: u64 = 10_000_000;
const HNS_PER_US: u64 = 10;
const MIN_SR: u32 = 8_000;
const MAX_SR: u32 = 768_000;
const MAX_ALIGN_RETRIES: u8 = 4;
const MIN_PERIOD_HNS: u64 = 10_000;
const MAX_PERIOD_HNS: u64 = 2_000_000;

type SpecResult<T> = Result<T, WasapiSpecError>;
use AudioShareMode as SMode;
use EndpointState as EState;
use StreamLifecycleState as SState;
use WasapiHresult as Hr;
use WasapiSpecError as ErrKind;

macro_rules! define_hresults {
    ($( $var:ident => ($code:expr, $msg:expr) ),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum WasapiHresult { $($var,)* Unknown(u32) }
        impl WasapiHresult {
            pub fn code(&self) -> u32 {
                match self { $(Self::$var => $code,)* Self::Unknown(raw) => *raw }
            }
            pub fn from_code(code: u32) -> Self {
                match code { $($code => Self::$var,)* other => Self::Unknown(other) }
            }
            pub fn is_endpoint_invalidation(&self) -> bool {
                matches!(self, Self::DeviceInvalidated | Self::ServiceNotRunning | Self::EndpointCreateFailed)
            }
            pub fn requires_alignment_retry(&self) -> bool {
                *self == Self::BufferSizeNotAligned
            }
            pub fn triggers_shared_fallback(&self) -> bool {
                matches!(
                    self,
                    Self::DeviceInUse | Self::UnsupportedFormat | Self::ExclusiveModeNotAllowed
                        | Self::InvalidDevicePeriod | Self::BufferTooLarge | Self::CpuUsageExceeded
                )
            }
        }
        impl fmt::Display for WasapiHresult {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    $(Self::$var => f.write_str($msg),)*
                    Self::Unknown(raw) => write!(f, "未知错误码 (0x{raw:08X})"),
                }
            }
        }
    };
}

define_hresults!(
    Ok => (0x0000_0000, "操作成功"),
    BufferSizeNotAligned => (0x8889_0019, "独占缓冲区未对齐"),
    DeviceInvalidated => (0x8889_0004, "音频端点已失效"),
    DeviceInUse => (0x8889_000A, "端点已被独占占用"),
    UnsupportedFormat => (0x8889_0008, "设备不支持该格式"),
    ExclusiveModeNotAllowed => (0x8889_000E, "系统禁止独占模式"),
    EndpointCreateFailed => (0x8889_000F, "无法创建端点实例"),
    ServiceNotRunning => (0x8889_0010, "音频服务未运行"),
    InvalidDevicePeriod => (0x8889_0020, "设备事件周期无效"),
    BufferTooLarge => (0x8889_0006, "缓冲区超硬件上限"),
    CpuUsageExceeded => (0x8889_0017, "回调超独占 CPU 预算"),
    WaitTimeout => (0x0000_0102, "事件回调等待超时"),
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WasapiSpecError {
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    InvalidBitDepth(u16, u16),
    InvalidChannelMask(u16, u32),
    FloatFormatRequires32Bit(u16, u16),
    FormatNegotiationFailed(usize, String),
    InvalidDevicePeriodRange(u64, u64),
    InvalidHardwareAlignment(u32),
    AlignmentRetriesExhausted(u8, u32),
    ZeroBufferFrames,
    MmcssInvalidTransition(MmcssState, &'static str),
    EndpointNotFound(String),
    EndpointUnavailable(String, EndpointState),
    StrictExclusiveFallbackForbidden(WasapiHresult),
    InvalidStreamState(StreamLifecycleState, &'static str),
    InvalidBackoffConfig(&'static str),
}

impl fmt::Display for WasapiSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(hz) => write!(f, "采样率 {hz} Hz 非法"),
            Self::InvalidChannelCount(ch) => write!(f, "声道数 {ch} 非法"),
            Self::InvalidBitDepth(c, v) => write!(f, "位深非法：{c}/{v}"),
            Self::InvalidChannelMask(ch, m) => write!(f, "掩码 0x{m:08X} 与 {ch} 声道不符"),
            Self::FloatFormatRequires32Bit(c, v) => write!(f, "浮点需 32/32 位，当前 {c}/{v}"),
            Self::FormatNegotiationFailed(n, msg) => write!(f, "协商失败({n})：{msg}"),
            Self::InvalidDevicePeriodRange(d, m) => write!(f, "周期非法：{d}/{m}"),
            Self::InvalidHardwareAlignment(a) => write!(f, "硬件对齐非法：{a}"),
            Self::AlignmentRetriesExhausted(r, fr) => write!(f, "对齐超限({r}轮/{fr}帧)"),
            Self::ZeroBufferFrames => f.write_str("缓冲区帧数为零"),
            Self::MmcssInvalidTransition(s, op) => write!(f, "MMCSS {:?} 禁止 {op}", s),
            Self::EndpointNotFound(id) => write!(f, "未找到端点：{id}"),
            Self::EndpointUnavailable(id, st) => write!(f, "端点 {id} 不可用({:?})", st),
            Self::StrictExclusiveFallbackForbidden(hr) => write!(f, "严格独占禁回退：{hr}"),
            Self::InvalidStreamState(st, op) => write!(f, "状态 {:?} 禁止：{op}", st),
            Self::InvalidBackoffConfig(msg) => write!(f, "退避配置非法：{msg}"),
        }
    }
}

impl Error for WasapiSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioSubFormat {
    PcmInt,
    IeeeFloat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleBitDepth {
    Float32,
    Int32,
    Int24In32,
    Int24Packed,
    Int16,
}

impl SampleBitDepth {
    pub fn container_bits(&self) -> u16 {
        match self {
            Self::Float32 | Self::Int32 | Self::Int24In32 => 32,
            Self::Int24Packed => 24,
            Self::Int16 => 16,
        }
    }

    pub fn valid_bits(&self) -> u16 {
        match self {
            Self::Float32 | Self::Int32 => 32,
            Self::Int24In32 | Self::Int24Packed => 24,
            Self::Int16 => 16,
        }
    }

    pub fn sub_format(&self) -> AudioSubFormat {
        if *self == Self::Float32 {
            AudioSubFormat::IeeeFloat
        } else {
            AudioSubFormat::PcmInt
        }
    }

    pub fn from_parts(c: u16, v: u16, sub: AudioSubFormat) -> SpecResult<Self> {
        match (sub, c, v) {
            (AudioSubFormat::IeeeFloat, 32, 32) => Ok(Self::Float32),
            (AudioSubFormat::IeeeFloat, _, _) => Err(ErrKind::FloatFormatRequires32Bit(c, v)),
            (AudioSubFormat::PcmInt, 32, 32) => Ok(Self::Int32),
            (AudioSubFormat::PcmInt, 32, 24) => Ok(Self::Int24In32),
            (AudioSubFormat::PcmInt, 24, 24) => Ok(Self::Int24Packed),
            (AudioSubFormat::PcmInt, 16, 16) => Ok(Self::Int16),
            _ => Err(ErrKind::InvalidBitDepth(c, v)),
        }
    }

    pub fn fallback_order(&self) -> [Self; 5] {
        use SampleBitDepth as D;
        match self {
            D::Float32 => [D::Float32, D::Int32, D::Int24In32, D::Int24Packed, D::Int16],
            D::Int32 => [D::Int32, D::Int24In32, D::Int24Packed, D::Float32, D::Int16],
            D::Int24In32 => [D::Int24In32, D::Int24Packed, D::Int32, D::Float32, D::Int16],
            D::Int24Packed => [D::Int24Packed, D::Int24In32, D::Int32, D::Float32, D::Int16],
            D::Int16 => [D::Int16, D::Int24In32, D::Int24Packed, D::Int32, D::Float32],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelMask(u32);

impl ChannelMask {
    pub fn raw(&self) -> u32 {
        self.0
    }
    pub fn stereo() -> Self {
        Self(0x0003)
    }
    pub fn surround_5_1() -> Self {
        Self(0x003F)
    }
    pub fn direct_out() -> Self {
        Self(0)
    }
    pub fn validate_for_channels(&self, ch: u16) -> SpecResult<()> {
        if !(1..=32).contains(&ch) {
            return Err(ErrKind::InvalidChannelCount(ch));
        }
        if self.0 != 0 && self.0.count_ones() != u32::from(ch) {
            return Err(ErrKind::InvalidChannelMask(ch, self.0));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WaveFormatExtensible {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub container_bits: u16,
    pub valid_bits_per_sample: u16,
    pub channel_mask: ChannelMask,
    pub sub_format: AudioSubFormat,
}

impl WaveFormatExtensible {
    pub fn new(sr: u32, ch: u16, d: SampleBitDepth, m: ChannelMask) -> SpecResult<Self> {
        Self::from_raw_fields(
            sr,
            ch,
            d.container_bits(),
            d.valid_bits(),
            m,
            d.sub_format(),
        )
    }

    pub fn from_raw_fields(
        sr: u32,
        ch: u16,
        cb: u16,
        vb: u16,
        mask: ChannelMask,
        sub: AudioSubFormat,
    ) -> SpecResult<Self> {
        let f = Self {
            sample_rate_hz: sr,
            channels: ch,
            container_bits: cb,
            valid_bits_per_sample: vb,
            channel_mask: mask,
            sub_format: sub,
        };
        f.validate()?;
        Ok(f)
    }

    pub fn validate(&self) -> SpecResult<()> {
        if !(MIN_SR..=MAX_SR).contains(&self.sample_rate_hz) {
            return Err(ErrKind::InvalidSampleRate(self.sample_rate_hz));
        }
        let _ = self.bit_depth()?;
        self.channel_mask.validate_for_channels(self.channels)
    }

    pub fn bit_depth(&self) -> SpecResult<SampleBitDepth> {
        SampleBitDepth::from_parts(
            self.container_bits,
            self.valid_bits_per_sample,
            self.sub_format,
        )
    }

    pub fn block_align(&self) -> u16 {
        self.channels.saturating_mul(self.container_bits / 8)
    }

    pub fn avg_bytes_per_sec(&self) -> u32 {
        self.sample_rate_hz
            .saturating_mul(u32::from(self.block_align()))
    }

    pub fn uses_extensible_header(&self) -> bool {
        self.channels > 2
            || self.container_bits > 16
            || self.valid_bits_per_sample != self.container_bits
            || self.channel_mask.0 != 0
    }

    pub fn frames_to_hns_round(&self, frames: u32) -> u64 {
        let sr = u64::from(self.sample_rate_hz).max(1);
        u64::from(frames)
            .saturating_mul(HNS_PER_SECOND)
            .saturating_add(sr / 2)
            / sr
    }

    pub fn hns_to_frames_round(&self, hns: u64) -> u32 {
        let n = hns
            .saturating_mul(u64::from(self.sample_rate_hz))
            .saturating_add(HNS_PER_SECOND / 2);
        (n / HNS_PER_SECOND).min(u64::from(u32::MAX)) as u32
    }

    pub fn hns_to_frames_ceil(&self, hns: u64) -> u32 {
        let n = hns
            .saturating_mul(u64::from(self.sample_rate_hz))
            .saturating_add(HNS_PER_SECOND - 1);
        (n / HNS_PER_SECOND).min(u64::from(u32::MAX)) as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointFormatCapability {
    pub exclusive_supported: bool,
    pub supported_sample_rates_hz: BTreeSet<u32>,
    pub supported_bit_depths: BTreeSet<SampleBitDepth>,
    pub supported_channel_masks: BTreeMap<u16, BTreeSet<u32>>,
    pub shared_mix_format: WaveFormatExtensible,
}

impl EndpointFormatCapability {
    pub fn supports_exclusive_format(&self, fmt: &WaveFormatExtensible) -> bool {
        let Ok(depth) = fmt.bit_depth() else {
            return false;
        };
        self.exclusive_supported
            && fmt.validate().is_ok()
            && self.supported_sample_rates_hz.contains(&fmt.sample_rate_hz)
            && self.supported_bit_depths.contains(&depth)
            && self
                .supported_channel_masks
                .get(&fmt.channels)
                .is_some_and(|m| m.contains(&fmt.channel_mask.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FormatFallbackStrategy {
    StrictExact,
    RelaxBitDepthFirst,
    RelaxSampleRateFirst,
    FullMatrixFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatNegotiationRequest {
    pub preferred: WaveFormatExtensible,
    pub strategy: FormatFallbackStrategy,
    pub allow_channel_downmix_to_stereo: bool,
    pub allow_direct_out_mask_fallback: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatNegotiationReport {
    pub selected: WaveFormatExtensible,
    pub is_exact_match: bool,
    pub degradation_score: u32,
    pub attempts: usize,
}

pub struct WaveFormatNegotiator;

impl WaveFormatNegotiator {
    pub fn negotiate(
        req: &FormatNegotiationRequest,
        cap: &EndpointFormatCapability,
    ) -> SpecResult<FormatNegotiationReport> {
        let p = req.preferred;
        p.validate()?;
        if !cap.exclusive_supported {
            return Err(ErrKind::FormatNegotiationFailed(
                0,
                String::from("不支持独占"),
            ));
        }
        if cap.supports_exclusive_format(&p) {
            return Ok(FormatNegotiationReport {
                selected: p,
                is_exact_match: true,
                degradation_score: 0,
                attempts: 1,
            });
        }
        if req.strategy == FormatFallbackStrategy::StrictExact {
            return Err(ErrKind::FormatNegotiationFailed(
                1,
                String::from("严格匹配禁回退"),
            ));
        }
        let pd = p.bit_depth()?;
        let mut chs = vec![(p.channels, p.channel_mask)];
        if req.allow_direct_out_mask_fallback {
            chs.push((p.channels, ChannelMask(0)));
        }
        if let Some(ms) = cap.supported_channel_masks.get(&p.channels) {
            chs.extend(ms.iter().map(|&raw| (p.channels, ChannelMask(raw))));
        }
        if req.allow_channel_downmix_to_stereo && p.channels > 2 {
            chs.push((2, ChannelMask::stereo()));
            if req.allow_direct_out_mask_fallback {
                chs.push((2, ChannelMask(0)));
            }
        }
        let mut best: Option<((u32, u32, u32, u32), WaveFormatExtensible)> = None;
        let mut attempts = 1usize;
        for &r in &cap.supported_sample_rates_hz {
            let rp = Self::rate_penalty(r, p.sample_rate_hz);
            for (di, d) in pd.fallback_order().into_iter().enumerate() {
                if !cap.supported_bit_depths.contains(&d) {
                    continue;
                }
                let dp = if d == pd { 0 } else { 5 + di as u32 * 3 };
                for (ci, &(ch, mask)) in chs.iter().enumerate() {
                    let Ok(c) = WaveFormatExtensible::new(r, ch, d, mask) else {
                        continue;
                    };
                    attempts += 1;
                    if !cap.supports_exclusive_format(&c) {
                        continue;
                    }
                    let cp = if ch != p.channels {
                        40 + ci as u32 * 5
                    } else if mask != p.channel_mask {
                        4 + ci as u32
                    } else {
                        0
                    };
                    let s = match req.strategy {
                        FormatFallbackStrategy::RelaxBitDepthFirst => rp * 4 + dp + cp * 2,
                        FormatFallbackStrategy::RelaxSampleRateFirst => rp + dp * 4 + cp * 2,
                        FormatFallbackStrategy::FullMatrixFallback => (rp + dp + cp) * 2,
                        FormatFallbackStrategy::StrictExact => 0,
                    };
                    let k = (s, r.abs_diff(p.sample_rate_hz), di as u32, ci as u32);
                    if best.as_ref().is_none_or(|(bk, _)| k < *bk) {
                        best = Some((k, c));
                    }
                }
            }
        }
        match best {
            Some(((degradation_score, _, _, _), selected)) => Ok(FormatNegotiationReport {
                selected,
                is_exact_match: false,
                degradation_score,
                attempts,
            }),
            None => Err(ErrKind::FormatNegotiationFailed(
                attempts,
                String::from("无兼容格式"),
            )),
        }
    }

    fn rate_penalty(r: u32, pref: u32) -> u32 {
        if r == pref {
            0
        } else if (r % 44_100 == 0 && pref % 44_100 == 0) || (r % 48_000 == 0 && pref % 48_000 == 0)
        {
            10
        } else {
            25
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DevicePeriodInfo {
    pub default_period_hns: u64,
    pub minimum_period_hns: u64,
    pub hardware_frame_alignment: u32,
    pub min_buffer_frames: u32,
    pub max_buffer_frames: u32,
}

impl DevicePeriodInfo {
    pub fn validate(&self) -> SpecResult<()> {
        if self.minimum_period_hns < MIN_PERIOD_HNS
            || self.default_period_hns < self.minimum_period_hns
            || self.default_period_hns > MAX_PERIOD_HNS
        {
            return Err(ErrKind::InvalidDevicePeriodRange(
                self.default_period_hns,
                self.minimum_period_hns,
            ));
        }
        if self.hardware_frame_alignment == 0 {
            return Err(ErrKind::InvalidHardwareAlignment(0));
        }
        if self.min_buffer_frames == 0 || self.max_buffer_frames < self.min_buffer_frames {
            return Err(ErrKind::ZeroBufferFrames);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlignedPeriodPlan {
    pub aligned_period_hns: u64,
    pub buffer_frames: u32,
    pub buffer_duration_hns: u64,
    pub single_period_budget_us: u64,
    pub double_buffer_latency_us: u64,
    pub correction_rounds: u8,
    pub aligned_by_reinitialize: bool,
}

pub struct BufferAlignmentCalculator;

impl BufferAlignmentCalculator {
    fn build(
        fmt: &WaveFormatExtensible,
        info: &DevicePeriodInfo,
        raw: u32,
        rounds: u8,
        reinit: bool,
    ) -> SpecResult<AlignedPeriodPlan> {
        let clamped = raw.clamp(info.min_buffer_frames, info.max_buffer_frames);
        let rem = clamped % info.hardware_frame_alignment;
        let aligned = if rem == 0 {
            clamped
        } else {
            clamped.saturating_add(info.hardware_frame_alignment - rem)
        };
        let frames = aligned.min(info.max_buffer_frames);
        let hns = fmt.frames_to_hns_round(frames).max(info.minimum_period_hns);
        let single_us = hns / HNS_PER_US;
        Ok(AlignedPeriodPlan {
            aligned_period_hns: hns,
            buffer_frames: frames,
            buffer_duration_hns: hns,
            single_period_budget_us: single_us,
            double_buffer_latency_us: single_us.saturating_mul(2),
            correction_rounds: rounds,
            aligned_by_reinitialize: reinit,
        })
    }

    pub fn compute_initial_plan(
        fmt: &WaveFormatExtensible,
        req_hns: u64,
        info: &DevicePeriodInfo,
        low_lat: bool,
    ) -> SpecResult<AlignedPeriodPlan> {
        fmt.validate()?;
        info.validate()?;
        let floor = if low_lat {
            info.minimum_period_hns
        } else {
            info.default_period_hns
        };
        Self::build(
            fmt,
            info,
            fmt.hns_to_frames_ceil(req_hns.clamp(floor, MAX_PERIOD_HNS)),
            0,
            false,
        )
    }

    pub fn handle_buffer_size_not_aligned(
        cur: &AlignedPeriodPlan,
        reported: u32,
        fmt: &WaveFormatExtensible,
        info: &DevicePeriodInfo,
    ) -> SpecResult<AlignedPeriodPlan> {
        fmt.validate()?;
        info.validate()?;
        if reported == 0 {
            return Err(ErrKind::ZeroBufferFrames);
        }
        let next = cur.correction_rounds.saturating_add(1);
        if next > MAX_ALIGN_RETRIES {
            return Err(ErrKind::AlignmentRetriesExhausted(
                cur.correction_rounds,
                reported,
            ));
        }
        Self::build(fmt, info, reported, next, true)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MmcssTaskProfile {
    ProAudio,
    Audio,
    Playback,
    Capture,
}

impl MmcssTaskProfile {
    pub fn windows_task_name(&self) -> &'static str {
        match self {
            Self::ProAudio => "Pro Audio",
            Self::Audio => "Audio",
            Self::Playback => "Playback",
            Self::Capture => "Capture",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MmcssThreadPriority {
    Low,
    Normal,
    High,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum MmcssState {
    #[default]
    Unregistered,
    Registered,
    PriorityElevated,
    Suspended,
    Faulted,
    Reverted,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MmcssThreadStateMachine {
    pub state: MmcssState,
    priority: Option<MmcssThreadPriority>,
    pub active_handle_id: Option<u64>,
    next_handle_id: u64,
    pub power_throttling_disabled: bool,
    pub registration_count: u32,
    pub revert_count: u32,
    pub fault_count: u32,
}

impl MmcssThreadStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    fn ensure(&self, ok: bool, op: &'static str) -> SpecResult<()> {
        if ok {
            Ok(())
        } else {
            Err(ErrKind::MmcssInvalidTransition(self.state, op))
        }
    }

    pub fn register(
        &mut self,
        _profile: MmcssTaskProfile,
        disable_throttling: bool,
    ) -> SpecResult<u64> {
        self.ensure(
            matches!(self.state, MmcssState::Unregistered | MmcssState::Reverted),
            "注册 MMCSS",
        )?;
        self.next_handle_id = self.next_handle_id.saturating_add(1);
        self.active_handle_id = Some(self.next_handle_id);
        self.priority = Some(MmcssThreadPriority::Normal);
        self.power_throttling_disabled = disable_throttling;
        self.registration_count += 1;
        self.state = MmcssState::Registered;
        Ok(self.next_handle_id)
    }

    pub fn elevate_priority(&mut self, priority: MmcssThreadPriority) -> SpecResult<()> {
        self.ensure(
            matches!(
                self.state,
                MmcssState::Registered | MmcssState::PriorityElevated
            ),
            "提升优先级",
        )?;
        self.priority = Some(priority);
        self.state = MmcssState::PriorityElevated;
        Ok(())
    }

    pub fn suspend(&mut self) -> SpecResult<()> {
        self.ensure(
            matches!(
                self.state,
                MmcssState::Registered | MmcssState::PriorityElevated
            ),
            "挂起调度",
        )?;
        self.state = MmcssState::Suspended;
        Ok(())
    }

    pub fn resume(&mut self) -> SpecResult<()> {
        self.ensure(self.state == MmcssState::Suspended, "恢复调度")?;
        self.state = match self.priority {
            Some(MmcssThreadPriority::High | MmcssThreadPriority::Critical) => {
                MmcssState::PriorityElevated
            }
            _ => MmcssState::Registered,
        };
        Ok(())
    }

    pub fn mark_fault(&mut self) -> SpecResult<()> {
        self.ensure(
            !matches!(self.state, MmcssState::Unregistered | MmcssState::Reverted),
            "标记故障",
        )?;
        self.fault_count += 1;
        self.state = MmcssState::Faulted;
        Ok(())
    }

    pub fn revert_idempotent(&mut self) -> bool {
        if matches!(self.state, MmcssState::Unregistered | MmcssState::Reverted) {
            return false;
        }
        self.active_handle_id = None;
        self.power_throttling_disabled = false;
        self.revert_count += 1;
        self.state = MmcssState::Reverted;
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum AudioShareMode {
    #[default]
    Exclusive,
    Shared,
    SharedLowLatency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FallbackPolicyMode {
    StrictExclusive,
    AutoFallbackToShared,
    PreferSharedWithExclusiveProbe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FallbackReason {
    DeviceInUse,
    UnsupportedFormat,
    ExclusiveNotAllowed,
    AlignmentRetryExhausted,
    RepeatedDeviceInvalidation,
    CpuBudgetExceeded,
}

impl FallbackReason {
    pub fn from_hresult(hr: Hr) -> Option<Self> {
        match hr {
            Hr::DeviceInUse => Some(Self::DeviceInUse),
            Hr::UnsupportedFormat => Some(Self::UnsupportedFormat),
            Hr::ExclusiveModeNotAllowed => Some(Self::ExclusiveNotAllowed),
            Hr::BufferSizeNotAligned => Some(Self::AlignmentRetryExhausted),
            Hr::DeviceInvalidated | Hr::ServiceNotRunning | Hr::EndpointCreateFailed => {
                Some(Self::RepeatedDeviceInvalidation)
            }
            Hr::CpuUsageExceeded => Some(Self::CpuBudgetExceeded),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FallbackPolicyConfig {
    pub mode: FallbackPolicyMode,
    pub max_exclusive_failures_before_fallback: u32,
    pub exclusive_probe_cooldown_ms: u64,
    pub allow_shared_low_latency: bool,
    pub auto_probe_exclusive_recovery: bool,
}

impl Default for FallbackPolicyConfig {
    fn default() -> Self {
        Self {
            mode: FallbackPolicyMode::AutoFallbackToShared,
            max_exclusive_failures_before_fallback: 2,
            exclusive_probe_cooldown_ms: 15_000,
            allow_shared_low_latency: true,
            auto_probe_exclusive_recovery: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackDecision {
    pub target_mode: AudioShareMode,
    pub mode_changed: bool,
    pub reason: Option<FallbackReason>,
    pub next_probe_allowed_at_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShareModeFallbackController {
    config: FallbackPolicyConfig,
    pub active_mode: AudioShareMode,
    consecutive_exclusive_failures: u32,
    pub total_fallbacks: u32,
    pub total_recoveries: u32,
    next_probe_allowed_at_ms: Option<u64>,
    pub reason_counts: BTreeMap<FallbackReason, u32>,
}

impl ShareModeFallbackController {
    pub fn new(config: FallbackPolicyConfig) -> Self {
        let active_mode = match config.mode {
            FallbackPolicyMode::PreferSharedWithExclusiveProbe
                if config.allow_shared_low_latency =>
            {
                SMode::SharedLowLatency
            }
            FallbackPolicyMode::PreferSharedWithExclusiveProbe => SMode::Shared,
            _ => SMode::Exclusive,
        };
        Self {
            config,
            active_mode,
            ..Self::default()
        }
    }

    pub fn can_probe_exclusive(&self, now_ms: u64) -> bool {
        self.active_mode != SMode::Exclusive
            && self.config.auto_probe_exclusive_recovery
            && self.next_probe_allowed_at_ms.is_none_or(|at| now_ms >= at)
    }

    fn bump_probe(&mut self, now_ms: u64) -> Option<u64> {
        let cd = self.config.exclusive_probe_cooldown_ms;
        self.next_probe_allowed_at_ms = self
            .config
            .auto_probe_exclusive_recovery
            .then(|| now_ms.saturating_add(cd));
        self.next_probe_allowed_at_ms
    }

    fn mk(t: SMode, ch: bool, r: Option<FallbackReason>, n: Option<u64>) -> FallbackDecision {
        FallbackDecision {
            target_mode: t,
            mode_changed: ch,
            reason: r,
            next_probe_allowed_at_ms: n,
        }
    }

    pub fn evaluate_exclusive_failure(
        &mut self,
        hr: Hr,
        now_ms: u64,
    ) -> SpecResult<FallbackDecision> {
        if self.config.mode == FallbackPolicyMode::StrictExclusive {
            return Err(ErrKind::StrictExclusiveFallbackForbidden(hr));
        }
        self.consecutive_exclusive_failures += 1;
        let reason = match FallbackReason::from_hresult(hr) {
            Some(r) => r,
            None => FallbackReason::RepeatedDeviceInvalidation,
        };
        let imm = matches!(hr, Hr::ExclusiveModeNotAllowed | Hr::UnsupportedFormat);
        let lim = self.config.max_exclusive_failures_before_fallback.max(1);
        if !imm && self.consecutive_exclusive_failures < lim {
            return Ok(Self::mk(SMode::Exclusive, false, Some(reason), None));
        }
        let target = if self.config.allow_shared_low_latency {
            SMode::SharedLowLatency
        } else {
            SMode::Shared
        };
        let changed = self.active_mode != target;
        self.active_mode = target;
        self.total_fallbacks += u32::from(changed);
        let next = self.bump_probe(now_ms);
        *self.reason_counts.entry(reason).or_insert(0) += 1;
        Ok(Self::mk(target, changed, Some(reason), next))
    }

    pub fn record_exclusive_probe_result(&mut self, ok: bool, now_ms: u64) -> FallbackDecision {
        if ok {
            let changed = self.active_mode != SMode::Exclusive;
            self.active_mode = SMode::Exclusive;
            self.consecutive_exclusive_failures = 0;
            self.next_probe_allowed_at_ms = None;
            self.total_recoveries += u32::from(changed);
            return Self::mk(SMode::Exclusive, changed, None, None);
        }
        let next = self.bump_probe(now_ms);
        Self::mk(
            self.active_mode,
            false,
            Some(FallbackReason::DeviceInUse),
            next,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EndpointState {
    Active,
    Disabled,
    NotPresent,
    Unplugged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndpointNotification {
    DeviceAdded(String),
    DeviceRemoved(String),
    DeviceStateChanged(String, EndpointState),
    DefaultDeviceChanged(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum StreamLifecycleState {
    #[default]
    Stopped,
    NegotiatingFormat,
    AligningBuffer,
    RunningExclusive,
    RunningShared,
    Invalidated,
    Reconnecting,
    DegradedStopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReconnectBackoffConfig {
    pub initial_delay_ms: u64,
    pub max_delay_ms: u64,
    pub backoff_multiplier: u32,
    pub max_attempts: u32,
    pub follow_default_endpoint: bool,
}

impl Default for ReconnectBackoffConfig {
    fn default() -> Self {
        Self {
            initial_delay_ms: 250,
            max_delay_ms: 8_000,
            backoff_multiplier: 2,
            max_attempts: 8,
            follow_default_endpoint: true,
        }
    }
}

impl ReconnectBackoffConfig {
    pub fn validate(&self) -> SpecResult<()> {
        if self.initial_delay_ms == 0 || self.max_delay_ms < self.initial_delay_ms {
            return Err(ErrKind::InvalidBackoffConfig("初始退避延迟非法"));
        }
        if self.backoff_multiplier == 0 || self.max_attempts == 0 {
            return Err(ErrKind::InvalidBackoffConfig(
                "退避倍率与最大重试次数必须大于零",
            ));
        }
        Ok(())
    }

    pub fn delay_for_attempt(&self, attempt_index: u32) -> u64 {
        let mut delay = self.initial_delay_ms;
        for _ in 0..attempt_index {
            delay = delay
                .saturating_mul(u64::from(self.backoff_multiplier.max(1)))
                .min(self.max_delay_ms);
        }
        delay.min(self.max_delay_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointDescriptor {
    pub endpoint_id: String,
    pub friendly_name: String,
    pub is_default: bool,
    pub state: EndpointState,
    pub capability: EndpointFormatCapability,
    pub period_info: DevicePeriodInfo,
    pub simulated_init_hresult: WasapiHresult,
    pub simulated_aligned_frames: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventLoopTickInput {
    pub wait_elapsed_us: u64,
    pub processing_elapsed_us: u64,
    pub current_padding_frames: u32,
    pub hresult: WasapiHresult,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventLoopTickAction {
    RenderFrames(u32, u64),
    SkipTimeout(u32),
    TriggerInvalidationReconnect(WasapiHresult, u64),
    TriggerSharedFallback(AudioShareMode, FallbackReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EventLoopMetrics {
    pub total_callbacks: u64,
    pub total_frames_processed: u64,
    pub xrun_count: u64,
    pub jitter_overrun_count: u64,
    pub timeout_count: u64,
    pub consecutive_timeouts: u32,
    pub consecutive_glitches: u32,
    pub max_callback_us: u64,
    pub invalidation_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamStartSummary {
    pub endpoint_id: String,
    pub share_mode: AudioShareMode,
    pub active_format: WaveFormatExtensible,
    pub period_plan: AlignedPeriodPlan,
    pub mmcss_handle_id: u64,
    pub negotiation_attempts: usize,
    pub fallback_decision: Option<FallbackDecision>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotificationAction {
    Ignored,
    EndpointRegistryUpdated(String),
    ScheduledReconnect(String, u64),
    ImmediateReconnectReady(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReconnectOutcome {
    NotDueYet(u64),
    Reconnected(StreamStartSummary),
    ScheduledNextAttempt(u32, u64, String),
    ExhaustedDegraded(u32, String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasapiControllerConfig {
    pub fallback_policy: FallbackPolicyConfig,
    pub reconnect_backoff: ReconnectBackoffConfig,
    pub mmcss_profile: MmcssTaskProfile,
    pub mmcss_priority: MmcssThreadPriority,
    pub disable_power_throttling: bool,
    pub requested_period_hns: u64,
    pub low_latency_mode: bool,
    pub max_consecutive_glitches_before_fallback: u32,
}

impl Default for WasapiControllerConfig {
    fn default() -> Self {
        Self {
            fallback_policy: FallbackPolicyConfig::default(),
            reconnect_backoff: ReconnectBackoffConfig::default(),
            mmcss_profile: MmcssTaskProfile::ProAudio,
            mmcss_priority: MmcssThreadPriority::Critical,
            disable_power_throttling: true,
            requested_period_hns: 30_000,
            low_latency_mode: true,
            max_consecutive_glitches_before_fallback: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WasapiExclusiveEventLoopController {
    config: WasapiControllerConfig,
    pub lifecycle_state: StreamLifecycleState,
    endpoints: BTreeMap<String, EndpointDescriptor>,
    active_endpoint_id: Option<String>,
    last_request: Option<FormatNegotiationRequest>,
    pub active_format: Option<WaveFormatExtensible>,
    active_period_plan: Option<AlignedPeriodPlan>,
    pub mmcss: MmcssThreadStateMachine,
    fallback: ShareModeFallbackController,
    pub metrics: EventLoopMetrics,
    reconnect_attempts: u32,
    next_reconnect_at_ms: Option<u64>,
}

impl WasapiExclusiveEventLoopController {
    pub fn new(config: WasapiControllerConfig) -> SpecResult<Self> {
        config.reconnect_backoff.validate()?;
        Ok(Self {
            config,
            fallback: ShareModeFallbackController::new(config.fallback_policy),
            ..Self::default()
        })
    }

    pub fn register_endpoint(&mut self, ep: EndpointDescriptor) {
        if ep.is_default {
            for e in self.endpoints.values_mut() {
                e.is_default = false;
            }
        }
        self.endpoints.insert(ep.endpoint_id.clone(), ep);
    }

    pub fn start_stream(
        &mut self,
        ep_id: &str,
        req: FormatNegotiationRequest,
        now_ms: u64,
    ) -> SpecResult<StreamStartSummary> {
        if matches!(
            self.lifecycle_state,
            SState::RunningExclusive | SState::RunningShared
        ) {
            return Err(ErrKind::InvalidStreamState(
                self.lifecycle_state,
                "启动新音频流",
            ));
        }
        let Some(ep) = self.endpoints.get(ep_id).cloned() else {
            return Err(ErrKind::EndpointNotFound(ep_id.to_string()));
        };
        if ep.state != EState::Active {
            return Err(ErrKind::EndpointUnavailable(ep_id.to_string(), ep.state));
        }
        self.last_request = Some(req);
        self.active_endpoint_id = Some(ep.endpoint_id.clone());
        let fb_dec = if self.fallback.active_mode != SMode::Exclusive {
            if self.fallback.can_probe_exclusive(now_ms) {
                if let Ok(s) = self.try_exclusive(&ep, &req) {
                    let _ = self.fallback.record_exclusive_probe_result(true, now_ms);
                    return Ok(s);
                }
                let _ = self.fallback.record_exclusive_probe_result(false, now_ms);
            }
            None
        } else {
            match self.try_exclusive(&ep, &req) {
                Ok(s) => {
                    self.fallback.consecutive_exclusive_failures = 0;
                    return Ok(s);
                }
                Err((err, hr)) => {
                    let dec = self.fallback.evaluate_exclusive_failure(hr, now_ms)?;
                    if dec.target_mode == SMode::Exclusive {
                        self.lifecycle_state = SState::Stopped;
                        return Err(err);
                    }
                    Some(dec)
                }
            }
        };
        let mix = ep.capability.shared_mix_format;
        let mode = self.fallback.active_mode;
        let plan = BufferAlignmentCalculator::compute_initial_plan(
            &mix,
            self.config.requested_period_hns,
            &ep.period_info,
            mode == SMode::SharedLowLatency,
        )?;
        self.finish_start(&ep, mode, mix, plan, 0, fb_dec)
    }

    fn try_exclusive(
        &mut self,
        ep: &EndpointDescriptor,
        req: &FormatNegotiationRequest,
    ) -> Result<StreamStartSummary, (WasapiSpecError, Hr)> {
        let rep = WaveFormatNegotiator::negotiate(req, &ep.capability)
            .map_err(|e| (e, Hr::UnsupportedFormat))?;
        let mut plan = BufferAlignmentCalculator::compute_initial_plan(
            &rep.selected,
            self.config.requested_period_hns,
            &ep.period_info,
            self.config.low_latency_mode,
        )
        .map_err(|e| (e, Hr::InvalidDevicePeriod))?;
        match ep.simulated_init_hresult {
            Hr::Ok => {}
            Hr::BufferSizeNotAligned => {
                let fr = match ep.simulated_aligned_frames {
                    Some(v) => v,
                    None => plan
                        .buffer_frames
                        .saturating_add(ep.period_info.hardware_frame_alignment),
                };
                plan = BufferAlignmentCalculator::handle_buffer_size_not_aligned(
                    &plan,
                    fr,
                    &rep.selected,
                    &ep.period_info,
                )
                .map_err(|e| (e, Hr::BufferSizeNotAligned))?;
            }
            other => {
                let e = ErrKind::FormatNegotiationFailed(
                    rep.attempts,
                    format!("端点初始化失败：{other}"),
                );
                return Err((e, other));
            }
        }
        self.finish_start(ep, SMode::Exclusive, rep.selected, plan, rep.attempts, None)
            .map_err(|e| (e, Hr::CpuUsageExceeded))
    }

    fn finish_start(
        &mut self,
        ep: &EndpointDescriptor,
        mode: SMode,
        fmt: WaveFormatExtensible,
        plan: AlignedPeriodPlan,
        attempts: usize,
        dec: Option<FallbackDecision>,
    ) -> SpecResult<StreamStartSummary> {
        let _ = self.mmcss.revert_idempotent();
        let h = self.mmcss.register(
            self.config.mmcss_profile,
            self.config.disable_power_throttling,
        )?;
        self.mmcss.elevate_priority(self.config.mmcss_priority)?;
        self.active_format = Some(fmt);
        self.active_period_plan = Some(plan);
        self.lifecycle_state = if mode == SMode::Exclusive {
            SState::RunningExclusive
        } else {
            SState::RunningShared
        };
        self.reconnect_attempts = 0;
        self.next_reconnect_at_ms = None;
        Ok(StreamStartSummary {
            endpoint_id: ep.endpoint_id.clone(),
            share_mode: mode,
            active_format: fmt,
            period_plan: plan,
            mmcss_handle_id: h,
            negotiation_attempts: attempts,
            fallback_decision: dec,
        })
    }

    pub fn process_event_tick(
        &mut self,
        tick: EventLoopTickInput,
        now_ms: u64,
    ) -> SpecResult<EventLoopTickAction> {
        if !matches!(
            self.lifecycle_state,
            SState::RunningExclusive | SState::RunningShared
        ) {
            return Err(ErrKind::InvalidStreamState(
                self.lifecycle_state,
                "处理事件回调",
            ));
        }
        if tick.hresult.is_endpoint_invalidation() {
            let at = self.enter_invalidation_at(now_ms);
            return Ok(EventLoopTickAction::TriggerInvalidationReconnect(
                tick.hresult,
                at,
            ));
        }
        if tick.hresult == Hr::WaitTimeout {
            self.metrics.timeout_count += 1;
            self.metrics.consecutive_timeouts += 1;
            return Ok(EventLoopTickAction::SkipTimeout(
                self.metrics.consecutive_timeouts,
            ));
        }
        let Some(plan) = self.active_period_plan else {
            return Err(ErrKind::ZeroBufferFrames);
        };
        let budget = plan.single_period_budget_us;
        let xrun = tick.processing_elapsed_us > budget;
        let jitter = tick.wait_elapsed_us > budget.saturating_mul(2);
        let m = &mut self.metrics;
        m.consecutive_timeouts = 0;
        m.total_callbacks += 1;
        m.max_callback_us = m.max_callback_us.max(tick.processing_elapsed_us);
        m.xrun_count += u64::from(xrun);
        m.jitter_overrun_count += u64::from(jitter);
        m.consecutive_glitches = if xrun || jitter {
            m.consecutive_glitches + 1
        } else {
            0
        };
        let lim = self.config.max_consecutive_glitches_before_fallback.max(1);
        if (tick.hresult == Hr::CpuUsageExceeded || m.consecutive_glitches >= lim)
            && self.lifecycle_state == SState::RunningExclusive
        {
            if let Ok(dec) = self
                .fallback
                .evaluate_exclusive_failure(Hr::CpuUsageExceeded, now_ms)
            {
                if dec.target_mode != SMode::Exclusive {
                    let _ = self.mmcss.revert_idempotent();
                    self.lifecycle_state = SState::Invalidated;
                    self.metrics.consecutive_glitches = 0;
                    return Ok(EventLoopTickAction::TriggerSharedFallback(
                        dec.target_mode,
                        FallbackReason::CpuBudgetExceeded,
                    ));
                }
            }
        }
        let frames = if self.lifecycle_state == SState::RunningExclusive {
            plan.buffer_frames
        } else {
            plan.buffer_frames
                .saturating_sub(tick.current_padding_frames)
        };
        self.metrics.total_frames_processed += u64::from(frames);
        let hr_us = budget.saturating_sub(tick.processing_elapsed_us);
        Ok(EventLoopTickAction::RenderFrames(frames, hr_us))
    }

    fn enter_invalidation_at(&mut self, now_ms: u64) -> u64 {
        let _ = self.mmcss.mark_fault();
        let _ = self.mmcss.revert_idempotent();
        self.metrics.invalidation_count += 1;
        self.lifecycle_state = SState::Invalidated;
        let d = self
            .config
            .reconnect_backoff
            .delay_for_attempt(self.reconnect_attempts);
        let at = now_ms.saturating_add(d);
        self.next_reconnect_at_ms = Some(at);
        at
    }

    pub fn handle_notification(
        &mut self,
        n: EndpointNotification,
        now_ms: u64,
    ) -> NotificationAction {
        let (id, st) = match n {
            EndpointNotification::DeviceAdded(id) => (id, EState::Active),
            EndpointNotification::DeviceRemoved(id) => (id, EState::NotPresent),
            EndpointNotification::DeviceStateChanged(id, st) => (id, st),
            EndpointNotification::DefaultDeviceChanged(id) => {
                for (k, ep) in self.endpoints.iter_mut() {
                    ep.is_default = k == &id;
                }
                return NotificationAction::EndpointRegistryUpdated(id);
            }
        };
        if let Some(ep) = self.endpoints.get_mut(&id) {
            ep.state = st;
        }
        if self.active_endpoint_id.as_deref() != Some(id.as_str()) {
            return NotificationAction::EndpointRegistryUpdated(id);
        }
        if st != EState::Active {
            let at = self.enter_invalidation_at(now_ms);
            return NotificationAction::ScheduledReconnect(id, at);
        }
        if matches!(
            self.lifecycle_state,
            SState::Invalidated | SState::Reconnecting | SState::DegradedStopped
        ) {
            self.next_reconnect_at_ms = Some(now_ms);
            self.lifecycle_state = SState::Reconnecting;
            return NotificationAction::ImmediateReconnectReady(id);
        }
        NotificationAction::EndpointRegistryUpdated(id)
    }

    pub fn poll_reconnect(&mut self, now_ms: u64) -> SpecResult<ReconnectOutcome> {
        if !matches!(
            self.lifecycle_state,
            SState::Invalidated | SState::Reconnecting
        ) {
            return Err(ErrKind::InvalidStreamState(
                self.lifecycle_state,
                "执行热拔插重连轮询",
            ));
        }
        if let Some(due) = self.next_reconnect_at_ms {
            if now_ms < due {
                return Ok(ReconnectOutcome::NotDueYet(due));
            }
        }
        self.lifecycle_state = SState::Reconnecting;
        let Some(req) = self.last_request else {
            return Err(ErrKind::InvalidStreamState(
                self.lifecycle_state,
                "缺少历史格式请求",
            ));
        };
        let active = self.active_endpoint_id.as_deref();
        let target = active
            .filter(|id| {
                self.endpoints
                    .get(*id)
                    .is_some_and(|e| e.state == EState::Active)
            })
            .map(str::to_string)
            .or_else(|| {
                self.config
                    .reconnect_backoff
                    .follow_default_endpoint
                    .then(|| {
                        self.endpoints
                            .values()
                            .find(|e| e.is_default && e.state == EState::Active)
                            .or_else(|| self.endpoints.values().find(|e| e.state == EState::Active))
                            .map(|e| e.endpoint_id.clone())
                    })?
            });
        let detail = match target {
            Some(id) => {
                self.lifecycle_state = SState::Stopped;
                match self.start_stream(&id, req, now_ms) {
                    Ok(s) => return Ok(ReconnectOutcome::Reconnected(s)),
                    Err(err) => err.to_string(),
                }
            }
            None => String::from("当前无可用的活动音频端点"),
        };
        self.reconnect_attempts += 1;
        if self.reconnect_attempts >= self.config.reconnect_backoff.max_attempts {
            self.lifecycle_state = SState::DegradedStopped;
            self.next_reconnect_at_ms = None;
            let _ = self.mmcss.revert_idempotent();
            return Ok(ReconnectOutcome::ExhaustedDegraded(
                self.reconnect_attempts,
                detail,
            ));
        }
        let d = self
            .config
            .reconnect_backoff
            .delay_for_attempt(self.reconnect_attempts);
        let next = now_ms.saturating_add(d);
        self.next_reconnect_at_ms = Some(next);
        self.lifecycle_state = SState::Reconnecting;
        Ok(ReconnectOutcome::ScheduledNextAttempt(
            self.reconnect_attempts,
            next,
            detail,
        ))
    }

    pub fn stop_stream(&mut self) -> SpecResult<()> {
        let _ = self.mmcss.revert_idempotent();
        self.lifecycle_state = SState::Stopped;
        self.next_reconnect_at_ms = None;
        self.reconnect_attempts = 0;
        Ok(())
    }
}
