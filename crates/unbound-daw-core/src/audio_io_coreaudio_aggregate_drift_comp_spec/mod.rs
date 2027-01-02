#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BUFFER_SIZE_FRAMES: u32 = 16;
const MAX_BUFFER_SIZE_FRAMES: u32 = 16_384;
const DEFAULT_MAX_TOTAL_CHANNELS: u16 = 256;
const PPM_TO_RATIO: f64 = 1.0e-6;
const RATIO_TO_PPM: f64 = 1.0e6;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SubDeviceUid(pub String);

impl SubDeviceUid {
    pub fn new(uid: impl Into<String>) -> Self {
        Self(uid.into())
    }
}

impl fmt::Display for SubDeviceUid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClockDomainId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubDeviceTransport {
    BuiltIn,
    Usb,
    Thunderbolt,
    Pci,
}

impl SubDeviceTransport {
    pub fn clock_stability_rank(self) -> u8 {
        match self {
            Self::Pci => 6,
            Self::Thunderbolt => 5,
            Self::BuiltIn => 3,
            Self::Usb => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubDeviceState {
    Online,
    DegradedMuted,
    Disconnected,
}

impl SubDeviceState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Online => "在线正常",
            Self::DegradedMuted => "降级静音",
            Self::Disconnected => "已热插拔掉线",
        }
    }

    pub fn is_active_audio(self) -> bool {
        matches!(self, Self::Online)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StreamDirection {
    Input,
    Output,
}

impl StreamDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubDeviceSpec {
    pub uid: SubDeviceUid,
    pub display_name: String,
    pub transport: SubDeviceTransport,
    pub clock_domain: ClockDomainId,
    pub input_channels: u16,
    pub output_channels: u16,
    pub input_latency_frames: u32,
    pub output_latency_frames: u32,
    pub input_safety_offset_frames: u32,
    pub output_safety_offset_frames: u32,
    pub nominal_sample_rate_hz: u32,
    pub drift_compensation_enabled: bool,
    pub priority_order: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftPiConfig {
    pub kp_ppm_per_frame: f64,
    pub ki_ppm_per_frame_sec: f64,
    pub max_integral_ppm: f64,
    pub max_ratio_deviation_ppm: f64,
    pub deadband_frames: f64,
    pub warning_drift_ppm: f64,
    pub critical_drift_ppm: f64,
    pub smoothing_alpha: f64,
    pub resampler_lookahead_frames: u32,
    pub target_ring_buffer_frames: f64,
}

impl Default for DriftPiConfig {
    fn default() -> Self {
        Self {
            kp_ppm_per_frame: 2.5,
            ki_ppm_per_frame_sec: 0.8,
            max_integral_ppm: 500.0,
            max_ratio_deviation_ppm: 1_000.0,
            deadband_frames: 0.05,
            warning_drift_ppm: 150.0,
            critical_drift_ppm: 450.0,
            smoothing_alpha: 0.25,
            resampler_lookahead_frames: 32,
            target_ring_buffer_frames: 64.0,
        }
    }
}

impl DriftPiConfig {
    pub fn validate(&self) -> Result<(), AggregateSpecError> {
        let nonneg = |v: f64| v.is_finite() && v >= 0.0;
        let pos = |v: f64| v.is_finite() && v > 0.0;
        let bad = if !nonneg(self.kp_ppm_per_frame) || !nonneg(self.ki_ppm_per_frame_sec) {
            Some("比例与积分增益必须为非负有限数值")
        } else if !pos(self.max_integral_ppm) || !pos(self.target_ring_buffer_frames) {
            Some("积分上限与目标缓冲水位必须为正有限数值")
        } else if !pos(self.max_ratio_deviation_ppm) || self.max_ratio_deviation_ppm > 50_000.0 {
            Some("重采样比率偏移上限必须位于 (0, 50000] ppm")
        } else if !nonneg(self.deadband_frames) {
            Some("抖动死区帧数必须为非负有限数值")
        } else if !pos(self.warning_drift_ppm)
            || !self.critical_drift_ppm.is_finite()
            || self.critical_drift_ppm <= self.warning_drift_ppm
        {
            Some("告警阈值须满足 0 < 警告阈值 < 严重阈值")
        } else if !pos(self.smoothing_alpha) || self.smoothing_alpha > 1.0 {
            Some("指数平滑系数必须位于 (0.0, 1.0]")
        } else {
            None
        };
        match bad {
            Some(msg) => Err(AggregateSpecError::InvalidDriftPiParameter(msg.to_string())),
            None => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotplugProtectionPolicy {
    pub allow_master_clock_failover: bool,
    pub max_consecutive_xruns_before_mute: u32,
}

impl Default for HotplugProtectionPolicy {
    fn default() -> Self {
        Self {
            allow_master_clock_failover: true,
            max_consecutive_xruns_before_mute: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AggregateDeviceConfig {
    pub aggregate_uid: String,
    pub aggregate_name: String,
    pub target_sample_rate_hz: u32,
    pub buffer_size_frames: u32,
    pub master_clock_uid: SubDeviceUid,
    pub auto_align_safety_offsets: bool,
    pub max_total_channels: u16,
    pub drift_controller: DriftPiConfig,
    pub hotplug_policy: HotplugProtectionPolicy,
    pub sub_devices: Vec<SubDeviceSpec>,
}

impl AggregateDeviceConfig {
    pub fn default_max_channels() -> u16 {
        DEFAULT_MAX_TOTAL_CHANNELS
    }

    pub fn validate(&self) -> Result<(), AggregateSpecError> {
        if self.aggregate_uid.trim().is_empty() {
            return Err(AggregateSpecError::EmptyIdentifier("聚合设备标识"));
        }
        if self.aggregate_name.trim().is_empty() {
            return Err(AggregateSpecError::EmptyIdentifier("聚合设备名称"));
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.target_sample_rate_hz) {
            return Err(AggregateSpecError::InvalidSampleRate(
                self.target_sample_rate_hz,
            ));
        }
        if !(MIN_BUFFER_SIZE_FRAMES..=MAX_BUFFER_SIZE_FRAMES).contains(&self.buffer_size_frames)
            || !self.buffer_size_frames.is_power_of_two()
        {
            return Err(AggregateSpecError::InvalidBufferSize(
                self.buffer_size_frames,
            ));
        }
        if self.sub_devices.is_empty() {
            return Err(AggregateSpecError::NoSubDevices);
        }
        self.drift_controller.validate()?;

        let mut seen = BTreeSet::new();
        let (mut total_in, mut total_out, mut master_found) = (0u32, 0u32, false);
        for sub in &self.sub_devices {
            if sub.uid.0.trim().is_empty() {
                return Err(AggregateSpecError::EmptyIdentifier("物理子设备标识"));
            }
            if !seen.insert(sub.uid.clone()) {
                return Err(AggregateSpecError::DuplicateSubDeviceUid(sub.uid.0.clone()));
            }
            if sub.input_channels == 0 && sub.output_channels == 0 {
                return Err(AggregateSpecError::SubDeviceHasNoChannels(
                    sub.uid.0.clone(),
                ));
            }
            if sub.nominal_sample_rate_hz != self.target_sample_rate_hz {
                return Err(AggregateSpecError::SubDeviceSampleRateMismatch {
                    uid: sub.uid.0.clone(),
                    target_hz: self.target_sample_rate_hz,
                    actual_hz: sub.nominal_sample_rate_hz,
                });
            }
            master_found |= sub.uid == self.master_clock_uid;
            total_in = total_in.saturating_add(u32::from(sub.input_channels));
            total_out = total_out.saturating_add(u32::from(sub.output_channels));
        }
        if !master_found {
            return Err(AggregateSpecError::MasterClockNotFound(
                self.master_clock_uid.0.clone(),
            ));
        }
        for (direction, total) in [
            (StreamDirection::Input, total_in),
            (StreamDirection::Output, total_out),
        ] {
            if total > u32::from(self.max_total_channels) {
                return Err(AggregateSpecError::TotalChannelsExceedLimit {
                    direction,
                    total,
                    limit: self.max_total_channels,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AggregateSpecError {
    EmptyIdentifier(&'static str),
    NoSubDevices,
    DuplicateSubDeviceUid(String),
    InvalidSampleRate(u32),
    InvalidBufferSize(u32),
    MasterClockNotFound(String),
    SubDeviceSampleRateMismatch {
        uid: String,
        target_hz: u32,
        actual_hz: u32,
    },
    SubDeviceHasNoChannels(String),
    TotalChannelsExceedLimit {
        direction: StreamDirection,
        total: u32,
        limit: u16,
    },
    InvalidDriftPiParameter(String),
    UnknownSubDevice(String),
    NonFiniteTelemetry {
        uid: String,
        field: &'static str,
    },
    InvalidDeltaTime {
        uid: String,
        dt_micros: i64,
    },
}

impl fmt::Display for AggregateSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(field) => write!(f, "{}不能为空", field),
            Self::NoSubDevices => write!(f, "聚合音频设备至少需要包含一个物理子设备"),
            Self::DuplicateSubDeviceUid(u) => write!(f, "检测到重复的物理子设备标识：{}", u),
            Self::InvalidSampleRate(r) => write!(
                f,
                "目标采样率 {} 赫兹超出允许范围（{} 至 {} 赫兹）",
                r, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidBufferSize(n) => write!(
                f,
                "缓冲区帧数 {} 无效，必须为 {} 至 {} 之间的 2 的整数次幂",
                n, MIN_BUFFER_SIZE_FRAMES, MAX_BUFFER_SIZE_FRAMES
            ),
            Self::MasterClockNotFound(u) => {
                write!(f, "指定的主时钟源子设备不存在于聚合配置中：{}", u)
            }
            Self::SubDeviceSampleRateMismatch {
                uid,
                target_hz,
                actual_hz,
            } => write!(
                f,
                "子设备 {} 采样率（{} 赫兹）与聚合目标（{} 赫兹）不一致",
                uid, actual_hz, target_hz
            ),
            Self::SubDeviceHasNoChannels(u) => {
                write!(f, "子设备 {} 的输入与输出通道数均为零，无法加入聚合设备", u)
            }
            Self::TotalChannelsExceedLimit {
                direction,
                total,
                limit,
            } => write!(
                f,
                "聚合{}总通道数（{}）超出上限（{}）",
                direction.label_zh(),
                total,
                limit
            ),
            Self::InvalidDriftPiParameter(m) => write!(f, "漂移补偿比例积分控制器参数无效：{}", m),
            Self::UnknownSubDevice(u) => write!(f, "未找到对应的物理子设备：{}", u),
            Self::NonFiniteTelemetry { uid, field } => {
                write!(f, "子设备 {} 的遥测字段「{}」包含非有限数值", uid, field)
            }
            Self::InvalidDeltaTime { uid, dt_micros } => write!(
                f,
                "子设备 {} 的采样周期（{} 微秒）必须严格大于零",
                uid, dt_micros
            ),
        }
    }
}

impl Error for AggregateSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplicedChannelEntry {
    pub aggregate_channel_index: u16,
    pub sub_device_uid: SubDeviceUid,
    pub local_channel_index: u16,
    pub direction: StreamDirection,
    pub alignment_padding_frames: u32,
    pub effective_safety_offset_frames: u32,
    pub muted_by_failover: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelSplicingPlan {
    pub total_input_channels: u16,
    pub total_output_channels: u16,
    pub max_common_input_latency_frames: u32,
    pub max_common_output_latency_frames: u32,
    pub aligned_input_safety_offset_frames: u32,
    pub aligned_output_safety_offset_frames: u32,
    pub input_table: Vec<SplicedChannelEntry>,
    pub output_table: Vec<SplicedChannelEntry>,
}

impl ChannelSplicingPlan {
    pub fn build(config: &AggregateDeviceConfig) -> Result<Self, AggregateSpecError> {
        config.validate()?;
        let mut ordered: Vec<&SubDeviceSpec> = config.sub_devices.iter().collect();
        ordered.sort_by(|a, b| {
            a.priority_order
                .cmp(&b.priority_order)
                .then_with(|| a.uid.cmp(&b.uid))
        });

        let (mut max_in_lat, mut max_out_lat, mut max_in_safe, mut max_out_safe) = (0, 0, 0, 0);
        for sub in &ordered {
            if sub.input_channels > 0 {
                max_in_lat = max_in_lat.max(sub.input_latency_frames);
                max_in_safe = max_in_safe.max(sub.input_safety_offset_frames);
            }
            if sub.output_channels > 0 {
                max_out_lat = max_out_lat.max(sub.output_latency_frames);
                max_out_safe = max_out_safe.max(sub.output_safety_offset_frames);
            }
        }

        let (mut input_table, mut output_table) = (Vec::new(), Vec::new());
        let (mut next_in, mut next_out) = (0u16, 0u16);
        let push = |tbl: &mut Vec<SplicedChannelEntry>,
                    idx: &mut u16,
                    uid: &SubDeviceUid,
                    count: u16,
                    dir: StreamDirection,
                    pad: u32,
                    safe: u32| {
            for local_ch in 0..count {
                tbl.push(SplicedChannelEntry {
                    aggregate_channel_index: *idx,
                    sub_device_uid: uid.clone(),
                    local_channel_index: local_ch,
                    direction: dir,
                    alignment_padding_frames: pad,
                    effective_safety_offset_frames: safe,
                    muted_by_failover: false,
                });
                *idx = idx.saturating_add(1);
            }
        };

        let align = config.auto_align_safety_offsets;
        for sub in ordered {
            let (in_pad, out_pad) = (
                max_in_lat.saturating_sub(sub.input_latency_frames),
                max_out_lat.saturating_sub(sub.output_latency_frames),
            );
            let (in_safe, out_safe) = if align {
                (max_in_safe, max_out_safe)
            } else {
                (
                    sub.input_safety_offset_frames,
                    sub.output_safety_offset_frames,
                )
            };
            push(
                &mut input_table,
                &mut next_in,
                &sub.uid,
                sub.input_channels,
                StreamDirection::Input,
                in_pad,
                in_safe,
            );
            push(
                &mut output_table,
                &mut next_out,
                &sub.uid,
                sub.output_channels,
                StreamDirection::Output,
                out_pad,
                out_safe,
            );
        }

        Ok(Self {
            total_input_channels: next_in,
            total_output_channels: next_out,
            max_common_input_latency_frames: max_in_lat,
            max_common_output_latency_frames: max_out_lat,
            aligned_input_safety_offset_frames: max_in_safe,
            aligned_output_safety_offset_frames: max_out_safe,
            input_table,
            output_table,
        })
    }

    pub fn lookup_channel(&self, dir: StreamDirection, idx: u16) -> Option<&SplicedChannelEntry> {
        match dir {
            StreamDirection::Input => self.input_table.get(usize::from(idx)),
            StreamDirection::Output => self.output_table.get(usize::from(idx)),
        }
    }

    pub fn sub_device_channel_range(
        &self,
        uid: &SubDeviceUid,
        dir: StreamDirection,
    ) -> Option<(u16, u16)> {
        let table = match dir {
            StreamDirection::Input => &self.input_table,
            StreamDirection::Output => &self.output_table,
        };
        let mut iter = table.iter().filter(|e| &e.sub_device_uid == uid);
        let first = iter.next()?.aggregate_channel_index;
        Some((first, 1u16.saturating_add(iter.count() as u16)))
    }

    pub fn set_sub_device_mute(&mut self, uid: &SubDeviceUid, muted: bool) -> (u16, u16) {
        let mark = |t: &mut [SplicedChannelEntry]| -> u16 {
            let mut cnt = 0u16;
            for e in t.iter_mut().filter(|e| &e.sub_device_uid == uid) {
                e.muted_by_failover = muted;
                if muted {
                    cnt = cnt.saturating_add(1);
                }
            }
            cnt
        };
        (mark(&mut self.input_table), mark(&mut self.output_table))
    }

    pub fn count_muted_channels(&self, uid: &SubDeviceUid) -> (u16, u16) {
        let c = |t: &[SplicedChannelEntry]| {
            t.iter()
                .filter(|e| &e.sub_device_uid == uid && e.muted_by_failover)
                .count() as u16
        };
        (c(&self.input_table), c(&self.output_table))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AggregateLatencySummary {
    pub buffer_size_frames: u32,
    pub resampler_lookahead_frames: u32,
    pub total_input_path_frames: u32,
    pub total_output_path_frames: u32,
    pub total_roundtrip_frames: u32,
    pub total_roundtrip_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftTelemetrySample {
    pub ring_buffer_fill_frames: f64,
    pub measured_phase_error_frames: Option<f64>,
    pub dt_sec: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftControlStep {
    pub compensation_active: bool,
    pub filtered_error_frames: f64,
    pub proportional_ppm: f64,
    pub integral_ppm: f64,
    pub applied_drift_ppm: f64,
    pub resampling_ratio: f64,
    pub saturated: bool,
}

impl DriftControlStep {
    fn bypass(filtered: f64, integral: f64) -> Self {
        Self {
            compensation_active: false,
            filtered_error_frames: filtered,
            proportional_ppm: 0.0,
            integral_ppm: integral,
            applied_drift_ppm: 0.0,
            resampling_ratio: 1.0,
            saturated: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftPiState {
    pub sub_device_uid: SubDeviceUid,
    pub is_clock_master: bool,
    pub shares_master_clock_domain: bool,
    pub compensation_enabled: bool,
    pub integral_ppm: f64,
    pub filtered_phase_error_frames: f64,
    pub current_ratio: f64,
    pub estimated_drift_ppm: f64,
    pub peak_abs_drift_ppm: f64,
    pub step_count: u64,
    pub saturated_steps: u64,
    pub consecutive_xruns: u32,
}

impl DriftPiState {
    pub fn requires_resampling(&self) -> bool {
        !self.is_clock_master && !self.shares_master_clock_domain && self.compensation_enabled
    }

    pub fn reset_integrator(&mut self) {
        self.integral_ppm = 0.0;
        self.filtered_phase_error_frames = 0.0;
        self.current_ratio = 1.0;
        self.estimated_drift_ppm = 0.0;
    }

    pub fn step(
        &mut self,
        cfg: &DriftPiConfig,
        sample: &DriftTelemetrySample,
    ) -> Result<DriftControlStep, AggregateSpecError> {
        let phase_val = match sample.measured_phase_error_frames {
            Some(v) => v,
            None => 0.0,
        };
        for (val, field) in [
            (sample.ring_buffer_fill_frames, "环形缓冲水位帧数"),
            (phase_val, "实测相位误差帧数"),
        ] {
            if !val.is_finite() {
                return Err(AggregateSpecError::NonFiniteTelemetry {
                    uid: self.sub_device_uid.0.clone(),
                    field,
                });
            }
        }
        if !sample.dt_sec.is_finite() || sample.dt_sec <= 0.0 {
            let dt_micros = if sample.dt_sec.is_finite() {
                (sample.dt_sec * 1_000_000.0) as i64
            } else {
                0
            };
            return Err(AggregateSpecError::InvalidDeltaTime {
                uid: self.sub_device_uid.0.clone(),
                dt_micros,
            });
        }

        self.step_count = self.step_count.saturating_add(1);
        if !self.requires_resampling() {
            self.reset_integrator();
            return Ok(DriftControlStep::bypass(0.0, 0.0));
        }

        let raw = match sample.measured_phase_error_frames {
            Some(err) => err,
            None => sample.ring_buffer_fill_frames - cfg.target_ring_buffer_frames,
        };
        let filtered = if self.step_count == 1 {
            raw
        } else {
            cfg.smoothing_alpha * raw
                + (1.0 - cfg.smoothing_alpha) * self.filtered_phase_error_frames
        };
        self.filtered_phase_error_frames = filtered;

        let eff = if filtered.abs() < cfg.deadband_frames {
            0.0
        } else {
            filtered
        };
        let proportional_ppm = cfg.kp_ppm_per_frame * eff;
        self.integral_ppm = (self.integral_ppm + cfg.ki_ppm_per_frame_sec * eff * sample.dt_sec)
            .clamp(-cfg.max_integral_ppm, cfg.max_integral_ppm);

        let raw_ppm = proportional_ppm + self.integral_ppm;
        let clamped_ppm = raw_ppm.clamp(-cfg.max_ratio_deviation_ppm, cfg.max_ratio_deviation_ppm);
        let saturated = (raw_ppm - clamped_ppm).abs() > 1.0e-9;
        if saturated {
            self.saturated_steps = self.saturated_steps.saturating_add(1);
        }

        let ratio = 1.0 + clamped_ppm * PPM_TO_RATIO;
        self.current_ratio = ratio;
        self.estimated_drift_ppm = (ratio - 1.0) * RATIO_TO_PPM;
        self.peak_abs_drift_ppm = self.peak_abs_drift_ppm.max(self.estimated_drift_ppm.abs());

        Ok(DriftControlStep {
            compensation_active: true,
            filtered_error_frames: filtered,
            proportional_ppm,
            integral_ppm: self.integral_ppm,
            applied_drift_ppm: self.estimated_drift_ppm,
            resampling_ratio: ratio,
            saturated,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugEvent {
    Disconnected {
        uid: SubDeviceUid,
        timestamp_ms: u64,
    },
    Reconnected {
        uid: SubDeviceUid,
        timestamp_ms: u64,
        sample_rate_hz: u32,
    },
    ClockLockLost {
        uid: SubDeviceUid,
        timestamp_ms: u64,
    },
    XrunBurst {
        uid: SubDeviceUid,
        count: u32,
        timestamp_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotplugActionReport {
    pub affected_uid: SubDeviceUid,
    pub new_state: SubDeviceState,
    pub muted_input_channels: u16,
    pub muted_output_channels: u16,
    pub channel_indices_preserved: bool,
    pub master_clock_switched_to: Option<SubDeviceUid>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DriftHealthLevel {
    Healthy,
    Warning,
    Critical,
    DegradedOffline,
}

impl DriftHealthLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康稳定",
            Self::Warning => "轻度漂移告警",
            Self::Critical => "严重漂移风险",
            Self::DegradedOffline => "降级静音或掉线",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubDeviceHealthEntry {
    pub uid: SubDeviceUid,
    pub display_name: String,
    pub state: SubDeviceState,
    pub current_ratio: f64,
    pub estimated_drift_ppm: f64,
    pub health_level: DriftHealthLevel,
    pub diagnosis_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftHealthReport {
    pub aggregate_name: String,
    pub overall_level: DriftHealthLevel,
    pub active_master_uid: SubDeviceUid,
    pub failover_count: u32,
    pub online_sub_devices: usize,
    pub muted_input_channels: u16,
    pub muted_output_channels: u16,
    pub latency_summary: AggregateLatencySummary,
    pub sub_device_reports: Vec<SubDeviceHealthEntry>,
    pub summary_zh: String,
    pub recommendations_zh: Vec<String>,
}

impl DriftHealthReport {
    pub fn format_chinese_report(&self) -> String {
        let lat = &self.latency_summary;
        let mut out = format!(
            "聚合音频设备诊断报告：{}\n总体状态：{}；主时钟：{}；切换：{} 次\n往返延迟：{} 帧（{:.2} 毫秒，缓冲 {}，前瞻 {}）",
            self.aggregate_name,
            self.overall_level.label_zh(),
            self.active_master_uid,
            self.failover_count,
            lat.total_roundtrip_frames,
            lat.total_roundtrip_ms,
            lat.buffer_size_frames,
            lat.resampler_lookahead_frames
        );
        for e in &self.sub_device_reports {
            out.push_str(&format!(
                "\n- {}（{}）：{}，比率={:.6}，{}",
                e.display_name,
                e.uid,
                e.state.label_zh(),
                e.current_ratio,
                e.diagnosis_zh
            ));
        }
        if !self.recommendations_zh.is_empty() {
            out.push_str("\n处理建议：\n* ");
            out.push_str(&self.recommendations_zh.join("\n* "));
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelProtectionOutcome {
    PassedThrough,
    MutedZeroFilled,
    OutOfRangeMuted,
}

#[derive(Debug, Clone)]
pub struct AggregateSession {
    config: AggregateDeviceConfig,
    splicing_plan: ChannelSplicingPlan,
    sub_device_specs: BTreeMap<SubDeviceUid, SubDeviceSpec>,
    sub_device_states: BTreeMap<SubDeviceUid, SubDeviceState>,
    drift_states: BTreeMap<SubDeviceUid, DriftPiState>,
    active_master_uid: SubDeviceUid,
    failover_count: u32,
    event_log: Vec<String>,
}

impl AggregateSession {
    pub fn new(config: AggregateDeviceConfig) -> Result<Self, AggregateSpecError> {
        let splicing_plan = ChannelSplicingPlan::build(&config)?;
        let (mut specs, mut states, mut drifts) =
            (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        let master_domain = config
            .sub_devices
            .iter()
            .find(|s| s.uid == config.master_clock_uid)
            .map_or(ClockDomainId(0), |s| s.clock_domain);
        for sub in &config.sub_devices {
            let is_m = sub.uid == config.master_clock_uid;
            specs.insert(sub.uid.clone(), sub.clone());
            states.insert(sub.uid.clone(), SubDeviceState::Online);
            drifts.insert(
                sub.uid.clone(),
                DriftPiState {
                    sub_device_uid: sub.uid.clone(),
                    is_clock_master: is_m,
                    shares_master_clock_domain: !is_m && sub.clock_domain == master_domain,
                    compensation_enabled: sub.drift_compensation_enabled,
                    integral_ppm: 0.0,
                    filtered_phase_error_frames: 0.0,
                    current_ratio: 1.0,
                    estimated_drift_ppm: 0.0,
                    peak_abs_drift_ppm: 0.0,
                    step_count: 0,
                    saturated_steps: 0,
                    consecutive_xruns: 0,
                },
            );
        }
        let active_master_uid = config.master_clock_uid.clone();
        Ok(Self {
            config,
            splicing_plan,
            sub_device_specs: specs,
            sub_device_states: states,
            drift_states: drifts,
            active_master_uid,
            failover_count: 0,
            event_log: Vec::new(),
        })
    }

    pub fn active_master_uid(&self) -> &SubDeviceUid {
        &self.active_master_uid
    }
    pub fn failover_count(&self) -> u32 {
        self.failover_count
    }
    pub fn drift_state(&self, uid: &SubDeviceUid) -> Option<&DriftPiState> {
        self.drift_states.get(uid)
    }
    fn ensure_known(&self, uid: &SubDeviceUid) -> Result<(), AggregateSpecError> {
        if self.sub_device_states.contains_key(uid) {
            Ok(())
        } else {
            Err(AggregateSpecError::UnknownSubDevice(uid.0.clone()))
        }
    }

    pub fn event_log(&self) -> &[String] {
        self.event_log.as_slice()
    }

    pub fn step_sub_device_drift(
        &mut self,
        uid: &SubDeviceUid,
        sample: DriftTelemetrySample,
    ) -> Result<DriftControlStep, AggregateSpecError> {
        let Some(state) = self.sub_device_states.get(uid).copied() else {
            return Err(AggregateSpecError::UnknownSubDevice(uid.0.clone()));
        };
        let Some(ctrl) = self.drift_states.get_mut(uid) else {
            return Err(AggregateSpecError::UnknownSubDevice(uid.0.clone()));
        };
        if !state.is_active_audio() {
            return Ok(DriftControlStep::bypass(
                ctrl.filtered_phase_error_frames,
                ctrl.integral_ppm,
            ));
        }
        ctrl.step(&self.config.drift_controller, &sample)
    }

    pub fn apply_hotplug_event(
        &mut self,
        event: HotplugEvent,
    ) -> Result<HotplugActionReport, AggregateSpecError> {
        let (ts, report) = match event {
            HotplugEvent::Disconnected { uid, timestamp_ms } => (
                timestamp_ms,
                self.handle_degrade(&uid, SubDeviceState::Disconnected, true)?,
            ),
            HotplugEvent::ClockLockLost { uid, timestamp_ms } => (
                timestamp_ms,
                self.handle_degrade(&uid, SubDeviceState::DegradedMuted, false)?,
            ),
            HotplugEvent::Reconnected {
                uid,
                timestamp_ms,
                sample_rate_hz,
            } => (timestamp_ms, self.handle_reconnect(&uid, sample_rate_hz)?),
            HotplugEvent::XrunBurst {
                uid,
                count,
                timestamp_ms,
            } => (timestamp_ms, self.handle_xrun_burst(&uid, count)?),
        };
        self.event_log
            .push(format!("[{}ms] {}", ts, report.summary_zh));
        Ok(report)
    }

    fn handle_degrade(
        &mut self,
        uid: &SubDeviceUid,
        new_state: SubDeviceState,
        is_disconnect: bool,
    ) -> Result<HotplugActionReport, AggregateSpecError> {
        self.ensure_known(uid)?;
        self.sub_device_states.insert(uid.clone(), new_state);
        let muted = self.splicing_plan.set_sub_device_mute(uid, true);
        if is_disconnect && let Some(ctrl) = self.drift_states.get_mut(uid) {
            ctrl.reset_integrator();
        }
        let mut switched = None;
        if &self.active_master_uid == uid && self.config.hotplug_policy.allow_master_clock_failover
        {
            let mut cands: Vec<&SubDeviceSpec> = self
                .sub_device_specs
                .values()
                .filter(|s| {
                    matches!(
                        self.sub_device_states.get(&s.uid).copied(),
                        Some(SubDeviceState::Online)
                    )
                })
                .collect();
            cands.sort_by(|a, b| {
                b.transport
                    .clock_stability_rank()
                    .cmp(&a.transport.clock_stability_rank())
                    .then_with(|| a.priority_order.cmp(&b.priority_order))
                    .then_with(|| a.uid.cmp(&b.uid))
            });
            if let Some(cand) = cands.first().map(|s| s.uid.clone()) {
                self.promote_master_clock(&cand);
                switched = Some(cand);
            }
        }
        let cause = if is_disconnect {
            "已热插拔掉线"
        } else {
            "丢失硬件时钟锁定"
        };
        let summary_zh = match &switched {
            Some(m) => format!(
                "子设备 {} {}，已静音 {} 入/{} 出并保留索引，主时钟切换至 {}",
                uid, cause, muted.0, muted.1, m
            ),
            None => format!(
                "子设备 {} {}，已静音 {} 入/{} 出并保留索引",
                uid, cause, muted.0, muted.1
            ),
        };
        Ok(HotplugActionReport {
            affected_uid: uid.clone(),
            new_state,
            muted_input_channels: muted.0,
            muted_output_channels: muted.1,
            channel_indices_preserved: true,
            master_clock_switched_to: switched,
            summary_zh,
        })
    }

    fn handle_reconnect(
        &mut self,
        uid: &SubDeviceUid,
        sample_rate_hz: u32,
    ) -> Result<HotplugActionReport, AggregateSpecError> {
        self.ensure_known(uid)?;
        if sample_rate_hz != self.config.target_sample_rate_hz {
            self.sub_device_states
                .insert(uid.clone(), SubDeviceState::DegradedMuted);
            let muted = self.splicing_plan.set_sub_device_mute(uid, true);
            return Ok(HotplugActionReport {
                affected_uid: uid.clone(),
                new_state: SubDeviceState::DegradedMuted,
                muted_input_channels: muted.0,
                muted_output_channels: muted.1,
                channel_indices_preserved: true,
                master_clock_switched_to: None,
                summary_zh: format!(
                    "子设备 {} 重连采样率 {} 赫兹不匹配目标 {} 赫兹，保持静音降级",
                    uid, sample_rate_hz, self.config.target_sample_rate_hz
                ),
            });
        }
        self.splicing_plan.set_sub_device_mute(uid, false);
        if let Some(ctrl) = self.drift_states.get_mut(uid) {
            ctrl.reset_integrator();
            ctrl.consecutive_xruns = 0;
        }
        self.sub_device_states
            .insert(uid.clone(), SubDeviceState::Online);
        Ok(HotplugActionReport {
            affected_uid: uid.clone(),
            new_state: SubDeviceState::Online,
            muted_input_channels: 0,
            muted_output_channels: 0,
            channel_indices_preserved: true,
            master_clock_switched_to: None,
            summary_zh: format!(
                "子设备 {} 已按 {} 赫兹重连恢复并解除静音",
                uid, sample_rate_hz
            ),
        })
    }

    fn handle_xrun_burst(
        &mut self,
        uid: &SubDeviceUid,
        count: u32,
    ) -> Result<HotplugActionReport, AggregateSpecError> {
        let Some(prev) = self.sub_device_states.get(uid).copied() else {
            return Err(AggregateSpecError::UnknownSubDevice(uid.0.clone()));
        };
        let threshold = self.config.hotplug_policy.max_consecutive_xruns_before_mute;
        let Some(ctrl) = self.drift_states.get_mut(uid) else {
            return Err(AggregateSpecError::UnknownSubDevice(uid.0.clone()));
        };
        ctrl.consecutive_xruns = ctrl.consecutive_xruns.saturating_add(count);
        let total = ctrl.consecutive_xruns;
        let (new_state, muted, summary_zh) = if threshold > 0 && total >= threshold {
            self.sub_device_states
                .insert(uid.clone(), SubDeviceState::DegradedMuted);
            let m = self.splicing_plan.set_sub_device_mute(uid, true);
            (
                SubDeviceState::DegradedMuted,
                m,
                format!(
                    "子设备 {} 连续欠载过载 {} 次达阈值 {}，触发静音降级",
                    uid, total, threshold
                ),
            )
        } else {
            (
                prev,
                (0, 0),
                format!(
                    "子设备 {} 发生 {} 次缓冲异常（累计 {} 次）",
                    uid, count, total
                ),
            )
        };
        Ok(HotplugActionReport {
            affected_uid: uid.clone(),
            new_state,
            muted_input_channels: muted.0,
            muted_output_channels: muted.1,
            channel_indices_preserved: true,
            master_clock_switched_to: None,
            summary_zh,
        })
    }

    fn promote_master_clock(&mut self, new_master: &SubDeviceUid) {
        let Some(domain) = self
            .sub_device_specs
            .get(new_master)
            .map(|s| s.clock_domain)
        else {
            return;
        };
        self.active_master_uid = new_master.clone();
        self.failover_count = self.failover_count.saturating_add(1);
        for (uid, ctrl) in &mut self.drift_states {
            let is_m = uid == new_master;
            let same_d = self
                .sub_device_specs
                .get(uid)
                .is_some_and(|s| !is_m && s.clock_domain == domain);
            ctrl.is_clock_master = is_m;
            ctrl.shares_master_clock_domain = same_d;
            if is_m || same_d {
                ctrl.reset_integrator();
            }
        }
    }

    pub fn render_audio_block_protection(
        &self,
        dir: StreamDirection,
        idx: u16,
        samples: &mut [f32],
    ) -> ChannelProtectionOutcome {
        let Some(entry) = self.splicing_plan.lookup_channel(dir, idx) else {
            samples.fill(0.0);
            return ChannelProtectionOutcome::OutOfRangeMuted;
        };
        let online = matches!(
            self.sub_device_states.get(&entry.sub_device_uid).copied(),
            Some(SubDeviceState::Online)
        );
        if entry.muted_by_failover || !online {
            samples.fill(0.0);
            ChannelProtectionOutcome::MutedZeroFilled
        } else {
            ChannelProtectionOutcome::PassedThrough
        }
    }

    pub fn compute_latency_summary(&self) -> AggregateLatencySummary {
        let resampling = self.drift_states.iter().any(|(uid, c)| {
            matches!(
                self.sub_device_states.get(uid).copied(),
                Some(SubDeviceState::Online)
            ) && c.requires_resampling()
        });
        let lookahead = if resampling {
            self.config.drift_controller.resampler_lookahead_frames
        } else {
            0
        };
        let p = &self.splicing_plan;
        let (norm_in, norm_out) = (
            p.max_common_input_latency_frames,
            p.max_common_output_latency_frames,
        );
        let safe_in = if p.total_input_channels > 0 {
            p.aligned_input_safety_offset_frames
        } else {
            0
        };
        let safe_out = if p.total_output_channels > 0 {
            p.aligned_output_safety_offset_frames
        } else {
            0
        };
        let buf = self.config.buffer_size_frames;
        let total_in = norm_in.saturating_add(safe_in).saturating_add(buf);
        let total_out = norm_out
            .saturating_add(safe_out)
            .saturating_add(buf)
            .saturating_add(lookahead);
        let roundtrip = total_in.saturating_add(total_out);
        AggregateLatencySummary {
            buffer_size_frames: self.config.buffer_size_frames,
            resampler_lookahead_frames: lookahead,
            total_input_path_frames: total_in,
            total_output_path_frames: total_out,
            total_roundtrip_frames: roundtrip,
            total_roundtrip_ms: (f64::from(roundtrip)
                / f64::from(self.config.target_sample_rate_hz))
                * 1_000.0,
        }
    }

    pub fn build_health_report(&self) -> DriftHealthReport {
        let mut overall = DriftHealthLevel::Healthy;
        let (mut online_cnt, mut degraded_cnt, mut total_mi, mut total_mo) =
            (0usize, 0usize, 0u16, 0u16);
        let (mut sub_reports, mut recs) = (Vec::new(), Vec::new());

        for (uid, spec) in &self.sub_device_specs {
            let state = match self.sub_device_states.get(uid).copied() {
                Some(s) => s,
                None => SubDeviceState::Disconnected,
            };
            let Some(ctrl) = self.drift_states.get(uid) else {
                continue;
            };
            let muted = self.splicing_plan.count_muted_channels(uid);
            total_mi = total_mi.saturating_add(muted.0);
            total_mo = total_mo.saturating_add(muted.1);
            if state.is_active_audio() {
                online_cnt += 1;
            } else {
                degraded_cnt += 1;
            }

            let abs_ppm = ctrl.estimated_drift_ppm.abs();
            let (level, diagnosis_zh) = if !state.is_active_audio() {
                recs.push(format!(
                    "请检查「{}」连接与采样率，恢复后可自动解除静音",
                    spec.display_name
                ));
                (
                    DriftHealthLevel::DegradedOffline,
                    format!(
                        "设备「{}」，{} 入/{} 出已静音保护",
                        state.label_zh(),
                        muted.0,
                        muted.1
                    ),
                )
            } else if ctrl.is_clock_master {
                (
                    DriftHealthLevel::Healthy,
                    "作为聚合主时钟源运行，无需软件重采样".to_string(),
                )
            } else if ctrl.shares_master_clock_domain {
                (
                    DriftHealthLevel::Healthy,
                    "与主时钟共享硬件时钟域，保持零漂移锁定".to_string(),
                )
            } else if !ctrl.compensation_enabled {
                recs.push(format!(
                    "建议为「{}」开启漂移补偿，避免跨时钟域爆音",
                    spec.display_name
                ));
                (
                    DriftHealthLevel::Warning,
                    "跨时钟域设备未启用漂移补偿，存在滑动风险".to_string(),
                )
            } else if abs_ppm >= self.config.drift_controller.critical_drift_ppm
                || ctrl.saturated_steps > 0
            {
                recs.push(format!(
                    "建议将「{}」与主时钟硬件同步或排查总线稳定性",
                    spec.display_name
                ));
                (
                    DriftHealthLevel::Critical,
                    format!(
                        "漂移偏高（{:+.2} ppm，饱和 {} 次）",
                        ctrl.estimated_drift_ppm, ctrl.saturated_steps
                    ),
                )
            } else if abs_ppm >= self.config.drift_controller.warning_drift_ppm {
                (
                    DriftHealthLevel::Warning,
                    format!(
                        "中度时钟漂移（{:+.2} ppm），比例积分持续跟踪中",
                        ctrl.estimated_drift_ppm
                    ),
                )
            } else {
                (
                    DriftHealthLevel::Healthy,
                    format!(
                        "漂移补偿正常（{:+.2} ppm，峰值 {:.2} ppm）",
                        ctrl.estimated_drift_ppm, ctrl.peak_abs_drift_ppm
                    ),
                )
            };
            if level > overall {
                overall = level;
            }

            sub_reports.push(SubDeviceHealthEntry {
                uid: uid.clone(),
                display_name: spec.display_name.clone(),
                state,
                current_ratio: ctrl.current_ratio,
                estimated_drift_ppm: ctrl.estimated_drift_ppm,
                health_level: level,
                diagnosis_zh,
            });
        }

        let latency = self.compute_latency_summary();
        let summary_zh = format!(
            "聚合设备「{}」状态「{}」，在线 {} 台、异常 {} 台，往返延迟 {} 帧（{:.2} 毫秒）",
            self.config.aggregate_name,
            overall.label_zh(),
            online_cnt,
            degraded_cnt,
            latency.total_roundtrip_frames,
            latency.total_roundtrip_ms
        );
        DriftHealthReport {
            aggregate_name: self.config.aggregate_name.clone(),
            overall_level: overall,
            active_master_uid: self.active_master_uid.clone(),
            failover_count: self.failover_count,
            online_sub_devices: online_cnt,
            muted_input_channels: total_mi,
            muted_output_channels: total_mo,
            latency_summary: latency,
            sub_device_reports: sub_reports,
            summary_zh,
            recommendations_zh: recs,
        }
    }
}

#[cfg(test)]
mod tests;
