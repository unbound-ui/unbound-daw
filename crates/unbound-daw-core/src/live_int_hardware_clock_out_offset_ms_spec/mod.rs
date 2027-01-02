use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const PPQN_MIDI_CLOCK: u32 = 24;
const CLOCKS_PER_SIXTEENTH: u32 = 6;
const MAX_SPP_VALUE: u32 = 16_383;
const MAX_PROFILE_COUNT: usize = 64;
const DEFAULT_MAX_ABS_OFFSET_MS: f64 = 500.0;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DIN_MIDI_BYTE_MS: f64 = 0.32;
const USB_MIDI_PACKET_MS: f64 = 0.125;
const RTP_MIDI_FRAME_MS: f64 = 0.5;
const BLE_MIDI_INTERVAL_MS: f64 = 7.5;
const CV_BRIDGE_LATENCY_MS: f64 = 0.05;
const TIGHT_JITTER_MS: f64 = 0.5;
const ACCEPTABLE_JITTER_MS: f64 = 2.0;
const MARGINAL_JITTER_MS: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiInterfaceKind {
    DinFivePin,
    UsbMidi,
    RtpMidi,
    BleMidi,
    CvClockBridge,
}

impl MidiInterfaceKind {
    pub fn wire_delay_ms(self, byte_count: usize) -> f64 {
        match self {
            Self::DinFivePin => DIN_MIDI_BYTE_MS * (byte_count as f64),
            Self::UsbMidi => USB_MIDI_PACKET_MS,
            Self::RtpMidi => RTP_MIDI_FRAME_MS,
            Self::BleMidi => BLE_MIDI_INTERVAL_MS,
            Self::CvClockBridge => CV_BRIDGE_LATENCY_MS,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::DinFivePin => "标准五针 DIN MIDI",
            Self::UsbMidi => "USB MIDI 直连",
            Self::RtpMidi => "网络 RTP-MIDI",
            Self::BleMidi => "蓝牙 BLE-MIDI",
            Self::CvClockBridge => "CV 时钟桥接器",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockStabilityGrade {
    Tight,
    Acceptable,
    Marginal,
    Unstable,
}

impl ClockStabilityGrade {
    pub fn from_jitter_ms(jitter_ms: f64) -> Self {
        if jitter_ms <= TIGHT_JITTER_MS {
            Self::Tight
        } else if jitter_ms <= ACCEPTABLE_JITTER_MS {
            Self::Acceptable
        } else if jitter_ms <= MARGINAL_JITTER_MS {
            Self::Marginal
        } else {
            Self::Unstable
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Tight => "极稳",
            Self::Acceptable => "良好",
            Self::Marginal => "边缘",
            Self::Unstable => "不稳定",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartBeatAlignmentMode {
    Immediate,
    NextBeat,
    NextBar,
    QuantizedClock { clocks: u32 },
    CountInBars { bars: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiRealtimeMessage {
    TimingClock,
    Start,
    Continue,
    Stop,
    SongPositionPointer { sixteenths: u16 },
}

impl MidiRealtimeMessage {
    pub fn byte_len(self) -> usize {
        match self {
            Self::TimingClock | Self::Start | Self::Continue | Self::Stop => 1,
            Self::SongPositionPointer { .. } => 3,
        }
    }

    pub fn status_byte(self) -> u8 {
        match self {
            Self::TimingClock => 0xF8,
            Self::Start => 0xFA,
            Self::Continue => 0xFB,
            Self::Stop => 0xFC,
            Self::SongPositionPointer { .. } => 0xF2,
        }
    }

    pub fn encode_bytes(self) -> Vec<u8> {
        match self {
            Self::TimingClock | Self::Start | Self::Continue | Self::Stop => {
                vec![self.status_byte()]
            }
            Self::SongPositionPointer { sixteenths } => {
                let lsb = (sixteenths & 0x7F) as u8;
                let msb = ((sixteenths >> 7) & 0x7F) as u8;
                vec![0xF2, lsb, msb]
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledClockMessage {
    pub send_ms: f64,
    pub send_sample: i64,
    pub message: MidiRealtimeMessage,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeSignatureSpec {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignatureSpec {
    pub fn validate(&self) -> Result<(), ClockOutOffsetError> {
        if self.numerator == 0 || self.numerator > 32 {
            return Err(ClockOutOffsetError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        if !matches!(self.denominator, 1 | 2 | 4 | 8 | 16) {
            return Err(ClockOutOffsetError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn clocks_per_beat(&self) -> u32 {
        (PPQN_MIDI_CLOCK * 4) / (self.denominator as u32)
    }

    pub fn clocks_per_bar(&self) -> u32 {
        self.clocks_per_beat() * (self.numerator as u32)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardwareClockOutProfile {
    pub port_id: String,
    pub device_name: String,
    pub interface_kind: MidiInterfaceKind,
    pub user_offset_ms: f64,
    pub driver_latency_ms: f64,
    pub hardware_jitter_ms: f64,
    pub send_start_message: bool,
    pub send_spp_on_continue: bool,
    pub send_stop_on_pause: bool,
    pub enabled: bool,
    pub max_abs_offset_ms: f64,
}

impl HardwareClockOutProfile {
    pub fn new(
        port_id: impl Into<String>,
        device_name: impl Into<String>,
        interface_kind: MidiInterfaceKind,
    ) -> Self {
        Self {
            port_id: port_id.into(),
            device_name: device_name.into(),
            interface_kind,
            user_offset_ms: 0.0,
            driver_latency_ms: 0.0,
            hardware_jitter_ms: 0.0,
            send_start_message: true,
            send_spp_on_continue: true,
            send_stop_on_pause: true,
            enabled: true,
            max_abs_offset_ms: DEFAULT_MAX_ABS_OFFSET_MS,
        }
    }

    pub fn validate(&self) -> Result<(), ClockOutOffsetError> {
        let trimmed = self.port_id.trim();
        if trimmed.is_empty() || trimmed.len() > 64 {
            return Err(ClockOutOffsetError::InvalidPortId(self.port_id.clone()));
        }
        if self.device_name.trim().is_empty() {
            return Err(ClockOutOffsetError::EmptyDeviceName(self.port_id.clone()));
        }
        if !self.max_abs_offset_ms.is_finite() || self.max_abs_offset_ms <= 0.0 {
            return Err(ClockOutOffsetError::InvalidOffsetBound {
                port_id: self.port_id.clone(),
                bound_ms: self.max_abs_offset_ms,
            });
        }
        if !self.user_offset_ms.is_finite() || self.user_offset_ms.abs() > self.max_abs_offset_ms {
            return Err(ClockOutOffsetError::OffsetOutOfRange {
                port_id: self.port_id.clone(),
                offset_ms: self.user_offset_ms,
                bound_ms: self.max_abs_offset_ms,
            });
        }
        if !self.driver_latency_ms.is_finite() || self.driver_latency_ms < 0.0 {
            return Err(ClockOutOffsetError::NegativeLatency {
                port_id: self.port_id.clone(),
                value_ms: self.driver_latency_ms,
            });
        }
        if !self.hardware_jitter_ms.is_finite() || self.hardware_jitter_ms < 0.0 {
            return Err(ClockOutOffsetError::NegativeJitter {
                port_id: self.port_id.clone(),
                value_ms: self.hardware_jitter_ms,
            });
        }
        Ok(())
    }

    pub fn effective_offset_ms(&self, message_bytes: usize) -> f64 {
        let wire_ms = self.interface_kind.wire_delay_ms(message_bytes);
        self.user_offset_ms - self.driver_latency_ms - wire_ms
    }

    pub fn stability_grade(&self) -> ClockStabilityGrade {
        ClockStabilityGrade::from_jitter_ms(self.hardware_jitter_ms)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StartAlignmentRequest {
    pub bpm: f64,
    pub sample_rate_hz: u32,
    pub current_clock_pulse: u64,
    pub time_signature: TimeSignatureSpec,
    pub alignment_mode: StartBeatAlignmentMode,
    pub resume_from_continue: bool,
    pub follow_pulses: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignedStartPlan {
    pub port_id: String,
    pub device_name: String,
    pub alignment_mode: StartBeatAlignmentMode,
    pub target_clock_pulse: u64,
    pub target_bar: u64,
    pub target_beat: u32,
    pub nominal_start_ms: f64,
    pub serial_wire_ms: f64,
    pub effective_offset_ms: f64,
    pub scheduled_send_ms: f64,
    pub scheduled_send_sample: i64,
    pub spp_value: Option<u16>,
    pub requires_pre_roll: bool,
    pub pre_roll_ms: f64,
    pub stability_grade: ClockStabilityGrade,
    pub messages: Vec<ScheduledClockMessage>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultiPortAlignmentReport {
    pub bpm: f64,
    pub sample_rate_hz: u32,
    pub clock_interval_ms: f64,
    pub target_clock_pulse: u64,
    pub max_lookahead_ms: f64,
    pub max_jitter_ms: f64,
    pub earliest_send_ms: f64,
    pub latest_send_ms: f64,
    pub skew_spread_ms: f64,
    pub per_port_plans: BTreeMap<String, AlignedStartPlan>,
    pub degraded_ports: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClockOutOffsetError {
    InvalidBpm(f64),
    InvalidSampleRate(u32),
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidPortId(String),
    EmptyDeviceName(String),
    DuplicatePortId(String),
    PortNotFound(String),
    MaxPortsExceeded(usize),
    InvalidOffsetBound {
        port_id: String,
        bound_ms: f64,
    },
    OffsetOutOfRange {
        port_id: String,
        offset_ms: f64,
        bound_ms: f64,
    },
    NegativeLatency {
        port_id: String,
        value_ms: f64,
    },
    NegativeJitter {
        port_id: String,
        value_ms: f64,
    },
    InvalidQuantizeClocks(u32),
    ZeroCountInBars,
    SongPositionOutOfRange(u64),
    NoEnabledPorts,
}

impl fmt::Display for ClockOutOffsetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBpm(bpm) => {
                write!(
                    f,
                    "速度 BPM 无效：{bpm}，必须在 {MIN_BPM} 至 {MAX_BPM} 之间且为有限值"
                )
            }
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率无效：{rate} Hz，必须在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz 之间"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号无效：{numerator}/{denominator}，分子须为 1 至 32，分母须为 1、2、4、8 或 16"
                )
            }
            Self::InvalidPortId(port_id) => {
                write!(
                    f,
                    "硬件 MIDI 端口标识无效：「{port_id}」，长度须为 1 至 64 字符且不可为空白"
                )
            }
            Self::EmptyDeviceName(port_id) => {
                write!(f, "端口「{port_id}」的硬件设备名称不可为空")
            }
            Self::DuplicatePortId(port_id) => {
                write!(f, "硬件 MIDI 端口标识重复：「{port_id}」已存在")
            }
            Self::PortNotFound(port_id) => {
                write!(f, "未找到指定的硬件 MIDI 端口：「{port_id}」")
            }
            Self::MaxPortsExceeded(limit) => {
                write!(f, "外部硬件 MIDI 时钟输出端口数量超过上限：{limit}")
            }
            Self::InvalidOffsetBound { port_id, bound_ms } => {
                write!(
                    f,
                    "端口「{port_id}」的偏移上限无效：{bound_ms} ms，必须为正的有限值"
                )
            }
            Self::OffsetOutOfRange {
                port_id,
                offset_ms,
                bound_ms,
            } => {
                write!(
                    f,
                    "端口「{port_id}」的时钟偏移补偿 {offset_ms} ms 超出允许范围 ±{bound_ms} ms"
                )
            }
            Self::NegativeLatency { port_id, value_ms } => {
                write!(
                    f,
                    "端口「{port_id}」的驱动延迟不可为负或非有限值：{value_ms} ms"
                )
            }
            Self::NegativeJitter { port_id, value_ms } => {
                write!(
                    f,
                    "端口「{port_id}」的硬件抖动不可为负或非有限值：{value_ms} ms"
                )
            }
            Self::InvalidQuantizeClocks(clocks) => {
                write!(f, "量化时钟脉冲数无效：{clocks}，必须大于 0")
            }
            Self::ZeroCountInBars => write!(f, "预备拍小节数必须至少为 1 小节"),
            Self::SongPositionOutOfRange(spp) => {
                write!(
                    f,
                    "MIDI 歌曲位置指针超出 14 位上限：{spp}，最大支持 {MAX_SPP_VALUE}"
                )
            }
            Self::NoEnabledPorts => write!(f, "当前没有已启用的外部硬件 MIDI 时钟输出端口"),
        }
    }
}

impl std::error::Error for ClockOutOffsetError {}

pub fn midi_clock_interval_ms(bpm: f64) -> Result<f64, ClockOutOffsetError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(ClockOutOffsetError::InvalidBpm(bpm));
    }
    Ok(60_000.0 / (bpm * (PPQN_MIDI_CLOCK as f64)))
}

pub fn ms_to_samples(ms: f64, sample_rate_hz: u32) -> Result<i64, ClockOutOffsetError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(ClockOutOffsetError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(((ms * (sample_rate_hz as f64)) / 1000.0).round() as i64)
}

pub fn align_target_clock_pulse(
    current_clock_pulse: u64,
    time_signature: &TimeSignatureSpec,
    mode: StartBeatAlignmentMode,
) -> Result<u64, ClockOutOffsetError> {
    time_signature.validate()?;
    let target = match mode {
        StartBeatAlignmentMode::Immediate => current_clock_pulse,
        StartBeatAlignmentMode::NextBeat => {
            let step = time_signature.clocks_per_beat() as u64;
            let rem = current_clock_pulse % step;
            if rem == 0 {
                current_clock_pulse
            } else {
                current_clock_pulse.saturating_add(step - rem)
            }
        }
        StartBeatAlignmentMode::NextBar => {
            let step = time_signature.clocks_per_bar() as u64;
            let rem = current_clock_pulse % step;
            if rem == 0 {
                current_clock_pulse
            } else {
                current_clock_pulse.saturating_add(step - rem)
            }
        }
        StartBeatAlignmentMode::QuantizedClock { clocks } => {
            if clocks == 0 {
                return Err(ClockOutOffsetError::InvalidQuantizeClocks(clocks));
            }
            let step = clocks as u64;
            let rem = current_clock_pulse % step;
            if rem == 0 {
                current_clock_pulse
            } else {
                current_clock_pulse.saturating_add(step - rem)
            }
        }
        StartBeatAlignmentMode::CountInBars { bars } => {
            if bars == 0 {
                return Err(ClockOutOffsetError::ZeroCountInBars);
            }
            let bar_clocks = time_signature.clocks_per_bar() as u64;
            let rem = current_clock_pulse % bar_clocks;
            let base = if rem == 0 {
                current_clock_pulse
            } else {
                current_clock_pulse.saturating_add(bar_clocks - rem)
            };
            base.saturating_add(bar_clocks.saturating_mul(bars as u64))
        }
    };
    Ok(target)
}

pub fn clock_pulse_to_spp(clock_pulse: u64) -> Result<u16, ClockOutOffsetError> {
    let spp = clock_pulse / (CLOCKS_PER_SIXTEENTH as u64);
    if spp > (MAX_SPP_VALUE as u64) {
        return Err(ClockOutOffsetError::SongPositionOutOfRange(spp));
    }
    Ok(spp as u16)
}

#[derive(Debug, Clone, Default)]
pub struct HardwareClockOutSpec {
    profiles: BTreeMap<String, HardwareClockOutProfile>,
}

impl HardwareClockOutSpec {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
        }
    }

    pub fn register_profile(
        &mut self,
        profile: HardwareClockOutProfile,
    ) -> Result<(), ClockOutOffsetError> {
        profile.validate()?;
        if self.profiles.contains_key(&profile.port_id) {
            return Err(ClockOutOffsetError::DuplicatePortId(profile.port_id));
        }
        if self.profiles.len() >= MAX_PROFILE_COUNT {
            return Err(ClockOutOffsetError::MaxPortsExceeded(MAX_PROFILE_COUNT));
        }
        self.profiles.insert(profile.port_id.clone(), profile);
        Ok(())
    }

    pub fn update_offset_ms(
        &mut self,
        port_id: &str,
        offset_ms: f64,
    ) -> Result<(), ClockOutOffsetError> {
        let profile = self
            .profiles
            .get_mut(port_id)
            .ok_or_else(|| ClockOutOffsetError::PortNotFound(port_id.to_string()))?;
        let mut candidate = profile.clone();
        candidate.user_offset_ms = offset_ms;
        candidate.validate()?;
        profile.user_offset_ms = offset_ms;
        Ok(())
    }

    pub fn remove_profile(
        &mut self,
        port_id: &str,
    ) -> Result<HardwareClockOutProfile, ClockOutOffsetError> {
        self.profiles
            .remove(port_id)
            .ok_or_else(|| ClockOutOffsetError::PortNotFound(port_id.to_string()))
    }

    pub fn get_profile(&self, port_id: &str) -> Option<&HardwareClockOutProfile> {
        self.profiles.get(port_id)
    }

    pub fn profile_count(&self) -> usize {
        self.profiles.len()
    }

    pub fn enabled_port_ids(&self) -> BTreeSet<String> {
        self.profiles
            .iter()
            .filter(|(_, profile)| profile.enabled)
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn plan_port(
        &self,
        port_id: &str,
        request: &StartAlignmentRequest,
    ) -> Result<AlignedStartPlan, ClockOutOffsetError> {
        let profile = self
            .profiles
            .get(port_id)
            .ok_or_else(|| ClockOutOffsetError::PortNotFound(port_id.to_string()))?;
        build_port_plan(profile, request)
    }

    pub fn plan_all_enabled(
        &self,
        request: &StartAlignmentRequest,
    ) -> Result<MultiPortAlignmentReport, ClockOutOffsetError> {
        let clock_interval_ms = midi_clock_interval_ms(request.bpm)?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&request.sample_rate_hz) {
            return Err(ClockOutOffsetError::InvalidSampleRate(
                request.sample_rate_hz,
            ));
        }
        let target_clock_pulse = align_target_clock_pulse(
            request.current_clock_pulse,
            &request.time_signature,
            request.alignment_mode,
        )?;

        let mut per_port_plans = BTreeMap::new();
        let mut degraded_ports = BTreeSet::new();
        let mut max_lookahead_ms = 0.0_f64;
        let mut max_jitter_ms = 0.0_f64;
        let mut earliest_send_ms = f64::INFINITY;
        let mut latest_send_ms = f64::NEG_INFINITY;

        for (port_id, profile) in &self.profiles {
            if !profile.enabled {
                continue;
            }
            let plan = build_port_plan(profile, request)?;
            if plan.pre_roll_ms > max_lookahead_ms {
                max_lookahead_ms = plan.pre_roll_ms;
            }
            if profile.hardware_jitter_ms > max_jitter_ms {
                max_jitter_ms = profile.hardware_jitter_ms;
            }
            if plan.scheduled_send_ms < earliest_send_ms {
                earliest_send_ms = plan.scheduled_send_ms;
            }
            if plan.scheduled_send_ms > latest_send_ms {
                latest_send_ms = plan.scheduled_send_ms;
            }
            if matches!(
                plan.stability_grade,
                ClockStabilityGrade::Marginal | ClockStabilityGrade::Unstable
            ) {
                degraded_ports.insert(port_id.clone());
            }
            per_port_plans.insert(port_id.clone(), plan);
        }

        if per_port_plans.is_empty() {
            return Err(ClockOutOffsetError::NoEnabledPorts);
        }

        let skew_spread_ms = latest_send_ms - earliest_send_ms;

        Ok(MultiPortAlignmentReport {
            bpm: request.bpm,
            sample_rate_hz: request.sample_rate_hz,
            clock_interval_ms,
            target_clock_pulse,
            max_lookahead_ms,
            max_jitter_ms,
            earliest_send_ms,
            latest_send_ms,
            skew_spread_ms,
            per_port_plans,
            degraded_ports,
        })
    }

    pub fn format_summary_zh(&self, report: &MultiPortAlignmentReport) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "外部硬件 MIDI 时钟对齐方案：BPM={:.2}，采样率={} Hz，目标脉冲={}，最大预读={:.3} ms，端口时差跨度={:.3} ms\n",
            report.bpm,
            report.sample_rate_hz,
            report.target_clock_pulse,
            report.max_lookahead_ms,
            report.skew_spread_ms
        ));
        for (port_id, plan) in &report.per_port_plans {
            let interface_name = self
                .profiles
                .get(port_id)
                .map(|p| p.interface_kind.display_name())
                .unwrap_or("未知接口");
            out.push_str(&format!(
                "- {}（{}，{}）：第 {} 小节第 {} 拍，有效偏移 {:.3} ms，发送时刻 {:.3} ms（样本 {}），稳定性：{}\n",
                plan.device_name,
                port_id,
                interface_name,
                plan.target_bar,
                plan.target_beat,
                plan.effective_offset_ms,
                plan.scheduled_send_ms,
                plan.scheduled_send_sample,
                plan.stability_grade.display_name()
            ));
        }
        out
    }
}

fn build_port_plan(
    profile: &HardwareClockOutProfile,
    request: &StartAlignmentRequest,
) -> Result<AlignedStartPlan, ClockOutOffsetError> {
    profile.validate()?;
    let clock_interval_ms = midi_clock_interval_ms(request.bpm)?;
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&request.sample_rate_hz) {
        return Err(ClockOutOffsetError::InvalidSampleRate(
            request.sample_rate_hz,
        ));
    }
    let target_clock_pulse = align_target_clock_pulse(
        request.current_clock_pulse,
        &request.time_signature,
        request.alignment_mode,
    )?;

    let clocks_per_beat = request.time_signature.clocks_per_beat() as u64;
    let clocks_per_bar = request.time_signature.clocks_per_bar() as u64;
    let target_bar = (target_clock_pulse / clocks_per_bar) + 1;
    let target_beat = ((target_clock_pulse % clocks_per_bar) / clocks_per_beat) as u32 + 1;

    let delta_pulses = target_clock_pulse.saturating_sub(request.current_clock_pulse);
    let nominal_start_ms = (delta_pulses as f64) * clock_interval_ms;

    let spp_value = if request.resume_from_continue && profile.send_spp_on_continue {
        Some(clock_pulse_to_spp(target_clock_pulse)?)
    } else {
        None
    };

    let lead_message_bytes = if let Some(sixteenths) = spp_value {
        MidiRealtimeMessage::SongPositionPointer { sixteenths }.byte_len()
    } else {
        1
    };
    let serial_wire_ms = profile.interface_kind.wire_delay_ms(lead_message_bytes);
    let effective_offset_ms = profile.effective_offset_ms(lead_message_bytes);
    let scheduled_send_ms = nominal_start_ms + effective_offset_ms;
    let scheduled_send_sample = ms_to_samples(scheduled_send_ms, request.sample_rate_hz)?;

    let requires_pre_roll = scheduled_send_ms < 0.0;
    let pre_roll_ms = if requires_pre_roll {
        -scheduled_send_ms
    } else {
        0.0
    };

    let mut messages = Vec::new();
    let mut cursor_ms = scheduled_send_ms;

    if let Some(sixteenths) = spp_value {
        let spp_msg = MidiRealtimeMessage::SongPositionPointer { sixteenths };
        let send_sample = ms_to_samples(cursor_ms, request.sample_rate_hz)?;
        messages.push(ScheduledClockMessage {
            send_ms: cursor_ms,
            send_sample,
            message: spp_msg,
        });
        cursor_ms += profile.interface_kind.wire_delay_ms(spp_msg.byte_len());
    }

    if profile.send_start_message {
        let transport_msg = if request.resume_from_continue {
            MidiRealtimeMessage::Continue
        } else {
            MidiRealtimeMessage::Start
        };
        let send_sample = ms_to_samples(cursor_ms, request.sample_rate_hz)?;
        messages.push(ScheduledClockMessage {
            send_ms: cursor_ms,
            send_sample,
            message: transport_msg,
        });
    }

    for pulse_index in 0..request.follow_pulses {
        let pulse_ms = scheduled_send_ms + (pulse_index as f64) * clock_interval_ms;
        let pulse_sample = ms_to_samples(pulse_ms, request.sample_rate_hz)?;
        messages.push(ScheduledClockMessage {
            send_ms: pulse_ms,
            send_sample: pulse_sample,
            message: MidiRealtimeMessage::TimingClock,
        });
    }

    Ok(AlignedStartPlan {
        port_id: profile.port_id.clone(),
        device_name: profile.device_name.clone(),
        alignment_mode: request.alignment_mode,
        target_clock_pulse,
        target_bar,
        target_beat,
        nominal_start_ms,
        serial_wire_ms,
        effective_offset_ms,
        scheduled_send_ms,
        scheduled_send_sample,
        spp_value,
        requires_pre_roll,
        pre_roll_ms,
        stability_grade: profile.stability_grade(),
        messages,
    })
}

#[cfg(test)]
mod tests;
