use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_RATE_HZ: u32 = 8_000;
const MAX_RATE_HZ: u32 = 768_000;
const DEFAULT_RATES: [u32; 5] = [44_100, 48_000, 88_200, 96_000, 192_000];
const MAX_XRUN_HISTORY: usize = 256;
const MICROS_PER_SEC: u64 = 1_000_000;
const REWIRE_GRACE_US: u64 = 250_000;
const CLOCK_GRACE_US: u64 = 500_000;
const RESAMPLER_DELAY: u32 = 64;

type Res<T> = Result<T, QuantumNegotiateError>;
use QuantumNegotiateError as QErr;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuantumNegotiateError {
    EmptyIdentifier(&'static str),
    InvalidSampleRate {
        rate_hz: u32,
        min_hz: u32,
        max_hz: u32,
    },
    SampleRateNotAllowed {
        requested_hz: u32,
        allowed_rates: Vec<u32>,
    },
    EmptyAllowedRates,
    InvalidQuantumBounds {
        floor_frames: u32,
        min_frames: u32,
        max_frames: u32,
        limit_frames: u32,
    },
    InvalidQuantumValue {
        frames: u32,
        reason: &'static str,
    },
    InvalidNodeLatencySpec {
        raw: String,
        reason: &'static str,
    },
    ForceLockConflict {
        detail: String,
    },
    AlsaPeriodDivisibilityViolation {
        buffer_frames: u32,
        period_frames: u32,
        period_count: u32,
    },
    AlsaHardwareRangeViolation {
        field: &'static str,
        actual: u32,
        min_allowed: u32,
        max_allowed: u32,
    },
    ClockSourceUnavailable {
        source: ClockSourceKind,
        reason: &'static str,
    },
    ClockSwitchRejected {
        from: ClockSourceKind,
        to: ClockSourceKind,
        reason: String,
    },
    ResourceNotFound(&'static str, String),
    DuplicateResource(&'static str, String),
}

impl fmt::Display for QuantumNegotiateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(field) => write!(f, "标识不能为空：{field}"),
            Self::InvalidSampleRate {
                rate_hz: r,
                min_hz: lo,
                max_hz: hi,
            } => {
                write!(f, "采样率 {r} Hz 越界 [{lo}, {hi}]")
            }
            Self::SampleRateNotAllowed {
                requested_hz: r,
                allowed_rates: a,
            } => {
                write!(f, "采样率 {r} Hz 不在允许列表 {a:?}")
            }
            Self::EmptyAllowedRates => write!(f, "允许采样率集合不能为空"),
            Self::InvalidQuantumBounds {
                floor_frames: fl,
                min_frames: mn,
                max_frames: mx,
                limit_frames: lm,
            } => {
                write!(f, "量子边界非法：floor={fl} min={mn} max={mx} limit={lm}")
            }
            Self::InvalidQuantumValue { frames, reason } => {
                write!(f, "量子帧数 {frames} 非法：{reason}")
            }
            Self::InvalidNodeLatencySpec { raw, reason } => {
                write!(f, "节点延迟 \"{raw}\" 非法：{reason}")
            }
            Self::ForceLockConflict { detail } => write!(f, "强制锁定冲突：{detail}"),
            Self::AlsaPeriodDivisibilityViolation {
                buffer_frames: b,
                period_frames: p,
                period_count: c,
            } => {
                write!(
                    f,
                    "ALSA 缓冲帧整除校验失败：buffer={b} period={p} count={c}"
                )
            }
            Self::AlsaHardwareRangeViolation {
                field,
                actual: a,
                min_allowed: lo,
                max_allowed: hi,
            } => {
                write!(f, "ALSA 参数 {field} 越界：{a} 不在 [{lo}, {hi}]")
            }
            Self::ClockSourceUnavailable { source, reason } => {
                write!(f, "时钟源 {} 不可用：{reason}", source.zh_label())
            }
            Self::ClockSwitchRejected { from, to, reason } => {
                write!(
                    f,
                    "拒绝时钟切换 {} -> {}：{reason}",
                    from.zh_label(),
                    to.zh_label()
                )
            }
            Self::ResourceNotFound(kind, id) => write!(f, "未找到{kind}：{id}"),
            Self::DuplicateResource(kind, id) => write!(f, "{kind}重复：{id}"),
        }
    }
}

impl Error for QuantumNegotiateError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioBackendKind {
    PipeWireNative,
    PipeWireAlsaPcm,
    PipeWireJackBridge,
    AlsaDirectHw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockSourceKind {
    InternalMonotonic,
    AlsaHardwareIrq,
    PtpNetworkMaster,
    ExternalWordClock,
    SpdifAdatSync,
    FreewheelOffline,
}

impl ClockSourceKind {
    pub fn zh_label(self) -> &'static str {
        match self {
            Self::InternalMonotonic => "系统单调时钟",
            Self::AlsaHardwareIrq => "ALSA 硬件中断时钟",
            Self::PtpNetworkMaster => "PTP 精密网络主时钟",
            Self::ExternalWordClock => "外部字时钟",
            Self::SpdifAdatSync => "数字光纤同轴同步时钟",
            Self::FreewheelOffline => "离线自由轮转时钟",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockSwitchPolicy {
    StrictLocked,
    AllowSeamlessOnly,
    AllowWithMuteFade,
    ForceImmediate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuantumClampReason {
    None,
    ClampedToFloor,
    ClampedToMin,
    ClampedToMax,
    ClampedToLimit,
    RoundedToPowerOfTwo,
    OverriddenByForceQuantum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RateResolutionReason {
    DefaultRate,
    ClientRequested,
    NearestAllowed,
    OverriddenByForceRate,
    DriverHardwareLocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum XRunCategory {
    GraphRewireTransient,
    ClockSwitchJitter,
    AlsaBufferUnderrun,
    AlsaBufferOverrun,
    DriverDeadlineMiss,
    JackCallbackTimeout,
}

impl XRunCategory {
    pub fn is_transient(self) -> bool {
        matches!(self, Self::GraphRewireTransient | Self::ClockSwitchJitter)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum JackPortDirection {
    Input,
    Output,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NegotiationHealthGrade {
    Optimal,
    Degraded,
    Critical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TopologyRewireReason {
    NodeAdded,
    NodeRemoved,
    NodeActivated,
    NodeSuspended,
    DriverChanged,
    ClockSourceChanged,
    LinkReconnected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeLatencyRequest {
    pub frames: u32,
    pub sample_rate_hz: u32,
}

impl NodeLatencyRequest {
    pub fn new(frames: u32, sample_rate_hz: u32) -> Res<Self> {
        let spec = Self {
            frames,
            sample_rate_hz,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn parse_property(raw: &str) -> Res<Self> {
        let t = raw.trim();
        let err = |reason: &'static str| QErr::InvalidNodeLatencySpec {
            raw: raw.to_string(),
            reason,
        };
        if t.is_empty() {
            return Err(err("属性值不能为空"));
        }
        let mut it = t.split('/');
        let (a, b) = match (it.next(), it.next(), it.next()) {
            (Some(a), Some(b), None) => (a, b),
            (Some(_), None, _) => return Err(err("缺少斜杠分隔的采样率分母")),
            _ => return Err(err("包含多余的斜杠分隔符")),
        };
        let frames = a
            .trim()
            .parse::<u32>()
            .map_err(|_| err("分子帧数不是合法无符号整数"))?;
        let rate = b
            .trim()
            .parse::<u32>()
            .map_err(|_| err("分母采样率不是合法无符号整数"))?;
        Self::new(frames, rate)
    }

    pub fn validate(&self) -> Res<()> {
        if self.frames == 0 {
            return Err(QErr::InvalidQuantumValue {
                frames: 0,
                reason: "节点延迟帧数必须大于零",
            });
        }
        validate_sample_rate_range(self.sample_rate_hz)
    }

    pub fn format_property(&self) -> String {
        format!("{}/{}", self.frames, self.sample_rate_hz)
    }

    pub fn scaled_frames_for_rate(&self, target_rate_hz: u32) -> Res<u32> {
        self.validate()?;
        validate_sample_rate_range(target_rate_hz)?;
        if target_rate_hz == self.sample_rate_hz {
            return Ok(self.frames);
        }
        let scaled = (u64::from(self.frames) * u64::from(target_rate_hz))
            .div_ceil(u64::from(self.sample_rate_hz));
        if scaled > u64::from(u32::MAX) {
            return Err(QErr::InvalidQuantumValue {
                frames: u32::MAX,
                reason: "换算后的量子帧数发生溢出",
            });
        }
        Ok((scaled as u32).max(1))
    }

    pub fn duration_micros(&self) -> u64 {
        frames_to_micros(self.frames, self.sample_rate_hz)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PipeWireClockConfig {
    pub default_rate_hz: u32,
    pub allowed_rates_hz: BTreeSet<u32>,
    pub default_quantum_frames: u32,
    pub min_quantum_frames: u32,
    pub max_quantum_frames: u32,
    pub quantum_limit_frames: u32,
    pub quantum_floor_frames: u32,
    pub power_of_two_quantum: bool,
    pub force_rate_hz: Option<u32>,
    pub force_quantum_frames: Option<u32>,
    pub clock_switch_policy: ClockSwitchPolicy,
}

impl Default for PipeWireClockConfig {
    fn default() -> Self {
        Self {
            default_rate_hz: 48_000,
            allowed_rates_hz: BTreeSet::from(DEFAULT_RATES),
            default_quantum_frames: 1_024,
            min_quantum_frames: 32,
            max_quantum_frames: 8_192,
            quantum_limit_frames: 8_192,
            quantum_floor_frames: 16,
            power_of_two_quantum: true,
            force_rate_hz: None,
            force_quantum_frames: None,
            clock_switch_policy: ClockSwitchPolicy::AllowWithMuteFade,
        }
    }
}

impl PipeWireClockConfig {
    pub fn validate(&self) -> Res<()> {
        validate_sample_rate_range(self.default_rate_hz)?;
        if self.allowed_rates_hz.is_empty() {
            return Err(QErr::EmptyAllowedRates);
        }
        for &r in &self.allowed_rates_hz {
            validate_sample_rate_range(r)?;
        }
        let check_allowed = |r: u32| -> Res<()> {
            if self.allowed_rates_hz.contains(&r) {
                Ok(())
            } else {
                Err(QErr::SampleRateNotAllowed {
                    requested_hz: r,
                    allowed_rates: self.allowed_rates_hz.iter().copied().collect(),
                })
            }
        };
        check_allowed(self.default_rate_hz)?;
        let (fl, mn, mx, lm) = (
            self.quantum_floor_frames,
            self.min_quantum_frames,
            self.max_quantum_frames,
            self.quantum_limit_frames,
        );
        if fl == 0 || mn == 0 || mx == 0 || lm == 0 || fl > mn || mn > mx || mx > lm {
            return Err(QErr::InvalidQuantumBounds {
                floor_frames: fl,
                min_frames: mn,
                max_frames: mx,
                limit_frames: lm,
            });
        }
        if !(mn..=mx).contains(&self.default_quantum_frames) {
            return Err(QErr::InvalidQuantumValue {
                frames: self.default_quantum_frames,
                reason: "默认量子不在最小与最大量子区间内",
            });
        }
        if let Some(fr) = self.force_rate_hz {
            validate_sample_rate_range(fr)?;
            check_allowed(fr)?;
        }
        if let Some(fq) = self.force_quantum_frames
            && (fq == 0 || fq < fl || fq > lm)
        {
            return Err(QErr::InvalidQuantumValue {
                frames: fq,
                reason: "强制量子超出硬下限与全局上限范围",
            });
        }
        Ok(())
    }

    pub fn clamp_quantum(
        &self,
        raw_frames: u32,
        enforce_pot: bool,
    ) -> Res<(u32, QuantumClampReason)> {
        self.validate()?;
        if raw_frames == 0 {
            return Err(QErr::InvalidQuantumValue {
                frames: 0,
                reason: "待钳位的量子帧数必须大于零",
            });
        }
        let (mut cur, mut reason) = (raw_frames, QuantumClampReason::None);
        if cur < self.quantum_floor_frames {
            (cur, reason) = (
                self.quantum_floor_frames,
                QuantumClampReason::ClampedToFloor,
            );
        }
        if cur < self.min_quantum_frames {
            (cur, reason) = (self.min_quantum_frames, QuantumClampReason::ClampedToMin);
        }
        if cur > self.quantum_limit_frames {
            (cur, reason) = (
                self.quantum_limit_frames,
                QuantumClampReason::ClampedToLimit,
            );
        }
        if cur > self.max_quantum_frames {
            (cur, reason) = (self.max_quantum_frames, QuantumClampReason::ClampedToMax);
        }
        if (self.power_of_two_quantum || enforce_pot) && !cur.is_power_of_two() {
            let aligned = next_power_of_two_clamped(cur, self.max_quantum_frames);
            if aligned != cur {
                (cur, reason) = (aligned, QuantumClampReason::RoundedToPowerOfTwo);
            }
        }
        Ok((cur, reason))
    }

    pub fn resolve_rate(&self, requested: Option<u32>) -> Res<(u32, RateResolutionReason)> {
        self.validate()?;
        if let Some(forced) = self.force_rate_hz {
            return Ok((forced, RateResolutionReason::OverriddenByForceRate));
        }
        let Some(target) = requested else {
            return Ok((self.default_rate_hz, RateResolutionReason::DefaultRate));
        };
        validate_sample_rate_range(target)?;
        if self.allowed_rates_hz.contains(&target) {
            return Ok((target, RateResolutionReason::ClientRequested));
        }
        let (mut best_r, mut best_d) = (self.default_rate_hz, u32::MAX);
        for &c in &self.allowed_rates_hz {
            let d = c.abs_diff(target);
            if d < best_d || (d == best_d && c > best_r) {
                (best_d, best_r) = (d, c);
            }
        }
        Ok((best_r, RateResolutionReason::NearestAllowed))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlsaHwParamsSpec {
    pub device_name: String,
    pub period_frames: u32,
    pub period_count: u32,
    pub buffer_frames: u32,
    pub headroom_frames: u32,
    pub min_period_frames: u32,
    pub max_period_frames: u32,
    pub min_buffer_frames: u32,
    pub max_buffer_frames: u32,
    pub batch_mode: bool,
    pub disable_mmap: bool,
}

impl Default for AlsaHwParamsSpec {
    fn default() -> Self {
        Self {
            device_name: String::from("hw:0,0"),
            period_frames: 256,
            period_count: 3,
            buffer_frames: 768,
            headroom_frames: 64,
            min_period_frames: 32,
            max_period_frames: 4_096,
            min_buffer_frames: 64,
            max_buffer_frames: 32_768,
            batch_mode: false,
            disable_mmap: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlsaAlignmentReport {
    pub quantum_divisible_by_period: bool,
    pub period_divisible_by_quantum: bool,
    pub effective_hardware_latency_frames: u32,
    pub irq_wakeups_per_second: u32,
    pub warnings: Vec<String>,
}

impl AlsaHwParamsSpec {
    pub fn validate(&self) -> Res<()> {
        non_empty(&self.device_name, "device_name")?;
        let (pmin, pmax) = (self.min_period_frames, self.max_period_frames);
        let (bmin, bmax) = (self.min_buffer_frames, self.max_buffer_frames);
        check_range("min_period_frames", pmin, 1, pmax)?;
        check_range("min_buffer_frames", bmin, 1, bmax)?;
        check_range("period_count", self.period_count, 2, 16)?;
        check_range("period_frames", self.period_frames, pmin, pmax)?;
        check_range("buffer_frames", self.buffer_frames, bmin, bmax)?;
        if self.buffer_frames % self.period_frames != 0
            || self.buffer_frames / self.period_frames != self.period_count
        {
            return Err(QErr::AlsaPeriodDivisibilityViolation {
                buffer_frames: self.buffer_frames,
                period_frames: self.period_frames,
                period_count: self.period_count,
            });
        }
        check_range(
            "headroom_frames",
            self.headroom_frames,
            0,
            self.buffer_frames.saturating_sub(1),
        )
    }

    pub fn evaluate_alignment(&self, quantum: u32, rate_hz: u32) -> Res<AlsaAlignmentReport> {
        self.validate()?;
        validate_sample_rate_range(rate_hz)?;
        if quantum == 0 {
            return Err(QErr::InvalidQuantumValue {
                frames: 0,
                reason: "用于 ALSA 对齐评估的量子帧数必须大于零",
            });
        }
        let q_div_p = quantum % self.period_frames == 0;
        let p_div_q = self.period_frames % quantum == 0;
        let mut warnings = Vec::new();
        if !q_div_p && !p_div_q {
            warnings.push(format!(
                "当前量子 {quantum} 帧与 ALSA 周期 {} 帧不成整除关系，可能引入唤醒抖动",
                self.period_frames
            ));
        }
        if self.batch_mode {
            warnings.push(String::from(
                "ALSA 设备处于批量传输模式，将额外叠加一个硬件周期延迟",
            ));
        }
        if self.disable_mmap {
            warnings.push(String::from(
                "ALSA 内存映射已禁用，读写路径退化为内核拷贝模式",
            ));
        }
        if quantum.saturating_add(self.headroom_frames) > self.buffer_frames {
            warnings.push(format!(
                "量子 {quantum} 帧叠加余量 {} 帧超过硬件总缓冲 {} 帧，存在欠载风险",
                self.headroom_frames, self.buffer_frames
            ));
        }
        let extra = if self.batch_mode {
            self.period_frames
        } else {
            0
        };
        let hw = self
            .period_frames
            .saturating_add(self.headroom_frames)
            .saturating_add(extra);
        Ok(AlsaAlignmentReport {
            quantum_divisible_by_period: q_div_p,
            period_divisible_by_quantum: p_div_q,
            effective_hardware_latency_frames: hw,
            irq_wakeups_per_second: rate_hz.div_ceil(self.period_frames),
            warnings,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphNodeSpec {
    pub node_id: String,
    pub display_name: String,
    pub backend: AudioBackendKind,
    pub active: bool,
    pub is_driver: bool,
    pub priority_driver: u32,
    pub latency_request: Option<NodeLatencyRequest>,
    pub preferred_rate_hz: Option<u32>,
    pub internal_latency_frames: u32,
    pub requires_power_of_two: bool,
    pub lock_quantum: bool,
}

impl GraphNodeSpec {
    pub fn validate(&self) -> Res<()> {
        non_empty(&self.node_id, "node_id")?;
        non_empty(&self.display_name, "display_name")?;
        if let Some(req) = self.latency_request {
            req.validate()?;
        }
        if let Some(rate) = self.preferred_rate_hz {
            validate_sample_rate_range(rate)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeNegotiatedLatency {
    pub resampler_active: bool,
    pub resampler_delay_frames: u32,
    pub total_node_latency_frames: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuantumNegotiationOutcome {
    pub active_driver_node_id: Option<String>,
    pub active_clock_source: ClockSourceKind,
    pub negotiated_rate_hz: u32,
    pub rate_reason: RateResolutionReason,
    pub raw_requested_quantum_frames: u32,
    pub negotiated_quantum_frames: u32,
    pub clamp_reason: QuantumClampReason,
    pub alsa_alignment: AlsaAlignmentReport,
    pub node_latencies: BTreeMap<String, NodeNegotiatedLatency>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JackLatencyRange {
    pub min_frames: u32,
    pub max_frames: u32,
}

impl JackLatencyRange {
    pub fn new(a: u32, b: u32) -> Self {
        Self {
            min_frames: a.min(b),
            max_frames: a.max(b),
        }
    }

    pub fn add_offset(&self, offset: u32) -> Self {
        Self {
            min_frames: self.min_frames.saturating_add(offset),
            max_frames: self.max_frames.saturating_add(offset),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JackPortSpec {
    pub port_id: String,
    pub owner_node_id: String,
    pub direction: JackPortDirection,
    pub physical_terminal: bool,
    pub extra_dsp_latency_frames: u32,
}

impl JackPortSpec {
    pub fn validate(&self) -> Res<()> {
        non_empty(&self.port_id, "port_id")?;
        non_empty(&self.owner_node_id, "owner_node_id")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JackPortLatencyEntry {
    pub direction: JackPortDirection,
    pub range_frames: JackLatencyRange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JackLatencyReport {
    pub sample_rate_hz: u32,
    pub jack_buffer_frames: u32,
    pub port_entries: BTreeMap<String, JackPortLatencyEntry>,
    pub roundtrip_min_frames: u32,
    pub roundtrip_max_frames: u32,
    pub roundtrip_max_us: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClockSourceDescriptor {
    pub kind: ClockSourceKind,
    pub available: bool,
    pub seamless_capable: bool,
    pub estimated_drift_ppm: u32,
    pub switch_relock_us: u64,
    pub supported_rates_hz: BTreeSet<u32>,
}

impl ClockSourceDescriptor {
    fn preset(kind: ClockSourceKind, drift_ppm: u32, relock_us: u64) -> Self {
        Self {
            kind,
            available: true,
            seamless_capable: true,
            estimated_drift_ppm: drift_ppm,
            switch_relock_us: relock_us,
            supported_rates_hz: BTreeSet::from(DEFAULT_RATES),
        }
    }

    pub fn supports_rate(&self, rate_hz: u32) -> bool {
        self.supported_rates_hz.is_empty() || self.supported_rates_hz.contains(&rate_hz)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClockSwitchTransition {
    pub from: ClockSourceKind,
    pub to: ClockSourceKind,
    pub mute_fade_frames: u32,
    pub grace_window_us: u64,
    pub drift_delta_ppm: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClockDomainController {
    active_source: ClockSourceKind,
    descriptors: BTreeMap<ClockSourceKind, ClockSourceDescriptor>,
    seamless_max_drift_ppm: u32,
    mute_fade_ms: u32,
}

impl Default for ClockDomainController {
    fn default() -> Self {
        let (m, h) = (
            ClockSourceKind::InternalMonotonic,
            ClockSourceKind::AlsaHardwareIrq,
        );
        let descriptors = BTreeMap::from([
            (m, ClockSourceDescriptor::preset(m, 25, 2_000)),
            (h, ClockSourceDescriptor::preset(h, 15, 5_000)),
        ]);
        Self {
            active_source: h,
            descriptors,
            seamless_max_drift_ppm: 100,
            mute_fade_ms: 10,
        }
    }
}

impl ClockDomainController {
    pub fn active_source(&self) -> ClockSourceKind {
        self.active_source
    }

    pub fn register_source(&mut self, desc: ClockSourceDescriptor) {
        self.descriptors.insert(desc.kind, desc);
    }

    pub fn descriptor(&self, kind: ClockSourceKind) -> Option<&ClockSourceDescriptor> {
        self.descriptors.get(&kind)
    }

    pub fn switch_source(
        &mut self,
        target: ClockSourceKind,
        rate_hz: u32,
        policy: ClockSwitchPolicy,
    ) -> Res<ClockSwitchTransition> {
        validate_sample_rate_range(rate_hz)?;
        let from = self.active_source;
        let reject = |reason: String| QErr::ClockSwitchRejected {
            from,
            to: target,
            reason,
        };
        if from == target {
            return Ok(ClockSwitchTransition {
                from,
                to: target,
                mute_fade_frames: 0,
                grace_window_us: 0,
                drift_delta_ppm: 0,
            });
        }
        let Some(desc) = self.descriptors.get(&target).cloned() else {
            return Err(QErr::ClockSourceUnavailable {
                source: target,
                reason: "目标时钟源未注册",
            });
        };
        if !desc.available {
            return Err(QErr::ClockSourceUnavailable {
                source: target,
                reason: "目标时钟源处于离线或失锁状态",
            });
        }
        if !desc.supports_rate(rate_hz) {
            return Err(reject(format!("目标时钟源不支持采样率 {rate_hz} Hz")));
        }
        let cur_ppm = self
            .descriptors
            .get(&from)
            .map_or(0, |d| d.estimated_drift_ppm);
        let drift = desc.estimated_drift_ppm.abs_diff(cur_ppm);
        let (fade, grace) = match policy {
            ClockSwitchPolicy::StrictLocked => {
                return Err(reject(String::from("严格锁定策略禁止切换时钟源")));
            }
            ClockSwitchPolicy::AllowSeamlessOnly => {
                if !desc.seamless_capable {
                    return Err(reject(String::from("目标时钟源不支持无缝相位跟踪切换")));
                }
                if drift > self.seamless_max_drift_ppm {
                    return Err(reject(format!(
                        "频偏差值 {drift} ppm 超过阈值 {} ppm",
                        self.seamless_max_drift_ppm
                    )));
                }
                (0, desc.switch_relock_us.max(50_000))
            }
            ClockSwitchPolicy::AllowWithMuteFade => {
                let f = ((u64::from(rate_hz) * u64::from(self.mute_fade_ms)) / 1_000) as u32;
                (f.max(1), desc.switch_relock_us.max(CLOCK_GRACE_US))
            }
            ClockSwitchPolicy::ForceImmediate => (0, desc.switch_relock_us.max(CLOCK_GRACE_US)),
        };
        self.active_source = target;
        Ok(ClockSwitchTransition {
            from,
            to: target,
            mute_fade_frames: fade,
            grace_window_us: grace,
            drift_delta_ppm: drift,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TopologyRewireEvent {
    pub topology_revision: u64,
    pub timestamp_us: u64,
    pub reason: TopologyRewireReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XRunRecord {
    pub timestamp_us: u64,
    pub category: XRunCategory,
    pub within_grace_window: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XRunStatisticsSnapshot {
    pub total_xruns: u64,
    pub transient_xruns: u64,
    pub steady_state_xruns: u64,
    pub consecutive_steady_xruns: u32,
    pub counts_by_category: BTreeMap<XRunCategory, u64>,
    pub counts_by_node: BTreeMap<String, u64>,
    pub health_grade: NegotiationHealthGrade,
    pub recommended_quantum_frames: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct XRunTracker {
    topology_revision: u64,
    grace_until_us: u64,
    last_grace_kind: Option<XRunCategory>,
    total_xruns: u64,
    transient_xruns: u64,
    steady_xruns: u64,
    consecutive_steady: u32,
    rewire_events: Vec<TopologyRewireEvent>,
    history: Vec<XRunRecord>,
    by_category: BTreeMap<XRunCategory, u64>,
    by_node: BTreeMap<String, u64>,
}

impl XRunTracker {
    pub fn new() -> Self {
        Self {
            topology_revision: 1,
            ..Self::default()
        }
    }

    pub fn rewire_events(&self) -> &[TopologyRewireEvent] {
        &self.rewire_events
    }

    pub fn record_rewire(
        &mut self,
        ts_us: u64,
        reason: TopologyRewireReason,
        custom_grace_us: Option<u64>,
    ) -> TopologyRewireEvent {
        let is_clk = reason == TopologyRewireReason::ClockSourceChanged;
        let grace = custom_grace_us.map_or(
            if is_clk {
                CLOCK_GRACE_US
            } else {
                REWIRE_GRACE_US
            },
            |v| v,
        );
        self.topology_revision = self.topology_revision.saturating_add(1);
        let until = ts_us.saturating_add(grace);
        if until >= self.grace_until_us {
            self.grace_until_us = until;
            self.last_grace_kind = Some(if is_clk {
                XRunCategory::ClockSwitchJitter
            } else {
                XRunCategory::GraphRewireTransient
            });
        }
        let ev = TopologyRewireEvent {
            topology_revision: self.topology_revision,
            timestamp_us: ts_us,
            reason,
        };
        self.rewire_events.push(ev.clone());
        ev
    }

    pub fn record_clean_cycle(&mut self) {
        self.consecutive_steady = 0;
    }

    pub fn record_xrun(
        &mut self,
        ts_us: u64,
        node_id: &str,
        requested: XRunCategory,
    ) -> Res<XRunRecord> {
        non_empty(node_id, "node_id")?;
        let in_grace = ts_us <= self.grace_until_us;
        let category = if in_grace && !requested.is_transient() {
            self.last_grace_kind
                .map_or(XRunCategory::GraphRewireTransient, |k| k)
        } else {
            requested
        };
        self.total_xruns = self.total_xruns.saturating_add(1);
        if in_grace || category.is_transient() {
            self.transient_xruns = self.transient_xruns.saturating_add(1);
        } else {
            self.steady_xruns = self.steady_xruns.saturating_add(1);
            self.consecutive_steady = self.consecutive_steady.saturating_add(1);
        }
        *self.by_category.entry(category).or_insert(0) += 1;
        *self.by_node.entry(node_id.to_string()).or_insert(0) += 1;
        let rec = XRunRecord {
            timestamp_us: ts_us,
            category,
            within_grace_window: in_grace,
        };
        if self.history.len() >= MAX_XRUN_HISTORY {
            self.history.remove(0);
        }
        self.history.push(rec.clone());
        Ok(rec)
    }

    pub fn snapshot(
        &self,
        now_us: u64,
        window_us: u64,
        cur_q: u32,
        max_q: u32,
    ) -> XRunStatisticsSnapshot {
        let start = now_us.saturating_sub(window_us);
        let recent = self
            .history
            .iter()
            .filter(|r| {
                r.timestamp_us >= start
                    && r.timestamp_us <= now_us
                    && !r.within_grace_window
                    && !r.category.is_transient()
            })
            .count() as u32;
        let grade = if self.consecutive_steady >= 3 || recent >= 6 {
            NegotiationHealthGrade::Critical
        } else if recent >= 2 || self.consecutive_steady > 0 {
            NegotiationHealthGrade::Degraded
        } else {
            NegotiationHealthGrade::Optimal
        };
        let rec_q = (grade == NegotiationHealthGrade::Critical && cur_q < max_q)
            .then(|| cur_q.saturating_mul(2).min(max_q))
            .filter(|&d| d > cur_q);
        XRunStatisticsSnapshot {
            total_xruns: self.total_xruns,
            transient_xruns: self.transient_xruns,
            steady_state_xruns: self.steady_xruns,
            consecutive_steady_xruns: self.consecutive_steady,
            counts_by_category: self.by_category.clone(),
            counts_by_node: self.by_node.clone(),
            health_grade: grade,
            recommended_quantum_frames: rec_q,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticSummary {
    pub negotiated_rate_hz: u32,
    pub negotiated_quantum_frames: u32,
    pub roundtrip_max_frames: u32,
    pub health_grade: NegotiationHealthGrade,
    pub recommended_quantum_frames: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PipeWireAlsaNegotiator {
    clock_config: PipeWireClockConfig,
    alsa_spec: AlsaHwParamsSpec,
    clock_controller: ClockDomainController,
    nodes: BTreeMap<String, GraphNodeSpec>,
    jack_ports: BTreeMap<String, JackPortSpec>,
    xrun_tracker: XRunTracker,
}

impl PipeWireAlsaNegotiator {
    pub fn new(clock_config: PipeWireClockConfig, alsa_spec: AlsaHwParamsSpec) -> Res<Self> {
        clock_config.validate()?;
        alsa_spec.validate()?;
        Ok(Self {
            clock_config,
            alsa_spec,
            clock_controller: ClockDomainController::default(),
            nodes: BTreeMap::new(),
            jack_ports: BTreeMap::new(),
            xrun_tracker: XRunTracker::new(),
        })
    }

    pub fn clock_controller(&self) -> &ClockDomainController {
        &self.clock_controller
    }

    pub fn clock_controller_mut(&mut self) -> &mut ClockDomainController {
        &mut self.clock_controller
    }

    pub fn xrun_tracker(&self) -> &XRunTracker {
        &self.xrun_tracker
    }

    pub fn update_clock_config(&mut self, cfg: PipeWireClockConfig) -> Res<()> {
        cfg.validate()?;
        self.clock_config = cfg;
        Ok(())
    }

    pub fn set_force_quantum(&mut self, force_q: Option<u32>) -> Res<()> {
        let mut next = self.clock_config.clone();
        next.force_quantum_frames = force_q;
        next.validate()?;
        self.clock_config = next;
        Ok(())
    }

    pub fn register_node(&mut self, node: GraphNodeSpec, ts_us: u64) -> Res<()> {
        node.validate()?;
        if self.nodes.contains_key(&node.node_id) {
            return Err(QErr::DuplicateResource("音频图节点", node.node_id));
        }
        self.nodes.insert(node.node_id.clone(), node);
        self.xrun_tracker
            .record_rewire(ts_us, TopologyRewireReason::NodeAdded, None);
        Ok(())
    }

    pub fn remove_node(&mut self, node_id: &str, ts_us: u64) -> Res<GraphNodeSpec> {
        let Some(removed) = self.nodes.remove(node_id) else {
            return Err(QErr::ResourceNotFound("音频图节点", node_id.to_string()));
        };
        self.jack_ports.retain(|_, p| p.owner_node_id != node_id);
        self.xrun_tracker
            .record_rewire(ts_us, TopologyRewireReason::NodeRemoved, None);
        Ok(removed)
    }

    pub fn set_node_active(&mut self, node_id: &str, active: bool, ts_us: u64) -> Res<()> {
        let Some(node) = self.nodes.get_mut(node_id) else {
            return Err(QErr::ResourceNotFound("音频图节点", node_id.to_string()));
        };
        if node.active != active {
            node.active = active;
            let r = if active {
                TopologyRewireReason::NodeActivated
            } else {
                TopologyRewireReason::NodeSuspended
            };
            self.xrun_tracker.record_rewire(ts_us, r, None);
        }
        Ok(())
    }

    pub fn register_jack_port(&mut self, port: JackPortSpec) -> Res<()> {
        port.validate()?;
        if !self.nodes.contains_key(&port.owner_node_id) {
            return Err(QErr::ResourceNotFound("音频图节点", port.owner_node_id));
        }
        if self.jack_ports.contains_key(&port.port_id) {
            return Err(QErr::DuplicateResource("JACK 兼容端口", port.port_id));
        }
        self.jack_ports.insert(port.port_id.clone(), port);
        Ok(())
    }

    pub fn switch_clock_source(
        &mut self,
        target: ClockSourceKind,
        ts_us: u64,
    ) -> Res<ClockSwitchTransition> {
        let out = self.negotiate()?;
        let tr = self.clock_controller.switch_source(
            target,
            out.negotiated_rate_hz,
            self.clock_config.clock_switch_policy,
        )?;
        if tr.from != tr.to {
            self.xrun_tracker.record_rewire(
                ts_us,
                TopologyRewireReason::ClockSourceChanged,
                Some(tr.grace_window_us),
            );
        }
        Ok(tr)
    }

    pub fn record_xrun(
        &mut self,
        ts_us: u64,
        node_id: &str,
        category: XRunCategory,
        _overrun_us: u64,
    ) -> Res<XRunRecord> {
        if !self.nodes.contains_key(node_id) {
            return Err(QErr::ResourceNotFound("音频图节点", node_id.to_string()));
        }
        self.xrun_tracker.record_xrun(ts_us, node_id, category)
    }

    pub fn record_clean_cycle(&mut self) {
        self.xrun_tracker.record_clean_cycle();
    }

    pub fn elect_driver_node(&self) -> Option<&GraphNodeSpec> {
        self.nodes
            .values()
            .filter(|n| n.active && n.is_driver)
            .fold(None, |best, n| match best {
                None => Some(n),
                Some(c)
                    if n.priority_driver > c.priority_driver
                        || (n.priority_driver == c.priority_driver && n.node_id < c.node_id) =>
                {
                    Some(n)
                }
                Some(c) => Some(c),
            })
    }

    pub fn negotiate(&self) -> Res<QuantumNegotiationOutcome> {
        let driver = self.elect_driver_node();
        let mut warnings = Vec::new();
        let (rate_hz, rate_reason) = self.resolve_graph_rate(driver)?;
        let (mut min_req, mut any_pot, mut locked) = (None::<u32>, false, Vec::new());
        for n in self.nodes.values().filter(|n| n.active) {
            any_pot |= n.requires_power_of_two;
            if let Some(req) = n.latency_request {
                let s = req.scaled_frames_for_rate(rate_hz)?;
                min_req = Some(min_req.map_or(s, |c| c.min(s)));
                if n.lock_quantum {
                    locked.push((n.node_id.clone(), s));
                }
            }
        }
        let raw_q = min_req.map_or(self.clock_config.default_quantum_frames, |v| v);
        let (quantum, clamp_reason) = if let Some(forced) = self.clock_config.force_quantum_frames {
            for (nid, req) in &locked {
                if *req != forced {
                    warnings.push(format!(
                        "节点 {nid} 请求锁定量子 {req} 帧，已被全局强制量子 {forced} 帧覆盖"
                    ));
                }
            }
            if (self.clock_config.power_of_two_quantum || any_pot) && !forced.is_power_of_two() {
                return Err(QErr::ForceLockConflict {
                    detail: format!("强制量子 {forced} 帧不是二的整数次幂"),
                });
            }
            (forced, QuantumClampReason::OverriddenByForceQuantum)
        } else {
            if let Some((_, first)) = locked.first() {
                for (nid, val) in locked.iter().skip(1) {
                    if val != first {
                        warnings.push(format!(
                            "多节点量子锁定分歧（节点 {nid} 请求 {val} 帧），按最小量子协商"
                        ));
                    }
                }
            }
            self.clock_config.clamp_quantum(raw_q, any_pot)?
        };
        let alsa_alignment = self.alsa_spec.evaluate_alignment(quantum, rate_hz)?;
        warnings.extend(alsa_alignment.warnings.iter().cloned());
        let active_clock_source = self.clock_controller.active_source();
        if self
            .clock_controller
            .descriptor(active_clock_source)
            .is_some_and(|d| !d.supports_rate(rate_hz))
        {
            warnings.push(format!(
                "当前时钟源 {} 未声明支持 {rate_hz} Hz，建议切换",
                active_clock_source.zh_label()
            ));
        }
        let mut node_latencies = BTreeMap::new();
        for n in self.nodes.values() {
            let resampler_active = n.preferred_rate_hz.is_some_and(|p| p != rate_hz);
            let resampler_delay_frames = if resampler_active { RESAMPLER_DELAY } else { 0 };
            let total = quantum
                .saturating_add(n.internal_latency_frames)
                .saturating_add(resampler_delay_frames);
            node_latencies.insert(
                n.node_id.clone(),
                NodeNegotiatedLatency {
                    resampler_active,
                    resampler_delay_frames,
                    total_node_latency_frames: total,
                },
            );
        }
        Ok(QuantumNegotiationOutcome {
            active_driver_node_id: driver.map(|n| n.node_id.clone()),
            active_clock_source,
            negotiated_rate_hz: rate_hz,
            rate_reason,
            raw_requested_quantum_frames: raw_q,
            negotiated_quantum_frames: quantum,
            clamp_reason,
            alsa_alignment,
            node_latencies,
            warnings,
        })
    }

    pub fn compute_jack_latency_report(&self) -> Res<JackLatencyReport> {
        let out = self.negotiate()?;
        self.build_jack_report(&out)
    }

    fn build_jack_report(&self, out: &QuantumNegotiationOutcome) -> Res<JackLatencyReport> {
        let (rate_hz, q, hw) = (
            out.negotiated_rate_hz,
            out.negotiated_quantum_frames,
            out.alsa_alignment.effective_hardware_latency_frames,
        );
        let mut port_entries = BTreeMap::new();
        let (mut in_min, mut in_max, mut out_min, mut out_max) = (0u32, 0u32, 0u32, 0u32);
        for p in self.jack_ports.values() {
            let Some(owner) = self.nodes.get(&p.owner_node_id) else {
                return Err(QErr::ResourceNotFound(
                    "音频图节点",
                    p.owner_node_id.clone(),
                ));
            };
            let rs_delay = out
                .node_latencies
                .get(&owner.node_id)
                .map_or(0, |i| i.resampler_delay_frames);
            let base = match (p.direction, p.physical_terminal) {
                (JackPortDirection::Input, true) => {
                    JackLatencyRange::new(self.alsa_spec.period_frames, hw)
                }
                (JackPortDirection::Input, false) => {
                    JackLatencyRange::new(q, q.saturating_add(self.alsa_spec.headroom_frames))
                }
                (JackPortDirection::Output, true) => JackLatencyRange::new(q, q.saturating_add(hw)),
                (JackPortDirection::Output, false) => JackLatencyRange::new(q, q.saturating_mul(2)),
            };
            let range = base.add_offset(
                owner
                    .internal_latency_frames
                    .saturating_add(rs_delay)
                    .saturating_add(p.extra_dsp_latency_frames),
            );
            if p.direction == JackPortDirection::Input {
                (in_min, in_max) = (in_min.max(range.min_frames), in_max.max(range.max_frames));
            } else {
                (out_min, out_max) = (out_min.max(range.min_frames), out_max.max(range.max_frames));
            }
            port_entries.insert(
                p.port_id.clone(),
                JackPortLatencyEntry {
                    direction: p.direction,
                    range_frames: range,
                },
            );
        }
        let rt_min = if in_min == 0 && out_min == 0 {
            q.saturating_add(self.alsa_spec.period_frames)
        } else {
            in_min.saturating_add(out_min)
        };
        let rt_max = if in_max == 0 && out_max == 0 {
            q.saturating_add(hw)
        } else {
            in_max.saturating_add(out_max)
        };
        Ok(JackLatencyReport {
            sample_rate_hz: rate_hz,
            jack_buffer_frames: q,
            port_entries,
            roundtrip_min_frames: rt_min,
            roundtrip_max_frames: rt_max,
            roundtrip_max_us: frames_to_micros(rt_max, rate_hz),
        })
    }

    pub fn xrun_snapshot(&self, now_us: u64, window_us: u64) -> Res<XRunStatisticsSnapshot> {
        let out = self.negotiate()?;
        Ok(self.xrun_tracker.snapshot(
            now_us,
            window_us,
            out.negotiated_quantum_frames,
            self.clock_config.max_quantum_frames,
        ))
    }

    pub fn build_diagnostic_summary(&self, now_us: u64, window_us: u64) -> Res<DiagnosticSummary> {
        let out = self.negotiate()?;
        let jack = self.build_jack_report(&out)?;
        let xrun = self.xrun_tracker.snapshot(
            now_us,
            window_us,
            out.negotiated_quantum_frames,
            self.clock_config.max_quantum_frames,
        );
        Ok(DiagnosticSummary {
            negotiated_rate_hz: out.negotiated_rate_hz,
            negotiated_quantum_frames: out.negotiated_quantum_frames,
            roundtrip_max_frames: jack.roundtrip_max_frames,
            health_grade: xrun.health_grade,
            recommended_quantum_frames: xrun.recommended_quantum_frames,
        })
    }

    fn resolve_graph_rate(
        &self,
        driver: Option<&GraphNodeSpec>,
    ) -> Res<(u32, RateResolutionReason)> {
        if let Some(forced) = self.clock_config.force_rate_hz {
            return Ok((forced, RateResolutionReason::OverriddenByForceRate));
        }
        if let Some(drv) = driver
            && drv.backend == AudioBackendKind::AlsaDirectHw
            && let Some(rate) = drv.preferred_rate_hz
        {
            if !self.clock_config.allowed_rates_hz.contains(&rate) {
                return Err(QErr::SampleRateNotAllowed {
                    requested_hz: rate,
                    allowed_rates: self.clock_config.allowed_rates_hz.iter().copied().collect(),
                });
            }
            return Ok((rate, RateResolutionReason::DriverHardwareLocked));
        }
        let req = self
            .nodes
            .values()
            .filter(|n| n.active)
            .filter_map(|n| n.preferred_rate_hz)
            .max();
        self.clock_config.resolve_rate(req)
    }
}

fn non_empty(val: &str, field: &'static str) -> Res<()> {
    if val.trim().is_empty() {
        return Err(QErr::EmptyIdentifier(field));
    }
    Ok(())
}

fn check_range(field: &'static str, actual: u32, lo: u32, hi: u32) -> Res<()> {
    if actual < lo || actual > hi {
        return Err(QErr::AlsaHardwareRangeViolation {
            field,
            actual,
            min_allowed: lo,
            max_allowed: hi,
        });
    }
    Ok(())
}

pub fn validate_sample_rate_range(rate_hz: u32) -> Res<()> {
    if !(MIN_RATE_HZ..=MAX_RATE_HZ).contains(&rate_hz) {
        return Err(QErr::InvalidSampleRate {
            rate_hz,
            min_hz: MIN_RATE_HZ,
            max_hz: MAX_RATE_HZ,
        });
    }
    Ok(())
}

pub fn frames_to_micros(frames: u32, sample_rate_hz: u32) -> u64 {
    if sample_rate_hz == 0 {
        return 0;
    }
    (u64::from(frames) * MICROS_PER_SEC) / u64::from(sample_rate_hz)
}

pub fn next_power_of_two_clamped(value: u32, max_bound: u32) -> u32 {
    if value <= 1 {
        return 1.min(max_bound);
    }
    if value.is_power_of_two() {
        return value.min(max_bound);
    }
    match value.checked_next_power_of_two() {
        Some(next_pot) if next_pot <= max_bound => next_pot,
        _ => highest_power_of_two_le(max_bound),
    }
}

pub fn highest_power_of_two_le(bound: u32) -> u32 {
    if bound == 0 {
        return 0;
    }
    1u32 << (31 - bound.leading_zeros())
}
